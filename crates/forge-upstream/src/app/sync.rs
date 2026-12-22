use std::io;
use std::path::Path;
use std::time::Duration;

use forge_kit::git::remote::repository_of;
use forge_kit::{Answer, Git, Invocation, PatternInvalid, RunError};

use crate::app::ports::{Context, Ports};
use crate::app::run::Options;
use crate::domain::notes::{
    breaking_lines, changelog_lines, latest_tag, merged_release, notes, pull_request_body,
    source_url, starter,
};
use crate::error::Error;

pub const BASE: &str = "origin/main";
const NETWORK_TIMEOUT: Duration = Duration::from_secs(600);
pub const BOT_NAME: &str = "github-actions[bot]";
const BOT_EMAIL: &str = "41898282+github-actions[bot]@users.noreply.github.com";

struct Release {
    url: String,
    tag: String,
    branch: String,
    title: String,
    notes: String,
}

pub fn sync(options: &Options, context: &Context, ports: &mut Ports) -> Result<(), Error> {
    let git = Git::new(ports.commands, ".");
    if !git
        .quiet(&["rev-parse", "--git-dir"])
        .is_ok_and(|answer| answer.succeeded())
    {
        return Err(Error::NotACheckout);
    }

    let url = source_url(&chosen_source(&git, options))?;
    let Some(tag) = latest_release(&git, &url)? else {
        say(ports.out, &format!("{url} has no release yet."));
        return Ok(());
    };
    fetch(&git, &url, &tag)?;
    if is_merged(&git, &tag) {
        say(ports.out, &format!("Already up to date with {tag}."));
        return Ok(());
    }

    let release = Release {
        notes: release_notes(&git, &tag)?,
        branch: format!("chore/sync-upstream-{tag}"),
        title: format!("chore: sync with upstream {tag}"),
        url,
        tag,
    };
    say(
        ports.out,
        &format!(
            "{} {} is not merged in the main branch of this fork yet.\n\n{}\n",
            release.url, release.tag, release.notes
        ),
    );

    if !ready(&git, &release, options.yes, ports)? {
        return Ok(());
    }
    prepare(&git, &release, context, ports)
}

fn chosen_source(git: &Git, options: &Options) -> String {
    options.source.clone().unwrap_or_else(|| {
        git.quiet(&["remote", "get-url", "upstream"])
            .ok()
            .filter(Answer::succeeded)
            .map_or_else(starter, |upstream| upstream.line().to_owned())
    })
}

fn latest_release(git: &Git, url: &str) -> Result<Option<String>, Error> {
    let tags = network(git, &["ls-remote", "--tags", url, "refs/tags/v[0-9]*"]).unwrap_or_default();
    if !tags.succeeded() {
        return Err(Error::Tags(url.to_owned()));
    }
    Ok(latest_tag(&tags.stdout))
}

fn fetch(git: &Git, url: &str, tag: &str) -> Result<(), Error> {
    let tag_ref = format!("+refs/tags/{tag}:refs/tags/{tag}");
    if !git
        .attached(&["fetch", "-q", "--no-tags", url, &tag_ref])
        .is_ok_and(|answer| answer.succeeded())
    {
        return Err(Error::FetchRelease {
            tag: tag.to_owned(),
            url: url.to_owned(),
        });
    }
    let main_ref = "+refs/heads/main:refs/remotes/origin/main";
    if !git
        .attached(&["fetch", "-q", "--no-tags", "origin", main_ref])
        .is_ok_and(|answer| answer.succeeded())
    {
        return Err(Error::FetchMain);
    }
    Ok(())
}

fn is_merged(git: &Git, tag: &str) -> bool {
    git.quiet(&["merge-base", "--is-ancestor", tag, BASE])
        .is_ok_and(|answer| answer.succeeded())
}

fn release_notes(git: &Git, tag: &str) -> Result<String, PatternInvalid> {
    let log = git
        .quiet(&["log", "--format=%B", &format!("{BASE}..{tag}")])
        .unwrap_or_default();
    let diff = git
        .quiet(&["diff", &format!("{BASE}...{tag}"), "--", "CHANGELOG.md"])
        .unwrap_or_default();
    Ok(notes(
        &breaking_lines(&log.stdout)?,
        &changelog_lines(&diff.stdout),
    ))
}

fn ready(git: &Git, release: &Release, yes: bool, ports: &mut Ports) -> Result<bool, Error> {
    let branch = &release.branch;
    let on_origin = git.run(
        &git.invocation(&["ls-remote", "--exit-code", "--heads", "origin", branch])
            .timeout(NETWORK_TIMEOUT)
            .loud(),
    );
    if on_origin.is_ok_and(|listed| listed.succeeded()) {
        say(
            ports.out,
            &format!("{branch} is already on origin: its pull request is waiting for your review."),
        );
        return Ok(false);
    }

    let local = format!("refs/heads/{branch}");
    if git
        .quiet(&["rev-parse", "--verify", "-q", &local])
        .is_ok_and(|answer| answer.succeeded())
    {
        return Err(Error::BranchExists(branch.clone()));
    }

    if !git
        .quiet(&["status", "--porcelain"])
        .unwrap_or_default()
        .stdout
        .is_empty()
    {
        return Err(Error::UncommittedChanges);
    }

    if yes || accepted(branch, ports) {
        return Ok(true);
    }
    say(ports.out, "Nothing changed.");
    Ok(false)
}

fn accepted(branch: &str, ports: &mut Ports) -> bool {
    let _ = write!(ports.err, "Prepare branch {branch}? [y/N] ");
    let _ = ports.err.flush();
    let answer = ports.terminal.line("").unwrap_or_default();
    is_yes(&answer)
}

fn is_yes(answer: &str) -> bool {
    answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes")
}

fn prepare(
    git: &Git,
    release: &Release,
    context: &Context,
    ports: &mut Ports,
) -> Result<(), Error> {
    let branch = &release.branch;
    if context.ci {
        identify_bot(git)?;
    }
    let start = current_position(git)?;
    if !git
        .loud(&["switch", "-q", "-c", branch, BASE])
        .is_ok_and(|answer| answer.succeeded())
    {
        return Err(Error::CreateBranch(branch.clone()));
    }
    let repository = merge_and_push(git, release).inspect_err(|_| abandon(git, &start, branch))?;

    let body_file = write_body(git, release, ports)?;
    open_pull_request(context, &repository, release, &body_file, ports)
}

fn identify_bot(git: &Git) -> Result<(), Error> {
    for (key, value) in [("user.name", BOT_NAME), ("user.email", BOT_EMAIL)] {
        if !git
            .loud(&["config", key, value])
            .is_ok_and(|answer| answer.succeeded())
        {
            return Err(Error::Identity);
        }
    }
    Ok(())
}

fn merge_and_push(git: &Git, release: &Release) -> Result<String, Error> {
    merge(git, release)?;
    let origin = git
        .quiet(&["remote", "get-url", "origin"])
        .unwrap_or_default();
    if !origin.succeeded() {
        return Err(Error::Origin);
    }
    let repository = repository_of(origin.line())?;

    let branch = &release.branch;
    if !git
        .attached(&["push", "-q", "-u", "origin", branch])
        .is_ok_and(|answer| answer.succeeded())
    {
        return Err(Error::Push(branch.clone()));
    }
    Ok(repository)
}

fn merge(git: &Git, release: &Release) -> Result<(), Error> {
    let Release {
        tag, branch, title, ..
    } = release;
    let refused = match git.quiet(&["merge", "--no-ff", "--no-edit", "-m", title, tag]) {
        Ok(merged) if merged.succeeded() => return Ok(()),
        Ok(merged) => Error::Merge {
            tag: tag.clone(),
            complaint: combined(&merged),
        },
        Err(source) => Error::MergeNotRun {
            tag: tag.clone(),
            source,
        },
    };

    let conflicts = git
        .quiet(&["diff", "--name-only", "--diff-filter=U"])
        .unwrap_or_default();
    let files = conflicts.stdout.lines().collect::<Vec<_>>().join(" ");
    if files.is_empty() {
        return Err(refused);
    }
    Err(Error::Conflicts {
        tag: tag.clone(),
        files,
        branch: branch.clone(),
    })
}

fn current_position(git: &Git) -> Result<String, Error> {
    let branch = git
        .quiet(&["symbolic-ref", "-q", "--short", "HEAD"])
        .unwrap_or_default();
    if branch.succeeded() {
        return Ok(branch.line().to_owned());
    }
    let commit = git.quiet(&["rev-parse", "HEAD"]).unwrap_or_default();
    if commit.succeeded() {
        return Ok(commit.line().to_owned());
    }
    Err(Error::Head)
}

fn abandon(git: &Git, start: &str, branch: &str) {
    if git
        .quiet(&["rev-parse", "-q", "--verify", "MERGE_HEAD"])
        .is_ok_and(|answer| answer.succeeded())
    {
        let _ = git.loud(&["merge", "--abort"]);
    }
    let start_branch = format!("refs/heads/{start}");
    if git
        .quiet(&["show-ref", "-q", "--verify", &start_branch])
        .is_ok_and(|answer| answer.succeeded())
    {
        let _ = git.loud(&["switch", "-q", start]);
    } else {
        let _ = git.loud(&["switch", "-q", "--detach", start]);
    }
    let _ = git.loud(&["branch", "-q", "-D", branch]);
}

fn combined(answer: &Answer) -> String {
    [answer.stdout.trim_end(), answer.stderr.trim_end()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn write_body(git: &Git, release: &Release, ports: &Ports) -> Result<String, Error> {
    let Release {
        url, tag, notes, ..
    } = release;
    let cannot_write = |source| Error::Body {
        tag: tag.clone(),
        source,
    };

    let git_dir = git
        .quiet(&["rev-parse", "--absolute-git-dir"])
        .unwrap_or_default();
    if !git_dir.succeeded() {
        return Err(cannot_write(None));
    }
    let body_file = format!("{}/upstream-{tag}.md", git_dir.line());
    let commits = git
        .quiet(&[
            "log",
            "--oneline",
            "--no-decorate",
            &format!("{BASE}..{tag}"),
        ])
        .unwrap_or_default();
    let body = pull_request_body(&merged_release(url, tag)?, &commits.stdout, notes);
    ports
        .storage
        .write(Path::new(&body_file), body.as_bytes())
        .map_err(|source| cannot_write(Some(source)))?;
    Ok(body_file)
}

fn open_pull_request(
    context: &Context,
    repository: &str,
    release: &Release,
    body_file: &str,
    ports: &mut Ports,
) -> Result<(), Error> {
    let Release { branch, title, .. } = release;
    let logged_in = context.gh.as_deref().filter(|gh| {
        ports
            .commands
            .run(&Invocation::new(gh, &["auth", "status"]).discard_output())
            .is_ok_and(|answer| answer.succeeded())
    });

    let Some(gh) = logged_in else {
        say(
            ports.out,
            &format!(
                "{branch} is on origin. Open its pull request with:\n\n  gh pr create --repo {repository} --base main --head {branch} --title \"{title}\" --body-file {body_file}"
            ),
        );
        return Ok(());
    };

    let created = ports.commands.run(
        &Invocation::new(
            gh,
            &[
                "pr",
                "create",
                "--repo",
                repository,
                "--base",
                "main",
                "--head",
                branch,
                "--title",
                title,
                "--body-file",
                body_file,
            ],
        )
        .attached(),
    );
    if created.is_ok_and(|created| created.succeeded()) {
        return Ok(());
    }
    Err(Error::PullRequest(branch.clone()))
}

fn network(git: &Git, args: &[&str]) -> Result<Answer, RunError> {
    git.run(&git.invocation(args).timeout(NETWORK_TIMEOUT).loud())
}

fn say(out: &mut dyn io::Write, text: &str) {
    let _ = writeln!(out, "{text}");
}

#[cfg(test)]
mod tests {
    use super::is_yes;

    #[test]
    fn only_y_or_yes_in_any_case_accepts() {
        for answer in ["y", "Y", "yes", "YES", "yEs"] {
            assert!(is_yes(answer), "{answer}");
        }
        for answer in ["", "n", "no", "ye", "yess", "yes please"] {
            assert!(!is_yes(answer), "{answer}");
        }
    }
}
