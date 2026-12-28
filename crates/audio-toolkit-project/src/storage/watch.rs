//! An editor can write through an advisory lock, even through a hard link.
//! Observe writes to the open file when timestamps cannot distinguish them.
use super::{FileError, Stamp};
use anyhow::{ensure, Result};
use std::{fs::File, os::fd::AsRawFd, path::Path};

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
pub(super) struct WriteWatch(std::os::fd::OwnedFd);

#[cfg(target_os = "linux")]
impl WriteWatch {
    pub fn start(file: &File) -> Result<Self> {
        use rustix::fs::inotify::{self, CreateFlags, WatchFlags};

        let watch = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        let path = format!("/proc/self/fd/{}", file.as_raw_fd());
        inotify::add_watch(&watch, path, WatchFlags::MODIFY)?;
        Ok(Self(watch))
    }

    pub fn check(&self) -> Result<()> {
        // Leave events queued so a retry still sees the change.
        ensure!(
            rustix::io::ioctl_fionread(&self.0)? == 0,
            FileError::ExternalChange
        );
        Ok(())
    }
}

#[cfg(target_os = "macos")]
use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};

#[cfg(target_os = "macos")]
pub(super) struct WriteWatch(Kqueue, KEvent);

#[cfg(target_os = "macos")]
impl WriteWatch {
    pub fn start(file: &File) -> Result<Self> {
        let queue = Kqueue::new()?;
        let event = KEvent::new(
            file.as_raw_fd() as usize,
            EventFilter::EVFILT_VNODE,
            EvFlags::EV_ADD | EvFlags::EV_CLEAR,
            FilterFlag::NOTE_WRITE,
            0,
            0,
        );
        queue.kevent(&[event], &mut [], None)?;
        Ok(Self(queue, event))
    }

    pub fn check(&self) -> Result<()> {
        let timeout = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        ensure!(
            self.0.kevent(&[], &mut [self.1], Some(timeout))? == 0,
            FileError::ExternalChange
        );
        Ok(())
    }
}
