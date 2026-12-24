//! ALSA can reuse a card index or symbolic ID after hotplug. Remember the
//! control node created for this registration, without keeping any handles.
use super::alsa_pcm;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AlsaConnection {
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

impl AlsaConnection {
    pub(crate) fn identify(id: &str) -> Option<Self> {
        let (card, _) = alsa_pcm(id).ok()?;
        Self::read(Path::new("/proc/asound"), Path::new("/dev/snd"), card)
    }

    #[cfg(unix)]
    fn read(cards: &Path, nodes: &Path, card: &str) -> Option<Self> {
        use std::{fs, os::unix::fs::MetadataExt};

        // Named entries in /proc/asound point to cardN.
        let path = cards.join(card_dir(card)?).canonicalize().ok()?;
        let index = path
            .file_name()?
            .to_str()?
            .strip_prefix("card")?
            .parse::<u32>()
            .ok()?;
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
    fn both_card_names_follow_the_current_control_node() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("card1")).unwrap();
        symlink("card1", root.join("USB")).unwrap();
        let node = root.join("controlC1");
        let read = |card| AlsaConnection::read(root, root, card);

        assert_eq!(read("USB"), None);
        fs::write(&node, []).unwrap();
        let first = read("1").unwrap();
        assert_eq!(read("USB"), Some(first));

        fs::rename(&node, root.join("old")).unwrap();
        fs::write(&node, []).unwrap();

        assert_ne!(read("USB").unwrap(), first);
        assert_eq!(read("USB"), read("1"));
        assert_eq!(read("../USB"), None);
    }
}
