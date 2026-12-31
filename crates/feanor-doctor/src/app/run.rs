use std::io::{self, Write};

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::app::ports::System;
use crate::app::{
    boot, forks, history, impermanence, luks, secure_boot, signers, snapshots, space, units,
    updates, upgrades,
};
use crate::domain::format;
use crate::domain::report::{self, Totals};
use crate::error::Error;
use crate::settings::Config;

pub(crate) const ROOT_HINT: &str = "run sudo feanor doctor";

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub all: bool,
    pub colors: bool,
}

pub(crate) struct Context<'a> {
    pub(crate) config: &'a Config,
    pub(crate) system: &'a System<'a>,
    pub(crate) root: bool,
    pub(crate) now: Timestamp,
    pub(crate) zone: TimeZone,
    pub(crate) all: bool,
}

impl Context<'_> {
    pub(crate) fn short_date(&self, timestamp: Timestamp) -> String {
        format::short_date(timestamp, &self.zone)
    }
}

impl<'a> Context<'a> {
    fn new(config: &'a Config, system: &'a System<'a>, all: bool) -> Self {
        Self {
            config,
            system,
            root: system.host.uid() == 0,
            now: system.clock.now(),
            zone: system.clock.zone(),
            all,
        }
    }
}

pub fn history(config: &Config, system: &System, out: &mut dyn Write) -> Result<(), Error> {
    history::show(&Context::new(config, system, false), out).map_err(Error::History)
}

pub fn run(
    config: &Config,
    system: &System,
    options: Options,
    out: &mut dyn Write,
) -> Result<Totals, Error> {
    let context = Context::new(config, system, options.all);
    checked(&context, options.colors, out).map_err(Error::Report)
}

fn checked(context: &Context, colors: bool, out: &mut dyn Write) -> io::Result<Totals> {
    if !context.root {
        writeln!(
            out,
            "Running without root: the checks that need it are skipped. Run sudo feanor doctor for all of them."
        )?;
        writeln!(out)?;
    }

    let mut report = report::Report::new(out, colors);
    secure_boot::check(context, &mut report)?;
    luks::check(context, &mut report)?;
    snapshots::check(context, &mut report)?;
    space::check(context, &mut report)?;
    units::check(context, &mut report)?;
    updates::check(context, &mut report)?;
    upgrades::check(context, &mut report)?;
    signers::check(context, &mut report)?;
    boot::check(context, &mut report)?;
    impermanence::check(context, &mut report)?;
    forks::check(context, &mut report)?;
    report.finish()
}
