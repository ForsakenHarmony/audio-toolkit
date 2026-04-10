# GPUI In Zed: Merged Study

## Scope

This report merges the strongest parts of the earlier Claude and Codex reports, but only keeps claims I could ground in the checked-in source.

Primary source areas:

- `crates/gpui`
- `crates/ui`
- representative integrations in `crates/zed`, `crates/workspace`, `crates/channel`, `crates/tab_switcher`, `crates/git_graph`, `crates/language_tools`, and `crates/settings_ui`

The target audience is someone planning to build a new project on GPUI.

## Executive Summary

GPUI in this repo is not just a widget toolkit. It is the application runtime, entity/state model, task system, input/action system, rendering system, and low-level element escape hatch.

The practical stack is:

1. `Application` / `App` for startup, windows, globals, menus, keymaps, and executors
2. `Entity<T>` + `Context<T>` for durable state and cross-component communication
3. `Render` for stateful entity-backed views
4. `RenderOnce` for reusable stateless components
5. `Element`-level APIs for layout, paint, overlays, animation, virtualization, and custom input
6. `crates/ui` as Zed's semantic design-system layer over raw GPUI

The checked-in README describes GPUI as a hybrid immediate and retained mode framework. That matches the code better than calling it purely retained-mode.

## Repo-Wide Usage Snapshot

Approximate `rg` counts across `crates/`:

- `impl Render for`: 330
- `impl RenderOnce for`: 120
- `actions!(` sites: 178
- `observe_new(` sites: 86
- `impl Global for`: 95
- `cx.listener(` sites: 1444
- `cx.spawn(` sites: 923
- `background_spawn(` sites: 483
- `cx.subscribe(` sites: 300
- `cx.observe(` sites: 105
- `window.use_state(` sites: 12
- `window.use_keyed_state(` sites: 8

Inside `crates/ui`:

- `impl RenderOnce for`: 66
- `impl Render for`: 4

That is a good summary of the real architecture:

- app features and panels are mostly `Render`
- reusable visual building blocks are mostly `RenderOnce`
- entities plus async flows are everywhere
- local persistent element state exists, but it is a second layer below entity ownership

## Architecture Overview

Relevant sources:

- `crates/gpui/README.md`
- `crates/gpui/src/gpui.rs`
- `crates/gpui/src/app.rs`
- `crates/zed/src/main.rs`

The GPUI README frames the system as three "registers":

1. entity-based state and communication
2. high-level declarative UI with views
3. low-level imperative UI with elements

That framing is accurate for Zed.

At runtime, Zed layers those registers like this:

```text
application features and screens
  -> crates/ui semantic components and style helpers
  -> crates/gpui core state/render/input/window framework
  -> native platform backends and GPU rendering
```

## Verified Core Signatures

These are the signatures that matter most when writing GPUI code.

```rust
pub trait Render: 'static + Sized {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement;
}

pub trait RenderOnce: 'static {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement;
}

pub trait IntoElement: Sized {
    type Element: Element;
    fn into_element(self) -> Self::Element;
    fn into_any_element(self) -> AnyElement { ... }
}

pub trait ParentElement {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>);
    fn child(mut self, child: impl IntoElement) -> Self where Self: Sized { ... }
    fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self
    where
        Self: Sized,
    { ... }
}
```

Low-level element lifecycle:

```rust
pub trait Element: 'static + IntoElement {
    type RequestLayoutState: 'static;
    type PrepaintState: 'static;

    fn id(&self) -> Option<ElementId>;
    fn source_location(&self) -> Option<&'static panic::Location<'static>>;

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState);

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState;

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    );
}
```

App/runtime capability surface:

```rust
pub trait AppContext {
    fn new<T: 'static>(&mut self, build_entity: impl FnOnce(&mut Context<T>) -> T) -> Entity<T>;
    fn reserve_entity<T: 'static>(&mut self) -> Reservation<T>;
    fn insert_entity<T: 'static>(
        &mut self,
        reservation: Reservation<T>,
        build_entity: impl FnOnce(&mut Context<T>) -> T,
    ) -> Entity<T>;
    fn update_entity<T, R>(
        &mut self,
        handle: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R
    where
        T: 'static;
    fn read_entity<T, R>(&self, handle: &Entity<T>, read: impl FnOnce(&T, &App) -> R) -> R
    where
        T: 'static;
    fn background_spawn<R>(&self, future: impl Future<Output = R> + Send + 'static) -> Task<R>
    where
        R: Send + 'static;
}
```

Representative interactive fluent methods on `Div`:

```rust
fn on_click(self, listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self
fn on_action<A: Action>(
    self,
    listener: impl Fn(&A, &mut Window, &mut App) + 'static,
) -> Self
fn on_key_down(
    self,
    listener: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
) -> Self
fn on_drag<T, W>(
    self,
    value: T,
    constructor: impl Fn(&T, Point<Pixels>, &mut Window, &mut App) -> Entity<W> + 'static,
) -> Self
where
    T: 'static,
    W: 'static + Render
fn on_drop<T: 'static>(
    self,
    listener: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Self
fn can_drop(
    self,
    predicate: impl Fn(&dyn Any, &mut Window, &mut App) -> bool + 'static,
) -> Self
fn hover(self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self
fn group(self, group_name: impl Into<SharedString>) -> Self
fn group_hover(
    self,
    group_name: impl Into<SharedString>,
    f: impl FnOnce(StyleRefinement) -> StyleRefinement,
) -> Self
```

## Application And Startup Model

### `Application`

`Application` is the pre-launch builder. It configures:

- platform
- assets
- HTTP client
- quit mode
- URL-open and reopen hooks

Important note:

- the README still mentions `Application::new()`
- the checked-in `Application` impl I verified exposes `Application::with_platform(...)`
- the checked-in GPUI examples typically use `gpui_platform::application().run(...)`
- Zed itself uses `Application::with_platform(...).with_assets(...).run(...)`

For a new project based on this checkout, the safest startup patterns are the ones used in the examples and in Zed itself.

### Minimal Startup Pattern

This is the checked-in example shape from `crates/gpui/examples/hello_world.rs`:

```rust
use gpui::{
    App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use gpui_platform::application;

struct HelloWorld {
    text: SharedString,
}

impl Render for HelloWorld {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .bg(rgb(0x505050))
            .size(px(500.0))
            .justify_center()
            .items_center()
            .text_xl()
            .text_color(rgb(0xffffff))
            .child(format!("Hello, {}!", &self.text))
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(500.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| HelloWorld { text: "World".into() }),
        )
        .unwrap();
        cx.activate(true);
    });
}
```

### `App`

`App` is the mutable runtime context.

Zed uses it for:

- `open_window`
- entity creation and mutation
- reading and setting globals
- binding keys
- setting menus
- foreground and background task spawning
- app lifecycle hooks

Representative startup orchestration in `crates/zed/src/main.rs` includes:

- setting many globals
- initializing feature crates through `init(cx)` entrypoints
- wiring theme/settings observers
- creating stores and services as entities
- opening and restoring windows/workspaces

## Core API Surface

### GPUI Prelude

The checked-in `gpui::prelude::*` exports:

- `AppContext`
- `BorrowAppContext`
- `Context`
- `Element`
- `InteractiveElement`
- `IntoElement`
- `ParentElement`
- `Refineable`
- `Render`
- `RenderOnce`
- `StatefulInteractiveElement`
- `Styled`
- `StyledImage`
- `VisualContext`
- `FluentBuilder`

That is the real ergonomic import set used throughout the repo.

### Derive Macros And Registration Macros

From `crates/gpui/src/gpui.rs` and `crates/gpui/src/action.rs`, the important macro surface is:

- `#[derive(IntoElement)]` for `RenderOnce` components
- `#[derive(Action)]` for payload-carrying actions
- `actions!(namespace, [ActionA, ActionB])` for unit actions
- `register_action!(Type)` for manual action registration
- `#[gpui::test]` for GPUI-aware tests
- `#[gpui::property_test]` for GPUI-aware property tests

Important correction from the earlier Claude docs: the checked-in top-level `gpui` re-exports `AppContext`, `IntoElement`, `Render`, `VisualContext`, `property_test`, `register_action`, and `test`. `Action` is re-exported from `crates/gpui/src/action.rs`, not from that top-level macro list.

## Context System

### Context Cheat Sheet

| Type | Where you get it | What it is for |
|---|---|---|
| `&mut App` | startup, app hooks, `RenderOnce`, many callbacks | windows, globals, menus, entity creation, background work |
| `&mut Context<T>` | inside `Entity<T>` creation/update and `Render` | everything in `App`, plus entity-scoped APIs like `notify`, `emit`, `observe`, `subscribe`, `spawn`, `listener` |
| `&mut Window` | `Render`, many callbacks, `update_in` | focus, dispatch, input, overlay placement, paint/layout integration |
| `&mut AsyncApp` | `cx.spawn(...)` | foreground async work across `await` |
| `&mut AsyncWindowContext` | `cx.spawn_in(...)` | foreground async work that still needs window access |
| `TestAppContext` | `#[gpui::test]` | deterministic tests, scheduler control, entity/window operations |

### `Context<T>`

`Context<T>` is the main capability object in GPUI app code.

In addition to derefing into `App`, important entity-scoped methods include:

- `notify`
- `emit`
- `observe`
- `subscribe`
- `observe_global`
- `observe_global_in`
- `on_release`
- `observe_release`
- `on_focus`, `on_focus_in`, `on_blur`, `on_focus_out`
- `spawn`
- `spawn_in`
- `listener`

The focus subscription methods matter because earlier docs were too loose here. The checked-in source clearly exposes focus subscriptions on `Context`, while rendered elements commonly use `.track_focus(...)`.

### `Window`

`Window` is not just an incidental argument. Zed uses it for:

- focus management
- action dispatch
- local persistent state via `use_state` and `use_keyed_state`
- layout and paint integration
- popovers/modals/overlay behavior
- scroll and content-mask behavior

## Entity And State Management

### `Entity<T>`

`Entity<T>` is the default durable state boundary in this repo.

Used for:

- views
- stores
- registries
- controller-like state
- UI-local state that still needs durable identity and cross-frame persistence

Core operations:

- `cx.new(...)`
- `entity.read(cx)`
- `entity.read_with(cx, ...)`
- `entity.update(cx, ...)`
- `entity.update_in(cx, ...)`
- `entity.downgrade()`

### `WeakEntity<T>`

Used heavily in:

- async tasks
- long-lived callbacks
- subscriptions
- cross-component backreferences

This is how Zed avoids retaining entities unnecessarily and lets lifetimes collapse naturally.

### Reservation And Early Identity

GPUI supports `reserve_entity` / `insert_entity` when you need an entity id before full construction. This is uncommon, but it appears in the codebase and matters for circular setup or early identity needs.

### Global State

The generic GPUI API is:

- `cx.set_global(...)`
- `cx.global::<G>()`
- `cx.try_global::<G>()`
- `cx.global_mut::<G>()`

Zed often wraps globals in type-specific helpers like `Foo::global(cx)`, but that is an application pattern layered on top of the generic API, not the framework API itself.

## Communication Model

### `observe` / `notify`

Use this when:

- a dependent entity needs to know "something changed"
- a rich payload is not necessary
- the reaction is derived-state refresh or rerender invalidation

### `subscribe` / `emit`

Use this when:

- a typed event matters
- the payload affects behavior
- dismissal, selection, or command-like state transitions are being expressed

Both patterns are used heavily in Zed. The distinction is worth preserving.

## Rendering Model

### `Render`

Use for stateful views tied to entities.

Typical examples in this repo:

- `Workspace`
- `TabSwitcher`
- `LspLogView`
- many panels, pickers, tools, and modal views

These views usually own:

- focus handles
- subscriptions
- tasks
- references to other entities
- mutable selection/filter/UI state

### `RenderOnce`

Use for reusable visual components.

Typical examples in `crates/ui`:

- `Button`
- `Label`
- `List`
- `Modal`
- `Toggle`
- `Divider`

These components are recipe-like and compositional. Most of `crates/ui` is built this way.

### `AnyElement` And `AnyView`

Type erasure is a normal part of the model.

Use cases:

- heterogeneous child collections
- popovers, modals, and menus
- trait-object-like view containers

### View Caching

`AnyView::cached(...)` exists and GPUI tracks dirty views plus cached prepaint/paint ranges. This is an advanced optimization path rather than the default app pattern, but it matters for understanding why stable identity and notification discipline are important.

## Element System

### `div()`

`div()` is the universal container and the most important element primitive in normal app code.

In practice, most of Zed's UI trees are built from:

- `div()`
- `h_flex()`
- `v_flex()`
- reusable `RenderOnce` components

### Built-In Advanced Elements

The checked-in GPUI tree includes specialized elements such as:

- `uniform_list`
- list-related primitives
- animation helpers
- `deferred`
- `anchored`
- image and SVG elements
- `canvas`

### When Zed Uses Custom Elements

Zed drops below ordinary declarative composition when it needs:

- virtualization
- anchored overlays
- custom painting
- fine-grained hitbox and dispatch behavior
- custom text-input plumbing
- manual layout control

Representative places:

- `UniformList`
- `PopoverMenu`
- `ContextMenu`
- `canvas(...)` users in workspace/editor/title-bar/UI components

## Styling, Units, Geometry, And Colors

### Raw GPUI Style Quick Reference

These are not the full generated style methods, but they are all verified in checked-in examples or `crates/ui` usage.

Layout and flex:

- `.flex()`
- `.flex_col()`
- `.flex_row()`
- `.flex_row_reverse()`
- `.flex_wrap()`
- `.flex_1()`
- `.flex_none()`
- `.flex_grow()`
- `.flex_shrink_0()`
- `.items_center()`
- `.justify_center()`
- `.justify_between()`

Sizing:

- `.size(px(...))`
- `.size_8()`
- `.size_full()`
- `.w_full()`
- `.h_full()`
- `.min_w_0()`
- `.max_w_full()`

Spacing:

- `.gap_0p5()`
- `.gap_1()`
- `.gap_1p5()`
- `.gap_2()`
- `.gap_4()`
- `.gap_6()`
- `.p_1()`
- `.p_2()`
- `.p_4()`
- `.p_5()`
- `.px_1()`
- `.px_2()`
- `.py_0p5()`
- `.py_1()`
- `.py_4()`
- `.py_12()`

Borders and radius:

- `.border_1()`
- `.border_dashed()`
- `.border_color(...)`
- `.rounded(px(...))`
- `.rounded_sm()`
- `.rounded_md()`
- `.rounded_lg()`
- `.rounded_full()`

Color and text:

- `.bg(...)`
- `.text_color(...)`
- `.text_xs()`
- `.text_sm()`
- `.text_xl()`
- `.font_family(...)`
- `.truncate()`

Overflow and cursors:

- `.overflow_hidden()`
- `.cursor_pointer()`

Conditional builder helpers:

- `.when(condition, |this| ...)`
- `.when_some(option, |this, value| ...)`
- `.map(|this| ...)`

### Geometry And Unit Types

The fundamental GPUI geometry/unit types are:

- `Point<T>`
- `Size<T>`
- `Bounds<T>`
- `Edges<T>`
- `Corners<T>`
- `Pixels`
- `Rems`

Verified helpers:

```rust
pub const fn point<T>(x: T, y: T) -> Point<T>
pub const fn size<T>(width: T, height: T) -> Size<T>
pub fn bounds<T>(origin: Point<T>, size: Size<T>) -> Bounds<T>
pub const fn px(pixels: f32) -> Pixels
pub const fn rems(rems: f32) -> Rems
```

Important distinction:

- `Pixels` are absolute lengths
- `Rems` scale with the window rem size via `Window::set_rem_size`

### Color Types And Helpers

The fundamental color types are `Rgba` and `Hsla`.

Verified helpers:

```rust
pub fn rgb(hex: u32) -> Rgba
pub fn rgba(hex: u32) -> Rgba
pub fn hsla(h: f32, s: f32, l: f32, a: f32) -> Hsla
pub const fn black() -> Hsla
pub const fn white() -> Hsla
pub const fn transparent_black() -> Hsla
```

Practical pattern in the repo:

- use `rgb(0xffffff)` or `rgba(0xffffffff)` for literal values
- use semantic theme colors in `crates/ui`
- use `hsla(...)` when adjusting opacity or composing derived colors

### `SharedString`

`SharedString` is a practical type worth calling out because it appears everywhere in GPUI and Zed APIs.

Verified shape:

```rust
pub struct SharedString(...);

impl SharedString {
    pub const fn new_static(str: &'static str) -> Self
    pub fn new(str: impl Into<Arc<str>>) -> Self
    pub fn as_str(&self) -> &str
}
```

It is effectively an immutable, cheap-to-clone string abstraction over `&'static str` and `Arc<str>`. Use it when strings live in state, actions, or repeated UI composition and you do not want incidental cloning everywhere.

## Input, Events, Actions, And Focus

### Input Events

GPUI has a typed input model for:

- `KeyDownEvent`
- `KeyUpEvent`
- `ModifiersChangedEvent`
- `MouseDownEvent`
- `MouseUpEvent`
- `MouseMoveEvent`
- `ClickEvent`
- scroll and gesture events where supported

Verified fluent handlers on `Div` include:

- `on_click`
- `on_mouse_down`
- `on_mouse_up`
- `on_mouse_move`
- `on_hover`
- `on_key_down`
- `on_key_up`
- `on_modifiers_changed`
- `on_drag`
- `on_drop`
- `drag_over`
- `can_drop`

### Actions

Actions are the core command abstraction.

Zed uses:

- `actions!(...)` for unit actions
- `#[derive(Action)]` for payload-carrying actions
- `.on_action(...)` in the element tree
- `window.dispatch_action(...)`
- `focus_handle.dispatch_action(...)`

This is the backbone of keyboard-driven UI in the repo.

### Key Contexts

Key context is explicit and central.

Typical pattern:

1. define actions
2. bind keys to those actions
3. assign `key_context(...)` to the relevant subtree
4. handle those actions inside the focused context

### Focus

Focus is explicit and heavily used.

Common tools:

- `cx.focus_handle()`
- `impl Focusable`
- `.track_focus(&handle)`
- `window.focus(...)`
- `contains_focused(...)`
- `is_focused(...)`

Important correction relative to looser earlier docs:

- focus event subscription is clearly available through `Context` methods like `cx.on_focus(...)` and `cx.on_blur(...)`
- the common rendered-tree focus hook is `.track_focus(...)`

### `cx.listener(...)`

This is one of the most important idioms in the repo.

It bridges:

- element callbacks, which usually receive `&mut App`
- entity logic, which usually wants `&mut Context<Self>`

Representative pattern:

```rust
div().on_click(cx.listener(|this: &mut MyView, _event, _window, cx| {
    this.count += 1;
    cx.notify();
}))
```

## Animation, Drag And Drop, And Overlay Primitives

### Animation API

Verified animation surface:

```rust
Animation::new(duration: Duration)
    .with_easing(...)
    .repeat()

element.with_animation(key, animation, |element, delta| { ... })
```

This is used both in raw GPUI examples and in Zed UI helpers like loading labels and thread items.

### Drag And Drop API

Verified drag/drop surface:

```rust
element
    .on_drag(value, |value, offset, window, cx| { ... })
    .drag_over::<MyType>(|style, value, window, cx| { ... })
    .can_drop(|any, window, cx| { ... })
    .on_drop(|value: &MyType, window, cx| { ... })
```

Key design detail: `on_drag` constructs an `Entity<W>` where `W: Render` to render the drag preview, so drag initiation is part data transfer and part view construction.

### Group Hover And Group Drag Styling

Verified group-style API:

```rust
div()
    .group("row")
    .child(
        div().group_hover("row", |style| style.bg(rgb(0xf0f0f0)))
    )
```

This pattern appears throughout `crates/ui` for row actions, buttons, toggles, list items, and icon decorations.

### Overlay Pattern: `deferred()` + `anchored()`

This is one of the most important low-level rendering patterns in the repo.

Verified primitives:

```rust
deferred(child)
anchored()
    .anchor(...)
    .position(...)
    .offset(...)
    .position_mode(...)
    .snap_to_window()
    .snap_to_window_with_margin(px(8.0))
```

Practical shape used in GPUI examples and Zed menus:

```rust
deferred(
    anchored()
        .snap_to_window_with_margin(px(8.0))
        .child(div().occlude().child(menu))
)
```

Use this when content must paint above normal layout flow, especially menus, popovers, and right-click surfaces.

## Async And Concurrency Model

### Foreground

Foreground work is single-threaded and owns UI/entity mutation.

Main tools:

- `cx.spawn(...)`
- `cx.spawn_in(window, ...)`
- `AsyncApp`
- `AsyncWindowContext`

### Background

Background work is for:

- I/O
- timers
- expensive computation
- work that must not block foreground mutation/rendering

Main tools:

- `cx.background_spawn(...)`
- `cx.background_executor()`
- executor timers

### Task Ownership

Tasks are canceled when dropped.

The repo consistently uses three strategies:

- await
- store
- detach

That is not incidental. Task ownership is part of control flow and lifecycle design.

## State Below The Entity Level

One of the most useful practical findings from Zed is that GPUI has a second state layer:

- `window.use_state(...)`
- `window.use_keyed_state(...)`

Representative uses in the repo:

- `crates/ui/src/components/data_table.rs`: hover state
- `crates/ui/src/components/button/copy_button.rs`: keyed copy feedback
- `crates/ui/src/components/scrollbar.rs`: per-element controller state
- `crates/settings_ui/src/components/number_field.rs`: edit mode, focus handle, transient editors

This pattern is underemphasized in API-catalog-style summaries, but it matters a lot in real GPUI apps.

## Lists, Virtualization, And Text Input

### `uniform_list`

The checked-in virtualization example uses:

```rust
uniform_list(
    "entries",
    50,
    cx.processor(|_this, range, _window, _cx| {
        let mut items = Vec::new();
        for ix in range {
            items.push(div().id(ix).child(format!("Item {ix}")));
        }
        items
    }),
)
```

The key point is not just `uniform_list` itself. It is the pattern:

- item count is static input
- visible range is supplied by GPUI
- `cx.processor(...)` turns the visible range into rendered children

### Real Text Input

For editor-like or field-like input, Zed and GPUI use the dedicated input path:

- `EntityInputHandler`
- `ElementInputHandler`
- `Window::handle_input`

Do not assume raw key handlers are enough for real text input.

## Managed Views: Modals, Popovers, Menus

`ManagedView` is the abstraction for focused, dismissible transient surfaces.

Zed builds:

- modals
- popovers
- context menus
- right-click menus
- transient workspace overlays

on top of that model.

The consistent pattern is:

- `Focusable`
- `EventEmitter<DismissEvent>`
- `Render`
- focus restoration and dismissal rules managed explicitly

This is a strong reusable design for new GPUI apps.

## `crates/ui` As Semantic Layer

`crates/ui` is not a replacement for GPUI. It is Zed's semantic wrapper over GPUI.

It contributes:

- a convenience prelude
- semantic style helpers
- common components
- small trait adapters like `Clickable`, `Toggleable`, `Disableable`
- a design-system vocabulary for colors, spacing, typography, and elevation

### Verified `crates/ui` Prelude Surface

The `crates/ui/src/prelude.rs` export set is a good summary of what feature code is expected to reach for:

- raw GPUI building blocks like `Div`, `Element`, `SharedString`, `px`, `rems`, `div`
- semantic helpers like `StyledTypography`, `PlatformStyle`, `Severity`, `TextSize`
- Zed-specific traits like `StyledExt`, `Clickable`, `Toggleable`, `Disableable`
- design-system types like `Color`, `DynamicSpacing`
- higher-level components like `Button`, `IconButton`, `Label`, `Headline`, `Icon`
- layout helpers like `h_flex`, `v_flex`, `h_group`, `v_group`

### Verified Semantic Style Helpers

From `StyledExt` and typography helpers:

- `h_flex()` means `flex().flex_row().items_center()`
- `v_flex()` means `flex().flex_col()`
- `elevation_1/2/3(...)` apply background, radius, border, and shadow by elevation tier
- `border_primary(...)` and `border_muted(...)` lift theme border colors into semantic usage
- `text_ui(...)`, `text_ui_sm(...)`, `text_ui_lg(...)`, `text_ui_xs(...)` expose semantic UI typography
- `font_ui(...)` and `font_buffer(...)` select the theme's semantic font families

This is the transferable lesson from `crates/ui`: keep feature code operating on semantic intent, not raw tokens.

### `crates/ui` Module Inventory

The component root re-exports these modules:

| Category | Modules |
|---|---|
| Core controls | `button`, `toggle`, `dropdown_menu`, `disclosure`, `chip` |
| Text and labels | `label`, `keybinding`, `keybinding_hint`, `callout`, `banner` |
| Navigation and structure | `list`, `tab`, `tab_bar`, `tree_view_item`, `navigable`, `stack`, `group`, `divider`, `sticky_items` |
| Menus and transient UI | `modal`, `popover`, `popover_menu`, `context_menu`, `right_click_menu`, `tooltip`, `notification` |
| Visual/media | `icon`, `image`, `avatar`, `facepile`, `gradient_fade`, `indent_guides` |
| Status and data | `indicator`, `progress`, `count_badge`, `diff_stat`, `data_table`, `scrollbar` |
| App-specific groups | `ai`, `collab` |

Representative exported types visible from the prelude or component files include:

- `Button`, `IconButton`, `SelectableButton`
- `Label`, `LoadingLabel`, `Headline`
- `Icon`, `IconName`, `IconSize`
- modal/popover/menu containers
- list headers/items/separators
- `CircularProgress`, `ProgressBar`

This is not a separate rendering system. Every one of these components is still just GPUI composition.

## Testing

GPUI has first-class testing support, and Zed uses it seriously.

Important pieces:

- `#[gpui::test]`
- `#[gpui::property_test]`
- `TestAppContext`
- visual/offscreen test contexts
- deterministic scheduler-driven execution

This is a meaningful framework advantage. If you build on GPUI, lean into it early.

## Integration Patterns Across The Repo

### `init(cx)` Registration

Many crates expose `init(cx: &mut App)` entrypoints and register themselves through:

- globals
- `observe_new(...)`
- workspace action registration
- feature-specific setup hooks

This gives the repo a modular application feel without a separate plugin runtime.

### Workspace-Centric Composition

A large amount of UI integration happens by registering actions, renderers, and feature hooks against `Workspace` or workspace-adjacent entities rather than by centralizing everything in one monolithic bootstrap file.

### Semantic Wrapper First, Custom Element Second

Zed generally pushes complexity upward into:

- semantic UI helpers
- reusable `RenderOnce` components

before dropping downward into custom element implementations.

That ordering is worth copying.

## Recommendations For A New GPUI Project

If you are starting fresh, the evidence in this repo points to this approach:

1. use entities as the default durable state boundary
2. reserve `Render` for stateful views and `RenderOnce` for reusable visual components
3. create a small semantic UI layer early
4. design around actions, focus handles, and key contexts from the start
5. use `use_state` / `use_keyed_state` for local persistent UI state instead of promoting everything into top-level app state
6. only write custom elements for real layout/input/performance reasons
7. adopt GPUI test contexts early

## Bottom Line

The main architectural conclusion from both earlier reports still stands, but the source-backed version is sharper:

- GPUI is an application framework with an entity graph, declarative render layer, command/focus system, async runtime, and low-level element escape hatches
- Zed's `crates/ui` layer is an important pattern worth emulating
- the most valuable practical additions from the repo survey are the local state layer, managed-view discipline, semantic styling wrapper, and explicit task-ownership habits
