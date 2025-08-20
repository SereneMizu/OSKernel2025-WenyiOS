use alloc::format;
use alloc::vec::Vec;
use axerrno::AxError;
use axfs_ng_vfs::{NodeOps, VfsError, VfsResult};

use super::file::DeviceOps;

pub struct ProcInterruptsFile;

impl ProcInterruptsFile {
    pub fn new() -> Self {
        Self
    }

    fn get_current_content(&self) -> Vec<u8> {
        debug!("run get_current_content");
        let stats = axhal::irq_stats::get_all_irq_stats();
        let mut result = Vec::new();

        for (irq_num, count) in stats {
            let line = format!("{}: {}\n", irq_num, count);
            result.extend_from_slice(line.as_bytes());
        }
        debug!("run get_current_content done");

        result
    }
}

impl DeviceOps for ProcInterruptsFile {
    fn read_at(&self, buf: &mut [u8], offset: u64) -> VfsResult<usize> {
        debug!("run ProcInterruptsFile read_at");

        let content = self.get_current_content();
        let start = content.len().min(offset as usize);
        let end = content.len().min(offset as usize + buf.len());
        let src = &content[start..end];
        buf[..src.len()].copy_from_slice(src);
        debug!("run ProcInterruptsFile read_at done");

        Ok(src.len())
    }

    fn write_at(&self, buf: &[u8], _offset: u64) -> VfsResult<usize> {
        Err(VfsError::EPERM)
    }
}
