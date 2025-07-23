use alloc::vec::Vec;
use axerrno::AxError;
use axfs_vfs::{VfsNodeAttr, VfsNodeOps, VfsResult, impl_vfs_non_dir_default};
use spin::RwLock;

pub struct ProcInterruptsFile {
    content: RwLock<Vec<u8>>,
}

impl ProcInterruptsFile {
    pub fn new() -> Self {
        let initial_content = b"5:        0\n8:        0\n10:        0\n".to_vec();
        Self {
            content: RwLock::new(initial_content),
        }
    }

    pub fn update_content(&self, new_content: Vec<u8>) {
        *self.content.write() = new_content;
    }
}

impl VfsNodeOps for ProcInterruptsFile {
    fn get_attr(&self) -> VfsResult<VfsNodeAttr> {
        let perm = axfs_vfs::VfsNodePerm::from_bits_truncate(0o444);
        Ok(VfsNodeAttr::new(
            perm,
            axfs_vfs::VfsNodeType::File,
            self.content.read().len() as u64,
            0,
        ))
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> VfsResult<usize> {
        let content = self.content.read();
        let start = content.len().min(offset as usize);
        let end = content.len().min(offset as usize + buf.len());
        let src = &content[start..end];
        buf[..src.len()].copy_from_slice(src);
        Ok(src.len())
    }

    fn write_at(&self, _offset: u64, _buf: &[u8]) -> VfsResult<usize> {
        Err(AxError::PermissionDenied)
    }

    fn truncate(&self, _size: u64) -> VfsResult {
        Err(AxError::PermissionDenied)
    }

    impl_vfs_non_dir_default! {}
}
