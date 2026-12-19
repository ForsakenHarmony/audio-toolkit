use super::*;

use audio_toolkit_tiling::{docking, Axis, Divider, Geometry, SplitId, GUTTER};

trait Measurements {
    fn pane(&self, target: Pane) -> Rect;
    fn divider(&self, id: SplitId) -> Divider;
}

impl Measurements for Geometry<Pane> {
    fn pane(&self, target: Pane) -> Rect {
        self.panes
            .iter()
            .find(|(pane, _)| pane.pane == target)
            .unwrap()
            .1
    }

    fn divider(&self, id: SplitId) -> Divider {
        *self.dividers.iter().find(|d| d.id == id).unwrap()
    }
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.001, "expected {b}, got {a}");
}

#[test]
fn compare_defaults_track_window_size_and_compact_breakpoints() {
    let layout = presets::compare();
    let large = layout.geometry(viewport(1440., 900.));
    close(large.pane(Pane::Project).w, 259.2);
    close(large.pane(Pane::Live).w, 285.);
    close(large.pane(Pane::Magnitude).h, 846. * 0.68 * 0.55);
    close(large.pane(Pane::Transfer).h, 293.);
    let small = layout.geometry(viewport(1100., 700.));
    close(small.pane(Pane::Project).w, 224.);
    close(small.pane(Pane::Live).h, 117.);
    close(small.pane(Pane::History).h, 646. * 0.32 - GUTTER);
    let compact = layout.geometry(viewport(1100., 640.));
    close(compact.pane(Pane::Live).h, 111.);
    close(compact.pane(Pane::Transfer).h, 275.);
    close(compact.pane(Pane::History).h, 45.);
    assert_eq!(compact.dividers.len(), 6);
}

#[test]
fn each_divider_reserves_both_minima_and_the_gutter() {
    let workspace = viewport(1600., 900.);
    let mut layout = presets::compare();
    let initial = layout.geometry(workspace);
    assert_eq!(initial.dividers.len(), 7);
    for &divider in &initial.dividers {
        for delta in [-2000., 2000.] {
            layout.resize(divider, delta);
            let result = layout.geometry(workspace);
            let moved = result.divider(divider.id);
            // The neighboring pane can reach its minimum before the
            // parent reaches the minimum for its entire subtree.
            match (divider.id, delta < 0.) {
                (SplitId::Named("Sidebar"), false) => close(result.pane(Pane::Magnitude).w, 350.),
                (SplitId::Named("History"), true) => close(result.pane(Pane::Phase).h, 124.),
                (SplitId::Named("Live"), false) => close(result.pane(Pane::Transfer).h, 128.),
                (_, true) => close(moved.first, divider.minimum[0]),
                (_, false) => close(moved.span - moved.first - GUTTER, divider.minimum[1]),
            }
            for d in result.dividers {
                assert!(d.first >= d.minimum[0] - 0.001);
                assert!(d.span - d.first - GUTTER >= d.minimum[1] - 0.001);
            }
        }
        layout.reset_divider(divider);
        assert_eq!(layout.geometry(workspace).panes, initial.panes);
    }
}

#[test]
fn dragging_history_preserves_a_manually_resized_response() {
    let mut layout = presets::compare();
    let workspace = viewport(1440., 900.);
    let initial = layout.geometry(workspace);
    let response = initial.divider(SplitId::Named("Response"));
    layout.resize(response, 50.);
    let resized = layout.geometry(workspace);
    let taller = layout
        .geometry(viewport(1440., 1000.))
        .divider(SplitId::Named("Response"));
    close(
        taller.first,
        taller.span * (response.first + 50.) / response.span,
    );

    layout.resize(initial.divider(SplitId::Named("History")), -500.);
    let constrained = layout.geometry(workspace);
    close(constrained.pane(Pane::Phase).h, 124.);
    close(
        constrained.pane(Pane::Magnitude).h,
        resized.pane(Pane::Magnitude).h,
    );
    layout.reset_divider(initial.divider(SplitId::Named("History")));
    assert_eq!(layout.geometry(workspace).panes, resized.panes);
}

#[test]
fn history_folds_only_in_its_slot_and_restores_the_expanded_split() {
    let mut layout = presets::compare();
    let workspace = viewport(1100., 700.);
    let divider = layout
        .geometry(workspace)
        .divider(SplitId::Named("History"));
    layout.resize(divider, -40.);
    let expanded = layout.geometry(workspace);
    let id = TileId(Pane::History as usize);
    layout.set_folded(id, true);
    let folded = layout.geometry(workspace);
    assert!(!folded
        .dividers
        .iter()
        .any(|d| d.id == SplitId::Named("History")));
    close(folded.pane(Pane::History).h, 45.);

    layout.change_view(id, Pane::Rta);
    assert!(!layout.can_fold(id));
    assert_eq!(layout.active().unwrap().pane, Pane::Rta);
    assert_eq!(
        layout.geometry(workspace).pane(Pane::Rta),
        expanded.pane(Pane::History)
    );
    layout.toggle_maximize(id);
    let maximized = layout.geometry(workspace);
    assert_eq!(
        maximized.panes,
        [(layout.active().unwrap(), workspace.bounds())]
    );
    assert!(maximized.dividers.is_empty());
    layout.change_view(id, Pane::History);
    assert_eq!(layout.maximized(), Some(id));
    layout.toggle_maximize(id);
    assert!(layout.can_fold(id));
    assert_eq!(layout.geometry(workspace).panes, folded.panes);
    layout.set_folded(id, false);
    assert_eq!(layout.geometry(workspace).panes, expanded.panes);
}

#[test]
fn presets_collapse_empty_branches_and_leave_only_functional_dividers() {
    use Pane::*;
    let bounds = viewport(1100., 640.);
    for (layout, panes, focus) in [
        (
            presets::transfer(),
            vec![Magnitude, Phase, Live, Transfer, Impulse],
            Magnitude,
        ),
        (
            presets::impulse(),
            vec![Project, Inspector, Impulse, Magnitude],
            Impulse,
        ),
        (
            presets::spectrum(),
            vec![Rta, History, Live, Transfer, Project],
            Rta,
        ),
    ] {
        let geometry = layout.geometry(bounds);
        assert_eq!(
            geometry
                .panes
                .iter()
                .map(|(p, _)| p.pane)
                .collect::<Vec<_>>(),
            panes
        );
        assert_eq!(layout.active().unwrap().pane, focus);
        assert_eq!(geometry.dividers.len(), panes.len() - 1);
        let area = |rect: Rect| rect.w * rect.h;
        let covered = geometry
            .panes
            .iter()
            .map(|(_, rect)| area(*rect))
            .chain(geometry.dividers.iter().map(|d| area(d.rect)))
            .sum::<f32>();
        assert!((covered - area(bounds.bounds())).abs() < 1.);
    }
    close(
        presets::impulse().geometry(bounds).pane(Impulse).h,
        bounds.bounds().h * 0.60,
    );
    close(
        presets::spectrum().geometry(bounds).pane(Rta).h,
        bounds.bounds().h * 0.47,
    );
}

#[test]
fn shared_rails_follow_the_full_split_and_suppress_equivalent_compass_points() {
    use docking::{Kind, Side, Targets};
    let layout = presets::compare();
    let bounds = viewport(1440., 900.);
    let geometry = layout.geometry(bounds);
    let source = TileId(Pane::Impulse as usize);
    let mut targets = Targets::for_tile(&layout, source, false, bounds).unwrap();
    let mag = geometry.pane(Pane::Magnitude);
    targets.update(mag.x + mag.w / 2., mag.y + mag.h / 2.);
    assert_eq!(
        targets
            .iter()
            .filter(|t| matches!(t.kind, Kind::Outer(_)))
            .count(),
        4
    );
    // Inserting above Phase and splitting below Magnitude are the same row.
    assert!(!targets
        .iter()
        .any(|t| matches!(t.kind, Kind::Compass(Side::Bottom))));
    let divider = geometry.divider(SplitId::Named("Controls")).rect;
    let rail = targets
        .iter()
        .find(|t| matches!(t.kind,Kind::Shared(Axis::X,edge) if edge==divider))
        .unwrap()
        .rect;
    let x = rail.x + rail.w / 2.;
    let y = rail.y + rail.h / 2.;
    close(x, divider.x + divider.w / 2.);
    close(y, bounds.bounds().h / 2.);
    targets.update(x - 8., y);
    let landing = targets.preview().unwrap();
    close(landing.h, bounds.bounds().h);
    targets.update(x + 8., y);
    assert_eq!(targets.preview(), Some(landing));
    let result = targets.choice().unwrap().result.geometry(bounds);
    assert_eq!(result.pane(Pane::Impulse), landing);
    assert_eq!(result.panes.len(), geometry.panes.len());
    assert!(
        result.pane(Pane::Magnitude).x < landing.x && result.pane(Pane::Transfer).x > landing.x
    );
}

#[test]
fn all_presets_offer_distinct_drop_results_and_preserve_tile_identities() {
    use docking::Targets;
    use std::collections::HashSet;
    for layout in [
        presets::compare(),
        presets::transfer(),
        presets::spectrum(),
        presets::impulse(),
    ] {
        let bounds = viewport(1100., 700.);
        let original = layout.geometry(bounds);
        let ids: HashSet<_> = original.panes.iter().map(|(t, _)| t.id).collect();
        for &(source, _) in &original.panes {
            for copy in [true, false] {
                let mut targets = Targets::for_tile(&layout, source.id, copy, bounds).unwrap();
                for (_, rect) in &original.panes {
                    targets.update(rect.x + rect.w / 2., rect.y + rect.h / 2.);
                    let mut placements = HashSet::new();
                    for t in targets.iter() {
                        assert!(placements.insert(t.result.arrangement()));
                        let result = t.result.geometry(bounds);
                        let after: HashSet<_> = result.panes.iter().map(|(t, _)| t.id).collect();
                        assert!(ids.is_subset(&after));
                        assert_eq!(after.len(), ids.len() + usize::from(copy));
                        assert_eq!(result.panes.len(), after.len());
                        assert_eq!(t.result.active().unwrap().pane, source.pane);
                        assert_eq!(result.dividers.len() + 1, after.len());
                    }
                }
            }
        }
    }
}

#[test]
fn closing_the_last_tile_leaves_an_empty_layout_that_can_be_reused() {
    let mut layout = presets::compare();
    let bounds = viewport(1100., 700.);
    while let Some(tile) = layout.active() {
        let n = layout.geometry(bounds).panes.len();
        layout.toggle_maximize(tile.id);
        layout.close(tile.id);
        assert!(layout.maximized().is_none());
        assert_eq!(layout.geometry(bounds).panes.len(), n - 1);
    }
    assert!(layout.geometry(bounds).dividers.is_empty());
    layout.add_to_empty(Pane::Live);
    assert_eq!(
        layout.geometry(bounds).panes,
        [(layout.active().unwrap(), bounds.bounds())]
    );
}

fn position(divider: Divider) -> f32 {
    match divider.axis {
        Axis::X => divider.rect.x,
        Axis::Y => divider.rect.y,
    }
}

fn assert_independent_edges(layout: &Layout, size: Viewport) {
    let before = layout.geometry(size);
    for &divider in &before.dividers {
        let mut resized = layout.clone();
        for delta in [20., 2000., -20., -2000., 0.] {
            resized.resize(divider, delta);
            let after = resized.geometry(size);
            for &edge in &before.dividers {
                if edge.id == divider.id {
                    continue;
                }
                let actual = position(after.divider(edge.id));
                let original = position(edge);
                assert!(
                    (actual - original).abs() < 0.001,
                    "dragging {:?} moved {:?} from {original} to {actual}",
                    divider.id,
                    edge.id
                );
            }
        }
    }
}

#[test]
fn dragging_a_divider_only_moves_that_edge_in_every_preset() {
    for layout in [
        presets::compare(),
        presets::transfer(),
        presets::spectrum(),
        presets::impulse(),
    ] {
        for size in [viewport(1440., 900.), viewport(1100., 640.)] {
            assert_independent_edges(&layout, size);
        }
    }
}

#[test]
fn dividers_stay_independent_after_docking() {
    let layout = presets::compare();
    for size in [viewport(1100., 640.), viewport(1440., 900.)] {
        let source = TileId(Pane::Impulse as usize);
        let mut targets = docking::Targets::for_tile(&layout, source, true, size).unwrap();
        for (_, rect) in layout.geometry(size).panes {
            targets.update(rect.x + rect.w / 2., rect.y + rect.h / 2.);
            for target in targets.iter() {
                assert_independent_edges(&target.result, size);
            }
        }
    }
}
