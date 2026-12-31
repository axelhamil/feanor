#![expect(clippy::disallowed_methods)]

pub(crate) mod try_install;

use std::env;
use std::path::PathBuf;

use feanor_ci::{badges, build, closure_diff, flaky, mirror, pin_kernels, promote, report};

pub(crate) fn plan_summary() -> Option<PathBuf> {
    env::var_os("GITHUB_STEP_SUMMARY")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

pub(crate) fn pull_request_title() -> Option<String> {
    filled("PR_TITLE")
}

pub(crate) fn build_environment() -> build::Environment {
    build::Environment {
        base_input: filled("BASE_INPUT"),
        base_sha: text("BASE_SHA"),
        repository: text("GITHUB_REPOSITORY"),
        temp_dir: env::temp_dir(),
    }
}

pub(crate) fn badges_environment() -> badges::Environment {
    badges::Environment {
        results_dir: results_dir(),
        planned: env::var("PLANNED").ok(),
        skipped: env::var("SKIPPED").ok(),
        host_checks: env::var("HOST_CHECKS").ok(),
        lint_result: text("LINT_RESULT"),
        host: filled("BADGE_HOST"),
    }
}

pub(crate) fn report_environment() -> report::Environment {
    report::Environment {
        results_dir: results_dir(),
        planned: env::var("PLANNED").ok(),
        skipped: env::var("SKIPPED").ok(),
        host_checks: env::var("HOST_CHECKS").ok(),
        descriptions: env::var("DESCRIPTIONS").ok(),
        cache_outcome: text("CACHE_OUTCOME"),
        lint_result: text("LINT_RESULT"),
        plan_result: text("PLAN_RESULT"),
        run_url: filled("RUN_URL"),
    }
}

pub(crate) fn promote_environment() -> promote::Environment {
    promote::Environment {
        host_checks: env::var("HOST_CHECKS").ok(),
        planned: env::var("PLANNED").ok(),
        skipped: env::var("SKIPPED").ok(),
        signing_key: env::var_os("DEPLOY_SIGNING_KEY").filter(|key| !key.is_empty()),
        annotate: env::var_os("GITHUB_ACTIONS").is_some_and(|value| !value.is_empty()),
    }
}

pub(crate) fn flaky_report_environment() -> flaky::report::Environment {
    flaky::report::Environment {
        matrix: filled("MATRIX"),
        planned: filled("PLANNED"),
    }
}

pub(crate) fn pin_kernels_environment() -> pin_kernels::Environment {
    pin_kernels::Environment {
        has_token: env::var_os("CACHIX_AUTH_TOKEN").is_some_and(|token| !token.is_empty()),
    }
}

pub(crate) fn mirror_environment() -> mirror::Environment {
    mirror::Environment {
        token: filled("MIRROR_TOKEN"),
    }
}

pub(crate) fn closure_diff_environment() -> closure_diff::Environment {
    closure_diff::Environment {
        build: text("BUILD"),
        flake_dir: env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    }
}

fn results_dir() -> PathBuf {
    filled("RESULTS_DIR").map_or_else(|| PathBuf::from("results"), PathBuf::from)
}

fn text(name: &str) -> String {
    env::var(name).unwrap_or_default()
}

fn filled(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}
