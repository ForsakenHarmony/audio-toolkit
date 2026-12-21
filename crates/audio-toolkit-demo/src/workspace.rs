use crate::layout::{presets, Pane};

pub(crate) type Workspace = audio_toolkit_shell::Workspace<Pane>;

pub(crate) fn demo_workspace() -> Workspace {
    Workspace::new(
        Some("Monitor 02"),
        [
            ("Compare", presets::compare()),
            ("Transfer", presets::transfer()),
            ("Impulse", presets::impulse()),
            ("Spectrum", presets::spectrum()),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{viewport, TileId};
    use audio_toolkit_tiling::SplitId;

    #[test]
    fn finishing_a_removed_copy_does_not_change_its_replacement() {
        let mut workspace = demo_workspace();
        let stale = workspace.duplicate(900.);
        workspace.remove();
        let replacement = workspace.duplicate(900.);
        workspace.rename(replacement, "Replacement");

        workspace.rename(stale, "Stale");

        assert_eq!(workspace.name(), "Replacement");
    }

    #[test]
    fn cancelling_a_copy_after_earlier_removal_restores_its_source() {
        let mut workspace = demo_workspace();
        workspace.duplicate(900.);
        let source = workspace.duplicate(900.);
        workspace.rename(source, "Source");
        let copy = workspace.duplicate(900.);
        workspace.select(4);
        workspace.remove();
        workspace.select(5);

        workspace.cancel_rename(copy);

        assert_eq!(workspace.name(), "Source");
        assert_eq!(workspace.names().len(), 5);
    }

    #[test]
    fn copying_snapshots_current_dividers_focus_panes_and_fold_state() {
        let mut workspace = demo_workspace();
        let bounds = viewport(1440., 900.);
        let divider = |w: &Workspace| {
            w.layout()
                .geometry(bounds)
                .dividers
                .into_iter()
                .find(|divider| divider.id == SplitId::Named("Sidebar"))
                .unwrap()
        };
        let sidebar = divider(&workspace);
        let id = TileId(Pane::Magnitude as usize);
        workspace.tiling_mut().edit_layout(|source| {
            source.resize(sidebar, 33.);
            source.change_view(id, Pane::Phase);
            source.set_folded(TileId(Pane::History as usize), true);
            true
        });
        let original = workspace.layout().geometry(bounds).panes;
        workspace.tiling_mut().toggle_maximize();
        let target = workspace.duplicate(900.);
        assert_eq!(workspace.name(), "Compare copy");
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
        workspace.rename(target, "  Tweaked  ");
        let copied = divider(&workspace);
        workspace
            .tiling_mut()
            .edit_layout(|copy| copy.resize(copied, 58.));
        assert_ne!(workspace.layout().geometry(bounds).panes, original);
        workspace
            .tiling_mut()
            .edit_layout(|copy| copy.reset_divider(copied));
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
        workspace.tiling_mut().edit_layout(|copy| {
            copy.change_view(id, Pane::Rta);
            copy.set_folded(TileId(Pane::History as usize), false);
            true
        });
        workspace.select(0);
        assert_eq!(workspace.layout().active().unwrap().pane, Pane::Phase);
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
        workspace.tiling_mut().reset();
        workspace.select(4);
        assert!(workspace
            .layout()
            .geometry(bounds)
            .panes
            .iter()
            .any(|(t, _)| t.pane == Pane::Phase));
        assert_eq!(workspace.layout().active().unwrap().pane, Pane::Rta);
        workspace.tiling_mut().reset();
        assert_eq!(workspace.name(), "Tweaked");
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
    }

    #[test]
    fn rename_and_cancel_respect_the_original_target_after_a_tab_switch() {
        let mut workspace = demo_workspace();
        let copy = workspace.duplicate(900.);
        workspace.select(1);
        workspace.rename(copy, "Edited");
        assert_eq!(workspace.name(), "Transfer");
        assert_eq!(workspace.names().last(), Some("Edited"));
        let new_copy = workspace.duplicate(900.);
        workspace.select(4);
        workspace.cancel_rename(new_copy);
        assert_eq!(workspace.name(), "Edited");
        assert_eq!(workspace.names().len(), 5);
    }

    #[test]
    fn cancelling_copy_restores_origin_and_only_copies_can_be_removed() {
        let mut workspace = demo_workspace();
        workspace.select(1);
        workspace.remove();
        assert_eq!(workspace.name(), "Transfer");
        let target = workspace.duplicate(900.);
        workspace.rename(target, "   ");
        assert_eq!(workspace.name(), "Transfer");
        assert_eq!(workspace.names().len(), 4);
        let name = "🎸".repeat(20);
        workspace.rename(workspace.layout_rename(), &name);
        workspace.duplicate(900.);
        assert_eq!(workspace.name(), format!("{} copy", "🎸".repeat(17)));
        workspace.remove();
        assert_eq!(workspace.name(), "Spectrum");
    }
}
