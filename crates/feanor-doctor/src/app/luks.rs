use std::io;

use crate::domain::report::{Report, Status};
use feanor_kit::Invocation;

use crate::app::run::{Context, ROOT_HINT};

const CHECK: &str = "LUKS unlock";

pub(crate) fn check(context: &Context, report: &mut Report) -> io::Result<()> {
    let Some(device) = &context.config.luks_device else {
        return report.line(Status::Skip, CHECK, "needs disk and secure-boot");
    };

    if !context.root {
        return report.line(Status::Skip, CHECK, &format!("needs root, {ROOT_HINT}"));
    }

    let device = device.display().to_string();
    let listed = context
        .system
        .commands
        .run(&Invocation::new("systemd-cryptenroll", &[&device]));
    let unreadable = match &listed {
        Ok(answer) if answer.succeeded() => None,
        Ok(answer) => Some(answer.output()),
        Err(error) => Some(error.to_string()),
    };
    if let Some(output) = unreadable {
        return report.hinted(
            Status::Fail,
            CHECK,
            &format!("cannot read the keyslots of {device}"),
            output.trim_end(),
        );
    }
    let answer = listed.unwrap_or_default();

    let types: Vec<&str> = answer
        .stdout
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect();

    if !types
        .iter()
        .any(|kind| matches!(*kind, "password" | "recovery"))
    {
        return report.hinted(
            Status::Fail,
            CHECK,
            "no passphrase keyslot, nothing to fall back on if the TPM2 refuses",
            &format!("add one now: sudo systemd-cryptenroll --password {device}"),
        );
    }
    if !types.contains(&"tpm2") {
        return report.hinted(
            Status::Warn,
            CHECK,
            "no TPM2 token, the passphrase is asked at every boot",
            "tpm2-enroll adds one once Secure Boot is enforced: journalctl -b -u tpm2-enroll",
        );
    }
    report.line(
        Status::Ok,
        CHECK,
        "TPM2 token, passphrase kept as a fallback",
    )
}
