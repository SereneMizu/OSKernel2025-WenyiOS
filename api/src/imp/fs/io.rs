use core::ffi::{c_int, c_long, c_uint};

use alloc::vec;
use axerrno::{LinuxError, LinuxResult};
use axio::SeekFrom;
use linux_raw_sys::general::{__kernel_off_t, iovec};

use crate::{
    file::{File, FileLike, get_file_like},
    ptr::{UserConstPtr, UserPtr, nullable},
};

/// Read data from the file indicated by `fd`.
///
/// Return the read size if success.
pub fn sys_read(fd: i32, buf: UserPtr<u8>, len: usize) -> LinuxResult<isize> {
    let buf = buf.get_as_mut_slice(len)?;
    debug!(
        "sys_read <= fd: {}, buf: {:p}, len: {}",
        fd,
        buf.as_ptr(),
        buf.len()
    );
    Ok(get_file_like(fd)?.read(buf)? as _)
}

pub fn sys_readv(fd: i32, iov: UserPtr<iovec>, iocnt: usize) -> LinuxResult<isize> {
    if !(0..=1024).contains(&iocnt) {
        return Err(LinuxError::EINVAL);
    }

    let iovs = iov.get_as_mut_slice(iocnt)?;
    let mut ret = 0;
    for iov in iovs {
        if iov.iov_len == 0 {
            continue;
        }
        let buf = UserPtr::<u8>::from(iov.iov_base as usize);
        let buf = buf.get_as_mut_slice(iov.iov_len as _)?;
        debug!(
            "sys_readv <= fd: {}, buf: {:p}, len: {}",
            fd,
            buf.as_ptr(),
            buf.len()
        );

        let read = get_file_like(fd)?.read(buf)?;
        ret += read as isize;

        if read < buf.len() {
            break;
        }
    }

    Ok(ret)
}

/// Write data to the file indicated by `fd`.
///
/// Return the written size if success.
pub fn sys_write(fd: i32, buf: UserConstPtr<u8>, len: usize) -> LinuxResult<isize> {
    let buf = buf.get_as_slice(len)?;
    debug!(
        "sys_write <= fd: {}, buf: {:p}, len: {}",
        fd,
        buf.as_ptr(),
        buf.len()
    );
    Ok(get_file_like(fd)?.write(buf)? as _)
}

pub fn sys_writev(fd: i32, iov: UserConstPtr<iovec>, iocnt: usize) -> LinuxResult<isize> {
    if !(0..=1024).contains(&iocnt) {
        return Err(LinuxError::EINVAL);
    }

    let iovs = iov.get_as_slice(iocnt)?;
    let mut ret = 0;
    for iov in iovs {
        if iov.iov_len == 0 {
            continue;
        }
        let buf = UserConstPtr::<u8>::from(iov.iov_base as usize);
        let buf = buf.get_as_slice(iov.iov_len as _)?;
        debug!(
            "sys_writev <= fd: {}, buf: {:p}, len: {}",
            fd,
            buf.as_ptr(),
            buf.len()
        );

        let written = get_file_like(fd)?.write(buf)?;
        ret += written as isize;

        if written < buf.len() {
            break;
        }
    }

    Ok(ret)
}

pub fn sys_lseek(fd: c_int, offset: __kernel_off_t, whence: c_int) -> LinuxResult<isize> {
    debug!("sys_lseek <= {} {} {}", fd, offset, whence);
    let pos = match whence {
        0 => SeekFrom::Start(offset as _),
        1 => SeekFrom::Current(offset as _),
        2 => SeekFrom::End(offset as _),
        _ => return Err(LinuxError::EINVAL),
    };
    let off = File::from_fd(fd)?.inner().seek(pos)?;
    Ok(off as _)
}

fn do_sendfile<F, D>(mut read: F, dest: &D) -> LinuxResult<usize>
where
    F: FnMut(&mut [u8]) -> LinuxResult<usize>,
    D: FileLike + ?Sized,
{
    let mut buf = vec![0; 0x4000];
    let mut total_written = 0;
    loop {
        let bytes_read = read(&mut buf)?;
        if bytes_read == 0 {
            break;
        }

        let bytes_written = dest.write(&buf[..bytes_read])?;
        if bytes_written < bytes_read {
            break;
        }
        total_written += bytes_written;
    }

    Ok(total_written)
}

pub fn sys_sendfile(
    out_fd: c_int,
    in_fd: c_int,
    offset: UserPtr<u64>,
    len: usize,
) -> LinuxResult<isize> {
    debug!(
        "sys_sendfile <= out_fd: {}, in_fd: {}, offset: {}, len: {}",
        out_fd,
        in_fd,
        !offset.is_null(),
        len
    );

    let src = get_file_like(in_fd)?;
    let dest = get_file_like(out_fd)?;
    let offset = nullable!(offset.get_as_mut())?;

    if let Some(offset) = offset {
        let src = src
            .into_any()
            .downcast::<File>()
            .map_err(|_| LinuxError::ESPIPE)?;

        do_sendfile(
            |buf| {
                let bytes_read = src.inner().read_at(*offset, buf)?;
                *offset += bytes_read as u64;
                Ok(bytes_read)
            },
            dest.as_ref(),
        )
    } else {
        do_sendfile(|buf| src.read(buf), dest.as_ref())
    }
    .map(|n| n as _)
}

pub fn sys_ftruncate(fd: c_int, length: c_long) -> LinuxResult<isize> {
    let file_like = get_file_like(fd)?.into_any();
    let api_file = file_like.downcast_ref::<File>().ok_or(LinuxError::EINVAL)?;
    api_file
        .inner()
        .truncate(length as u64)
        .map_err(|_| axerrno::LinuxError::EIO)?;
    Ok(0)
}

pub fn sys_pread64(fd: c_int, buf: UserPtr<u8>, count: usize, offset: usize) -> LinuxResult<isize> {
    let buf = buf.get_as_mut_slice(count)?;
    let file = File::from_fd(fd)?;
    let file = file.inner();
    let read_len = file.read_at(offset as _, buf)?;
    Ok(read_len as _)
}

pub fn sys_pwrite64(
    fd: c_int,
    buf: UserConstPtr<u8>,
    count: usize,
    offset: usize,
) -> LinuxResult<isize> {
    let buf = buf.get_as_slice(count)?;
    let file = File::from_fd(fd)?;
    let file = file.inner();
    let write_len = file.write_at(offset as _, buf)?;
    Ok(write_len as _)
}

pub fn sys_copy_file_range(
    fd_in: c_int,
    off_in: UserPtr<u64>,
    fd_out: c_int,
    off_out: UserPtr<u64>,
    len: usize,
    flags: c_uint,
) -> LinuxResult<isize> {
    debug!(
        "sys_copy_file_range <= fd_in: {}, off_in: {}, fd_out: {}, off_out: {}, len: {}",
        fd_in,
        !off_in.is_null(),
        fd_out,
        !off_out.is_null(),
        len
    );

    if flags != 0 {
        return Err(LinuxError::EINVAL);
    }
    if fd_in < 0 || fd_out < 0 {
        return Err(LinuxError::EBADF);
    }

    let src_file = File::from_fd(fd_in)?;
    let dest_file = File::from_fd(fd_out)?;

    let mut off_in_val = nullable!(off_in.get_as_mut())?;
    let mut off_out_val = nullable!(off_out.get_as_mut())?;

    debug!(
        "sys_copy_file_range <= off_in_val: {:?}, off_out_val: {:?}",
        off_in_val, off_out_val
    );

    // if fd_in == fd_out {
    //     let in_off = off_in_val.clone().cloned().unwrap_or(0);
    //     let out_off = off_out_val.clone().cloned().unwrap_or(0);
    //     if in_off < out_off + len as u64 && out_off < in_off + len as u64 {
    //         return Err(LinuxError::EINVAL);
    //     }
    // }

    // 不对？
    // let src_file_size = src_file.stat()?.size;
    // let dest_file_size = dest_file.stat()?.size;

    let src_file_size = src_file.inner().get_attr()?.size();
    let dest_file_size = dest_file.inner().get_attr()?.size();

    debug!(
        "sys_copy_file_range <= src_file_size: {}, dest_file_size: {}",
        src_file_size, dest_file_size
    );

    let mut total_copied = 0;
    let buffer_size = 0x4000;
    let mut buffer = vec![0; buffer_size];

    while total_copied <= len {
        let bytes_to_read = (len - total_copied).min(buffer_size);

        // 读
        let bytes_read = if let Some(off) = off_in_val.as_mut() {
            src_file
                .inner()
                .read_at(**off, &mut buffer[0..bytes_to_read])?
        } else {
            let read = src_file.inner().read(&mut buffer[0..bytes_to_read])?;
            src_file.inner().seek(SeekFrom::Current(read as i64))?;
            read
        };

        if bytes_read == 0 {
            break; // 到达文件末尾
        }
        let bytes_to_write = bytes_read.min(bytes_to_read);

        let bytes_written = if let Some(off) = off_out_val.as_mut() {
            dest_file
                .inner()
                .write_at(**off, &buffer[0..bytes_to_write])?
        } else {
            let written = dest_file.inner().write(&buffer[0..bytes_to_write])?;
            dest_file.inner().seek(SeekFrom::Current(written as i64))?;
            written
        };

        if bytes_written != bytes_read {
            return Err(LinuxError::EIO);
        }

        total_copied += bytes_written;

        if let Some(off) = off_in_val.as_mut() {
            **off += bytes_written as u64;
        }
        if let Some(off) = off_out_val.as_mut() {
            **off += bytes_written as u64;
        }
    }
    debug!("sys_copy_file_range <= total_copied: {}", total_copied);
    Ok(total_copied as isize)
}
