//! Themora's shared code: reading themes, colour maths, cursor files, and the
//! edits made to Windows Terminal and VS Code settings. Nothing here touches the
//! system; the apps call these and then write the results.
pub mod color;
pub mod cursor;
pub mod jsonc;
pub mod terminal;
pub mod theme;
pub mod vscode;

pub use color::Rgb;
pub use theme::Theme;
