use std::collections::{BTreeSet, HashMap};

use serde_json::Number;

use super::causes::{Causes, Diagnosis};
use super::inputs::{Inputs, ReportedBoot, ReportedJob, Sides, Unmeasured};
use crate::model::{CheckKey, SkipReason, Status};

const TREEFMT: &str = "treefmt";
const LINT_SYSTEM: &str = "x86_64-linux";

pub(super) enum View<'a> {
    NotPlanned(NotPlanned<'a>),
    Planned(Box<Planned<'a>>),
}

pub(super) struct NotPlanned<'a> {
    pub(super) plan_failed: bool,
    pub(super) run: Option<&'a str>,
}

pub(super) struct Planned<'a> {
    pub(super) verdict: Verdict<'a>,
    pub(super) notices: Notices,
    pub(super) machines: Vec<MachineChecks<'a>>,
    pub(super) modules: Vec<Row<'a>>,
    pub(super) boot_times: Vec<BootRow<'a>>,
    pub(super) performance: Performance<'a>,
    pub(super) screenshots: Vec<Screenshots<'a>>,
    pub(super) failures: Vec<Failure<'a>>,
    pub(super) run: Option<&'a str>,
}

pub(super) enum Verdict<'a> {
    Works,
    Broken {
        checks: usize,
        how: Breakage,
        machines: Vec<&'a str>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Breakage {
    Failed,
    DidNotFinish,
    Both,
}

pub(super) struct Notices {
    pub(super) cache_unreachable: bool,
    pub(super) kernels_wait: bool,
    pub(super) cached: usize,
}

pub(super) struct MachineChecks<'a> {
    pub(super) host: &'a str,
    pub(super) rows: Vec<Row<'a>>,
}

#[derive(Debug, Clone)]
pub(super) struct Row<'a> {
    pub(super) check: &'a str,
    pub(super) system: &'a str,
    pub(super) status: Status,
    pub(super) cached: bool,
    pub(super) excerpt: &'a [String],
    pub(super) description: Option<&'a str>,
    pub(super) on_several_systems: bool,
}

impl Row<'_> {
    pub(super) fn is_bad(&self) -> bool {
        matches!(self.status, Status::Failed | Status::DidNotFinish)
    }
}

pub(super) struct BootRow<'a> {
    pub(super) host: &'a str,
    pub(super) current: ReportedBoot,
    pub(super) base: ReportedBoot,
}

pub(super) struct Performance<'a> {
    pub(super) machines: Vec<Measured<'a>>,
    pub(super) unmeasured: Vec<(String, Unmeasured)>,
}

pub(super) struct Measured<'a> {
    pub(super) name: String,
    pub(super) rounds: Option<&'a Number>,
    pub(super) sides: &'a Sides,
}

pub(super) struct Screenshots<'a> {
    pub(super) check: &'a str,
    pub(super) system: &'a str,
    pub(super) files: &'a [String],
}

pub(super) struct Failure<'a> {
    pub(super) row: Row<'a>,
    pub(super) cause: Cause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cause {
    NotFinished,
    NotFormatted,
    Known(Diagnosis<'static>),
    Unknown,
}

impl Cause {
    fn of(row: &Row, causes: &Causes) -> Self {
        if row.status == Status::DidNotFinish {
            return Self::NotFinished;
        }

        if row.check == TREEFMT {
            return Self::NotFormatted;
        }

        causes
            .diagnose(row.excerpt)
            .map_or(Self::Unknown, Self::Known)
    }
}

impl<'a> View<'a> {
    pub(super) fn build(inputs: &'a Inputs, causes: &Causes) -> Self {
        let run = inputs.run.as_deref();
        let Some(planned) = &inputs.planned else {
            return Self::NotPlanned(NotPlanned {
                plan_failed: inputs.plan_failed,
                run,
            });
        };

        let rows = rows(inputs, planned);
        let bad: Vec<&Row> = rows.iter().filter(|row| row.is_bad()).collect();
        Self::Planned(Box::new(Planned {
            verdict: verdict(inputs, &bad),
            notices: Notices {
                cache_unreachable: inputs.cache_unreachable,
                kernels_wait: inputs
                    .skipped
                    .iter()
                    .any(|job| job.reason == SkipReason::CompilesAKernel),
                cached: rows.iter().filter(|row| row.cached).count(),
            },
            machines: machines(inputs, &rows),
            modules: modules(inputs, &rows),
            boot_times: boot_times(inputs),
            performance: performance(inputs),
            screenshots: screenshots(inputs),
            failures: bad
                .into_iter()
                .map(|row| Failure {
                    cause: Cause::of(row, causes),
                    row: row.clone(),
                })
                .collect(),
            run,
        }))
    }
}

fn rows<'a>(inputs: &'a Inputs, planned: &'a [ReportedJob]) -> Vec<Row<'a>> {
    let results: HashMap<CheckKey, _> = inputs
        .results
        .iter()
        .map(|result| (CheckKey::new(&result.system, &result.check), result))
        .collect();
    let row = |check: &'a str, system: &'a str, status: Status| Row {
        check,
        system,
        status,
        cached: false,
        excerpt: &[],
        description: inputs.descriptions.get(check).map(String::as_str),
        on_several_systems: false,
    };

    let planned = planned.iter().map(|job| {
        let result = results.get(&CheckKey::new(&job.system, &job.check));
        let outcome = result.and_then(|result| result.outcome.clone());
        Row {
            excerpt: result.map_or(&[], |result| result.excerpt.as_slice()),
            ..row(
                &job.check,
                &job.system,
                outcome.unwrap_or(Status::DidNotFinish),
            )
        }
    });
    let skipped = inputs.skipped.iter().map(|job| Row {
        cached: job.reason == SkipReason::Cached,
        ..row(&job.check, &job.system, Status::Skipped)
    });
    let lint = row(TREEFMT, LINT_SYSTEM, inputs.lint.clone());
    let mut rows: Vec<Row> = planned.chain(skipped).chain([lint]).collect();

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for row in &rows {
        *counts.entry(row.check).or_default() += 1;
    }
    for row in &mut rows {
        row.on_several_systems = counts.get(row.check).is_some_and(|count| *count > 1);
    }
    rows
}

fn verdict<'a>(inputs: &'a Inputs, bad: &[&Row]) -> Verdict<'a> {
    if bad.is_empty() {
        return Verdict::Works;
    }

    let how = if bad.iter().all(|row| row.status == Status::Failed) {
        Breakage::Failed
    } else if bad.iter().all(|row| row.status == Status::DidNotFinish) {
        Breakage::DidNotFinish
    } else {
        Breakage::Both
    };
    let machines = inputs
        .hosts
        .iter()
        .filter(|(_, checks)| {
            checks
                .iter()
                .any(|check| bad.iter().any(|row| row.check == check))
        })
        .map(|(host, _)| host.as_str())
        .collect();
    Verdict::Broken {
        checks: bad.len(),
        how,
        machines,
    }
}

fn machines<'a>(inputs: &'a Inputs, rows: &[Row<'a>]) -> Vec<MachineChecks<'a>> {
    inputs
        .hosts
        .iter()
        .map(|(host, checks)| MachineChecks {
            host,
            rows: checks
                .iter()
                .flat_map(|check| rows.iter().filter(move |row| row.check == check))
                .cloned()
                .collect(),
        })
        .filter(|machine| !machine.rows.is_empty())
        .collect()
}

fn modules<'a>(inputs: &Inputs, rows: &[Row<'a>]) -> Vec<Row<'a>> {
    let of_a_host: BTreeSet<&str> = inputs
        .hosts
        .values()
        .flatten()
        .map(String::as_str)
        .collect();
    let mut modules: Vec<Row> = rows
        .iter()
        .filter(|row| !of_a_host.contains(row.check))
        .cloned()
        .collect();
    modules.sort_by_key(|row| row.check);
    modules
}

fn boot_times(inputs: &Inputs) -> Vec<BootRow<'_>> {
    let rows: Vec<BootRow> = inputs
        .hosts
        .iter()
        .filter_map(|(host, checks)| {
            let boots = format!("{host}-boots");
            if !checks.contains(&boots) {
                return None;
            }

            let current = inputs
                .results
                .iter()
                .filter(|result| result.check == boots)
                .find_map(|result| result.boot_time);
            Some(BootRow {
                host,
                current: current.unwrap_or_default(),
                base: inputs.base_boot.get(host).copied().unwrap_or_default(),
            })
        })
        .collect();
    if rows
        .iter()
        .any(|row| row.current.recorded || row.base.recorded)
    {
        return rows;
    }
    Vec::new()
}

fn performance(inputs: &Inputs) -> Performance<'_> {
    let name = |host: &str, system: &str| {
        if inputs.perf.len() > 1 {
            return format!("{host} ({system})");
        }
        host.to_owned()
    };
    let mut performance = Performance {
        machines: Vec::new(),
        unmeasured: Vec::new(),
    };
    for (system, measures) in &inputs.perf {
        performance
            .machines
            .extend(measures.hosts.iter().map(|(host, sides)| Measured {
                name: name(host, system),
                rounds: measures.rounds.as_ref(),
                sides,
            }));
        performance.unmeasured.extend(
            measures
                .skipped
                .iter()
                .map(|(host, reason)| (name(host, system), *reason)),
        );
    }
    performance
}

fn screenshots(inputs: &Inputs) -> Vec<Screenshots<'_>> {
    let mut shots: Vec<Screenshots> = inputs
        .results
        .iter()
        .filter(|result| !result.screenshots.is_empty())
        .map(|result| Screenshots {
            check: &result.check,
            system: &result.system,
            files: &result.screenshots,
        })
        .collect();
    shots.sort_by_key(|shot| (shot.check, shot.system));
    shots
}
