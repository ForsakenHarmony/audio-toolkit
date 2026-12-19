use super::*;
use crate::{docking::Targets, Tiling};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Editor;

impl Pane for Editor {
    type Settings = u8;
    const ALL: &'static [Self] = &[Editor];

    fn name(self) -> &'static str {
        "Editor"
    }
    fn key(self) -> &'static str {
        "editor"
    }
}

const VIEWPORT: Viewport = Viewport {
    width: 800.,
    height: 500.,
    top: 50.,
    bottom: 10.,
};

fn editors() -> Layout<Editor> {
    let split = Preset::split(
        "Editors",
        Axis::X,
        [80., 100.],
        |_, bounds| bounds.w / 2.,
        [
            Preset::leaf(TileId(3), Editor),
            Preset::leaf(TileId(9), Editor),
        ],
    );
    Layout::new(split, TileId(9))
}

#[test]
fn docking_a_copy_preserves_settings_and_previews_its_final_bounds() {
    let mut tiling = Tiling::new(editors());
    tiling.edit_settings(TileId(9), |value| *value = 7);
    let source = tiling.layout().active().unwrap();
    let mut targets = Targets::for_tile(tiling.layout(), source.id, true, VIEWPORT).unwrap();
    targets.update(1., 200.);
    let preview = targets.preview().unwrap();
    assert_eq!(preview.h, 440.);
    tiling.replace_layout(targets.choice().unwrap().result.clone());
    let copy = tiling.layout().active().unwrap();
    assert_ne!(copy.id, source.id);
    assert_eq!(copy.settings, 7);
    assert_eq!(tiling.layout().geometry(VIEWPORT).panes[0], (copy, preview));

    tiling.edit_settings(copy.id, |value| *value = 4);
    tiling.toggle_maximize();
    tiling.undo();
    assert_eq!(tiling.layout().maximized, Some(copy.id));
    assert_eq!(tiling.layout().active(), Some(copy));
    tiling.undo();
    assert_eq!(tiling.layout().maximized, None);
    assert_eq!(tiling.layout().active(), Some(source));
    assert!(tiling.layout().tile(copy.id).is_none());
}

#[test]
fn undersized_splits_share_space_in_proportion_to_their_minima() {
    let layout = editors();
    for width in [0., 2. * GUTTER, 3. * GUTTER + 90.] {
        let geometry = layout.geometry(Viewport { width, ..VIEWPORT });
        let a = geometry.panes[0].1;
        let b = geometry.panes[1].1;
        let available = (width - 3. * GUTTER).max(0.);
        assert_eq!(a.w, available * 80. / 180.);
        assert_eq!(b.w, available - a.w);
    }
}

#[test]
fn snapshot_keeps_the_responsive_fold_state_when_the_window_grows() {
    let split = Preset::split(
        "Stack",
        Axis::Y,
        [100., 80.],
        |_, bounds| bounds.h / 2.,
        [
            Preset::leaf(TileId(1), Editor),
            Preset::leaf(TileId(2), Editor),
        ],
    )
    .foldable(Editor, 30., Some(VIEWPORT.height));
    let layout = Layout::new(split, TileId(1));
    let taller = Viewport {
        height: VIEWPORT.height + 100.,
        ..VIEWPORT
    };
    assert_eq!(layout.geometry(VIEWPORT).panes[1].1.h, 30.);
    assert_eq!(layout.geometry(taller).dividers.len(), 1);

    let mut copy = Tiling::new(layout.snapshot(VIEWPORT.height));
    assert_eq!(copy.layout().geometry(taller).panes[1].1.h, 30.);
    copy.set_folded(TileId(2), false);
    assert_eq!(copy.layout().geometry(taller).dividers.len(), 1);
    copy.undo();
    assert!(copy.layout().geometry(taller).dividers.is_empty());
}

#[test]
fn adding_a_first_tile_cannot_discard_an_existing_tree() {
    let mut layout = editors();
    let original = layout.geometry(VIEWPORT).panes;
    layout.add_to_empty(Editor);
    assert_eq!(layout.geometry(VIEWPORT).panes, original);
}

#[test]
fn a_closed_tile_cannot_be_duplicated_or_docked_from_a_stale_snapshot() {
    let mut layout = editors();
    let stale = layout.active().unwrap();
    layout.close(stale.id);
    let remaining = layout.geometry(VIEWPORT).panes;
    layout.duplicate(stale.id, docking::Side::Right);
    for copy in [false, true] {
        assert!(Targets::for_tile(&layout, stale.id, copy, VIEWPORT).is_none());
    }
    assert_eq!(layout.geometry(VIEWPORT).panes, remaining);
}

#[test]
fn rejected_edits_cannot_consume_undo_history_or_leave_phantom_focus() {
    let mut tiling = Tiling::new(editors());
    let missing = TileId(77);
    tiling.focus(missing);
    tiling.edit_layout(|layout| layout.duplicate(missing, docking::Side::Right));
    tiling.edit_layout(|layout| layout.add_to_empty(Editor));
    tiling.edit_layout(|layout| layout.close(missing));
    assert!(!tiling.can_undo());
    assert_eq!(tiling.layout().focused(), Some(TileId(9)));

    let mut layout = tiling.layout().clone();
    layout.toggle_maximize(missing);
    assert_eq!(layout.maximized(), None);
    layout.close(TileId(3));
    layout.close(TileId(9));
    assert!(!layout.change_view(missing, Editor));
    assert_eq!(layout.focused(), None);
}

#[test]
fn fractional_minima_at_the_exact_threshold_do_not_invert_clamp_bounds() {
    let [a, b] = [291.38635_f32, 319.52628_f32];
    assert_eq!(constrained(300., a + b + GUTTER, [a, b]), a);
}

#[test]
fn nested_drag_stops_at_the_tightest_neighbor_on_either_side_without_drift() {
    let pair = |name, start, fraction: fn(Viewport, Rect) -> f32| {
        Preset::split(
            name,
            Axis::X,
            [50., 50.],
            fraction,
            [
                Preset::leaf(TileId(start), Editor),
                Preset::leaf(TileId(start + 1), Editor),
            ],
        )
    };
    let rows = Preset::split(
        "rows",
        Axis::Y,
        [60., 60.],
        |_, bounds| bounds.h / 2.,
        [
            pair("top", 1, |_, bounds| bounds.w * 0.6),
            pair("bottom", 3, |_, bounds| bounds.w * 0.3),
        ],
    );
    let root = Preset::split(
        "main",
        Axis::X,
        [100., 100.],
        |_, bounds| bounds.w * 0.5,
        [rows, pair("right", 5, |_, bounds| bounds.w * 0.4)],
    );
    let mut layout = Layout::new(root, TileId(1));
    let before = layout.geometry(VIEWPORT);
    let main = before.dividers[0];
    let stable = |geometry: &Geometry<Editor>| {
        for (old, new) in before.dividers.iter().zip(&geometry.dividers).skip(1) {
            assert_eq!(old.id, new.id);
            assert!((old.rect.x - new.rect.x).abs() < 0.001);
            assert!((old.rect.y - new.rect.y).abs() < 0.001);
        }
    };
    for delta in (-500..=500).chain((-500..=500).rev()) {
        layout.resize(main, delta as f32 * 0.5);
        let after = layout.geometry(VIEWPORT);
        stable(&after);
        match delta {
            -500 => assert!((after.panes[1].1.w - 50.).abs() < 0.001),
            500 => assert!((after.panes[4].1.w - 50.).abs() < 0.001),
            _ => {}
        }
    }
    assert!(layout.reset_divider(main));
    let restored = layout.geometry(VIEWPORT);
    stable(&restored);
    assert_eq!(restored.dividers[0].rect, main.rect);
}

#[test]
fn horizontal_pointer_fraction_accounts_for_the_outer_gutter_and_pane_offset() {
    let rect = editors().geometry(VIEWPORT).panes[1].1;
    let left = rect.x + GUTTER;
    assert_eq!(rect.x_fraction(left - 1.), 0.);
    assert_eq!(rect.x_fraction(left + rect.w / 2.), 0.5);
    assert_eq!(rect.x_fraction(left + rect.w + 1.), 1.);
    assert_eq!(Rect { w: 0., ..rect }.x_fraction(left), 0.);
}
