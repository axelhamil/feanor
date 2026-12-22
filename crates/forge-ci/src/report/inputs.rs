use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Number, Value};

use crate::model::{Descriptions, HostChecks, SkipReason, Status};

type Object = Map<String, Value>;

#[derive(Debug)]
pub(super) struct Inputs {
    pub(super) planned: Option<Vec<ReportedJob>>,
    pub(super) skipped: Vec<ReportedJob>,
    pub(super) hosts: HostChecks,
    pub(super) descriptions: Descriptions,
    pub(super) base_boot: BTreeMap<String, ReportedBoot>,
    pub(super) results: Vec<ReportedResult>,
    pub(super) perf: BTreeMap<String, Measures>,
    pub(super) cache_unreachable: bool,
    pub(super) lint: Status,
    pub(super) plan_failed: bool,
    pub(super) run: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(from = "Object")]
pub(super) struct ReportedJob {
    pub(super) check: String,
    pub(super) system: String,
    pub(super) reason: SkipReason,
}

impl From<Object> for ReportedJob {
    fn from(job: Object) -> Self {
        Self {
            check: text(&job, "check"),
            system: text(&job, "system"),
            reason: text(&job, "reason").into(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(from = "Object")]
pub(super) struct ReportedResult {
    pub(super) check: String,
    pub(super) system: String,
    pub(super) outcome: Option<Status>,
    pub(super) excerpt: Vec<String>,
    pub(super) boot_time: Option<ReportedBoot>,
    pub(super) screenshots: Vec<String>,
}

impl From<Object> for ReportedResult {
    fn from(result: Object) -> Self {
        Self {
            check: text(&result, "check"),
            system: text(&result, "system"),
            outcome: outcome(&result),
            excerpt: strings(&result, "excerpt"),
            boot_time: object(&result, "bootTime").map(ReportedBoot::from),
            screenshots: strings(&result, "screenshots"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ReportedBoot {
    pub(super) recorded: bool,
    pub(super) total: Option<f64>,
    pub(super) userspace: Option<f64>,
}

impl From<&Object> for ReportedBoot {
    fn from(boot: &Object) -> Self {
        let seconds = |field: &str| boot.get(field).and_then(Value::as_f64);
        Self {
            recorded: !boot.is_empty(),
            total: seconds("total"),
            userspace: seconds("userspace"),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(from = "Object")]
pub(super) struct Measures {
    pub(super) rounds: Option<Number>,
    pub(super) hosts: BTreeMap<String, Sides>,
    pub(super) skipped: BTreeMap<String, Unmeasured>,
}

impl From<Object> for Measures {
    fn from(measures: Object) -> Self {
        Self {
            rounds: number(measures.get("rounds")).cloned(),
            hosts: entries(&measures, "hosts")
                .filter_map(|(host, sides)| Some((host.clone(), Sides::from(sides.as_object()?))))
                .collect(),
            skipped: entries(&measures, "skipped")
                .map(|(host, reason)| (host.clone(), Unmeasured::from(reason)))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Unmeasured {
    Absent,
    NoVm,
    Unknown,
}

impl From<&Value> for Unmeasured {
    fn from(reason: &Value) -> Self {
        match reason.as_str() {
            Some("absent") => Self::Absent,
            Some("no-vm") => Self::NoVm,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug)]
pub(super) struct Sides {
    pub(super) base: Side,
    pub(super) current: Side,
}

impl From<&Object> for Sides {
    fn from(sides: &Object) -> Self {
        let side = |name: &str| object(sides, name).map(Side::from).unwrap_or_default();
        Self {
            base: side("base"),
            current: side("current"),
        }
    }
}

type Numbers = BTreeMap<String, Number>;

#[derive(Debug, Default)]
pub(super) struct Side {
    pub(super) whole: Numbers,
    pub(super) min: Numbers,
    pub(super) median: Numbers,
}

impl From<&Object> for Side {
    fn from(side: &Object) -> Self {
        let of = |name: &str| object(side, name).map(numbers).unwrap_or_default();
        Self {
            whole: numbers(side),
            min: of("min"),
            median: of("median"),
        }
    }
}

pub(super) fn readable<T: DeserializeOwned>(values: Vec<Value>) -> Vec<T> {
    values
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect()
}

pub(super) fn boots_of(hosts: &Object) -> BTreeMap<String, ReportedBoot> {
    hosts
        .iter()
        .filter_map(|(host, boot)| Some((host.clone(), ReportedBoot::from(boot.as_object()?))))
        .collect()
}

fn text(object: &Object, field: &str) -> String {
    object
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn object<'a>(object: &'a Object, field: &str) -> Option<&'a Object> {
    object.get(field).and_then(Value::as_object)
}

fn entries<'a>(parent: &'a Object, field: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
    object(parent, field).into_iter().flatten()
}

fn number(value: Option<&Value>) -> Option<&Number> {
    match value? {
        Value::Number(number) => Some(number),
        _ => None,
    }
}

fn numbers(object: &Object) -> Numbers {
    object
        .iter()
        .filter_map(|(name, value)| Some((name.clone(), number(Some(value))?.clone())))
        .collect()
}

fn strings(object: &Object, field: &str) -> Vec<String> {
    object
        .get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn outcome(result: &Object) -> Option<Status> {
    match result.get("outcome")? {
        Value::Null | Value::Bool(false) => None,
        Value::String(outcome) => Some(Status::from_outcome(outcome)),
        other => Some(Status::from_outcome(&other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_field_of_the_wrong_type_is_absent_and_the_rest_is_kept() {
        let results: Vec<ReportedResult> = readable(vec![
            json!({"check": "docs", "system": 1, "outcome": null, "excerpt": ["a", 2, "b"], "bootTime": []}),
            json!(["not", "an", "object"]),
            json!({"outcome": 3, "bootTime": {"total": null}}),
        ]);

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].check, "docs");
        assert_eq!(results[0].system, "");
        assert_eq!(results[0].outcome, None);
        assert_eq!(results[0].excerpt, ["a", "b"]);
        assert!(results[0].boot_time.is_none());
        assert_eq!(results[1].outcome, Some(Status::Other("3".to_owned())));
        let boot = results[1].boot_time.unwrap();
        assert!(boot.recorded && boot.total.is_none());
    }

    #[test]
    fn measures_keep_the_hosts_that_are_objects_and_only_their_numbers() {
        let measures: Measures = serde_json::from_value(json!({
            "rounds": "five",
            "hosts": {"example": {"base": {"closure": 2, "min": {"total": 7.0, "cpu": "x"}}}, "server": 1},
            "skipped": {"laptop": "absent", "pi": "no-vm", "other": 1},
        }))
        .unwrap();

        assert!(measures.rounds.is_none());
        assert_eq!(measures.hosts.keys().collect::<Vec<_>>(), ["example"]);
        let sides = &measures.hosts["example"];
        assert_eq!(sides.base.whole["closure"].to_string(), "2");
        assert_eq!(sides.base.min.keys().collect::<Vec<_>>(), ["total"]);
        assert!(sides.current.whole.is_empty());
        assert!(matches!(measures.skipped["laptop"], Unmeasured::Absent));
        assert!(matches!(measures.skipped["pi"], Unmeasured::NoVm));
        assert!(matches!(measures.skipped["other"], Unmeasured::Unknown));
    }
}
