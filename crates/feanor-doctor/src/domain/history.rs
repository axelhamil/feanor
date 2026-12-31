use feanor_contracts::auto_upgrade::HistoryRow;

const ROWS: usize = 10;

pub(crate) fn table(history: &str) -> String {
    let rows: Vec<_> = history.lines().filter_map(HistoryRow::parse).collect();
    let shown = rows
        .get(rows.len().saturating_sub(ROWS)..)
        .unwrap_or_default();

    let mut lines = vec![row("TIME", "OUTCOME", "FROM", "TO", "SOURCE")];
    for run in shown {
        lines.push(row(
            &run.time,
            run.outcome.as_str(),
            &run.from.as_deref().map_or_else(absent, hash),
            &run.to.as_deref().map_or_else(absent, hash),
            &run.source.clone().unwrap_or_else(absent),
        ));
    }
    lines.join("\n") + "\n"
}

fn row(time: &str, outcome: &str, from: &str, to: &str, source: &str) -> String {
    format!("{time:<25}  {outcome:<11}  {from:<12}  {to:<12}  {source}")
}

fn hash(value: &str) -> String {
    value.chars().take(12).collect()
}

fn absent() -> String {
    "-".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_keeps_the_last_ten_runs_with_short_hashes() {
        let history = (1..=12)
            .map(|day| format!("2026-01-{day:02}T04:00:00+00:00\tupgraded\taaaaaaaaaaaaaaaaaaaa\t\thttps://example.org/fork.git"))
            .collect::<Vec<_>>()
            .join("\n");

        insta::assert_snapshot!(table(&history));
    }
}
