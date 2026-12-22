use super::inputs::{Side, Sides};
use crate::model::{jq_number, one_decimal, seconds};

const MEBIBYTE: f64 = 1_048_576.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    Min,
    Median,
    Whole,
}

#[derive(Debug, Clone, Copy)]
enum Unit {
    Seconds,
    Mebibytes,
    Bytes,
    Count,
    EventsPerSecond,
    MebibytesPerSecond,
    OperationsPerSecond,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Metric {
    key: &'static str,
    pub(super) name: &'static str,
    unit: Unit,
    of: Of,
    higher_is_better: bool,
    relative: u32,
    absolute: f64,
}

pub(super) const METRICS: [Metric; 8] = [
    Metric {
        key: "total",
        name: "Boot, total",
        unit: Unit::Seconds,
        of: Of::Min,
        higher_is_better: false,
        relative: 10,
        absolute: 0.5,
    },
    Metric {
        key: "userspace",
        name: "Boot, userspace",
        unit: Unit::Seconds,
        of: Of::Min,
        higher_is_better: false,
        relative: 10,
        absolute: 0.5,
    },
    Metric {
        key: "memory",
        name: "Idle RAM",
        unit: Unit::Mebibytes,
        of: Of::Min,
        higher_is_better: false,
        relative: 10,
        absolute: 32.0,
    },
    Metric {
        key: "closure",
        name: "Closure",
        unit: Unit::Bytes,
        of: Of::Whole,
        higher_is_better: false,
        relative: 5,
        absolute: 50.0 * MEBIBYTE,
    },
    Metric {
        key: "services",
        name: "Running services",
        unit: Unit::Count,
        of: Of::Median,
        higher_is_better: false,
        relative: 0,
        absolute: 1.0,
    },
    Metric {
        key: "cpu",
        name: "CPU, sysbench",
        unit: Unit::EventsPerSecond,
        of: Of::Median,
        higher_is_better: true,
        relative: 5,
        absolute: 100.0,
    },
    Metric {
        key: "memoryBandwidth",
        name: "Memory bandwidth, sysbench",
        unit: Unit::MebibytesPerSecond,
        of: Of::Median,
        higher_is_better: true,
        relative: 5,
        absolute: 1000.0,
    },
    Metric {
        key: "randomRead",
        name: "Disk, 4k random read",
        unit: Unit::OperationsPerSecond,
        of: Of::Median,
        higher_is_better: true,
        relative: 10,
        absolute: 2000.0,
    },
];

#[derive(Debug, Clone)]
struct Measure {
    value: f64,
    text: String,
}

impl Measure {
    fn computed(value: f64) -> Self {
        Self {
            value,
            text: jq_number(value),
        }
    }
}

impl Metric {
    pub(super) fn label(&self) -> String {
        let suffix = match self.of {
            Of::Min => " (best)",
            Of::Median => " (median)",
            Of::Whole => "",
        };
        format!("{}{suffix}", self.name)
    }

    fn measure(&self, side: &Side) -> Option<Measure> {
        let numbers = match self.of {
            Of::Whole => &side.whole,
            Of::Min => &side.min,
            Of::Median => &side.median,
        };
        let number = numbers.get(self.key)?;

        Some(Measure {
            value: number.as_f64()?,
            text: number.to_string(),
        })
    }

    fn value(&self, measure: Option<&Measure>) -> String {
        let Some(measure) = measure else {
            return "n/a".to_owned();
        };

        let value = measure.value;
        match self.unit {
            Unit::Seconds => seconds(value),
            Unit::Mebibytes => format!("{} MiB", one_decimal(value)),
            Unit::Bytes => format!("{} MiB", one_decimal(value / MEBIBYTE)),
            Unit::Count => measure.text.clone(),
            Unit::EventsPerSecond => format!("{} events/s", one_decimal(value)),
            Unit::MebibytesPerSecond => format!("{} MiB/s", one_decimal(value)),
            Unit::OperationsPerSecond => format!("{} IOPS", jq_number(value.round())),
        }
    }

    pub(super) fn limit(&self) -> String {
        if self.relative == 0 {
            return if self.higher_is_better {
                "any decrease"
            } else {
                "any increase"
            }
            .to_owned();
        }

        let sign = if self.higher_is_better { '-' } else { '+' };
        format!(
            "{sign}{} % and {sign}{}",
            self.relative,
            self.value(Some(&Measure::computed(self.absolute)))
        )
    }

    fn crossed(&self, base: f64, current: f64, change: f64) -> bool {
        let relative = f64::from(self.relative);
        if self.higher_is_better {
            return change < -relative && base - current >= self.absolute;
        }

        change > relative && current - base >= self.absolute
    }

    pub(super) fn regression(&self, sides: &Sides) -> Option<Regression> {
        let base = self.measure(&sides.base)?;
        let current = self.measure(&sides.current)?;
        let change = change(Some(&base), Some(&current))?;
        if !self.crossed(base.value, current.value, change) {
            return None;
        }

        let difference = self.value(Some(&Measure::computed(current.value - base.value)));
        Some(Regression {
            change: percent(Some(change)),
            difference: if difference.starts_with('-') {
                difference
            } else {
                format!("+{difference}")
            },
        })
    }

    pub(super) fn compared(&self, sides: &Sides) -> Compared {
        let base = self.measure(&sides.base);
        let current = self.measure(&sides.current);
        Compared {
            base: self.value(base.as_ref()),
            current: self.value(current.as_ref()),
            change: percent(change(base.as_ref(), current.as_ref())),
        }
    }
}

pub(super) struct Regression {
    pub(super) change: String,
    pub(super) difference: String,
}

pub(super) struct Compared {
    pub(super) base: String,
    pub(super) current: String,
    pub(super) change: String,
}

fn change(base: Option<&Measure>, current: Option<&Measure>) -> Option<f64> {
    let (base, current) = (base?.value, current?.value);
    if base == 0.0 {
        return (current == 0.0).then_some(0.0);
    }

    Some((current - base) / base * 100.0)
}

fn percent(change: Option<f64>) -> String {
    let Some(change) = change else {
        return "n/a".to_owned();
    };

    let text = one_decimal(change);
    if text == "-0.0" {
        return "0.0 %".to_owned();
    }

    if text.starts_with('-') || text == "0.0" {
        return format!("{text} %");
    }

    format!("+{text} %")
}
