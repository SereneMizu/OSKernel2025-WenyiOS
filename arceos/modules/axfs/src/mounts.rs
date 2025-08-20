use alloc::sync::Arc;
use axfs_vfs::{VfsNodeType, VfsOps, VfsResult};

use crate::fs;
use crate::proc_interrupts::ProcInterruptsFile;
use crate::readonly_ramfs::ReadOnlyRamFileSystem;

#[cfg(feature = "devfs")]
pub(crate) fn devfs() -> Arc<fs::devfs::DeviceFileSystem> {
    let null = fs::devfs::NullDev;
    let zero = fs::devfs::ZeroDev;
    let urandom = fs::devfs::ZeroDev;
    let bar = fs::devfs::ZeroDev;
    let devfs = fs::devfs::DeviceFileSystem::new();
    let foo_dir = devfs.mkdir("foo");
    devfs.add("null", Arc::new(null));
    devfs.add("zero", Arc::new(zero));
    devfs.add("urandom", Arc::new(urandom));
    foo_dir.add("bar", Arc::new(bar));
    // hwclock: /dev/misc/rtc
    let rtc = fs::devfs::ZeroDev;
    let misc = devfs.mkdir("misc");
    misc.add("rtc", Arc::new(rtc));
    // shm
    let shm = fs::ramfs::RamFileSystem::new();
    devfs.add("shm", shm.root_dir_node());
    Arc::new(devfs)
}

#[cfg(feature = "ramfs")]
pub(crate) fn ramfs() -> Arc<fs::ramfs::RamFileSystem> {
    Arc::new(fs::ramfs::RamFileSystem::new())
}

#[cfg(feature = "procfs")]
pub(crate) fn procfs() -> VfsResult<Arc<ReadOnlyRamFileSystem>> {
    let procfs = Arc::new(ReadOnlyRamFileSystem::new());
    let proc_root = procfs.root_dir_node();

    // Create /proc/sys/net/core/somaxconn
    let sys_dir = proc_root.create_subdir("sys")?;
    let net_dir = sys_dir.create_subdir("net")?;
    let core_dir = net_dir.create_subdir("core")?;
    core_dir.create_readonly_file("somaxconn", b"4096\n")?;

    // Create /proc/sys/vm/overcommit_memory
    let vm_dir = sys_dir.create_subdir("vm")?;
    vm_dir.create_readonly_file("overcommit_memory", b"0\n")?;

    // Create /proc/meminfo
    proc_root.create_readonly_file("meminfo", b"MemTotal:        8130280 kB\nMemFree:          957268 kB\nMemAvailable:    3733764 kB\nSwapCached:         6312 kB\nSwapTotal:        998396 kB\nSwapFree:         884532 kB")?;

    // Create /proc/mounts
    proc_root.create_readonly_file("mounts", b"")?;

    // Create /proc/self/stat
    let self_dir = proc_root.create_subdir("self")?;
    self_dir.create_readonly_file("stat", b"")?;

    // 添加 /proc/interrupts 节点
    let interrupts_file = Arc::new(ProcInterruptsFile::new());
    proc_root.add_custom_node("interrupts", interrupts_file)?;

    Ok(procfs)
}

#[cfg(feature = "sysfs")]
pub(crate) fn sysfs() -> VfsResult<Arc<fs::ramfs::RamFileSystem>> {
    let sysfs = fs::ramfs::RamFileSystem::new();
    let sys_root = sysfs.root_dir();

    // Create /sys/kernel/mm/transparent_hugepage/enabled
    sys_root.create("kernel", VfsNodeType::Dir)?;
    sys_root.create("kernel/mm", VfsNodeType::Dir)?;
    sys_root.create("kernel/mm/transparent_hugepage", VfsNodeType::Dir)?;
    sys_root.create("kernel/mm/transparent_hugepage/enabled", VfsNodeType::File)?;
    let file_hp = sys_root
        .clone()
        .lookup("./kernel/mm/transparent_hugepage/enabled")?;
    file_hp.write_at(0, b"always [madvise] never\n")?;

    // Create /sys/devices/system/clocksource/clocksource0/current_clocksource
    sys_root.create("devices", VfsNodeType::Dir)?;
    sys_root.create("devices/system", VfsNodeType::Dir)?;
    sys_root.create("devices/system/clocksource", VfsNodeType::Dir)?;
    sys_root.create("devices/system/clocksource/clocksource0", VfsNodeType::Dir)?;
    sys_root.create(
        "devices/system/clocksource/clocksource0/current_clocksource",
        VfsNodeType::File,
    )?;
    let file_cc = sys_root
        .clone()
        .lookup("devices/system/clocksource/clocksource0/current_clocksource")?;
    file_cc.write_at(0, b"tsc\n")?;

    Ok(Arc::new(sysfs))
}
