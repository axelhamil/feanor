use feanor_kit::Invocation;
use feanor_kit::interrupt::Interrupted;
use feanor_kit::os::partitions;

use crate::app::ports::Ports;
use crate::domain::disks::{candidates, contents, layout_holders};
use crate::error::Error;

fn live_media(ports: &Ports) -> Result<Vec<String>, Interrupted> {
    let mounted = ports.run(&Invocation::new("findmnt", &["-no", "SOURCE", "/iso"]))?;
    if !mounted.succeeded() {
        return Ok(Vec::new());
    }
    let mut source = mounted.line().to_owned();

    let backing = ports.run(&Invocation::new("losetup", &["-nO", "BACK-FILE", &source]))?;
    if backing.succeeded() && !backing.line().is_empty() {
        let holder = ports.run(&Invocation::new(
            "findmnt",
            &["-no", "SOURCE", "-T", backing.line()],
        ))?;
        if !holder.succeeded() {
            return Ok(Vec::new());
        }
        holder.line().clone_into(&mut source);
    }

    if !ports.storage.is_block_device(source.as_ref()) {
        return Ok(Vec::new());
    }
    let chain = ports.run(&Invocation::new("lsblk", &["-nprs", "-o", "NAME", &source]))?;
    Ok(chain.stdout.lines().map(str::to_owned).collect())
}

pub(crate) fn list(ports: &Ports) -> Result<Vec<String>, Interrupted> {
    let live = live_media(ports)?;
    let listing = ports.run(&Invocation::new(
        "lsblk",
        &["-J", "-d", "-p", "-b", "-o", "NAME,TYPE,SIZE,RO"],
    ))?;
    Ok(candidates(&listing.stdout, &live))
}

pub(crate) fn others_with_layout(ports: &Ports, target: &str) -> Result<Vec<String>, Error> {
    let listed = partitions::list(ports.commands, None);
    ports.checkpoint()?;
    Ok(layout_holders(&listed?, target))
}

pub(crate) fn describe(ports: &Ports, disk: &str) -> Result<String, Interrupted> {
    let size = ports.run(&Invocation::new("lsblk", &["-dno", "SIZE", disk]))?;
    let model = ports.run(&Invocation::new("lsblk", &["-dno", "MODEL", disk]))?;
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

pub(crate) fn held_by(ports: &Ports, disk: &str) -> Result<Vec<String>, Interrupted> {
    let listing = ports.run(&Invocation::new(
        "lsblk",
        &["-J", "-l", "-o", "NAME,TYPE,SIZE,FSTYPE,LABEL", disk],
    ))?;
    Ok(contents(&listing.stdout))
}
