use alloc::sync::Arc;
use core::ffi::c_int;

use axerrno::{LinuxError, LinuxResult};

use axio::{PollState, Read};
use axsync::{Mutex, MutexGuard, RawMutex};

use super::{FileLike, Kstat, get_file_like};

/* */
use axfs_ng::{FS_CONTEXT, FsContext, OpenOptions};
use axfs_ng_vfs::{Location, Metadata};

pub use linux_raw_sys::general::__kernel_mode_t as mode_t;

#[allow(unused)]
use linux_raw_sys::general::{
    __kernel_mode_t, __kernel_off_t as off_t, AT_EMPTY_PATH, AT_FDCWD, AT_SYMLINK_NOFOLLOW,
    F_DUPFD, F_DUPFD_CLOEXEC, F_SETFL, O_APPEND, O_CREAT, O_DIRECTORY, O_EXCL, O_NONBLOCK, O_PATH,
    O_RDONLY, O_TRUNC, O_WRONLY, S_IFDIR, stat, timespec
};

pub fn with_fs<R>(
    dirfd: c_int,
    f: impl FnOnce(&mut FsContext<RawMutex>) -> LinuxResult<R>,
) -> LinuxResult<R> {
    let mut fs = FS_CONTEXT.lock();
    if dirfd == AT_FDCWD {
        f(&mut fs)
    } else {
        let dir = Directory::from_fd(dirfd)?.inner.clone();
        f(&mut fs.with_current_dir(dir)?)
    }
}

pub fn metadata_to_kstat(metadata: &Metadata) -> Kstat {
    trace!("metadata_to_kstat");
    let ty = metadata.node_type as u8;
    let perm = metadata.mode.bits() as u32;
    let mode = ((ty as u32) << 12) | perm;
    Kstat {
        dev: metadata.device,
        ino: metadata.inode,
        mode,
        nlink: metadata.nlink as _,
        uid: metadata.uid,
        gid: metadata.gid,
        size: metadata.size,
        blksize: metadata.block_size as _,
        blocks: metadata.blocks,
        rdev: metadata.rdev,
        st_atime: timespec {
            tv_sec: metadata.atime.as_secs() as _,
            tv_nsec: metadata.atime.subsec_nanos() as _,
        },
        st_mtime: timespec {
            tv_sec: metadata.mtime.as_secs() as _,
            tv_nsec: metadata.mtime.subsec_nanos() as _,
        },
        st_ctime: timespec {
            tv_sec: metadata.ctime.as_secs() as _,
            tv_nsec: metadata.ctime.subsec_nanos() as _,
        },
    }
}

pub enum ResolveAtResult {
    File(Location<RawMutex>),
    Other(Arc<dyn FileLike>),
}
impl ResolveAtResult {
    pub fn into_file(self) -> Option<Location<RawMutex>> {
        match self {
            Self::File(file) => Some(file),
            Self::Other(_) => None,
        }
    }

    pub fn stat(&self) -> LinuxResult<Kstat> {
        match self {
            Self::File(file) => file.metadata().map(|it| metadata_to_kstat(&it)),
            Self::Other(file_like) => file_like.stat(),
        }
    }
}

pub fn resolve_at(dirfd: c_int, path: Option<&str>, flags: u32) -> LinuxResult<ResolveAtResult> {
    match path {
        Some("") | None => {
            if flags & AT_EMPTY_PATH == 0 {
                return Err(LinuxError::ENOENT);
            }
            let file_like = get_file_like(dirfd)?;
            let f = file_like.clone().into_any();
            Ok(if let Some(file) = f.downcast_ref::<File>() {
                ResolveAtResult::File(file.inner().inner().clone())
            } else if let Some(dir) = f.downcast_ref::<Directory>() {
                ResolveAtResult::File(dir.inner().clone())
            } else {
                ResolveAtResult::Other(file_like)
            })
        }
        Some(path) => with_fs(dirfd, |fs| {
            if flags & AT_SYMLINK_NOFOLLOW != 0 {
                fs.resolve_no_follow(path)
            } else {
                fs.resolve(path)
            }
            .map(ResolveAtResult::File)
        }),
    }
}

/// File wrapper for `axfs::fops::File`.
pub struct File {
    inner: Mutex<axfs_ng::File<RawMutex>>,
}

impl File {
    pub fn new(inner: axfs_ng::File<RawMutex>) -> Self {
        Self {
            inner: Mutex::new(inner),
        }
    }
    /// Get the inner node of the file.    
    pub fn inner(&self) -> MutexGuard<axfs_ng::File<RawMutex>> {
        self.inner.lock()
    }
}

impl File {
    pub fn add_to_fd_table(self) -> LinuxResult<c_int> {
        super::add_file_like(Arc::new(self))
    }

    pub fn from_fd(fd: c_int) -> LinuxResult<Arc<Self>> {
        let f = super::get_file_like(fd)?;
        f.into_any()
            .downcast::<Self>()
            .map_err(|_| LinuxError::EINVAL)
    }
}

impl FileLike for File {
    fn read(&self, buf: &mut [u8]) -> LinuxResult<usize> {
        Ok(self.inner.lock().read(buf)?)
    }

    fn write(&self, buf: &[u8]) -> LinuxResult<usize> {
        Ok(self.inner.lock().write(buf)?)
    }

    fn stat(&self) -> LinuxResult<Kstat> {
        Ok(metadata_to_kstat(&self.inner().metadata()?))
    }

    fn into_any(self: Arc<Self>) -> Arc<dyn core::any::Any + Send + Sync> {
        self
    }

    fn poll(&self) -> LinuxResult<PollState> {
        Ok(PollState {
            readable: true,
            writable: true,
        })
    }

    fn set_nonblocking(&self, _nonblocking: bool) -> LinuxResult {
        Ok(())
    }
    fn flush(&self) -> LinuxResult<usize> {
        //self.inner.lock().flush()?;
        Ok(0)
    }
}

/// Convert open flags to [`OpenOptions`].
const O_EXEC: u32 = O_PATH;
pub(crate) fn flags_to_options(
    flags: c_int,
    mode: __kernel_mode_t,
    (uid, gid): (u32, u32),
) -> OpenOptions {
    let flags = flags as u32;
    let mut options = OpenOptions::new();
    options.mode(mode).user(uid, gid);
    match flags & 0b11 {
        O_RDONLY => options.read(true),
        O_WRONLY => options.write(true),
        _ => options.read(true).write(true),
    };
    if flags & O_APPEND != 0 {
        options.append(true);
    }
    if flags & O_TRUNC != 0 {
        options.truncate(true);
    }
    if flags & O_CREAT != 0 {
        options.create(true);
    }
    if flags & O_EXEC != 0 {
        options.execute(true);
    }
    if flags & O_EXCL != 0 {
        options.create_new(true);
    }
    if flags & O_DIRECTORY != 0 {
        options.directory(true);
    }
    options
}

/// Directory wrapper for `axfs::fops::Directory`.
pub struct Directory {
    inner: Location<RawMutex>,
    pub position: Mutex<u64>,
}

impl Directory {
    pub fn new(inner: Location<RawMutex>) -> Self {
        Self {
            inner,
            position: Mutex::new(0),
        }
    }
    pub fn inner(&self) -> &Location<RawMutex> {
        &self.inner
    }
}
impl Directory {
    pub fn add_to_fd_table(self) -> LinuxResult<c_int> {
        super::add_file_like(Arc::new(self))
    }

    /// Open a directory by `fd`.
    pub fn from_fd(fd: c_int) -> LinuxResult<Arc<Self>> {
        let f = super::get_file_like(fd)?;
        f.into_any()
            .downcast::<Self>()
            .map_err(|_| LinuxError::EINVAL)
    }

    /// Get current read position in directory
    pub fn position(&self) -> MutexGuard<u64> {
        self.position.lock()
    }
}

impl FileLike for Directory {
    fn read(&self, _buf: &mut [u8]) -> LinuxResult<usize> {
        Err(LinuxError::EBADF)
    }

    fn write(&self, _buf: &[u8]) -> LinuxResult<usize> {
        Err(LinuxError::EBADF)
    }

    fn stat(&self) -> LinuxResult<Kstat> {
        Ok(metadata_to_kstat(&self.inner.metadata()?))
    }
    fn into_any(self: Arc<Self>) -> Arc<dyn core::any::Any + Send + Sync> {
        self
    }

    fn poll(&self) -> LinuxResult<PollState> {
        Ok(PollState {
            readable: true,
            writable: false,
        })
    }

    fn set_nonblocking(&self, _nonblocking: bool) -> LinuxResult {
        Ok(())
    }
    fn flush(&self) -> LinuxResult<usize> {
        Err(LinuxError::EPERM)
    }
}
