use std::path::Path;

use forge_kit::interrupt::Interrupted;
use forge_kit::{Confirm, InteractError, PatternInvalid};

use crate::app::ports::{Environment, Ports};
use crate::domain::answers::{
    AnswerRejected, Answers, Check, EXAMPLE_PERSON, PROFILES, SYSTEMS, TEMPLATE, default_apps,
    default_features, default_hardware, detected_locale, detected_time_zone, list_block, words,
};
use crate::domain::options::Flags;
use crate::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    Required,
    Optional,
}

pub(crate) struct Asker<'s, 'p, 'a> {
    pub ports: &'s mut Ports<'a>,
    pub root: &'p Path,
    pub env: &'p Environment,
    pub template: &'p str,
    pub yes: bool,
    known_features: Vec<String>,
}

impl<'s, 'p, 'a> Asker<'s, 'p, 'a> {
    pub(crate) fn new(
        ports: &'s mut Ports<'a>,
        root: &'p Path,
        env: &'p Environment,
        template: &'p str,
        yes: bool,
    ) -> Result<Self, PatternInvalid> {
        let known_features = list_block(template, "features")?
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        Ok(Self {
            ports,
            root,
            env,
            template,
            yes,
            known_features,
        })
    }

    fn exists(&self, relative: &str) -> bool {
        self.ports.storage.exists(&self.root.join(relative))
    }

    fn rejection(
        &self,
        check: Check,
        value: &str,
    ) -> Result<Option<AnswerRejected>, PatternInvalid> {
        let rejected = check.rejection(value, &self.known_features)?;
        Ok(rejected.or_else(|| self.taken(check, value)))
    }

    fn taken(&self, check: Check, value: &str) -> Option<AnswerRejected> {
        match check {
            Check::Host if self.exists(&format!("modules/hosts/{value}")) => {
                Some(AnswerRejected::HostTaken(value.to_owned()))
            }
            Check::Login
                if value != EXAMPLE_PERSON && self.exists(&format!("modules/users/{value}")) =>
            {
                Some(AnswerRejected::LoginTaken(value.to_owned()))
            }
            _ => None,
        }
    }

    fn accepted(&self, flag: &str, check: Check, value: &str) -> Result<String, Error> {
        match self.rejection(check, value)? {
            Some(reason) => Err(Error::Answer {
                flag: flag.to_owned(),
                reason,
            }),
            None => Ok(value.to_owned()),
        }
    }

    fn ask(
        &mut self,
        flag: &str,
        given: Option<&str>,
        prompt: &str,
        default: &str,
        check: Check,
        need: Need,
    ) -> Result<String, Error> {
        if let Some(value) = given {
            return self.accepted(flag, check, value);
        }

        if self.yes {
            if default.is_empty() && need == Need::Required {
                return Err(Error::AnswerRequired(flag.to_owned()));
            }
            return self.accepted(flag, check, default);
        }

        let shown = if default.is_empty() {
            format!("{prompt}: ")
        } else {
            format!("{prompt} [{default}]: ")
        };
        loop {
            let reply =
                answered(self.ports.terminal.line(&shown))?.ok_or_else(|| Error::NoAnswer {
                    prompt: prompt.to_owned(),
                    flag: flag.to_owned(),
                })?;
            let reply = if reply.is_empty() {
                default.to_owned()
            } else {
                reply
            };
            if reply.is_empty() && need == Need::Required {
                self.ports.warn("  an answer is needed");
                continue;
            }
            match self.rejection(check, &reply)? {
                Some(reason) => self.ports.warn(&format!("  {reason}")),
                None => return Ok(reply),
            }
        }
    }

    fn ask_yes_no(&mut self, given: bool, prompt: &str) -> Result<bool, Interrupted> {
        if given {
            return Ok(true);
        }
        if self.yes {
            return Ok(false);
        }
        let confirmed = self
            .ports
            .terminal
            .confirm(&format!("{prompt} [y/N]: "), Confirm::LeadingY);
        Ok(answered(confirmed)?.unwrap_or(false))
    }

    fn ask_email(&mut self, given: Option<&str>) -> Result<String, Error> {
        if let Some(email) = given {
            return self.ask("email", Some(email), "", "", Check::Email, Need::Optional);
        }
        if self.yes {
            return Err(Error::EmailRequired);
        }
        self.ask(
            "email",
            None,
            "Email, for git (blank for none)",
            "",
            Check::Email,
            Need::Optional,
        )
    }

    fn ask_list(
        &mut self,
        flag: &str,
        given: Option<&str>,
        suggested: &str,
        check: Check,
        prompt: &str,
        title: Option<&str>,
    ) -> Result<Vec<String>, Error> {
        if let Some(value) = given {
            return self
                .ask(flag, Some(value), "", "", check, Need::Optional)
                .map(|value| words(&value));
        }
        if self.yes {
            return Ok(words(suggested));
        }
        if let Some(title) = title {
            self.show_list(flag, title, suggested)?;
        }
        self.ask(flag, None, prompt, suggested, check, Need::Optional)
            .map(|value| words(&value))
    }

    fn show_list(
        &mut self,
        block: &str,
        title: &str,
        suggested: &str,
    ) -> Result<(), PatternInvalid> {
        let chosen = words(suggested);
        let entries = list_block(self.template, block)?;
        self.ports
            .warn(&format!("{title} (each one is described in {TEMPLATE}):"));
        for (name, description) in entries {
            let mark = if chosen.contains(&name) { "x" } else { " " };
            self.ports
                .warn(&format!("  [{mark}] {name:<14} {description}"));
        }
        Ok(())
    }

    fn required(
        &mut self,
        flag: &str,
        given: &str,
        prompt: &str,
        default: &str,
        check: Check,
    ) -> Result<String, Error> {
        let given = Some(given).filter(|value| !value.is_empty());
        self.ask(flag, given, prompt, default, check, Need::Required)
    }

    fn keep(&mut self, example: &str, given: bool) -> Result<bool, Interrupted> {
        let dir = self.root.join("modules/hosts").join(example);
        if !self.ports.files.is_dir(&dir) {
            return Ok(given);
        }
        self.ask_yes_no(given, &format!("Keep the {example} host"))
    }

    pub(crate) fn collect(&mut self, flags: &Flags) -> Result<Answers, Error> {
        let mut answers = Answers::default();
        self.ask_machine(flags, &mut answers)?;
        self.ask_person(flags, &mut answers)?;
        self.ask_locale(flags, &mut answers)?;
        self.ask_modules(flags, &mut answers)?;
        answers.keep_server = self.keep("example-server", flags.keep_server)?;
        answers.keep_pi = self.keep("example-pi", flags.keep_pi)?;
        Ok(answers)
    }

    fn ask_machine(&mut self, flags: &Flags, answers: &mut Answers) -> Result<(), Error> {
        answers.host = self.required("host", &flags.host, "Host name", "", Check::Host)?;
        let systems = format!("System ({})", SYSTEMS.join(" "));
        answers.system = self.required(
            "system",
            &flags.system,
            &systems,
            "x86_64-linux",
            Check::System,
        )?;
        let default_profile = if answers.system == "aarch64-linux" {
            "pi"
        } else {
            "desktop"
        };
        let profiles = format!("Profile ({})", PROFILES.join(" "));
        answers.profile = self.required(
            "profile",
            &flags.profile,
            &profiles,
            default_profile,
            Check::Profile,
        )?;
        Ok(())
    }

    fn ask_person(&mut self, flags: &Flags, answers: &mut Answers) -> Result<(), Error> {
        answers.login = self.required("login", &flags.login, "Login", "", Check::Login)?;
        answers.full_name =
            self.required("full-name", &flags.full_name, "Full name", "", Check::Text)?;
        answers.email = self.ask_email(flags.email.as_deref())?;
        Ok(())
    }

    fn ask_locale(&mut self, flags: &Flags, answers: &mut Answers) -> Result<(), Error> {
        let localtime = self.ports.files.canonicalize(Path::new("/etc/localtime"));
        let zone = detected_time_zone(&localtime);
        answers.time_zone = self.required(
            "time-zone",
            &flags.time_zone,
            "Time zone",
            &zone,
            Check::Word,
        )?;
        answers.keyboard = self.required(
            "keyboard",
            &flags.keyboard,
            "Keyboard layout",
            "us",
            Check::Word,
        )?;
        let language = detected_locale(&self.env.language)?;
        answers.locale =
            self.required("locale", &flags.locale, "Locale", &language, Check::Word)?;
        Ok(())
    }

    fn ask_modules(&mut self, flags: &Flags, answers: &mut Answers) -> Result<(), Error> {
        let profile = answers.profile.as_str();
        let features = default_features(profile, &answers.system, &self.known_features);
        answers.features = self.ask_list(
            "features",
            flags.features.as_deref(),
            &features,
            Check::Features,
            "Features, space separated (blank keeps the ones marked)",
            Some("Features"),
        )?;
        answers.hardware = self.ask_list(
            "hardware",
            flags.hardware.as_deref(),
            default_hardware(profile),
            Check::Names,
            "Hardware: starter modules or nixos-hardware profiles, space separated (blank for none)",
            None,
        )?;
        answers.apps = self.ask_list(
            "apps",
            flags.apps.as_deref(),
            default_apps(profile),
            Check::Names,
            "Apps for every user: starter apps or nixpkgs packages, space separated (blank keeps the ones marked)",
            Some("Apps"),
        )?;
        Ok(())
    }
}

fn answered<T>(answer: Result<T, InteractError>) -> Result<Option<T>, Interrupted> {
    match answer {
        Ok(reply) => Ok(Some(reply)),
        Err(InteractError::Interrupted(interrupted)) => Err(interrupted),
        Err(InteractError::Closed | InteractError::Io(_)) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use forge_kit::interrupt::Flag;
    use forge_testkit::Typed;

    use crate::app::fake::{environment, fork, run_init};

    #[test]
    fn an_empty_required_answer_and_a_wrong_one_are_asked_again() {
        let machine = fork();
        let mut terminal = Typed::new(&[
            "", "box", "", "", "bob", "Bob", "", "", "", "", "", "", "", "", "",
        ]);

        let outcome = run_init(
            &machine,
            &mut terminal,
            &Flag::default(),
            &environment(),
            &[],
        );

        assert_eq!(outcome.code, 0, "{}", outcome.err);
        assert!(
            outcome.err.starts_with("  an answer is needed\n"),
            "{}",
            outcome.err
        );
        assert_eq!(
            &outcome.prompts[..10],
            [
                "Host name: ",
                "Host name: ",
                "System (x86_64-linux aarch64-linux) [x86_64-linux]: ",
                "Profile (desktop laptop server pi) [desktop]: ",
                "Login: ",
                "Full name: ",
                "Email, for git (blank for none): ",
                "Time zone [Europe/Berlin]: ",
                "Keyboard layout [us]: ",
                "Locale [de_DE.UTF-8]: ",
            ]
        );
        assert_eq!(
            &outcome.prompts[10..],
            [
                "Features, space separated (blank keeps the ones marked) [disk secure-boot plymouth greetd nix-ld printing]: ",
                "Hardware: starter modules or nixos-hardware profiles, space separated (blank for none) [firmware audio bluetooth]: ",
                "Apps for every user: starter apps or nixpkgs packages, space separated (blank keeps the ones marked) [hyprland waybar fuzzel kitty mako lock upgrade-notify direnv firefox]: ",
                "Keep the example-server host [y/N]: ",
                "Keep the example-pi host [y/N]: ",
            ]
        );
    }

    #[test]
    fn the_end_of_input_at_a_yes_no_question_keeps_nothing() {
        let machine = fork();
        let mut terminal = Typed::new(&["box", "", "", "bob", "Bob", "", "", "", "", "", "", ""]);

        let outcome = run_init(
            &machine,
            &mut terminal,
            &Flag::default(),
            &environment(),
            &[],
        );

        assert_eq!(outcome.code, 0, "{}", outcome.err);
        assert!(
            machine
                .ran()
                .iter()
                .any(|line| line.ends_with("rm -r -q -- modules/hosts/example-server"))
        );
        assert!(
            machine
                .ran()
                .iter()
                .any(|line| line.ends_with("rm -r -q -- modules/hosts/example-pi"))
        );
    }

    #[test]
    fn an_example_host_is_kept_only_by_an_answer_that_starts_with_y() {
        let machine = fork();
        let mut terminal = Typed::new(&[
            "box", "", "", "bob", "Bob", "", "", "", "", "", "", "", "", "yeah",
        ]);

        let outcome = run_init(
            &machine,
            &mut terminal,
            &Flag::default(),
            &environment(),
            &[],
        );

        assert_eq!(outcome.code, 0, "{}", outcome.err);
        let removed = |host: &str| {
            let command = format!("rm -r -q -- modules/hosts/{host}");
            machine.ran().iter().any(|line| line.ends_with(&command))
        };
        assert!(removed("example-server"));
        assert!(!removed("example-pi"));
    }

    #[test]
    fn an_interrupt_at_a_prompt_exits_130_before_any_key_or_file() {
        let machine = fork();
        let mut terminal = Typed::new(&["box"]).then_fail(io::ErrorKind::Interrupted);

        let outcome = run_init(
            &machine,
            &mut terminal,
            &Flag::default(),
            &environment(),
            &[],
        );

        assert_eq!(outcome.code, 130);
        assert_eq!(outcome.err, "");
        assert_eq!(
            machine.ran(),
            ["git rev-parse --is-inside-work-tree --show-cdup"]
        );
    }

    #[test]
    fn a_given_value_that_fails_its_check_names_its_option() {
        let machine = fork();
        let mut terminal = Typed::new(&[]);

        let outcome = run_init(
            &machine,
            &mut terminal,
            &Flag::default(),
            &environment(),
            &[
                "--yes",
                "--host",
                "box",
                "--login",
                "bob",
                "--full-name",
                "Bob",
                "--email",
                "",
                "--apps",
                "fire$fox",
            ],
        );

        assert_eq!(outcome.code, 1);
        assert_eq!(
            outcome.err,
            "forge init: --apps: \"fire$fox\" is not a module or package name\n"
        );
    }
}
