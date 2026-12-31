use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use feanor_kit::{Coded, Commands, Exit, Git, Invocation, RunError};

const HEADER_VARIABLE: &str = "MIRROR_AUTH_HEADER";
const MAIN: &str = "refs/remotes/origin/main:refs/heads/main";
const DEPLOY: &str = "+refs/remotes/origin/deploy/*:refs/heads/deploy/*";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ci-mirror: {0}")]
    Push(#[source] RunError),
}

impl Coded for Error {
    fn code(&self) -> &'static str {
        match self {
            Self::Push(_) => "CI_MIRROR_PUSH_PROVIDER_FAILURE",
        }
    }
}

pub struct Environment {
    pub token: Option<String>,
}

fn push(git: &Git, url: &str, token: Option<&str>) -> Invocation {
    let push = ["push", "--prune", url, MAIN, DEPLOY];
    let Some(token) = token else {
        return git.invocation(&push);
    };

    let credentials = STANDARD.encode(format!("x-access-token:{token}"));
    let header = format!("Authorization: Basic {credentials}");
    let config = format!("--config-env=http.{url}.extraHeader={HEADER_VARIABLE}");
    git.with_env(HEADER_VARIABLE, &header)
        .invocation(&[&[config.as_str()], &push[..]].concat())
}

pub fn run(url: &str, environment: &Environment, commands: &dyn Commands) -> Result<Exit, Error> {
    let git = Git::new(commands, ".");
    let push = push(&git, url, environment.token.as_deref()).attached();
    let pushed = git.run(&push).map_err(Error::Push)?;
    if pushed.succeeded() {
        return Ok(Exit::Success);
    }
    Ok(Exit::Child(pushed.exit_code()))
}

#[cfg(test)]
mod tests {
    use feanor_kit::Answer;
    use feanor_testkit::FakeMachine;

    use super::*;

    const URL: &str = "https://example.org/alice/nixos.git";

    fn pushed(token: Option<&str>) -> Invocation {
        let machine = FakeMachine::new().otherwise(Answer::ok(""));
        let environment = Environment {
            token: token.map(str::to_owned),
        };
        run(URL, &environment, &machine).unwrap();
        machine.calls.borrow()[0].clone()
    }

    #[test]
    fn the_header_goes_by_env_name_never_on_argv() {
        let push = pushed(Some("s3cr3t-token"));

        assert_eq!(
            push.command_line(),
            format!(
                "git -C . --config-env=http.{URL}.extraHeader=MIRROR_AUTH_HEADER push --prune {URL} {MAIN} {DEPLOY}"
            )
        );
        assert_eq!(
            push.env,
            [(
                "MIRROR_AUTH_HEADER".to_owned(),
                "Authorization: Basic eC1hY2Nlc3MtdG9rZW46czNjcjN0LXRva2Vu".to_owned()
            )]
        );
    }

    #[test]
    fn without_a_token_no_header_and_no_config_env() {
        let push = pushed(None);

        assert_eq!(
            push.command_line(),
            format!("git -C . push --prune {URL} {MAIN} {DEPLOY}")
        );
        assert_eq!(push.env, []);
    }
}
