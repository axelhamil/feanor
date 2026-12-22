#![expect(clippy::disallowed_methods)]

use std::process::Command;

use crate::domain::plan::Plan;

#[must_use]
pub fn switch(plan: &Plan) -> Command {
    let mut command = Command::new("nh");
    command.args(&plan.switch);
    if let Some(nix_config) = plan.nix_config {
        command.env("NIX_CONFIG", nix_config);
    }
    command
}
