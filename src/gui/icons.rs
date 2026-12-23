//! Bootstrap Icons for the settings and log windows (ADR 0040).
//!
//! Which icons there are and the drawing behind each — nothing about how one
//! is put on screen, which is the drawing layer's (ADR 0093). The SVGs are
//! embedded as they are: they are a few hundred bytes each, and a toolkit
//! that draws SVG gives them the colour of the text around them, which is
//! what lets one drawing work in both the light and the dark theme.

/// Named for what they mark rather than for the Bootstrap icon behind them —
/// the drawing can be swapped without touching callers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Apps,
    Exclude,
    Rules,
    Macro,
    Ime,
    Notation,
    /// Leaves WinRemap for another application.
    External,
    /// Leaves WinRemap for the browser.
    Link,
    Reload,
    Clear,
    Copy,
    /// The config folder in the address bar (v0.4 screen design §2).
    Folder,
    /// The general-settings entry in the navigation tree.
    Gear,
    /// The keymap group heading in the navigation tree.
    Keyboard,
    /// Enters edit mode.
    Pencil,
    /// Saves the draft.
    Floppy,
    /// Discards the draft (arrow-counterclockwise).
    Revert,
    /// Adds a row or a keymap.
    Plus,
    /// Deletes the selected keymap.
    Dash,
    /// Reorders the selected keymap.
    ArrowUp,
    ArrowDown,
    /// Deletes one table row.
    Close,
    /// The foreground-capture countdown (B4).
    Hourglass,
}

impl Icon {
    /// The drawing itself.
    pub fn svg(self) -> &'static [u8] {
        match self {
            Icon::Apps => include_bytes!("../../assets/icons/window-stack.svg"),
            Icon::Exclude => include_bytes!("../../assets/icons/slash-circle.svg"),
            Icon::Rules => include_bytes!("../../assets/icons/arrow-left-right.svg"),
            Icon::Macro => include_bytes!("../../assets/icons/lightning-charge.svg"),
            Icon::Ime => include_bytes!("../../assets/icons/translate.svg"),
            Icon::Notation => include_bytes!("../../assets/icons/question-circle.svg"),
            Icon::External => include_bytes!("../../assets/icons/box-arrow-up-right.svg"),
            Icon::Link => include_bytes!("../../assets/icons/link-45deg.svg"),
            Icon::Reload => include_bytes!("../../assets/icons/arrow-clockwise.svg"),
            Icon::Clear => include_bytes!("../../assets/icons/trash.svg"),
            Icon::Copy => include_bytes!("../../assets/icons/clipboard.svg"),
            Icon::Folder => include_bytes!("../../assets/icons/folder.svg"),
            Icon::Gear => include_bytes!("../../assets/icons/gear.svg"),
            Icon::Keyboard => include_bytes!("../../assets/icons/keyboard.svg"),
            Icon::Pencil => include_bytes!("../../assets/icons/pencil.svg"),
            Icon::Floppy => include_bytes!("../../assets/icons/floppy.svg"),
            Icon::Revert => include_bytes!("../../assets/icons/arrow-counterclockwise.svg"),
            Icon::Plus => include_bytes!("../../assets/icons/plus.svg"),
            Icon::Dash => include_bytes!("../../assets/icons/dash.svg"),
            Icon::ArrowUp => include_bytes!("../../assets/icons/arrow-up.svg"),
            Icon::ArrowDown => include_bytes!("../../assets/icons/arrow-down.svg"),
            Icon::Close => include_bytes!("../../assets/icons/x.svg"),
            Icon::Hourglass => include_bytes!("../../assets/icons/hourglass.svg"),
        }
    }
}
