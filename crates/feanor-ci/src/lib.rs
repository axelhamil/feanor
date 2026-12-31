#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod badges;
pub mod badges_branch;
pub mod boot_time;
pub mod build;
pub mod closure_diff;
pub mod drv_unchanged;
pub mod flaky;
pub mod jobs;
pub mod mirror;
pub mod model;
#[cfg(test)]
mod patterns;
pub mod pin_kernels;
pub mod plan;
pub mod pr_policy;
pub mod promote;
pub mod report;
pub mod reproducibility;
pub mod results;
pub mod try_install;
pub mod vm_launchers;
