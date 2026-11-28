//! Consistent application diagnostics.

mod logging;

pub use logging::{init, report};

use std::io::{self, IsTerminal};

/// Show progress on an interactive terminal while an operation runs.
pub fn with_spinner<T>(message: &str, operation: impl FnOnce() -> T) -> T {
    if !io::stderr().is_terminal() {
        return operation();
    }
    let spinner = cliclack::spinner();
    spinner.start(message);
    let result = operation();
    spinner.clear();
    result
}
