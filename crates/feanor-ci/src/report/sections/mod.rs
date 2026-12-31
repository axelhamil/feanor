mod boot_times;
pub(super) mod changes;
mod checks;
mod failures;
mod not_planned;
mod notices;
mod performance;
mod screenshots;
mod verdict;

use super::view::View;

const TO_FIX: &str = "Fix what is listed below and push again: CI runs on every push.";
const OWN_TEST: &str = "its own test passes";

pub(super) fn render(view: &View, out: &mut String) {
    let planned = match view {
        View::NotPlanned(why) => return not_planned::render(why, out),
        View::Planned(planned) => planned,
    };

    verdict::render(&planned.verdict, out);
    notices::render(&planned.notices, out);
    checks::render(&planned.machines, &planned.modules, out);
    boot_times::render(&planned.boot_times, out);
    performance::render(&planned.performance, out);
    screenshots::render(&planned.screenshots, planned.run, out);
    failures::render(&planned.failures, planned.run, out);
}
