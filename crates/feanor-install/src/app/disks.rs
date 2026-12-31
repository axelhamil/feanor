use feanor_kit::Invocation;
use feanor_kit::interrupt::Interrupted;
use feanor_kit::os::partitions;

use crate::app::ports::Session;
use crate::domain::disks::{candidates, layout_holders};
use crate::error::Error;

fn live_media(session: &Session) -> Result<Vec<String>, Interrupted> {
    let mounted = session.run(&Invocation::new("findmnt", &["-no", "SOURCE", "/iso"]))?;
    if !mounted.succeeded() {
        return Ok(Vec::new());
    }
    let mut source = mounted.line().to_owned();

    let backing = session.run(&Invocation::new("losetup", &["-nO", "BACK-FILE", &source]))?;
    if backing.succeeded() && !backing.line().is_empty() {
        let holder = session.run(&Invocation::new(
            "findmnt",
            &["-no", "SOURCE", "-T", backing.line()],
        ))?;
        if !holder.succeeded() {
            return Ok(Vec::new());
        }
        holder.line().clone_into(&mut source);
    }

    if !session.ports.storage.is_block_device(source.as_ref()) {
        return Ok(Vec::new());
    }
    let chain = session.run(&Invocation::new("lsblk", &["-nprs", "-o", "NAME", &source]))?;
    Ok(chain.stdout.lines().map(str::to_owned).collect())
}

pub(crate) fn list(session: &Session) -> Result<Vec<String>, Interrupted> {
    let live = live_media(session)?;
    let listing = session.run(&Invocation::new(
        "lsblk",
        &["-J", "-d", "-p", "-b", "-o", "NAME,TYPE,SIZE,RO"],
    ))?;
    Ok(candidates(&listing.stdout, &live))
}

pub(crate) fn others_with_layout(session: &Session, target: &str) -> Result<Vec<String>, Error> {
    let listed = partitions::list(session.ports.commands, None);
    session.checkpoint()?;
    Ok(layout_holders(&listed?, target))
}

pub(crate) fn describe(session: &Session, disk: &str) -> Result<String, Interrupted> {
    let size = session.run(&Invocation::new("lsblk", &["-dno", "SIZE", disk]))?;
    let model = session.run(&Invocation::new("lsblk", &["-dno", "MODEL", disk]))?;
    let size = size.line().replace(' ', "");
    let model = model
        .stdout
        .lines()
        .map(|line| line.trim_end_matches(' '))
        .collect::<Vec<_>>()
        .join("\n");
    let model = model.trim_end_matches('\n');
    let model = if model.is_empty() {
        "unknown model"
    } else {
        model
    };
    Ok(format!("{size}, {model}"))
}
