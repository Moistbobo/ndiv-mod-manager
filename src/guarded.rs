//! Running a parser that may panic on a damaged file, with the panic being an error and not a crash.

use std::cell::Cell;
use std::panic::{UnwindSafe, catch_unwind};

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get() - 1);
    }
}

/// `None` when `work` panicked.
pub fn guarded<T>(work: impl FnOnce() -> T + UnwindSafe) -> Option<T> {
    catch_unwind(|| {
        DEPTH.set(DEPTH.get() + 1);
        let _guard = Guard;
        work()
    })
    .ok()
}

/// Whether a panic on this thread now would be caught by `guarded`. For panic hooks, which run
/// before the panic is caught.
pub fn is_guarded() -> bool {
    DEPTH.get() > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_none_and_ends_the_guard() {
        assert_eq!(guarded(is_guarded), Some(true));
        assert_eq!(guarded(|| -> u8 { panic!("damaged") }), None);
        assert!(!is_guarded());
    }
}
