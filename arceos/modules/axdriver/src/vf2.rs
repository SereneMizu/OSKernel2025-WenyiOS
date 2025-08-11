use axconfig::devices::TIMER_FREQUENCY;
use axdriver_base::{BaseDriverOps, DevResult, DeviceType};
use axdriver_block::BlockDriverOps;
use axhal::mem::{PhysAddr, phys_to_virt};
use axhal::time::{busy_wait, current_ticks, monotonic_time, wall_time};
use axsync::Mutex;
use core::time::Duration;
use visionfive2_sd::{SDIo, SleepOps, Vf2SdDriver as InnerDriver};

pub struct VisionFive2SdDriver(Mutex<InnerDriver<SdIoImpl, SleepOpsImpl>>);

struct SdIoImpl;

// const SDIO_BASE: usize = phys_to_virt(PhysAddr::from_usize(0x16020000)).as_usize();

const SDIO_BASE: usize = 0x16020000;

impl SDIo for SdIoImpl {
    fn read_data_at(&self, offset: usize) -> u64 {
        // debug!("run SDIo::read_data_at");
        let addr = (phys_to_virt(SDIO_BASE.into()).as_usize() + offset) as *mut u64;
        unsafe { addr.read_volatile() }
    }
    fn read_reg_at(&self, offset: usize) -> u32 {
        // debug!("run SDIo::read_reg_at");
        let addr = (phys_to_virt(SDIO_BASE.into()).as_usize() + offset) as *mut u32;
        unsafe { addr.read_volatile() }
    }
    fn write_data_at(&mut self, offset: usize, val: u64) {
        // debug!("run SDIo::write_data_at");
        let addr = (phys_to_virt(SDIO_BASE.into()).as_usize() + offset) as *mut u64;
        unsafe { addr.write_volatile(val) }
    }
    fn write_reg_at(&mut self, offset: usize, val: u32) {
        // debug!("run SDIo::write_reg_at");
        let addr = (phys_to_virt(SDIO_BASE.into()).as_usize() + offset) as *mut u32;
        unsafe { addr.write_volatile(val) }
    }
}

struct SleepOpsImpl;

impl SleepOps for SleepOpsImpl {
    fn sleep_ms(ms: usize) {
        // debug!("run SleepOps::sleep_ms({ms})");
        busy_wait(Duration::from_millis(ms as u64));
    }
    fn sleep_ms_until(ms: usize, mut f: impl FnMut() -> bool) {
        let deadline = monotonic_time() + Duration::from_millis(ms as u64);
        while monotonic_time() < deadline {
            if f() {
                return;
            }
            core::hint::spin_loop();
        }
    }
}

impl VisionFive2SdDriver {
    /// Initialize the driver, returns `Ok` if successful.
    pub fn try_new() -> DevResult<Self> {
        debug!("run VisionFive2SdDriver::try_new");
        let mut inner = InnerDriver::<_, SleepOpsImpl>::new(SdIoImpl);
        inner.init();
        Ok(Self(Mutex::new(inner)))
    }
}

impl BaseDriverOps for VisionFive2SdDriver {
    fn device_type(&self) -> DeviceType {
        // debug!("run BaseDriverOps::device_type");
        DeviceType::Block
    }
    fn device_name(&self) -> &str {
        // debug!("run BaseDriverOps::device_name");
        "visionfive2-sd"
    }
}

impl BlockDriverOps for VisionFive2SdDriver {
    fn num_blocks(&self) -> u64 {
        // debug!("run BlockDriverOps::num_blocks");
        // 32GB
        32 * 1024 * 1024 * 1024 / 512
    }
    fn block_size(&self) -> usize {
        // debug!("run BlockDriverOps::block_size");
        512
    }
    fn read_block(&mut self, block_id: u64, buf: &mut [u8]) -> DevResult {
        // debug!("run BlockDriverOps::read_block");
        self.0.lock().read_block(block_id as usize, buf);
        // debug!("run BlockDriverOps::read_block end");
        Ok(())
    }
    fn write_block(&mut self, block_id: u64, buf: &[u8]) -> DevResult {
        // debug!("run BlockDriverOps::write_block");
        self.0.lock().write_block(block_id as usize, buf);
        // debug!("run BlockDriverOps::write_block end");
        Ok(())
    }
    fn flush(&mut self) -> DevResult {
        // debug!("run BlockDriverOps::flush");
        Ok(())
    }
}
