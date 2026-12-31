use std::io;

use crate::app::ports::ForkReport;
use crate::app::run::Context;
use crate::domain::report::{Report, Status};

pub(crate) fn check(context: &Context, report: &mut Report) -> io::Result<()> {
    context
        .system
        .forks
        .doctor_lines(context.root, &mut |fork: ForkReport| {
            for line in &fork.lines {
                report.hinted(line.status.into(), &line.check, &line.detail, &line.hint)?;
            }
            match &fork.problem {
                Some(problem) => report.line(Status::Fail, &fork.name, problem),
                None => Ok(()),
            }
        })
}
