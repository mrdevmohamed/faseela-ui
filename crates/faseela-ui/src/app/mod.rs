//! Application shell and settings: the frame applications build on.
//!
//! [`AppSettings`] holds the theme preset and reading direction, including a
//! plain-text encoding the application can persist wherever it keeps its own
//! settings. [`Shell`] draws the responsive sidebar/mobile frame around the
//! application's sections, with the settings controls in the sidebar footer.
//! Applications own their section content and all other state.

mod settings;
mod shell;

pub use settings::AppSettings;
pub use shell::{MOBILE_BREAKPOINT, Shell, ShellSection, ShellState};

#[cfg(test)]
mod tests;
