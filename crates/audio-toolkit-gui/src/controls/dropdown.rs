use crate::AudioToolkitApp;
use audio_toolkit_ui::Dropdown;
use gpui::{Context, Div, IntoElement};

impl AudioToolkitApp {
    /// Keep focus on the trigger while moving through the options. Commit only
    /// on a click, Enter or Space, so Escape always restores the prior value.
    pub(crate) fn dropdown(
        &self,
        dropdown: Dropdown,
        trigger: Div,
        cx: &mut Context<Self>,
        choose: impl Fn(&mut Self, usize, &mut Context<Self>) + Copy + 'static,
    ) -> impl IntoElement {
        dropdown.render(
            trigger,
            self.dropdown,
            cx,
            |this, menu| this.dropdown = menu,
            choose,
        )
    }
}
