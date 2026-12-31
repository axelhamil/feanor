const PUSH: &str = "push";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Push,
    Other,
}

impl Event {
    #[must_use]
    pub fn named(name: &str) -> Self {
        if name == PUSH {
            return Self::Push;
        }
        Self::Other
    }

    #[must_use]
    pub fn compiles_kernels(self) -> bool {
        self == Self::Push
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_push_compiles_kernels() {
        assert!(Event::named("push").compiles_kernels());
        for name in ["pull_request", "schedule", "workflow_dispatch", "Push", ""] {
            assert_eq!(Event::named(name), Event::Other, "{name}");
            assert!(!Event::named(name).compiles_kernels(), "{name}");
        }
    }
}
