use super::dynamic::{DynamicDir, DynamicFs};
use super::file::Device;
use super::proc_interrupt::ProcInterruptsFile;
use axfs_ng_vfs::{DeviceId, Filesystem, NodeType, VfsError, VfsResult};
use axsync::RawMutex;
pub fn builder() -> Filesystem<RawMutex> {
    DynamicFs::new_with("proc".into(), 0x9fa0, |fs| {
        let mut root = DynamicDir::builder(fs.clone());
        root.add(
            "interrupts",
            Device::new(
                fs.clone(),
                NodeType::CharacterDevice,
                DeviceId(114514),
                ProcInterruptsFile,
            ),
        );
        root.build()
    })
}
