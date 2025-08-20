use core::ffi::{c_int, c_long, c_uint};

use alloc::vec;
use axerrno::{LinuxError, LinuxResult};
use axio::{Seek, SeekFrom};
use axfs_ng::FileFlags;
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
                let bytes_read = src.inner().read_at(buf, *offset)?;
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
    let _ret = File::from_fd(fd)?
        .inner()
        .access(FileFlags::WRITE)?
        .set_len(length as _)?;
    Ok(0)
}

pub fn sys_pread64(fd: c_int, buf: UserPtr<u8>, count: usize, offset: usize) -> LinuxResult<isize> {
    let buf = buf.get_as_mut_slice(count)?;
    let file = File::from_fd(fd)?;
    let mut file = file.inner();
    let read_len = file.read_at(buf, offset as _)?;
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
    let mut file = file.inner();
    let write_len = file.write_at(buf, offset as _)?;
    Ok(write_len as _)
}

// pub fn sys_copy_file_range(
//     fd_in: c_int,
//     off_in: UserPtr<u64>,
//     fd_out: c_int,
//     off_out: UserPtr<u64>,
//     len: usize,
//     flags: c_uint,
// ) -> LinuxResult<isize> {
//     warn!(
//         "sys_copy_file_range <= fd_in: {}, off_in: {}, fd_out: {}, off_out: {}, len: {}",
//         fd_in,
//         !off_in.is_null(),
//         fd_out,
//         !off_out.is_null(),
//         len
//     );

//     if flags != 0 {
//         return Err(LinuxError::EINVAL);
//     }
//     if fd_in < 0 || fd_out < 0 {
//         return Err(LinuxError::EBADF);
//     }
//     if len == 0 {
//         return Ok(0);
//     }
//     let src_file = File::from_fd(fd_in)?;
//     let dest_file = File::from_fd(fd_out)?;

//     let mut off_in_val = nullable!(off_in.get_as_mut())?;
//     let mut off_out_val = nullable!(off_out.get_as_mut())?;

//     warn!(
//         "sys_copy_file_range <= off_in_val: {:?}, off_out_val: {:?}",
//         off_in_val, off_out_val
//     );

//     // 检查重叠区域但不转移所有权
//     if fd_in == fd_out {
//         // 使用 as_ref() 获取内部值的引用而不消耗 Option
//         let in_off = off_in_val.as_ref().map(|x| **x).unwrap_or_else(|| {
//             // 安全地获取当前位置而不改变状态
//             src_file.inner().seek(SeekFrom::Current(0)).unwrap_or(0) as u64
//         });

//         let out_off = off_out_val
//             .as_ref()
//             .map(|x| **x)
//             .unwrap_or_else(|| dest_file.inner().seek(SeekFrom::Current(0)).unwrap_or(0) as u64);

//         // 使用数学公式检查重叠
//         let in_end = in_off.checked_add(len as u64).ok_or(LinuxError::EINVAL)?;
//         let out_end = out_off.checked_add(len as u64).ok_or(LinuxError::EINVAL)?;

//         if (in_off < out_end) && (out_off < in_end) {
//             return Err(LinuxError::EINVAL);
//         }
//     }

//     // 不对？
//     // let src_file_size = src_file.stat()?.size;
//     // let dest_file_size = dest_file.stat()?.size;

//     let src_file_size = src_file.inner().access(FileFlags::empty())?.len()?;
//     let dest_file_size = dest_file.inner().access(FileFlags::empty())?.len()?;

//     warn!(
//         "sys_copy_file_range <= src_file_size: {}, dest_file_size: {}",
//         src_file_size, dest_file_size
//     );

//     let mut total_copied = 0;
//     let buffer_size = 0x4000;
//     // let buffer_size = 0x4;
//     let mut buffer = vec![0; buffer_size];

//     let mut counter = 1;
//     while total_copied < len {
//         let bytes_to_read = (len - total_copied).min(buffer_size);

//         // 读
//         let bytes_read = match &mut off_in_val {
//             Some(off) => src_file
//                 .inner()
//                 .read_at( &mut buffer[..bytes_to_read], **off)?,
//             None => src_file.inner().read(&mut buffer[..bytes_to_read])?, // 自动更新位置
//         };

//         if bytes_read == 0 {
//             break; // 到达文件末尾
//         }

//         let bytes_written = match &mut off_out_val {
//             Some(off) => dest_file.inner().write_at(&buffer[..bytes_read], **off)?,
//             None => dest_file.inner().write(&buffer[..bytes_read])?, // 自动更新位置
//         };

//         if bytes_written != bytes_read {
//             return Err(LinuxError::EIO);
//         }

//         if let Some(off) = &mut off_in_val {
//             **off += bytes_written as u64
//         }
//         if let Some(off) = &mut off_out_val {
//             **off += bytes_written as u64
//         }
//         total_copied += bytes_written;

//         warn!("copy {} bytes ,counter {}", bytes_written, counter);
//         counter = counter + 1;
//     }
//     warn!("sys_copy_file_range <= total_copied: {}", total_copied);
//     Ok(total_copied as isize)
// }
