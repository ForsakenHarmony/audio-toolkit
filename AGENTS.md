# Repository Guidelines

## Project Overview

Audio Toolkit is a desktop application for speaker development and system tuning, built with Rust and GPUI. Measurement starts empty. The separate demo runs on simulated data.

The project uses `jj` for version control. Keep Measurement workspace state and commands in `audio-toolkit-gui` and the simulated comparison workspace in `audio-toolkit-demo`.

## Build & Run

- `cargo run -p audio-toolkit`: launch the desktop app locally.
- `cargo run -p audio-toolkit-demo`: launch the simulated comparison workspace.
- `cargo run -p audio-toolkit-ui --example gallery`: inspect shared controls in isolation.
- `cargo run -p audio-toolkit-analysis --example headless`: capture and analyze a sweep with fake audio.
- `cargo check --workspace`: fast type-check for the whole workspace.
- `cargo build --workspace` and `cargo build --release`: debug or optimized builds.
- `cargo test --workspace`: run all Rust tests.
- `cargo test -p audio-toolkit-gui`: run tests only for the GUI crate.
- `cargo clippy --workspace --all-targets`: lint for common correctness and style issues.
- `cargo fmt --all`: format before opening a PR.

The workspace uses GPUI Fast with the `gpui` dependency name.

## Workspace Structure

- `crates/audio-toolkit/`: main binary crate; entry point is `src/main.rs`.
- `crates/audio-toolkit-gui/`: Measurement workspace.
- `crates/audio-toolkit-measurement/`: sweep capture, recordings, backend contracts and deterministic fake audio.
- `crates/audio-toolkit-cpal/`: device discovery, routing, native sample conversion and CPAL streams.
- `crates/audio-toolkit-analysis/`: offline sweep analysis, impulse and transfer functions.
- `crates/audio-toolkit-project/`: durable recordings, measurements, analysis outcomes and direct source links.
- `crates/audio-toolkit-units/`: sample peaks and dBFS conversion, independent of GPUI.
- `crates/audio-toolkit-audio-ui/`: shared audio controls, including level meters and Clip indicators.
- `crates/audio-toolkit-demo/`: simulated comparison workspace and layout presets.
- `crates/audio-toolkit-shell/`: native window setup, standard actions, title bar and footer.
- `crates/audio-toolkit-plots/`: plot rendering and interaction.
- `crates/audio-toolkit-tiling/`: split layouts, docking, tile header controls and undo.
- `crates/audio-toolkit-ui/`: generic GPUI controls, forms and tooltips.
- `crates/audio-toolkit-theme/`: shared colors, sizes, typography and bundled fonts.
- `docs/roadmap.md`: internal product roadmap.
- `docs/ideas.md`: unscheduled idea pool.
- `docs/reference/`: GPUI research notes; read these before introducing new framework patterns.
- `design/`: `.pen` design files; edit them with Pencil tools, not normal text readers.

Keep measurement, units, CPAL, analysis and project data independent of GPUI. CPAL and analysis each depend on measurement and remain independent of each other. Keep selection and running jobs out of project data.

## UI Design

Before proposing, prototyping or implementing a UI change, inspect the closest comparable views in both the main Measurement workspace (`audio-toolkit-gui`) and the demo (`audio-toolkit-demo`). Match their layout, spacing, typography, controls and interactions unless the user explicitly asks for a different design.

**Less is more.** Make the current state and available actions clear at a glance. Review the whole view for duplicate information. Cut text that repeats what nearby headings, controls or readouts already convey. Keep helper text only when it helps someone make a decision or avoid a mistake.

## GPUI Framework Notes

Reuse existing shared components. Build new reusable controls in the appropriate shared crate. If a control you need already exists in one app, extract its reusable parts into a shared component and use it in both apps. Keep simulated data and demo-specific commands in the demo.

Follow [ADR-0001](docs/adr/0001-share-desktop-components-with-the-demo.md). `audio-toolkit-gui` and `audio-toolkit-demo` own view composition, layout choices, commands and their key bindings. Shared components own styling, focus, accessibility and interaction, including activation, dragging and cancelling an edit. If both apps need the same padding, hover state or focus treatment, put it in the component.

For example, Measurement decides when **Stop** appears and when Escape cancels a sweep. The shell renders the footer shortcut, makes it reachable by Tab and styles its focus state.

Keep `audio-toolkit-ui` independent of audio concepts. [ADR-0002](docs/adr/0002-separate-audio-units-from-display-scales.md) assigns meters, gain and delay controls, readouts and trace legends to `audio-toolkit-audio-ui`. Keep audio quantities and conversions in `audio-toolkit-units` and display scales in `audio-toolkit-audio-ui`.

For GPUI work, keep render code declarative and stateful view logic inside entity-backed types. Prefer `Render` for stateful views and `RenderOnce` for stateless reusable pieces. Call `cx.notify()` after state changes that should repaint, and use `cx.listener(...)` when element callbacks need to reach entity methods.

Reuse the existing `.cargo/config.toml` settings; do not remove the custom `rustflags` without a reason.

## Coding Guidelines

- Write idiomatic Rust code with small, focused files and modules.
- Group related statements together and use blank lines between logical steps. In tests, separate setup, the operation under test and assertions so each is easy to spot.
- Put each UI component or element in its own module/file.
- Do not introduce code duplication; consolidate common logic and repeated UI into reusable abstractions or components.

## Conventions

- Standard Rust style: 4-space indentation, `snake_case` for functions/modules, `CamelCase` for types, and `SCREAMING_SNAKE_CASE` for constants.
- Unit tests go in `#[cfg(test)]` modules; integration tests go under the relevant crate’s `tests/` directory.
- Use Conventional Commits for commit messages and PR titles, for example `feat(ui): add measurement workspace` or `fix(audio): clamp invalid channel count`.
- Treat new prototypes as temporary local work. Keep them and their supporting assets out of commits unless the user explicitly asks to include them.
- Every change should pass `cargo check`, `cargo test`, `cargo clippy`, and `cargo fmt --all`.

## Verification

- Check UI changes at the [minimum window size](crates/audio-toolkit-shell/src/window.rs) as well as the default size. Exercise relevant states such as open menus, hidden panels and a sweep in progress.
- Test workflows through the controls a user would operate. Verify that the operation uses the selected settings and that the result reflects them. For example, select a non-default project sample rate, capture a sweep with fake audio and check the sample rate stored in the recording.

## Pull Requests

PRs should explain the user-visible change, note tradeoffs, and link the relevant issue or task.

For now, GitHub has limited macOS runner capacity. Don't hold up a PR while the optional `workspace (macos-latest)` job waits for a runner. If GitHub cancels it because no runner was available, skip the rerun and treat the cancellation as non-blocking. Investigate other cancellations and failures as usual.

For UI changes, embed screenshots or recordings in the PR description inside a collapsed `<details>` block with a descriptive `<summary>`. Give each image meaningful alt text. With GitHub CLI, reference the local file inside the block and pass `--attach` to `gh pr create` or `gh pr edit` so the upload stays in place. Avoid separate screenshot comments. Never commit PNG files.

## Planned Architecture

The intended product shape is four modes: Measurement, Process, Simulate, and Live. Keep new audio features compatible with a non-destructive workflow where derived measurements and processing layers do not overwrite original source data.

For product planning, milestone scoping, or work that changes acquisition and measurement architecture, read `docs/roadmap.md`. Use `docs/ideas.md` only when evaluating unscheduled features.

Before designing an acquisition workflow, trace the physical signal path and identify the timing reference. Limit diagnostics to what the recorded signal can establish. A full-scale input sample warrants **Possible input clipping**, but cannot prove clipping or identify where it occurred.

## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues for `ForsakenHarmony/audio-toolkit`. See `docs/agents/issue-tracker.md`.

Before implementing an issue, check its parent, dependencies and related tickets to see which work belongs in each. When rewriting issues, preserve domain decisions, numerical tolerances, acceptance criteria and dependency links.

### Triage labels

Triage uses the five default label names. See `docs/agents/triage-labels.md`.

### Domain docs

This repo uses a single-context domain-doc layout. See `docs/agents/domain.md`.
