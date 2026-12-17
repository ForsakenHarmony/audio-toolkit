use super::*;

impl Geometry {
    fn pane(&self, target: Pane) -> Rect {
        self.panes
            .iter()
            .find(|(pane, _)| *pane == target)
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
    let layout = Layout::default();
    let large = layout.geometry(Rect::workspace(1440., 900.));
    close(large.pane(Pane::Project).w, 259.2);
    close(large.pane(Pane::Live).w, 285.);
    close(large.pane(Pane::Magnitude).h, 846. * 0.68 * 0.55);
    close(large.pane(Pane::Transfer).h, 293.);
    let small = layout.geometry(Rect::workspace(1100., 700.));
    close(small.pane(Pane::Project).w, 224.);
    close(small.pane(Pane::Live).h, 117.);
    close(small.pane(Pane::History).h, 646. * 0.32 - GUTTER);
    let compact = layout.geometry(Rect::workspace(1100., 640.));
    close(compact.pane(Pane::Live).h, 111.);
    close(compact.pane(Pane::Transfer).h, 275.);
    close(compact.pane(Pane::History).h, 45.);
    assert_eq!(compact.dividers.len(), 6);
}

#[test]
fn each_divider_reserves_both_minima_and_the_gutter() {
    let workspace = Rect::workspace(1600., 900.);
    let mut layout = Layout::default();
    let initial = layout.geometry(workspace);
    assert_eq!(initial.dividers.len(), 7);
    for &divider in &initial.dividers {
        for delta in [-2000., 2000.] {
            layout.resize(divider, delta);
            let result = layout.geometry(workspace);
            let moved = result.divider(divider.id);
            if delta < 0. {
                close(moved.first, divider.minimum[0]);
            } else {
                close(moved.span - moved.first - GUTTER, divider.minimum[1]);
            }
            for d in result.dividers {
                assert!(d.first >= d.minimum[0] - 0.001);
                assert!(d.span - d.first - GUTTER >= d.minimum[1] - 0.001);
            }
        }
        layout.reset_divider(divider.id);
        assert_eq!(layout.geometry(workspace).panes, initial.panes);
    }
}

#[test]
fn resizing_a_parent_clamps_its_children_without_losing_their_proportions() {
    let mut layout = Layout::default();
    let workspace = Rect::workspace(1440., 900.);
    let initial = layout.geometry(workspace);
    let response = initial.divider(SplitId::Response);
    layout.resize(response, 50.);
    let resized = layout.geometry(workspace);
    let taller = layout
        .geometry(Rect::workspace(1440., 1000.))
        .divider(SplitId::Response);
    close(
        taller.first,
        taller.span * (response.first + 50.) / response.span,
    );

    layout.resize(initial.divider(SplitId::History), -500.);
    let constrained = layout.geometry(workspace);
    close(constrained.pane(Pane::Phase).h, 124.);
    layout.reset_divider(SplitId::History);
    assert_eq!(layout.geometry(workspace).panes, resized.panes);
}

#[test]
fn history_folds_only_in_its_slot_and_restores_the_expanded_split() {
    let mut layout = Layout::default();
    let workspace = Rect::workspace(1100., 700.);
    let divider = layout.geometry(workspace).divider(SplitId::History);
    layout.resize(divider, -40.);
    let expanded = layout.geometry(workspace);
    layout.fold_history = Some(true);
    let folded = layout.geometry(workspace);
    assert!(!folded.dividers.iter().any(|d| d.id == SplitId::History));
    close(folded.pane(Pane::History).h, 45.);

    layout.swap(Pane::History, Pane::Impulse);
    assert!(!layout.can_fold_history());
    assert_eq!(layout.focused, Pane::History);
    assert_eq!(
        layout.geometry(workspace).pane(Pane::Impulse),
        expanded.pane(Pane::History)
    );
    layout.toggle_maximize(Pane::History);
    let maximized = layout.geometry(workspace);
    assert_eq!(maximized.panes, [(Pane::History, workspace)]);
    assert!(maximized.dividers.is_empty());
    layout.swap(Pane::Impulse, Pane::History);
    assert_eq!(layout.maximized, Some(Pane::Impulse));
    layout.toggle_maximize(Pane::Impulse);
    assert!(layout.can_fold_history());
    assert_eq!(layout.geometry(workspace).panes, folded.panes);
    layout.fold_history = Some(false);
    assert_eq!(layout.geometry(workspace).panes, expanded.panes);
}

#[test]
fn presets_collapse_empty_branches_and_leave_only_functional_dividers() {
    use Pane::*;
    let bounds = Rect::workspace(1100., 640.);
    for (layout, panes, focus) in [
        (
            Layout::transfer(),
            vec![Magnitude, Phase, Live, Transfer, Impulse],
            Magnitude,
        ),
        (
            Layout::impulse(),
            vec![Project, Inspector, Impulse, Magnitude],
            Impulse,
        ),
        (
            Layout::spectrum(),
            vec![Rta, History, Live, Transfer, Project],
            Rta,
        ),
    ] {
        let geometry = layout.geometry(bounds);
        assert_eq!(
            geometry.panes.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
            panes
        );
        assert_eq!(layout.focused, focus);
        assert_eq!(geometry.dividers.len(), panes.len() - 1);
        let area = |rect: Rect| rect.w * rect.h;
        let covered = geometry
            .panes
            .iter()
            .map(|(_, rect)| area(*rect))
            .chain(geometry.dividers.iter().map(|d| area(d.rect)))
            .sum::<f32>();
        assert!((covered - area(bounds)).abs() < 1.);
    }
    close(
        Layout::impulse().geometry(bounds).pane(Impulse).h,
        bounds.h * 0.60,
    );
    close(
        Layout::spectrum().geometry(bounds).pane(Rta).h,
        bounds.h * 0.47,
    );
}
