//! Single-selection keyboard navigation for compact controls.
#[derive(Clone, Copy)]
pub enum Navigation {
    Tabs,
    Menu,
    Dropdown,
}

impl Navigation {
    /// Returns None for an unrelated key or an empty list. A newly opened menu
    /// can have no highlight until the first arrow key.
    pub fn next_highlight(self, key: &str, current: Option<usize>, count: usize) -> Option<usize> {
        let last = count.checked_sub(1)?;
        let (previous, next) = match self {
            Self::Tabs => ("left", "right"),
            Self::Menu | Self::Dropdown => ("up", "down"),
        };
        let wrap = !matches!(self, Self::Dropdown);
        match key {
            "home" => Some(0),
            "end" => Some(last),
            key if key == previous => Some(match current {
                None => last,
                Some(0) if wrap => last,
                Some(i) => i.saturating_sub(1),
            }),
            key if key == next => Some(match current {
                None => 0,
                Some(i) if i == last && wrap => 0,
                Some(i) => (i + 1).min(last),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Navigation::*;

    #[test]
    fn home_and_end_select_the_first_and_last_item() {
        for control in [Tabs, Menu, Dropdown] {
            assert_eq!(control.next_highlight("home", Some(1), 3), Some(0));
            assert_eq!(control.next_highlight("end", Some(1), 3), Some(2));
            assert_eq!(control.next_highlight("end", None, 0), None);
        }
    }

    #[test]
    fn arrows_wrap_in_menus_and_tabs_but_stop_in_dropdowns() {
        assert_eq!(Dropdown.next_highlight("up", Some(0), 3), Some(0));
        assert_eq!(Dropdown.next_highlight("down", Some(2), 3), Some(2));
        assert_eq!(Menu.next_highlight("up", None, 3), Some(2));
        assert_eq!(Menu.next_highlight("down", None, 3), Some(0));
        assert_eq!(Menu.next_highlight("down", Some(2), 3), Some(0));
        assert_eq!(Tabs.next_highlight("left", Some(0), 3), Some(2));
        assert_eq!(Tabs.next_highlight("right", Some(2), 3), Some(0));
        assert_eq!(Tabs.next_highlight("down", Some(0), 3), None);
        assert_eq!(Menu.next_highlight("right", Some(0), 3), None);
    }
}
