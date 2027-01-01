//! Compact GPUI controls shared by the desktop workspace.
//!
//! The application owns the current values. Controls report user actions through
//! GPUI listeners, so this crate has no dependency on the workspace or demo data.

mod alert;
mod button;
mod collapsible_section;
mod details;
mod dropdown;
mod empty_state;
mod field;
mod form;
mod inline_editor;
mod navigation;
mod popover;
mod popup_menu;
mod scale;
mod scroll;
mod scrollable_fields;
mod scrollable_form;
mod slider;
mod swatch;
mod switch;
mod text_field;
mod tooltip;
mod tooltip_label;
mod tree;
mod visibility;

const CONTROL_HEIGHT: f32 = 18.;

pub use alert::install_alerts;
pub use button::{action_button, button, shortcut_button};
pub use collapsible_section::collapsible_section;
pub use details::{details_header, details_row, details_table};
pub use dropdown::{dropdown_field, dropdown_label, Dropdown, OpenDropdown};
pub use empty_state::empty_state;
pub use field::{
    caption_row, control_bounds, field, leader, row, slider_field, stacked_slider_field,
};
pub use form::{form_body, Form};
pub use gpui_base::init;
pub use inline_editor::{edit, utf16_prefix, EditorStyle, InlineEditor};
pub use navigation::Navigation;
pub use popover::preview_popover;
pub use popup_menu::{
    menu_chevron, menu_row, menu_surface, menu_trigger, popup_at, MenuItem, MenuSpec, PopupMenu,
};
pub use scale::{Linear, Logarithmic, Scale};
pub use scroll::{scrollable, scrollable_form_body, tracked_scrollable};
pub use scrollable_fields::scrollable_fields;
pub use scrollable_form::{
    report_bounds as reveal_on_tab, reveal_focus, scrollable_form, tab_focus,
};
pub use slider::{Slider, SliderDrag};
pub use swatch::swatch;
pub use switch::switch;
pub use text_field::text_field;
pub use tooltip::tooltip;
pub use tooltip_label::{tooltip_label, TooltipLabel};
pub use tree::{
    dim_tree_content, draggable_tree_item, selection_tree, tree_action, tree_actions, tree_branch,
    tree_drop_target, tree_folder, tree_header, tree_item, tree_row, tree_value, TreeDrag,
    TREE_GUTTER, TREE_VALUE_GAP,
};
pub use visibility::{visibility_toggle, VisibilityToggle, VISIBILITY_WIDTH};
