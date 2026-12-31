#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::return_self_not_must_use
)]

mod expect;
mod fake_bin;
mod files;
mod machine;
mod patterns;
pub mod sandbox;
mod terminal;

pub use expect::Expect;
pub use fake_bin::FakeBin;
pub use files::Change;
pub use machine::FakeMachine;
pub use patterns::statics_declared_under;
pub use terminal::Typed;
