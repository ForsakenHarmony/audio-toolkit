use audio_toolkit_theme::{root_style, THEME};
use gpui::{div, prelude::*, px, rgb, Context, Window};

pub(super) struct CalibrationDetails;

impl CalibrationDetails {
    pub const DESCRIPTION: &str =
        "Magnitude is relative to the digital sweep. Device latency can shift the impulse peak.";
}

impl Render for CalibrationDetails {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        root_style(div())
            .debug_selector(|| "calibration-details".into())
            .bg(rgb(THEME.colors.raised))
            .border_1()
            .border_color(rgb(THEME.colors.strong_border))
            .rounded(px(THEME.radius.menu))
            .px(px(8.))
            .py(px(5.))
            .w(px(230.))
            .child(Self::DESCRIPTION)
    }
}
