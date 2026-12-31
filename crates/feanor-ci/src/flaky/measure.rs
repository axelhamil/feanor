use serde::Deserialize;
use serde_json::{Number, Value};

use crate::model::{CheckKey, FlakyRecord, FlakyRun};

#[derive(Debug, Clone, Deserialize)]
#[serde(from = "Value")]
pub(super) struct RunResult {
    pub(super) key: CheckKey,
    pub(super) record: FlakyRecord,
}

impl From<Value> for RunResult {
    fn from(result: Value) -> Self {
        let text = |field: &str| result.get(field).and_then(Value::as_str).map(str::to_owned);
        let check = text("check");
        let system = text("system");
        Self {
            key: CheckKey::new(
                system.as_deref().unwrap_or_default(),
                check.as_deref().unwrap_or_default(),
            ),
            record: FlakyRecord {
                check,
                system,
                runs: result
                    .get("runs")
                    .and_then(|runs| Vec::<FlakyRun>::deserialize(runs).ok())
                    .unwrap_or_default(),
            },
        }
    }
}

pub(super) struct Measure {
    pub(super) total: usize,
    pub(super) passed: usize,
    pub(super) rerun: bool,
    pub(super) median: String,
}

impl Measure {
    pub(super) fn of(record: &FlakyRecord, rerun: bool) -> Self {
        let total = record.runs.len();
        let passed = record.runs.iter().filter(|run| run.passed).count();
        Self {
            total,
            passed,
            rerun,
            median: median(&record.runs),
        }
    }

    pub(super) fn always_passed(&self) -> bool {
        self.passed == self.total
    }

    pub(super) fn rate(&self) -> usize {
        self.passed * 100 / self.total.max(1)
    }
}

fn median(runs: &[FlakyRun]) -> String {
    let mut seconds: Vec<&Number> = runs.iter().map(|run| &run.seconds).collect();
    seconds.sort_by(|a, b| {
        let value = |number: &Number| number.as_f64().unwrap_or(0.0);
        value(a).total_cmp(&value(b))
    });
    let middle = seconds.len() / 2;
    if seconds.len() % 2 == 1 {
        return seconds
            .get(middle)
            .map_or_else(|| "null".to_owned(), ToString::to_string);
    }

    let (Some(low), Some(high)) = (seconds.get(middle.wrapping_sub(1)), seconds.get(middle)) else {
        return "null".to_owned();
    };
    let sum = low.as_f64().unwrap_or(0.0) + high.as_f64().unwrap_or(0.0);
    let floored = (sum / 2.0).floor();
    format!("{floored}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(seconds: &[Value]) -> Vec<FlakyRun> {
        seconds
            .iter()
            .map(|seconds| FlakyRun {
                passed: true,
                seconds: serde_json::from_value(seconds.clone()).unwrap(),
            })
            .collect()
    }

    #[test]
    fn the_median_keeps_an_odd_middle_and_floors_an_even_mean() {
        assert_eq!(median(&runs(&[5.into(), 1.into(), 4.into()])), "4");
        assert_eq!(median(&runs(&[7.5.into(), 1.into(), 9.into()])), "7.5");
        assert_eq!(median(&runs(&[1.into(), 2.into()])), "1");
        assert_eq!(median(&runs(&[2.5.into(), 3.into()])), "2");
    }
}
