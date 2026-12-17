//! Keep the comparison pair visible, distinct and first in the legend.
//! Remaining traces retain the order in which the user enabled them.
#[derive(Clone)]
pub(super) struct Selection {
    pub a: usize,
    pub b: Option<usize>,
    visible: Vec<usize>,
}

impl Selection {
    pub fn pair(a: usize, b: usize) -> Self {
        Self {
            a,
            b: Some(b),
            visible: vec![a, b],
        }
    }

    pub fn visible(&self) -> impl Iterator<Item = usize> + '_ {
        std::iter::once(self.a).chain(self.b).chain(
            self.visible
                .iter()
                .copied()
                .filter(|&id| id != self.a && Some(id) != self.b),
        )
    }

    pub fn choose(&mut self, id: usize, as_b: bool) {
        if !self.visible.contains(&id) {
            self.visible.push(id);
        }
        if as_b && id != self.a {
            self.b = Some(id);
        } else if (as_b && id == self.a) || self.b == Some(id) {
            if let Some(b) = self.b {
                self.b = Some(self.a);
                self.a = b;
            }
        } else {
            self.a = id;
        }
        self.reconcile();
    }

    pub fn toggle(&mut self, id: usize) {
        if !self.visible.contains(&id) {
            self.visible.push(id);
        } else {
            self.visible.retain(|&item| item != id);
        }
        self.reconcile();
    }

    pub fn solo(&mut self) {
        self.visible = vec![self.a];
        self.b = None;
    }

    pub fn live_only(&mut self) {
        self.a = 0;
        self.solo();
    }

    pub fn show_all(&mut self, count: usize) {
        self.visible = (0..count).collect();
        self.reconcile();
    }

    // Visibility changes must never leave a hidden or duplicated A/B selection.
    fn reconcile(&mut self) {
        if !self.visible.contains(&self.a) {
            // A is mandatory. Restore it if the last visible row was removed.
            if let Some(&next) = self.visible.first() {
                self.a = next;
            } else {
                self.visible.push(self.a);
            }
        }
        self.b = self
            .b
            .filter(|&b| b != self.a && self.visible.contains(&b))
            .or_else(|| self.visible.iter().copied().find(|&id| id != self.a));
    }
}
