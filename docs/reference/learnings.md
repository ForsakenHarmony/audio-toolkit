# GPUI Learnings For A New Project

This is the practical companion to `report.md`. It is intentionally more implementation-oriented: short code patterns, verified API shapes, and design guidance that transfers cleanly to a new GPUI codebase.

## 1. Use The Right Mental Model

GPUI is best thought of as:

- an entity-based application framework
- a declarative render system for views
- a Tailwind-like fluent styling API
- a typed action/focus/input system
- a framework with a low-level custom-element escape hatch

The checked-in README describes it as hybrid immediate and retained mode. That is the right mental model for this checkout.

## 2. Start With This Split: `Render` For Views, `RenderOnce` For Components

Verified signatures:

```rust
pub trait Render: 'static + Sized {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement;
}

pub trait RenderOnce: 'static {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement;
}
```

Use `Render` when:

- the thing is entity-backed
- it owns persistent state, focus handles, subscriptions, or tasks
- it needs `Context<Self>`

Use `RenderOnce` when:

- it is a reusable visual building block
- it is data-in, elements-out
- it should not own app state

Minimal examples:

```rust
use gpui::{App, Context, IntoElement, Render, RenderOnce, Window, div, prelude::*};

struct CounterView {
    count: usize,
}

impl Render for CounterView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap_2()
            .child(format!("Count: {}", self.count))
            .child(
                div()
                    .cursor_pointer()
                    .on_click(cx.listener(|this: &mut Self, _event, _window, cx| {
                        this.count += 1;
                        cx.notify();
                    }))
                    .child("Increment"),
            )
    }
}

#[derive(IntoElement)]
struct Badge {
    text: &'static str,
}

impl RenderOnce for Badge {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div().px_2().py_1().rounded_md().child(self.text)
    }
}
```

## 3. Use `Entity<T>` As The Default Durable State Boundary

If state needs to:

- survive across frames
- own tasks or subscriptions
- communicate with other parts of the app
- be mutated from async flows

it should probably be an entity.

Typical lifecycle:

```rust
let counter = cx.new(|_cx| CounterView { count: 0 });

let current = counter.read(cx).count;

counter.update(cx, |counter, cx| {
    counter.count += 1;
    cx.notify();
});
```

Use `WeakEntity<T>` in long-lived async work:

```rust
let weak = counter.downgrade();

cx.spawn(async move |_, cx| {
    // await ...
    weak.update(cx, |counter, cx| {
        counter.count += 1;
        cx.notify();
    })?;
    anyhow::Ok(())
})
.detach();
```

## 4. Context Types Matter

Use this cheat sheet rather than treating every callback as the same kind of `cx`.

| Type | Where you get it | Use it for |
|---|---|---|
| `&mut App` | startup, `RenderOnce`, many element callbacks | windows, globals, entity creation, background work |
| `&mut Context<T>` | `Render`, `Entity::update`, entity creation | app capabilities plus `notify`, `emit`, `observe`, `subscribe`, `spawn`, `listener` |
| `&mut Window` | `Render`, many callbacks, `update_in` | focus, actions, overlays, local persistent state |
| `&mut AsyncApp` | `cx.spawn(...)` | foreground async across `await` |
| `&mut AsyncWindowContext` | `cx.spawn_in(...)` | foreground async plus window access |
| `TestAppContext` | `#[gpui::test]` | deterministic tests |

Important habit: inside `entity.update(cx, |this, cx| { ... })`, use the inner `cx`, not the outer one.

## 5. `cx.listener(...)` Is The Default Event Bridge

Many fluent element handlers receive `&mut App`, but most real logic belongs on the current entity.

Use `cx.listener(...)` by default in view code:

```rust
div().on_click(cx.listener(|this: &mut CounterView, _event, _window, cx| {
    this.count += 1;
    cx.notify();
}))
```

Use raw closures only when the callback truly does not need entity state.

## 6. Build A Small Semantic UI Layer Early

Raw GPUI styling is flexible, but feature code gets messy if every screen hand-rolls colors, spacing, elevation, and typography.

What to add early:

- colors
- spacing scale
- typography helpers
- elevation/shadows
- stack/group helpers
- a few components like button, label, modal, list row

Zed's `crates/ui` is the large version of this pattern. Copy the idea, not necessarily the full surface.

## 7. Styling Quick Reference

These method names are all verified in the checked-in examples or `crates/ui`.

Layout:

- `.flex()`
- `.flex_col()`
- `.flex_row()`
- `.items_center()`
- `.justify_center()`
- `.justify_between()`
- `.flex_1()`
- `.flex_none()`
- `.flex_grow()`
- `.flex_wrap()`

Sizing:

- `.size(px(...))`
- `.size_full()`
- `.size_8()`
- `.w_full()`
- `.h_full()`
- `.min_w_0()`
- `.max_w_full()`

Spacing:

- `.gap_1()`
- `.gap_2()`
- `.gap_4()`
- `.gap_6()`
- `.p_2()`
- `.p_4()`
- `.px_1()`
- `.px_2()`
- `.py_1()`
- `.py_4()`

Borders and color:

- `.bg(...)`
- `.border_1()`
- `.border_color(...)`
- `.rounded_sm()`
- `.rounded_md()`
- `.rounded_lg()`
- `.rounded_full()`
- `.text_color(...)`

Text and overflow:

- `.text_xs()`
- `.text_sm()`
- `.text_xl()`
- `.font_family(...)`
- `.truncate()`
- `.overflow_hidden()`

Conditional building:

- `.when(condition, |this| ...)`
- `.when_some(option, |this, value| ...)`
- `.map(|this| ...)`

Example:

```rust
div()
    .flex()
    .flex_col()
    .gap_2()
    .p_4()
    .rounded_lg()
    .border_1()
    .border_color(rgb(0xd0d0d0))
    .bg(rgb(0xffffff))
    .text_sm()
    .child("Card body")
```

## 8. Know The Core Unit, Geometry, And Color Types

Verified helpers:

```rust
use gpui::{
    Bounds, Corners, Edges, Hsla, Pixels, Point, Rems, Rgba, Size, bounds, hsla, point, px, rems,
    rgb, rgba, size,
};
```

The important distinction is:

- `Pixels` are absolute lengths
- `Rems` scale with the window rem size

Typical usage:

```rust
let origin: Point<Pixels> = point(px(8.0), px(12.0));
let dimensions: Size<Pixels> = size(px(320.0), px(48.0));
let rect: Bounds<Pixels> = bounds(origin, dimensions);

let solid = rgb(0x3366ff);
let translucent = rgba(0x3366ffcc);
let accent = hsla(220.0 / 360.0, 0.8, 0.55, 1.0);
```

## 9. `SharedString` Is Worth Using Deliberately

`SharedString` is effectively a cheap-to-clone immutable string over `&'static str` and `Arc<str>`.

Use it when:

- strings live in entity state
- strings travel through actions
- the same UI text is cloned often

Typical pattern:

```rust
use gpui::SharedString;

struct ViewState {
    title: SharedString,
}

let a = SharedString::new_static("Settings");
let b: SharedString = "Workspace".into();
```

## 10. Use `window.use_state` For The Second State Layer

One of the most practical patterns in Zed is that not all persistent UI state belongs in the top-level entity.

Use:

- `window.use_state(...)`
- `window.use_keyed_state(...)`

for:

- local edit mode
- hover/copy feedback
- per-element focus handles
- controllers tied to stable element identity

Typical pattern:

```rust
impl Render for RowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hovered = window.use_state(cx, |_window, _cx| false);

        div()
            .when(*hovered.read(cx), |this| this.border_1())
            .on_hover(move |&is_hovered, _window, cx| hovered.write(cx, is_hovered))
            .child("Row")
    }
}
```

Use `use_keyed_state` when identity matters across repeated elements:

```rust
let state = window.use_keyed_state(row_id.clone(), cx, |_window, _cx| RowLocalState::default());
```

## 11. Async Patterns: Foreground, Background, And Ownership

All entity mutation happens on the foreground thread. Heavy work should not.

Foreground async:

```rust
cx.spawn(async move |this, cx| {
    // await foreground-safe work
    this.update(cx, |this, cx| {
        this.loaded = true;
        cx.notify();
    })?;
    anyhow::Ok(())
})
.detach();
```

Background + foreground handoff:

```rust
let task = cx.background_spawn(async move {
    load_data_from_disk().await
});

cx.spawn(async move |this, cx| {
    let data = task.await;
    this.update(cx, |this, cx| {
        this.data = data;
        cx.notify();
    })?;
    anyhow::Ok(())
})
.detach();
```

Debounce with the GPUI executor, not ad hoc sleeps:

```rust
cx.spawn(async move |this, cx| {
    cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
    this.update(cx, |this, cx| {
        this.apply_filter();
        cx.notify();
    })?;
    anyhow::Ok(())
})
.detach();
```

Key rule: tasks are canceled on drop. Every task must be intentionally awaited, stored, or detached.

## 12. Design Actions And Focus Early

Do not bolt keyboard behavior on later.

Define typed actions:

```rust
use gpui::{Action, actions};

actions!(palette, [SelectNext, SelectPrev]);

#[derive(Clone, PartialEq, serde::Deserialize, schemars::JsonSchema, Action)]
#[action(namespace = palette)]
struct ConfirmSelection {
    replace_newest: bool,
}
```

Handle them in focused UI:

```rust
div()
    .track_focus(&self.focus_handle)
    .on_action(cx.listener(|this: &mut Self, action: &SelectNext, _window, cx| {
        this.select_next();
        cx.notify();
    }))
```

Use focus handles explicitly:

- `cx.focus_handle()`
- `window.focus(...)`
- `.track_focus(...)`
- `impl Focusable`

## 13. Overlay Pattern: `deferred()` + `anchored()`

For menus, popovers, and similar surfaces, the core pattern is:

```rust
use gpui::{anchored, deferred, div, px};

deferred(
    anchored()
        .snap_to_window_with_margin(px(8.0))
        .child(
            div()
                .occlude()
                .rounded_lg()
                .border_1()
                .child("Overlay content"),
        ),
)
```

Why this matters:

- `anchored()` controls placement logic
- `deferred()` lets the overlay paint above ordinary layout flow
- `.occlude()` prevents click-through behind the surface

If you are building popovers or menus, learn this pattern early.

## 14. Drag And Drop Is First-Class

Verified fluent pattern:

```rust
div()
    .on_drag(MyDragData { id }, |data, offset, _window, cx| {
        cx.new(|_cx| DragPreview {
            label: format!("Dragging {}", data.id).into(),
        })
    })
    .drag_over::<MyDragData>(|style, _data, _window, _cx| {
        style.border_color(rgb(0x3366ff))
    })
    .can_drop(|any, _window, _cx| any.is::<MyDragData>())
    .on_drop(|data: &MyDragData, _window, _cx| {
        println!("Dropped {}", data.id);
    })
```

Note the design:

- `on_drag` carries typed data
- the drag preview is itself a rendered view
- drop acceptance and drag-over styling are typed

## 15. Group Hover Is A High-Leverage Pattern

This comes up constantly in `crates/ui`.

```rust
div()
    .group("row")
    .child("Item")
    .child(
        div()
            .group_hover("row", |style| style.bg(rgb(0xf5f5f5)))
            .child("Trailing action"),
    )
```

Use it for:

- row actions that appear on parent hover
- icon decorations
- list item affordances
- toggle/button state coupling across nested elements

## 16. Use `uniform_list` For Big Lists

The checked-in example uses:

```rust
uniform_list(
    "entries",
    50,
    cx.processor(|_this, range, _window, _cx| {
        let mut items = Vec::new();
        for ix in range {
            items.push(
                div()
                    .id(ix)
                    .px_2()
                    .child(format!("Item {}", ix + 1)),
            );
        }
        items
    }),
)
```

That is the basic virtualization pattern:

- item count is known
- GPUI gives you the visible range
- you render only what is needed for that range

If your app has large uniform rows, start here instead of hand-rolling list virtualization.

## 17. If You Need Real Text Input, Use The Dedicated Input Path

For editor-like or field-like input, use:

- `EntityInputHandler`
- `ElementInputHandler`
- `Window::handle_input`

Do not try to fake serious text input purely with raw key handlers.

## 18. `crates/ui` Is The Pattern To Copy, Not The Exact Surface

The most portable takeaways from `crates/ui` are:

- a prelude that mixes raw GPUI with app-specific semantic helpers
- stack/group primitives like `h_flex()` and `v_flex()`
- semantic typography helpers like `text_ui(...)` and `font_ui(...)`
- elevation helpers instead of repeated border/background/shadow bundles
- reusable components that are still ordinary GPUI composition

Representative surface exported from the `ui` prelude:

- `Button`, `IconButton`, `SelectableButton`
- `Label`, `LoadingLabel`, `Headline`
- `Icon`, `IconName`, `IconSize`
- `Color`, `DynamicSpacing`
- `StyledExt`, `StyledTypography`
- `h_flex`, `v_flex`, `h_group`, `v_group`

## 19. Minimal App Template

This is the smallest source-grounded app shape worth starting from:

```rust
use gpui::{
    App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use gpui_platform::application;

struct AppView {
    title: SharedString,
}

impl Render for AppView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .bg(rgb(0xffffff))
            .child(self.title.clone())
            .child(Badge { text: "Ready" })
    }
}

#[derive(IntoElement)]
struct Badge {
    text: &'static str,
}

impl RenderOnce for Badge {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div().px_2().py_1().rounded_md().child(self.text)
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(960.0), px(640.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|_| AppView {
                    title: "My GPUI App".into(),
                })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
```

Suggested early file layout:

1. `main.rs` for bootstrap
2. `ui/` for semantic components/helpers
3. `features/<feature>.rs` for entity-backed views and stores
4. `actions.rs` once keyboard behavior starts growing

## 20. Testing Should Start Early

GPUI gives you deterministic scheduler-driven tests via:

- `#[gpui::test]`
- `TestAppContext`
- visual/offscreen test helpers

That is enough leverage that UI testing should be part of the first real feature, not a later retrofit.

## 21. Common Pitfalls

- forgetting `cx.notify()` after render-affecting state changes
- dropping subscriptions accidentally
- canceling tasks by dropping them unintentionally
- capturing strong entity handles in long-lived async work
- overusing globals
- promoting tiny local UI state into top-level app state
- skipping stable ids where state retention matters
- treating focus as incidental
- writing custom elements too early

## Bottom Line

If you are starting a new GPUI app, the safest architecture is:

- use entities for durable ownership
- use `Render` for stateful views and `RenderOnce` for reusable components
- add a thin semantic UI layer early
- treat focus/actions/async lifetime as architecture
- use `use_state` for local persistent UI state
- reserve custom elements for the cases where they are actually needed
