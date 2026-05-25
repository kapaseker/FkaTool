use iced::Color;

pub const TOOLTIP_BACKGROUND: Color = Color { r: 0.15, g: 0.15, b: 0.15, a: 1.0 };
pub const TOOLTIP_TEXT: Color = Color::WHITE;

pub const BUTTON_SELECTED_BACKGROUND: Color = Color { r: 0.3, g: 0.5, b: 0.8, a: 1.0 };
pub const BUTTON_SELECTED_TEXT: Color = Color::WHITE;

pub const OVERLAY_DIM: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 };

pub const GRAY_BG_BASE: Color = Color { r: 0.5, g: 0.5, b: 0.5, a: 1.0 };

pub const WARNING: Color = Color { r: 1.0, g: 0.65, b: 0.0, a: 1.0 };
pub const GIT_STATUS_ADDED: Color = Color { r: 0.2, g: 0.75, b: 0.35, a: 1.0 };
pub const GIT_STATUS_MODIFIED: Color = Color { r: 0.2, g: 0.5, b: 1.0, a: 1.0 };
pub const GIT_STATUS_DELETED: Color = Color { r: 0.9, g: 0.25, b: 0.25, a: 1.0 };
pub const GIT_STATUS_RENAMED: Color = Color { r: 0.6, g: 0.4, b: 0.95, a: 1.0 };
pub const GIT_STATUS_COPIED: Color = Color { r: 0.5, g: 0.35, b: 0.85, a: 1.0 };
pub const GIT_STATUS_UNMERGED: Color = Color { r: 1.0, g: 0.65, b: 0.0, a: 1.0 };
pub const GIT_STATUS_UNTRACKED: Color = Color { r: 0.55, g: 0.55, b: 0.55, a: 1.0 };
