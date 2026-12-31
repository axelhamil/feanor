#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use syn::visit::{self, Visit};
use syn::{
    Attribute, ItemImpl, ItemMod, ItemTrait, ItemUse, LitStr, Macro, Meta, UseTree, Visibility,
};

const LOOKAROUND_PATTERNS: &[&str] = &[
    "feanor-check-docs/src/domain/model.rs",
    "feanor-ci/src/report/causes.rs",
];

const RUSTIX_OUTSIDE_INFRA: &[&str] = &[
    "feanor-auto-upgrade/src/app/trust.rs",
    "feanor-kit/src/os/space.rs",
];

const CODE_SUFFIXES: &[&str] = &[
    "_CHILD_FAILED",
    "_INTERRUPTED",
    "_INVALID",
    "_NOT_FOUND",
    "_PROVIDER_FAILURE",
    "_REFUSED",
    "_UNAVAILABLE",
    "_USAGE",
];

const CI_SHARED: &[&str] = &["badges_branch", "jobs", "model", "results"];

const INFRA: &[&str] = &[
    "feanor-ci/src/results.rs",
    "feanor-kit/src/machine/",
    "feanor-kit/src/pattern.rs",
    "feanor-kit/src/process/",
    "feanor-kit/src/terminal/",
];

const ROOTS: &[&str] = &[
    "feanor/src/main.rs",
    "feanor/src/commands/",
    "feanor-ci/src/main.rs",
    "feanor-ci/src/commands/",
    "feanor-apps/src/bin/",
];

const LAYER_LINTS: &[&str] = &["disallowed_methods", "print_stdout", "print_stderr"];

const PANIC_LINTS: &[&str] = &[
    "unwrap_used",
    "expect_used",
    "panic",
    "indexing_slicing",
    "string_slice",
];

const LINT_GROUPS: &[&str] = &["all", "style", "restriction"];

const DOMAIN_BANNED: &[&str] = &[
    "crate::app",
    "crate::infra",
    "rustix",
    "std::env",
    "std::fs",
    "std::io::stderr",
    "std::io::stdin",
    "std::io::stdout",
    "std::net",
    "std::process",
    "std::time::Instant",
    "std::time::SystemTime",
    "tempfile",
    "walkdir",
];

const DOMAIN_KIT_VALUES: &[&str] = &[
    "feanor_kit::Answer",
    "feanor_kit::Invocation",
    "feanor_kit::Pattern",
    "feanor_kit::PatternInvalid",
    "feanor_kit::Revision",
    "feanor_kit::git::remote",
    "feanor_kit::os::partitions::Partition",
];

const NOT_PORTS: &[&str] = &["Coded", "Settings"];

#[derive(Default)]
struct Source {
    file: String,
    module: Vec<String>,
    aliases: BTreeMap<String, String>,
    paths: BTreeSet<String>,
    allowed_lints: BTreeSet<String>,
    traits: Vec<String>,
    implemented: Vec<String>,
    codes: Vec<String>,
    test_modules: Vec<String>,
}

impl Source {
    fn resolved(&self, segments: &[String]) -> String {
        let up = segments
            .iter()
            .take_while(|segment| ["self", "super"].contains(&segment.as_str()))
            .filter(|segment| *segment == "super")
            .count();
        let relative = segments[0] == "self" || segments[0] == "super";
        if relative {
            let rest = segments
                .iter()
                .skip_while(|segment| ["self", "super"].contains(&segment.as_str()));
            let kept = self.module.len().saturating_sub(up);
            return std::iter::once(&"crate".to_owned())
                .chain(&self.module[..kept])
                .chain(rest)
                .cloned()
                .collect::<Vec<_>>()
                .join("::");
        }
        match self.aliases.get(&segments[0]) {
            Some(target) => std::iter::once(target)
                .chain(&segments[1..])
                .cloned()
                .collect::<Vec<_>>()
                .join("::"),
            None => segments.join("::"),
        }
    }

    fn import(&mut self, tree: &UseTree, prefix: &[String]) {
        let mut segments = prefix.to_vec();
        match tree {
            UseTree::Path(path) => {
                segments.push(path.ident.to_string());
                self.import(&path.tree, &segments);
            }
            UseTree::Group(group) => {
                for item in &group.items {
                    self.import(item, prefix);
                }
            }
            UseTree::Name(name) if name.ident == "self" => {
                let bound = segments.last().unwrap().clone();
                self.bind(bound, &segments);
            }
            UseTree::Name(name) => {
                segments.push(name.ident.to_string());
                self.bind(name.ident.to_string(), &segments);
            }
            UseTree::Rename(rename) => {
                if rename.ident != "self" {
                    segments.push(rename.ident.to_string());
                }
                self.bind(rename.rename.to_string(), &segments);
            }
            UseTree::Glob(_) => {
                segments.push("*".to_owned());
                let path = self.resolved(&segments);
                self.paths.insert(path);
            }
        }
    }

    fn bind(&mut self, name: String, segments: &[String]) {
        let path = self.resolved(segments);
        self.paths.insert(path.clone());
        self.aliases.insert(name, path);
    }

    fn is_under(&self, places: &[&str]) -> bool {
        places.iter().any(|place| {
            self.file == *place || (place.ends_with('/') && self.file.starts_with(place))
        })
    }

    fn allows(&self, lints: &[&str]) -> bool {
        self.allowed_lints
            .iter()
            .any(|lint| lints.contains(&lint.as_str()) || LINT_GROUPS.contains(&lint.as_str()))
    }
}

struct Imports<'a>(&'a mut Source);

impl<'ast> Visit<'ast> for Imports<'_> {
    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        if is_test_only(&item.attrs) || item.content.is_none() {
            return;
        }
        self.0.module.push(item.ident.to_string());
        visit::visit_item_mod(self, item);
        self.0.module.pop();
    }

    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        if !is_test_only(&item.attrs) {
            self.0.import(&item.tree, &[]);
        }
    }
}

struct Literals<'a>(&'a mut Vec<String>);

impl<'ast> Visit<'ast> for Literals<'_> {
    fn visit_lit_str(&mut self, literal: &'ast LitStr) {
        self.0.push(literal.value());
    }
}

struct Items<'a>(&'a mut Source);

impl<'ast> Visit<'ast> for Items<'_> {
    fn visit_attribute(&mut self, attribute: &'ast Attribute) {
        self.0.allowed_lints.extend(allowed_lints(attribute));
    }

    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        if is_test_only(&item.attrs) {
            self.0.test_modules.push(item.ident.to_string());
            return;
        }
        if item.content.is_some() {
            self.0.module.push(item.ident.to_string());
            visit::visit_item_mod(self, item);
            self.0.module.pop();
        }
    }

    fn visit_item_trait(&mut self, item: &'ast ItemTrait) {
        if matches!(item.vis, Visibility::Public(_) | Visibility::Restricted(_)) {
            self.0.traits.push(item.ident.to_string());
        }
        visit::visit_item_trait(self, item);
    }

    fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
        if is_test_only(&item.attrs) {
            return;
        }
        if let Some((path, _)) = &item.trait_ {
            let name = path.segments.last().unwrap().ident.to_string();
            if name == "Coded" {
                Literals(&mut self.0.codes).visit_item_impl(item);
            }
            self.0.implemented.push(name);
        }
        visit::visit_item_impl(self, item);
    }

    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        for attribute in &item.attrs {
            self.visit_attribute(attribute);
        }
    }

    fn visit_macro(&mut self, item: &'ast Macro) {
        let text: String = item.tokens.to_string().split_whitespace().collect();
        let words = text.split(|character: char| {
            !(character.is_alphanumeric() || character == '_' || character == ':')
        });
        for word in words {
            let segments: Vec<String> = word
                .split("::")
                .filter(|segment| !segment.is_empty())
                .map(str::to_owned)
                .collect();
            if segments.len() > 1 {
                let resolved = self.0.resolved(&segments);
                self.0.paths.insert(resolved);
            }
        }
        visit::visit_macro(self, item);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        if segments.len() > 1 {
            let resolved = self.0.resolved(&segments);
            self.0.paths.insert(resolved);
        }
        visit::visit_path(self, path);
    }
}

fn tokens(attribute: &Attribute) -> (String, String) {
    let name = attribute.path().segments.last().unwrap().ident.to_string();
    let Meta::List(list) = &attribute.meta else {
        return (name, String::new());
    };
    let text = list.tokens.to_string();
    (name, text.split_whitespace().collect())
}

fn is_test_only(attributes: &[Attribute]) -> bool {
    attributes
        .iter()
        .map(tokens)
        .any(|(name, condition)| name == "cfg" && condition == "test")
}

fn allowed_lints(attribute: &Attribute) -> Vec<String> {
    let (name, text) = tokens(attribute);
    let lints = match name.as_str() {
        "allow" | "expect" | "warn" => text.as_str(),
        "cfg_attr" if !text.starts_with("test,") => text.as_str(),
        _ => return Vec::new(),
    };
    lints
        .split([',', '(', ')'])
        .filter_map(|lint| lint.strip_prefix("clippy::"))
        .map(str::to_owned)
        .collect()
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn module_of(file: &str) -> Vec<String> {
    let (_, inside) = file.split_once("/src/").unwrap();
    let mut module: Vec<String> = inside
        .trim_end_matches(".rs")
        .split('/')
        .map(str::to_owned)
        .collect();
    if ["mod", "lib", "main"].contains(&module.last().unwrap().as_str()) {
        module.pop();
    }
    module
}

fn source(root: &Path, path: &Path) -> Source {
    let file = path.strip_prefix(root).unwrap().display().to_string();
    let syntax = syn::parse_file(&fs::read_to_string(path).unwrap())
        .unwrap_or_else(|error| panic!("{file}: {error}"));
    let mut source = Source {
        module: module_of(&file),
        file,
        ..Source::default()
    };
    Imports(&mut source).visit_file(&syntax);
    Items(&mut source).visit_file(&syntax);
    source
}

fn production_sources() -> Vec<Source> {
    let root = workspace();
    let sources: Vec<Source> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path().join("src"))
        .filter(|src| src.is_dir())
        .flat_map(walkdir::WalkDir::new)
        .map(|entry| entry.unwrap().into_path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .map(|path| source(&root, &path))
        .filter(|source| !source.file.starts_with("feanor-testkit/"))
        .collect();

    let test_only: BTreeSet<(String, Vec<String>)> = sources
        .iter()
        .flat_map(|source| {
            source.test_modules.iter().map(|name| {
                let mut module = source.module.clone();
                module.push(name.clone());
                (crate_of(source), module)
            })
        })
        .collect();

    sources
        .into_iter()
        .filter(|source| {
            !test_only.iter().any(|(krate, module)| {
                *krate == crate_of(source) && source.module.starts_with(module)
            })
        })
        .collect()
}

fn crate_of(source: &Source) -> String {
    source.file.split('/').next().unwrap().to_owned()
}

fn is_or_is_under(path: &str, parent: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
}

fn files_allowing_a_layer_lint_out_of_place() -> BTreeSet<String> {
    production_sources()
        .into_iter()
        .filter(|source| source.allows(LAYER_LINTS))
        .filter(|source| !source.is_under(INFRA) && !source.is_under(ROOTS))
        .filter(|source| !source.module.iter().any(|segment| segment == "infra"))
        .map(|source| source.file)
        .collect()
}

fn is_an_item_of_the_crate_root(path: &str, modules: &BTreeSet<String>) -> bool {
    path.strip_prefix("crate::")
        .and_then(|rest| rest.split("::").next())
        .is_some_and(|first| !modules.contains(first))
}

fn is_a_code(literal: &str) -> bool {
    let upper_snake = literal.split('_').all(|word| {
        !word.is_empty()
            && word
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    });
    upper_snake && CODE_SUFFIXES.iter().any(|suffix| literal.ends_with(suffix))
}

fn domain_offence(path: &str) -> Option<String> {
    if let Some(banned) = DOMAIN_BANNED
        .iter()
        .find(|banned| is_or_is_under(path, banned))
    {
        return Some((*banned).to_owned());
    }
    let is_a_value = DOMAIN_KIT_VALUES
        .iter()
        .any(|value| is_or_is_under(path, value));
    if !is_or_is_under(path, "feanor_kit") || is_a_value {
        return None;
    }
    Some(path.split("::").take(2).collect::<Vec<_>>().join("::"))
}

#[test]
fn disallowed_allows_live_only_in_infra_or_roots() {
    let lookarounds = LOOKAROUND_PATTERNS
        .iter()
        .map(|&file| file.to_owned())
        .collect();

    assert_eq!(files_allowing_a_layer_lint_out_of_place(), lookarounds);
}

#[test]
fn a_lookaround_pattern_lifts_the_ban_for_its_function_only() {
    let whole_files: Vec<String> = LOOKAROUND_PATTERNS
        .iter()
        .map(|&file| file.to_owned())
        .filter(|file| {
            let text = fs::read_to_string(workspace().join(file)).unwrap();
            syn::parse_file(&text)
                .unwrap()
                .attrs
                .iter()
                .any(|attribute| !allowed_lints(attribute).is_empty())
        })
        .collect();

    assert_eq!(whole_files, Vec::<String>::new());
}

#[test]
fn domain_imports_no_io() {
    let offenders: Vec<String> = production_sources()
        .iter()
        .filter(|source| source.module.first().is_some_and(|layer| layer == "domain"))
        .flat_map(|source| {
            source
                .paths
                .iter()
                .filter_map(|path| domain_offence(path))
                .map(|offence| format!("{} -> {offence}", source.file))
        })
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn a_domain_names_the_module_of_what_it_takes_from_its_crate() {
    let sources = production_sources();
    let modules_of = |krate: &str| -> BTreeSet<String> {
        sources
            .iter()
            .filter(|source| crate_of(source) == krate)
            .filter_map(|source| source.module.first().cloned())
            .collect()
    };

    let offenders: Vec<String> = sources
        .iter()
        .filter(|source| source.module.first().is_some_and(|layer| layer == "domain"))
        .flat_map(|source| {
            let modules = modules_of(&crate_of(source));
            source
                .paths
                .iter()
                .filter(move |path| is_an_item_of_the_crate_root(path, &modules))
                .map(|path| format!("{} -> {path}", source.file))
        })
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn rustix_is_called_only_in_infra_or_roots() {
    let callers: BTreeSet<String> = production_sources()
        .into_iter()
        .filter(|source| !source.is_under(INFRA) && !source.is_under(ROOTS))
        .filter(|source| !source.module.iter().any(|segment| segment == "infra"))
        .filter(|source| {
            source
                .paths
                .iter()
                .any(|path| is_or_is_under(path, "rustix"))
        })
        .map(|source| source.file)
        .collect();

    let named = RUSTIX_OUTSIDE_INFRA
        .iter()
        .map(|&file| file.to_owned())
        .collect();

    assert_eq!(callers, named);
}

#[test]
fn every_error_code_is_upper_snake_with_a_known_suffix() {
    let sources = production_sources();
    let codes: Vec<(&String, &String)> = sources
        .iter()
        .flat_map(|source| source.codes.iter().map(move |code| (&source.file, code)))
        .collect();

    let offenders: Vec<String> = codes
        .iter()
        .filter(|(_, code)| !is_a_code(code))
        .map(|(file, code)| format!("{file}: {code}"))
        .collect();

    assert_ne!(codes, []);
    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn ci_subcommands_import_only_what_they_share() {
    let sources: Vec<Source> = production_sources()
        .into_iter()
        .filter(|source| source.file.starts_with("feanor-ci/") && !source.is_under(ROOTS))
        .collect();
    let modules: BTreeSet<&String> = sources
        .iter()
        .filter_map(|source| source.module.first())
        .collect();

    let offenders: Vec<String> = sources
        .iter()
        .flat_map(|source| {
            let own = source.module.first();
            source
                .paths
                .iter()
                .filter_map(|path| path.strip_prefix("crate::")?.split("::").next())
                .map(str::to_owned)
                .filter(|sibling| modules.contains(sibling))
                .filter(move |sibling| {
                    Some(sibling) != own && !CI_SHARED.contains(&sibling.as_str())
                })
                .map(|sibling| format!("{} -> {sibling}", source.file))
        })
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn each_port_has_one_production_impl() {
    let sources = production_sources();
    let implemented: Vec<&String> = sources
        .iter()
        .flat_map(|source| &source.implemented)
        .collect();

    let offenders: Vec<String> = sources
        .iter()
        .flat_map(|source| source.traits.iter().map(move |port| (source, port)))
        .filter(|(_, port)| !NOT_PORTS.contains(&port.as_str()))
        .map(|(source, port)| {
            let count = implemented.iter().filter(|name| **name == port).count();
            (format!("{}: {port} has {count}", source.file), count)
        })
        .filter(|(_, count)| *count != 1)
        .map(|(offender, _)| offender)
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}

#[test]
fn panic_allows_live_only_in_test_crates() {
    let offenders: Vec<String> = production_sources()
        .into_iter()
        .filter(|source| source.allows(PANIC_LINTS))
        .map(|source| source.file)
        .collect();

    assert_eq!(offenders, Vec::<String>::new());
}
