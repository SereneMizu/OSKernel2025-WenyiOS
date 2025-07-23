use alloc::collections::BTreeMap;
use alloc::sync::{Arc, Weak};
use alloc::{string::String, vec::Vec};

use axerrno::AxError;
use axfs_vfs::{VfsDirEntry, VfsNodeAttr, VfsNodeOps, VfsNodeRef, VfsNodeType, VfsOps};
use axfs_vfs::{VfsError, VfsResult};
use spin::{RwLock, once::Once};

pub struct ReadOnlyRamFileSystem {
    parent: Once<VfsNodeRef>,
    root: Arc<ReadOnlyDirNode>,
}

impl ReadOnlyRamFileSystem {
    pub fn new() -> Self {
        Self {
            parent: Once::new(),
            root: ReadOnlyDirNode::new(None),
        }
    }

    pub fn root_dir_node(&self) -> Arc<ReadOnlyDirNode> {
        self.root.clone()
    }
}

impl VfsOps for ReadOnlyRamFileSystem {
    fn mount(&self, _path: &str, mount_point: VfsNodeRef) -> VfsResult {
        if let Some(parent) = mount_point.parent() {
            self.root.set_parent(Some(self.parent.call_once(|| parent)));
        } else {
            self.root.set_parent(None);
        }
        Ok(())
    }

    fn root_dir(&self) -> VfsNodeRef {
        self.root.clone()
    }
}

pub struct ReadOnlyDirNode {
    this: Weak<ReadOnlyDirNode>,
    parent: RwLock<Weak<dyn VfsNodeOps>>,
    children: RwLock<BTreeMap<String, VfsNodeRef>>,
}

impl ReadOnlyDirNode {
    pub fn new(parent: Option<Weak<dyn VfsNodeOps>>) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            parent: RwLock::new(parent.unwrap_or_else(|| Weak::<Self>::new())),
            children: RwLock::new(BTreeMap::new()),
        })
    }

    pub fn set_parent(&self, parent: Option<&VfsNodeRef>) {
        *self.parent.write() = parent.map_or(Weak::<Self>::new() as _, Arc::downgrade);
    }

    /// 添加自定义节点
    pub fn add_custom_node(&self, name: &str, node: VfsNodeRef) -> VfsResult {
        if self.children.read().contains_key(name) {
            return Err(VfsError::AlreadyExists);
        }
        self.children.write().insert(name.into(), node);
        Ok(())
    }

    // /// 添加只读文件
    // pub fn create_readonly_file(&self, name: &str, content: &[u8]) -> VfsResult {
    //     if self.children.read().contains_key(name) {
    //         return Err(VfsError::AlreadyExists);
    //     }
    //     let file = Arc::new(SimpleReadOnlyFile::new(content.to_vec()));
    //     self.children.write().insert(name.into(), file);
    //     Ok(())
    // }

    // /// 创建子目录
    // pub fn create_subdir(&self, name: &str) -> VfsResult<Arc<ReadOnlyDirNode>> {
    //     if self.children.read().contains_key(name) {
    //         return Err(VfsError::AlreadyExists);
    //     }
    //     let subdir = Self::new(Some(self.this.clone()));
    //     self.children.write().insert(name.into(), subdir.clone());
    //     Ok(subdir)
    // }
}

impl VfsNodeOps for ReadOnlyDirNode {
    fn get_attr(&self) -> VfsResult<VfsNodeAttr> {
        let perm = axfs_vfs::VfsNodePerm::from_bits_truncate(0o444);
        Ok(VfsNodeAttr::new(perm, VfsNodeType::Dir, 4096, 0))
    }

    fn parent(&self) -> Option<VfsNodeRef> {
        self.parent.read().upgrade()
    }

    fn lookup(self: Arc<Self>, path: &str) -> VfsResult<VfsNodeRef> {
        let (name, rest) = split_path(path);
        let node = match name {
            "" | "." => Ok(self.clone() as VfsNodeRef),
            ".." => self.parent().ok_or(VfsError::NotFound),
            _ => self
                .children
                .read()
                .get(name)
                .cloned()
                .ok_or(VfsError::NotFound),
        }?;

        if let Some(rest) = rest {
            node.lookup(rest)
        } else {
            Ok(node)
        }
    }

    fn read_dir(&self, start_idx: usize, dirents: &mut [VfsDirEntry]) -> VfsResult<usize> {
        let children = self.children.read();
        let mut children = children.iter().skip(start_idx.max(2) - 2);
        for (i, ent) in dirents.iter_mut().enumerate() {
            match i + start_idx {
                0 => *ent = VfsDirEntry::new(".", VfsNodeType::Dir),
                1 => *ent = VfsDirEntry::new("..", VfsNodeType::Dir),
                _ => {
                    if let Some((name, node)) = children.next() {
                        *ent = VfsDirEntry::new(name, node.get_attr().unwrap().file_type());
                    } else {
                        return Ok(i);
                    }
                }
            }
        }
        Ok(dirents.len())
    }

    fn create(&self, _path: &str, _ty: VfsNodeType) -> VfsResult {
        Err(AxError::PermissionDenied)
    }

    fn remove(&self, _path: &str) -> VfsResult {
        Err(AxError::PermissionDenied)
    }

    axfs_vfs::impl_vfs_dir_default! {}
}

fn split_path(path: &str) -> (&str, Option<&str>) {
    let trimmed_path = path.trim_start_matches('/');
    trimmed_path.find('/').map_or((trimmed_path, None), |n| {
        (&trimmed_path[..n], Some(&trimmed_path[n + 1..]))
    })
}

// 以下用不到了

// pub struct ReadOnlyFile {
//     content: Vec<u8>,
// }

// impl ReadOnlyFile {
//     pub fn new(content: Vec<u8>) -> Self {
//         Self { content }
//     }
// }

// impl VfsNodeOps for ReadOnlyFile {
//     fn get_attr(&self) -> VfsResult<VfsNodeAttr> {
//         let perm = axfs_vfs::VfsNodePerm::from_bits_truncate(0o444);
//         Ok(VfsNodeAttr::new(
//             perm,
//             VfsNodeType::File,
//             self.content.len() as u64,
//             0,
//         ))
//     }

//     fn read_at(&self, offset: u64, buf: &mut [u8]) -> VfsResult<usize> {
//         let start = self.content.len().min(offset as usize);
//         let end = self.content.len().min(offset as usize + buf.len());
//         let src = &self.content[start..end];
//         buf[..src.len()].copy_from_slice(src);
//         Ok(src.len())
//     }

//     fn write_at(&self, _offset: u64, _buf: &[u8]) -> VfsResult<usize> {
//         Err(AxError::PermissionDenied)
//     }

//     fn truncate(&self, _size: u64) -> VfsResult {
//         Err(AxError::PermissionDenied)
//     }

//     axfs_vfs::impl_vfs_non_dir_default! {}
// }
