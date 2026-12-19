//! Compact GPUI controls shared by the desktop workspace.
//!
//! The application owns the current values. Controls report user actions through
//! GPUI listeners, so this crate has no dependency on the workspace or demo data.

mod button;
mod dropdown;
mod empty_state;
mod field;
mod inline_editor;
mod navigation;
mod popup_menu;
mod switch;

pub use button::button;
pub use dropdown::{Dropdown, OpenDropdown};
pub use empty_state::empty_state;
pub use field::{control_bounds, leader, row};
pub use inline_editor::{utf16_prefix, EditorStyle, InlineEditor};
pub use navigation::Navigation;
pub use popup_menu::{menu_trigger, MenuItem, MenuSpec, PopupMenu};
pub use switch::switch;
