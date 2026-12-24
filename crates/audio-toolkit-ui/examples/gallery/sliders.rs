use super::{group, hint, section, Gallery};
use audio_toolkit_ui::{caption_row, slider_field, Linear, Logarithmic, Slider, SliderDrag};
use gpui::{prelude::*, Context, Div};

#[derive(Clone)]
enum Drag {
    Blend(SliderDrag<Linear>),
    Zoom(SliderDrag<Logarithmic>),
}

pub(super) struct Sliders {
    pub(super) blend: f32,
    pub(super) zoom: f32,
    drag: Option<Drag>,
}

impl Default for Sliders {
    fn default() -> Self {
        Self {
            blend: 35.,
            zoom: 10.,
            drag: None,
        }
    }
}

impl Sliders {
    pub(super) fn cancel(&mut self) {
        match self.drag.take() {
            Some(Drag::Blend(drag)) => self.blend = drag.original(),
            Some(Drag::Zoom(drag)) => self.zoom = drag.original(),
            None => {}
        }
    }

    pub(super) fn track(&self, root: Div, cx: &mut Context<Gallery>) -> Div {
        let finish = |this: &mut Gallery| this.sliders.drag = None;
        match self.drag.clone() {
            Some(Drag::Blend(drag)) => drag.track(root, cx, Gallery::set_blend, finish),
            Some(Drag::Zoom(drag)) => drag.track(root, cx, Gallery::set_zoom, finish),
            None => root,
        }
    }
}

impl Gallery {
    fn set_blend(&mut self, value: f32) {
        self.sliders.blend = value;
    }

    fn set_zoom(&mut self, value: f32) {
        self.sliders.zoom = value;
    }

    pub(super) fn sliders(&self, cx: &mut Context<Self>) -> Div {
        let Sliders { blend, zoom, .. } = self.sliders;
        let linear = Slider::new("blend", "Blend", blend, Linear::new(0., 100.), 5.).render(
            cx,
            |this, drag| this.sliders.drag = Some(Drag::Blend(drag)),
            Self::set_blend,
        );
        let log = Slider::new("zoom", "Zoom", zoom, Logarithmic::new(1., 100.), 1.).render(
            cx,
            |this, drag| this.sliders.drag = Some(Drag::Zoom(drag)),
            Self::set_zoom,
        );
        section("Sliders")
            .child(
                group()
                    .child(slider_field("Blend", linear, format!("{blend}%")))
                    .child(
                        caption_row()
                            .child("Linear")
                            .child("0% to 100% in steps of 5%"),
                    ),
            )
            .child(
                group()
                    .child(slider_field("Zoom", log, format!("{zoom}×")))
                    .child(
                        caption_row()
                            .child("Logarithmic")
                            .child("1× to 100× in steps of 1×"),
                    ),
            )
            .child(hint(
                "Arrow keys step · Home / End jump · Esc cancels a drag",
            ))
    }
}
