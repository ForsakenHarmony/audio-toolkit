use super::alsa_pcm;
use std::{collections::HashMap, path::Path};

pub(super) const CARDS: &str = "/proc/asound";
const NODES: &str = "/dev/snd";

/// ALSA can reuse a card ID after hotplug. We compare the control node's
/// inode and change time to detect replacement without opening the device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AlsaCardRegistration {
    pub(crate) inode: u64,
    changed: (i64, i64),
}

pub(crate) fn card_dir(card: &str) -> Option<String> {
    if card.bytes().all(|b| b.is_ascii_digit()) {
        Some(format!("card{card}"))
    } else if card
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        Some(card.to_owned())
    } else {
        None
    }
}

// Only symbolic IDs are links. A literal directory name like "card2"
// is not evidence that ALSA registered an ID with that name.
pub(super) fn named_index(cards: &Path, id: &str) -> Option<u32> {
    let entry = cards.join(card_dir(id)?);
    if !entry.is_symlink() {
        return None;
    }
    registered_index(&entry)
}

fn registered_index(entry: &Path) -> Option<u32> {
    let target = entry.canonicalize().ok()?;
    target
        .file_name()?
        .to_str()?
        .strip_prefix("card")?
        .parse()
        .ok()
}

// CPAL caches names during enumeration, before we query layouts. Keep
// the numeric and symbolic entries as they were before that first lookup.
pub(super) struct CardRegistrations(HashMap<String, AlsaCardRegistration>);

impl CardRegistrations {
    pub(super) fn before_scan() -> Self {
        Self::read(Path::new(CARDS), Path::new(NODES))
    }

    fn read(cards: &Path, nodes: &Path) -> Self {
        let mut registrations = HashMap::new();
        if let Ok(entries) = cards.read_dir() {
            for entry in entries.flatten() {
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if let Some(registration) = AlsaCardRegistration::read(cards, nodes, &name) {
                    registrations.insert(name, registration);
                }
            }
        }
        Self(registrations)
    }

    pub(super) fn matches(&self, id: &str, current: Option<AlsaCardRegistration>) -> bool {
        let Ok((card, _)) = alsa_pcm(id) else {
            // Indirect plugins remain listed but cannot form a route.
            return true;
        };
        self.matches_card(card, current)
    }

    pub(super) fn matches_card(&self, card: &str, current: Option<AlsaCardRegistration>) -> bool {
        let before = card_dir(card).and_then(|name| self.0.get(&name).copied());
        before == current
    }
}

impl AlsaCardRegistration {
    pub(crate) fn identify(id: &str) -> Option<Self> {
        let (card, _) = alsa_pcm(id).ok()?;
        Self::for_card(card)
    }

    pub(super) fn for_card(card: &str) -> Option<Self> {
        Self::read(Path::new(CARDS), Path::new(NODES), card)
    }

    #[cfg(unix)]
    fn read(cards: &Path, nodes: &Path, card: &str) -> Option<Self> {
        use std::{fs, os::unix::fs::MetadataExt};

        let index = registered_index(&cards.join(card_dir(card)?))?;
        let node = fs::metadata(nodes.join(format!("controlC{index}"))).ok()?;
        Some(Self {
            inode: node.ino(),
            changed: (node.ctime(), node.ctime_nsec()),
        })
    }

    #[cfg(not(unix))]
    fn read(_: &Path, _: &Path, _: &str) -> Option<Self> {
        None
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn replacement_during_discovery_invalidates_numeric_and_named_entries() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("card1")).unwrap();
        symlink("card1", root.join("USB")).unwrap();
        let node = root.join("controlC1");
        let read = |card| AlsaCardRegistration::read(root, root, card);
        assert_eq!(read("USB"), None);
        fs::write(&node, []).unwrap();
        let before = CardRegistrations::read(root, root);
        let first = read("1").unwrap();
        let ids = ["hw:CARD=1,DEV=0", "hw:CARD=USB,DEV=2"];
        assert_eq!(read("USB"), Some(first));
        for id in ids {
            assert!(before.matches(id, Some(first)));
        }

        fs::rename(&node, root.join("old")).unwrap();
        fs::write(&node, []).unwrap();

        let rescan = CardRegistrations::read(root, root);
        let replacement = read("1").unwrap();
        assert_ne!(replacement, first);
        assert_eq!(read("USB"), Some(replacement));
        assert_eq!(read("../USB"), None);
        for id in ids {
            assert!(!before.matches(id, Some(replacement)));
            assert!(rescan.matches(id, Some(replacement)));
        }
    }
}
