//! An editor can write through an advisory lock, even through a hard link.
//! Observe writes to the open file when timestamps cannot distinguish them.
use super::{FileError, Stamp};
use anyhow::Result;
use std::{fs::File, io, os::fd::AsRawFd, path::Path, sync::Mutex};

/// When file watches are unavailable, compare all bytes across the operation.
pub(super) enum WriteCheck {
    Watch(WriteWatch),
    Digest(Stamp),
}

impl WriteCheck {
    pub fn start(file: &File) -> Result<Self> {
        match WriteWatch::start(file) {
            Ok(watch) => Ok(Self::Watch(watch)),
            Err(_) => Ok(Self::Digest(Stamp::whole_file(file.try_clone()?)?)),
        }
    }

    pub fn check(&self, path: &Path) -> Result<()> {
        match self {
            Self::Watch(watch) => watch.check(),
            Self::Digest(stamp) => stamp.check(path, None).map(|_| ()),
        }
    }
}

#[cfg(target_os = "linux")]
#[derive(Debug)]
struct Events(std::os::fd::OwnedFd);

#[cfg(target_os = "linux")]
impl Events {
    pub fn start(file: &File) -> Result<Self> {
        use rustix::fs::inotify::{self, CreateFlags, WatchFlags};

        let watch = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        let path = format!("/proc/self/fd/{}", file.as_raw_fd());
        inotify::add_watch(&watch, path, WatchFlags::MODIFY)?;
        Ok(Self(watch))
    }

    fn take(&self) -> io::Result<bool> {
        // Only MODIFY is subscribed and identical unread events coalesce.
        match rustix::io::read(&self.0, &mut [0_u8; 4096]) {
            Ok(_) => Ok(true),
            Err(rustix::io::Errno::AGAIN) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(target_os = "macos")]
use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};

#[cfg(target_os = "macos")]
#[derive(Debug)]
struct Events {
    queue: Kqueue,
    event: KEvent,
    file: File,
    length: u64,
}

#[cfg(target_os = "macos")]
impl Events {
    pub fn start(file: &File) -> Result<Self> {
        let file = file.try_clone()?;
        let queue = Kqueue::new()?;
        let event = KEvent::new(
            file.as_raw_fd() as usize,
            EventFilter::EVFILT_VNODE,
            EvFlags::EV_ADD | EvFlags::EV_CLEAR,
            FilterFlag::NOTE_WRITE | FilterFlag::NOTE_EXTEND | FilterFlag::NOTE_ATTRIB,
            0,
            0,
        );
        queue.kevent(&[event], &mut [], None)?;
        Ok(Self {
            queue,
            event,
            length: file.metadata()?.len(),
            file,
        })
    }

    fn take(&mut self) -> io::Result<bool> {
        let timeout = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let mut events = [self.event];
        if self.queue.kevent(&[], &mut events, Some(timeout))? == 0 {
            return Ok(false);
        }
        // macOS reports a truncate as NOTE_ATTRIB, just like chmod.
        // NOTE_EXTEND also catches a truncate followed by regrowth.
        let flags = events[0].fflags();
        let mut changed = flags.intersects(FilterFlag::NOTE_WRITE | FilterFlag::NOTE_EXTEND);
        if flags.intersects(FilterFlag::NOTE_ATTRIB | FilterFlag::NOTE_EXTEND) {
            let length = self.file.metadata()?.len();
            changed |= self.length != length;
            self.length = length;
        }
        Ok(changed)
    }
}

/// Keep a detected conflict latched even on systems where reading the event
/// removes it. Serialize our own writes so they cannot mask each other.
#[derive(Debug)]
pub(super) struct WriteWatch(Mutex<Option<Events>>);

#[cfg(test)]
thread_local! {
    pub(super) static FAIL_WATCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl WriteWatch {
    pub fn start(file: &File) -> Result<Self> {
        #[cfg(test)]
        if FAIL_WATCH.take() {
            return Err(io::Error::other("file watch limit reached").into());
        }
        Ok(Self(Mutex::new(Some(Events::start(file)?))))
    }

    pub fn check(&self) -> Result<()> {
        self.while_unchanged(|_| Ok(()))
    }

    fn while_unchanged<T>(&self, action: impl FnOnce(&mut Events) -> Result<T>) -> Result<T> {
        let mut state = self.0.lock().unwrap();
        let events = state.as_mut().ok_or(FileError::ExternalChange)?;
        if events.take()? {
            *state = None;
            return Err(FileError::ExternalChange.into());
        }
        action(events)
    }

    pub fn write(
        &self,
        write: impl FnOnce() -> Result<(), redb::BackendError>,
    ) -> Result<(), redb::BackendError> {
        self.while_unchanged(|events| {
            let result = write();
            // The kernel also reports redb's own writes. Only consume the
            // notification for the interval occupied by this filesystem call.
            events.take()?;
            Ok(result)
        })
        .map_err(io::Error::other)?
    }
}
