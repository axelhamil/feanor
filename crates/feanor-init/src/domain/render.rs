use feanor_kit::{Pattern, PatternInvalid};

use crate::domain::answers::{Answers, EXAMPLE_PERSON};

const KEYWORDS: [&str; 10] = [
    "assert", "else", "if", "in", "inherit", "let", "or", "rec", "then", "with",
];

const IMPORT_INDENT: &str = "    ";

const OFF_IN_A_COPY: [&str; 1] = ["feanor.features.wipe-home"];

pub(crate) static BARE_ATTRIBUTE: Pattern = Pattern::new(r"^[A-Za-z_][A-Za-z0-9_-]*$");
pub(crate) static SIGNERS: Pattern = Pattern::new(r#"^  # update\.signers = \[ "[^"]*" \];(.*)$"#);
pub(crate) static FLAKE: Pattern = Pattern::new(r#"^  (# )?update\.flake = "github:"#);
pub(crate) static INDEX_ENTRY: Pattern =
    Pattern::new(r#"^  (?:[A-Za-z0-9_-]+|"[^"]+") = \./([^/;]+);"#);

#[must_use]
pub(crate) fn nix_string(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace("${", "\\${")
}

pub(crate) fn nix_attribute(name: &str) -> Result<String, PatternInvalid> {
    if BARE_ATTRIBUTE.is_match(name)? && !KEYWORDS.contains(&name) {
        return Ok(name.to_owned());
    }
    Ok(format!("\"{name}\""))
}

fn set_string(line: &str, value: &str) -> String {
    let Some(start) = line.find('"') else {
        return line.to_owned();
    };
    let (head, rest) = line.split_at(start + 1);
    let tail = rest
        .find('"')
        .and_then(|end| rest.get(end..))
        .unwrap_or(rest);
    format!("{head}{value}{tail}")
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive('\n')
        .map(|line| line.strip_suffix('\n').unwrap_or(line))
}

fn joined(lines: impl IntoIterator<Item = String>) -> String {
    lines.into_iter().fold(String::new(), |mut text, line| {
        text.push_str(&line);
        text.push('\n');
        text
    })
}

fn captures<'t>(pattern: &Pattern, line: &'t str) -> Result<Option<Vec<&'t str>>, PatternInvalid> {
    let groups = pattern.captures(line)?.map(|captures| {
        captures
            .iter()
            .map(|group| group.map_or("", |group| group.as_str()))
            .collect()
    });
    Ok(groups)
}

fn group<'t>(groups: &[&'t str], index: usize) -> &'t str {
    groups.get(index).copied().unwrap_or_default()
}

fn trust_signer(lines: Vec<String>, signer: &str) -> Result<Vec<String>, PatternInvalid> {
    if signer.is_empty() {
        return Ok(lines);
    }
    let mut trusted = Vec::with_capacity(lines.len() + 2);
    for line in lines {
        let Some(groups) = captures(&SIGNERS, &line)? else {
            trusted.push(line);
            continue;
        };
        trusted.push("  update.signers = [".to_owned());
        trusted.push(format!("    \"{signer}\""));
        trusted.push(format!("  ];{}", group(&groups, 1)));
    }
    Ok(trusted)
}

fn rename_person(line: &str, login: &str, login_attribute: &str) -> String {
    let example_attribute = format!("users.{EXAMPLE_PERSON}");
    line.split(&example_attribute)
        .map(|part| part.replace(EXAMPLE_PERSON, login))
        .collect::<Vec<_>>()
        .join(&format!("users.{login_attribute}"))
}

fn commented(line: &str) -> String {
    let code = line.trim_start_matches(' ');
    let indent = " ".repeat(line.len() - code.len());
    let code = code.strip_prefix("# ").unwrap_or(code);
    format!("{indent}# {code}")
}

fn uncommented(line: &str) -> String {
    let code = line.trim_start_matches(' ');
    let indent = " ".repeat(line.len() - code.len());
    format!("{indent}{}", code.strip_prefix("# ").unwrap_or(code))
}

fn import_of(line: &str) -> Option<&str> {
    let code = line.strip_prefix(IMPORT_INDENT)?;
    let code = code.strip_prefix("# ").unwrap_or(code);
    let import = code.split_whitespace().next()?;
    ["feanor.", "inputs."]
        .iter()
        .any(|root| import.starts_with(root))
        .then_some(import)
}

pub(crate) fn switch_imports(text: &str, on: &[String], off: &[String]) -> String {
    let named = |imports: &[String], line: &str| {
        import_of(line).is_some_and(|import| imports.iter().any(|name| name == import))
    };
    let mut switched: Vec<String> = lines(text)
        .map(|line| {
            if named(off, line) {
                return commented(line);
            }
            if named(on, line) {
                return uncommented(line);
            }
            line.to_owned()
        })
        .collect();

    let missing: Vec<String> = on
        .iter()
        .filter(|name| !switched.iter().any(|line| import_of(line) == Some(name)))
        .map(|name| format!("{IMPORT_INDENT}{name}"))
        .collect();
    let end = switched
        .iter()
        .position(|line| line == "  ];")
        .unwrap_or(switched.len());
    switched.splice(end..end, missing);
    joined(switched)
}

pub(crate) fn update_from(text: &str, checkout: &str) -> String {
    joined(lines(text).map(|line| {
        if line.starts_with("  update.flake = \"") {
            return set_string(line, checkout);
        }
        line.to_owned()
    }))
}

fn is_off_in_a_copy(line: &str) -> bool {
    line.split_whitespace()
        .next()
        .is_some_and(|import| OFF_IN_A_COPY.contains(&import))
}

fn follow_fork(line: &str, fork_flake: &str) -> Result<String, PatternInvalid> {
    let points_at_example = FLAKE.is_match(line)?;
    if !points_at_example && !line.starts_with("    feanor.features.auto-upgrade #") {
        return Ok(line.to_owned());
    }
    if fork_flake.is_empty() {
        return Ok(commented(line));
    }
    if points_at_example {
        return Ok(set_string(line, fork_flake));
    }
    Ok(line.to_owned())
}

pub(crate) fn update_example(
    text: &str,
    login: &str,
    fork_flake: &str,
    signer: &str,
) -> Result<String, PatternInvalid> {
    let updates_from_checkout = lines(text).any(|line| line.starts_with("  update.flake = \"/"));
    let login_attribute = nix_attribute(login)?;
    let updated = lines(text)
        .map(|line| {
            let followed = if updates_from_checkout {
                line.to_owned()
            } else {
                follow_fork(line, fork_flake)?
            };
            Ok(rename_person(&followed, login, &login_attribute))
        })
        .collect::<Result<_, PatternInvalid>>()?;
    Ok(joined(trust_signer(updated, signer)?))
}

pub(crate) fn render_host(
    template: &str,
    answers: &Answers,
    fork_flake: &str,
    signer: &str,
) -> Result<String, PatternInvalid> {
    let values = [
        ("  nixpkgs.hostPlatform = \"", &answers.system),
        ("  time.timeZone = \"", &answers.time_zone),
        ("  i18n.defaultLocale = \"", &answers.locale),
        ("  services.xserver.xkb.layout = \"", &answers.keyboard),
        ("  console.keyMap = \"", &answers.keymap),
    ];
    let own = update_example(template, &answers.login, fork_flake, signer)?;
    Ok(joined(lines(&own).map(|line| {
        if is_off_in_a_copy(line) {
            return commented(line);
        }
        values
            .iter()
            .find(|(option, _)| line.starts_with(option))
            .map_or_else(|| line.to_owned(), |(_, value)| set_string(line, value))
    })))
}

pub(crate) fn render_person(template: &str, answers: &Answers) -> Result<String, PatternInvalid> {
    let login = &answers.login;
    let login_attribute = nix_attribute(login)?;
    let full_name = nix_string(&answers.full_name);
    let rendered = lines(template).map(|line| {
        if line.starts_with("    description = \"") || line.starts_with("      name = \"") {
            return set_string(line, &full_name);
        }
        if line.starts_with("      email = \"") && !answers.email.is_empty() {
            return set_string(line, &nix_string(&answers.email));
        }
        let renamed = rename_person(line, login, &login_attribute);
        if line.starts_with("      email = \"") {
            return commented(&renamed);
        }
        renamed
    });
    Ok(joined(rendered))
}

fn indexed(line: &str) -> Result<Option<&str>, PatternInvalid> {
    Ok(captures(&INDEX_ENTRY, line)?.map(|groups| group(&groups, 1)))
}

pub(crate) fn render_index(
    text: &str,
    dropped: &[&str],
    added: &str,
) -> Result<Option<String>, PatternInvalid> {
    let index: Vec<&str> = text.split_inclusive('\n').collect();
    let start = index.iter().position(|line| line.trim() == "{");
    let end = index.iter().rposition(|line| line.trim() == "}");
    let (Some(_), Some(end)) = (start, end) else {
        return Ok(None);
    };

    let names = index
        .iter()
        .map(|line| indexed(line))
        .collect::<Result<Vec<_>, _>>()?;
    let is_dropped = |name: Option<&str>| name.is_some_and(|name| dropped.contains(&name));
    let is_after = |name: Option<&str>| name.is_some_and(|name| name > added);
    let place = names
        .iter()
        .position(|name| is_after(*name) && !is_dropped(*name))
        .unwrap_or(end);
    let listed = names.contains(&Some(added));

    let entry = format!("  {} = ./{added};\n", nix_attribute(added)?);
    let mut rendered = String::new();
    for (position, (line, name)) in index.iter().zip(names).enumerate() {
        if position == place && !listed {
            rendered.push_str(&entry);
        }
        if !is_dropped(name) {
            rendered.push_str(line);
        }
    }
    Ok(Some(rendered))
}

#[must_use]
pub(crate) fn point_readme(text: &str, host: &str, login: &str) -> String {
    let target = format!("hosts/{host}/default.nix");
    let person = format!("users/{login}/default.nix");
    let pointed = lines(text).map(|line| {
        if line.starts_with("The commented [`example`](hosts/example/default.nix) host ") {
            return format!("Your [`{host}`]({target}) host has one line for every profile, feature, hardware module and app upstream shipped when you ran `nix run .#init`, commented out when the example does not use it. Read it top to bottom and keep what you like.");
        }
        if line.starts_with("   - writes `hosts/<host>/default.nix` from the [example host]") {
            return format!("   - writes your host, [`{target}`]({target}), from the example host and your person, [`{person}`]({person}), from the example person;");
        }
        line.to_owned()
    });
    joined(pointed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::fake::{HOST, HOSTS, PEOPLE, PERSON, PI, README, SERVER};
    use crate::domain::answers::Example;

    const SIGNER: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFake deploy";

    const FORK: &str = "github:bob/my-nixos";

    fn laptop() -> Answers {
        Answers {
            host: "my-box".to_owned(),
            system: "x86_64-linux".to_owned(),
            example: Example::Desktop,
            login: "bob".to_owned(),
            full_name: "Bob \"the\" Builder ${x}".to_owned(),
            email: "bob@example.net".to_owned(),
            time_zone: "Europe/Paris".to_owned(),
            keyboard: "fr".to_owned(),
            keymap: "fr".to_owned(),
            locale: "fr_FR.UTF-8".to_owned(),
            keep_server: false,
            keep_pi: true,
        }
    }

    #[test]
    fn a_host_copies_the_example_with_its_own_values() {
        insta::assert_snapshot!(render_host(HOST, &laptop(), "", SIGNER).unwrap());
    }

    #[test]
    fn a_copy_leaves_wipe_home_off_whatever_the_example() {
        for example in [HOST, SERVER] {
            let copy = render_host(example, &laptop(), FORK, SIGNER).unwrap();
            let kept = update_example(example, "bob", FORK, SIGNER).unwrap();

            assert!(
                copy.contains("\n    # feanor.features.wipe-home #"),
                "{copy}"
            );
            assert!(kept.contains("\n    feanor.features.wipe-home #"), "{kept}");
        }
    }

    #[test]
    fn a_person_gets_an_escaped_full_name_and_loses_every_alice() {
        insta::assert_snapshot!(render_person(PERSON, &laptop()).unwrap());
    }

    #[test]
    fn a_pi_host_without_email_comments_out_the_email() {
        let answers = Answers {
            host: "pi-box".to_owned(),
            system: "aarch64-linux".to_owned(),
            example: Example::Pi,
            email: String::new(),
            ..laptop()
        };

        insta::assert_snapshot!(format!(
            "{}\n{}",
            render_host(PI, &answers, "", SIGNER).unwrap(),
            render_person(PERSON, &answers).unwrap()
        ));
    }

    #[test]
    fn nix_keywords_are_quoted_as_attributes() {
        let answers = Answers {
            host: "rec".to_owned(),
            login: "in".to_owned(),
            ..laptop()
        };

        insta::assert_snapshot!(format!(
            "{}\n{}\n{}",
            render_host(HOST, &answers, "", SIGNER).unwrap(),
            render_person(PERSON, &answers).unwrap(),
            point_readme(README, "rec", "in")
        ));
    }

    #[test]
    fn a_kept_example_follows_the_fork_or_drops_auto_upgrade_without_one() {
        insta::assert_snapshot!(format!(
            "{}\n{}",
            update_example(PI, "bob", FORK, SIGNER).unwrap(),
            update_example(SERVER, "alice", "", SIGNER).unwrap()
        ));
    }

    #[test]
    fn a_login_holding_alice_is_not_renamed_twice() {
        let answers = Answers {
            login: "alicex".to_owned(),
            ..laptop()
        };

        let person = render_person(PERSON, &answers).unwrap();

        assert!(
            person.contains("importing `feanor.users.alicex`"),
            "{person}"
        );
        assert!(!person.contains("alicexx"), "{person}");
    }

    fn index(folders: &[&str]) -> String {
        let list = joined(
            folders
                .iter()
                .map(|folder| format!("  {} = ./{folder};", nix_attribute(folder).unwrap())),
        );
        format!("{{\n{list}}}\n")
    }

    fn rendered_index(text: &str, dropped: &[&str], added: &str) -> String {
        render_index(text, dropped, added).unwrap().unwrap()
    }

    #[test]
    fn an_index_swaps_the_dropped_examples_for_the_new_folder() {
        let examples = ["example", "example-server", "example-pi"];

        assert_eq!(rendered_index(HOSTS, &examples, "box"), index(&["box"]));
        assert_eq!(rendered_index(PEOPLE, &["alice"], "bob"), index(&["bob"]));
    }

    #[test]
    fn an_index_keeps_the_examples_that_stay_and_sorts_the_new_folder_among_them() {
        assert_eq!(
            rendered_index(HOSTS, &["example"], "box"),
            index(&["box", "example-pi", "example-server"])
        );
        assert_eq!(
            rendered_index(HOSTS, &["example"], "zed"),
            index(&["example-pi", "example-server", "zed"])
        );
    }

    #[test]
    fn an_index_does_not_double_a_folder_it_already_lists() {
        assert_eq!(rendered_index(HOSTS, &[], "example"), HOSTS);
        assert_eq!(rendered_index(PEOPLE, &[], "alice"), PEOPLE);
    }

    #[test]
    fn an_index_quotes_a_keyword_or_a_leading_digit_as_a_name() {
        assert_eq!(rendered_index(PEOPLE, &["alice"], "rec"), index(&["rec"]));
        assert_eq!(
            rendered_index(HOSTS, &["example"], "1box"),
            index(&["1box", "example-pi", "example-server"])
        );
    }

    #[test]
    fn an_index_keeps_every_other_line_byte_for_byte() {
        let text = "# mine\n{\n  # work\n  zeta = ./zeta; # old\n  example = ./example;\n  shared = ../shared;\n\n  x = [\n  ];\n}";

        assert_eq!(
            rendered_index(text, &["example"], "box"),
            "# mine\n{\n  # work\n  box = ./box;\n  zeta = ./zeta; # old\n  shared = ../shared;\n\n  x = [\n  ];\n}"
        );
    }

    #[test]
    fn an_index_that_is_not_a_set_of_one_name_per_line_is_refused() {
        for text in ["", "{ }\n", "{ box = ./box; }\n", "{\n  a = ./a;\n"] {
            assert_eq!(render_index(text, &[], "box").unwrap(), None, "{text:?}");
        }
    }

    #[test]
    fn nix_strings_escape_backslashes_quotes_and_interpolations() {
        assert_eq!(nix_string(r#"a\b "c" ${d} $e"#), r#"a\\b \"c\" \${d} $e"#);
    }

    #[test]
    fn attributes_are_bare_unless_a_keyword_or_not_an_identifier() {
        assert_eq!(nix_attribute("my-box").unwrap(), "my-box");
        assert_eq!(nix_attribute("_x").unwrap(), "_x");
        assert_eq!(nix_attribute("in").unwrap(), "\"in\"");
        assert_eq!(nix_attribute("1box").unwrap(), "\"1box\"");
    }
}
