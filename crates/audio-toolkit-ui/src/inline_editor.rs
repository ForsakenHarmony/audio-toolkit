//! Shared single-line editor with native text input, selection and clipboard support.
use audio_toolkit_theme::{ui, THEME};
use gpui::{
    canvas, div, fill, point, prelude::*, px, rgb, App, Bounds, ClipboardItem, Context,
    DefiniteLength, ElementInputHandler, EntityInputHandler, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ShapedLine,
    TextAlign, UTF16Selection, Window,
};
use std::{cell::Cell, ops::Range, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;

/// Truncate at a Unicode scalar boundary within the platform's UTF-16 budget.
pub fn utf16_prefix(text: &str, mut units: usize) -> &str {
    for (index, ch) in text.char_indices() {
        if ch.len_utf16() > units {
            return &text[..index];
        }
        units -= ch.len_utf16();
    }
    text
}

#[derive(Clone, Copy)]
pub enum EditorStyle {
    /// Expand with the text, up to a fixed or viewport-relative width.
    Text {
        left: f32,
        right: f32,
        max_width: DefiniteLength,
    },
    /// A full-width text field in a form.
    Field,
    /// A centered number that fills the available space in a composite control.
    Number,
}

/// Shared commands for the native Edit menu and keyboard.
pub mod edit {
    pub use gpui_base::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    gpui::actions!(edit, [DeleteSelection]);

    struct Installed;
    impl gpui::Global for Installed {}

    pub fn init(cx: &mut gpui::App) {
        use gpui::KeyBinding;
        if cx.has_global::<Installed>() {
            return;
        }
        cx.set_global(Installed);
        let input = Some("InlineEditor");
        cx.bind_keys([
            KeyBinding::new("cmd-a", SelectAll, input),
            KeyBinding::new("cmd-c", Copy, input),
            KeyBinding::new("cmd-x", Cut, input),
            KeyBinding::new("cmd-v", Paste, input),
            KeyBinding::new("cmd-z", Undo, input),
            KeyBinding::new("cmd-shift-z", Redo, input),
            KeyBinding::new("ctrl-a", SelectAll, input),
            KeyBinding::new("ctrl-c", Copy, input),
            KeyBinding::new("ctrl-x", Cut, input),
            KeyBinding::new("ctrl-v", Paste, input),
            KeyBinding::new("ctrl-z", Undo, input),
            KeyBinding::new("ctrl-y", Redo, input),
            KeyBinding::new("ctrl-shift-z", Redo, input),
        ]);
    }
}

#[derive(Default)]
struct History {
    pending: Option<Snapshot>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

struct Snapshot {
    text: String,
    anchor: usize,
    caret: usize,
}

pub struct InlineEditor {
    history: History,
    id: &'static str,
    label: &'static str,
    max_utf16: usize,
    focus: FocusHandle,
    text: String,
    style: EditorStyle,
    // These are UTF-8 byte offsets. Only the platform input interface uses UTF-16.
    anchor: usize,
    caret: usize,
    marked: Option<Range<usize>>,
    selecting: bool,
    line: Option<ShapedLine>,
    origin: Rc<Cell<Point<Pixels>>>,
}

impl Focusable for InlineEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl InlineEditor {
    /// Start with all text selected. The parent decides when to commit or cancel.
    pub fn new(
        id: &'static str,
        label: &'static str,
        text: &str,
        style: EditorStyle,
        max_utf16: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        edit::init(cx);
        let text = utf16_prefix(text, max_utf16);
        Self {
            history: History::default(),
            id,
            label,
            max_utf16,
            focus: cx
                .focus_handle()
                .tab_stop(!matches!(style, EditorStyle::Text { .. })),
            text: text.into(),
            style,
            anchor: 0,
            caret: text.len(),
            marked: None,
            selecting: false,
            line: None,
            origin: Rc::default(),
        }
    }

    pub fn is_form_field(&self) -> bool {
        matches!(self.style, EditorStyle::Field)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn composing(&self) -> bool {
        self.marked.is_some()
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    fn text_changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.notify_text_input_changed(&self.focus);
        if self.is_form_field() {
            crate::reveal_focus(window, cx);
        }
        cx.notify();
    }

    fn select(&mut self, index: usize, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.caret = index;
        if !extend {
            self.anchor = index;
        }
        window.notify_text_selection_changed(&self.focus);
        if self.is_form_field() && !self.selecting {
            crate::reveal_focus(window, cx);
        }
        cx.notify();
    }

    fn index_at(&self, x: Pixels) -> usize {
        self.line
            .as_ref()
            .map_or(0, |line| line.closest_index_for_x(x - self.origin.get().x))
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked.is_some() {
            return;
        }
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        let command = modifiers.platform || modifiers.control;
        let selection = self.selection();
        match key {
            "left" | "right" | "home" | "end" | "backspace" | "delete" => {
                let left = matches!(key, "left" | "home" | "backspace");
                let delete = matches!(key, "backspace" | "delete");
                let next = if command || matches!(key, "home" | "end") {
                    if left {
                        0
                    } else {
                        self.text.len()
                    }
                } else if !selection.is_empty() && !modifiers.shift {
                    if left {
                        selection.start
                    } else {
                        selection.end
                    }
                } else if left {
                    self.text[..self.caret]
                        .grapheme_indices(true)
                        .next_back()
                        .map_or(0, |(i, _)| i)
                } else {
                    self.caret
                        + self.text[self.caret..]
                            .graphemes(true)
                            .next()
                            .map_or(0, str::len)
                };
                if delete {
                    let range = selection
                        .is_empty()
                        .then(|| self.to_utf16(next.min(self.caret)..next.max(self.caret)));
                    self.replace_text_in_range(range, "", window, cx);
                } else {
                    self.select(next, modifiers.shift, window, cx);
                }
            }
            // Printable keys must propagate to the platform input handler.
            _ => return,
        }
        cx.stop_propagation();
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            anchor: self.anchor,
            caret: self.caret,
        }
    }

    fn restore(&mut self, snapshot: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        self.text = snapshot.text;
        self.anchor = snapshot.anchor;
        self.caret = snapshot.caret;
        self.text_changed(window, cx);
    }

    fn undo(&mut self, _: &edit::Undo, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(previous) = self.history.undo.pop() {
            self.history.redo.push(self.snapshot());
            self.restore(previous, window, cx);
        }
    }

    fn redo(&mut self, _: &edit::Redo, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.history.redo.pop() {
            self.history.undo.push(self.snapshot());
            self.restore(next, window, cx);
        }
    }

    fn copy_selection(&self, cx: &mut App) {
        cx.write_to_clipboard(ClipboardItem::new_string(
            self.text[self.selection()].into(),
        ));
    }

    fn to_bytes(&self, range: Range<usize>) -> Range<usize> {
        utf16_prefix(&self.text, range.start).len()..utf16_prefix(&self.text, range.end).len()
    }

    fn to_utf16(&self, range: Range<usize>) -> Range<usize> {
        self.text[..range.start].encode_utf16().count()
            ..self.text[..range.end].encode_utf16().count()
    }

    fn replace(&mut self, range: Option<Range<usize>>, text: &str) -> Range<usize> {
        // The first marked text can equal the selection before the IME converts it.
        if self.history.pending.is_none() {
            self.history.pending = Some(self.snapshot());
        }
        let range = range
            .map(|r| self.to_bytes(r))
            .or(self.marked.take())
            .unwrap_or_else(|| self.selection());
        let remaining = self.text[..range.start].encode_utf16().count()
            + self.text[range.end..].encode_utf16().count();
        let clean = text.replace(['\n', '\r'], " ");
        let inserted = utf16_prefix(&clean, self.max_utf16.saturating_sub(remaining));
        let start = range.start;
        self.text.replace_range(range, inserted);
        self.caret = start + inserted.len();
        self.anchor = self.caret;
        start..self.caret
    }

    fn finish_edit(&mut self) {
        self.marked = None;
        let Some(previous) = self.history.pending.take() else {
            return;
        };
        if previous.text != self.text {
            if self.history.undo.len() == 100 {
                self.history.undo.remove(0);
            }
            self.history.undo.push(previous);
            self.history.redo.clear();
        }
    }
}

impl EntityInputHandler for InlineEditor {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.to_bytes(range);
        *adjusted = Some(self.to_utf16(range.clone()));
        Some(self.text[range].into())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.to_utf16(self.selection()),
            reversed: self.anchor > self.caret,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|range| self.to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.finish_edit();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, text);
        self.finish_edit();
        self.text_changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inserted = self.replace(range, text);
        if let Some(selection) = selected {
            let marked = &self.text[inserted.clone()];
            self.anchor = inserted.start + utf16_prefix(marked, selection.start).len();
            self.caret = inserted.start + utf16_prefix(marked, selection.end).len();
        }
        if inserted.is_empty() {
            self.finish_edit();
        } else {
            self.marked = Some(inserted);
        }
        self.text_changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        let bytes = self.to_bytes(range);
        let x = self.origin.get().x;
        Some(Bounds::from_corners(
            point(x + line.x_for_index(bytes.start), bounds.top()),
            point(x + line.x_for_index(bytes.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.to_utf16(0..self.index_at(point.x)).end)
    }
}

impl Render for InlineEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zoom = audio_toolkit_theme::interface_scale(window);
        let mut run = window.text_style().to_run(self.text.len());
        run.color = rgb(THEME.colors.emphasis).into();
        // Keep restored line breaks in the buffer. A space per CR or LF
        // preserves byte offsets for selection and hit testing on one line.
        let line = window.text_system().shape_line(
            self.text.replace(['\n', '\r'], " ").into(),
            px(THEME.font.title) * zoom,
            &[run],
            None,
        );
        self.line = Some(line.clone());
        let id = self.id;
        let release = |this: &mut Self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>| {
            this.selecting = false;
        };
        let editor = div()
            .id(id)
            .debug_selector(move || id.into())
            .track_focus(&self.focus)
            .aria_label(self.label)
            .aria_value(self.text.clone());
        let text_input = |editor: gpui::Stateful<gpui::Div>| {
            editor
                .role(gpui::Role::TextInput)
                .flex_none()
                .h(ui(crate::CONTROL_HEIGHT))
                .rounded(ui(THEME.radius.control))
                .bg(rgb(THEME.colors.raised))
                .border_1()
                .border_color(rgb(THEME.colors.accent))
        };
        let editor = match self.style {
            EditorStyle::Number => editor.size_full().role(gpui::Role::NumberInput),
            EditorStyle::Field => text_input(editor.w_full().px(ui(4.))),
            EditorStyle::Text {
                left,
                right,
                max_width,
            } => {
                let max =
                    max_width.to_pixels(window.viewport_size().width.into(), window.rem_size());
                let width = (line.width + px(left + right) * zoom)
                    .max(px(60.) * zoom)
                    .min(max);
                text_input(editor)
                    .w(width)
                    .max_w(gpui::relative(1.))
                    .pl(ui(left - 1.))
                    .pr(ui(right - 1.))
            }
        };
        editor
            .key_context("InlineEditor")
            .when(!self.composing(), |editor| {
                editor
                    .when(!self.history.undo.is_empty(), |editor| {
                        editor.on_action(cx.listener(Self::undo))
                    })
                    .when(!self.history.redo.is_empty(), |editor| {
                        editor.on_action(cx.listener(Self::redo))
                    })
                    .on_action(cx.listener(|this, _: &edit::SelectAll, window, cx| {
                        this.anchor = 0;
                        this.select(this.text.len(), true, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &edit::Paste, window, cx| {
                        if let Some(item) = cx.read_from_clipboard() {
                            this.paste(item, window, cx);
                        }
                    }))
                    .when(!self.selection().is_empty(), |editor| {
                        editor
                            .on_action(
                                cx.listener(|this, _: &edit::Copy, _, cx| this.copy_selection(cx)),
                            )
                            .on_action(cx.listener(|this, _: &edit::Cut, window, cx| {
                                this.copy_selection(cx);
                                this.replace_text_in_range(None, "", window, cx);
                            }))
                            .on_action(cx.listener(
                                |this, _: &edit::DeleteSelection, window, cx| {
                                    this.replace_text_in_range(None, "", window, cx);
                                },
                            ))
                    })
            })
            .cursor_text()
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    if event.click_count >= 2 && this.is_form_field() {
                        this.selecting = false;
                        this.anchor = 0;
                        this.select(this.text.len(), true, window, cx);
                        return;
                    }
                    this.selecting = true;
                    this.select(
                        this.index_at(event.position.x),
                        event.modifiers.shift,
                        window,
                        cx,
                    );
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                // The press that opened the editor belongs to the field underneath.
                if this.selecting && event.dragging() {
                    this.select(this.index_at(event.position.x), true, window, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(release))
            .child(
                div()
                    .size_full()
                    .overflow_hidden()
                    .child(self.text_surface(line, cx)),
            )
    }
}

impl InlineEditor {
    fn text_surface(&self, line: ShapedLine, cx: &Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let focus = self.focus.clone();
        let origin = self.origin.clone();
        let selection = self.selection();
        let marked = self.marked.clone();
        let caret = line.x_for_index(self.caret);
        let numeric = matches!(self.style, EditorStyle::Number);
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
                let x = bounds.left() - (caret - bounds.size.width + px(1.)).max(px(0.))
                    + if numeric {
                        ((bounds.size.width - line.width) / 2.).max(px(0.))
                    } else {
                        px(0.)
                    };
                let zoom = audio_toolkit_theme::interface_scale(window);
                let y = bounds.center().y - px(THEME.font.title_line) * zoom / 2.;
                origin.set(point(x, y));
                let rect = |range: Range<usize>, top, bottom| {
                    let start = x + line.x_for_index(range.start);
                    let end = (x + line.x_for_index(range.end)).max(start + px(1.));
                    Bounds::from_corners(
                        point(start, y + px(top) * zoom),
                        point(end, y + px(bottom) * zoom),
                    )
                };
                let color = if selection.is_empty() {
                    THEME.colors.emphasis
                } else {
                    THEME.colors.editor_selection()
                };
                window.paint_quad(fill(rect(selection, 0., THEME.font.title_line), rgb(color)));
                if let Some(mark) = marked {
                    window.paint_quad(fill(
                        rect(mark, THEME.font.title_line - 1., THEME.font.title_line),
                        rgb(THEME.colors.accent),
                    ));
                }
                let _ = line.paint(
                    point(x, y),
                    px(THEME.font.title_line) * zoom,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            },
        )
        .size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_limit_never_splits_a_surrogate_pair() {
        let text = "A𝄞BC";
        assert_eq!(utf16_prefix(text, 0), "");
        assert_eq!(utf16_prefix(text, 2), "A");
        assert_eq!(utf16_prefix(text, 3), "A𝄞");
        assert_eq!(utf16_prefix(text, 5), text);
    }

    #[test]
    fn ime_conversion_is_one_edit_even_if_the_first_mark_matches_the_selection() {
        let mut cx = gpui::TestAppContext::single();
        let editor = cx.add_window(|_, cx| {
            InlineEditor::new("editor", "Name", "かな", EditorStyle::Number, 40, cx)
        });
        editor
            .update(&mut cx, |editor, window, cx| {
                editor.replace_and_mark_text_in_range(None, "かな", None, window, cx);
                editor.replace_and_mark_text_in_range(None, "仮名", None, window, cx);
                editor.unmark_text(window, cx);

                editor.undo(&edit::Undo, window, cx);
                assert_eq!(editor.text(), "かな");
                assert_eq!(editor.selection(), 0.."かな".len());

                editor.replace_and_mark_text_in_range(None, "仮名", None, window, cx);
                editor.replace_text_in_range(None, "かな", window, cx);
                editor.redo(&edit::Redo, window, cx);
                assert_eq!(editor.text(), "仮名");
            })
            .unwrap();
    }
}
