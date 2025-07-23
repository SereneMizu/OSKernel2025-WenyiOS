//! VisionFive2 SD Card Driver Module
//!
//! This module provides integration for the VisionFive2 SD card driver
//! with the ArceOS driver framework.
//!
//! ## Usage
//!
//! This driver is automatically registered when the `visionfive2-sd` feature is enabled.
//! The driver will be probed during system initialization and made available as a
//! block device if the hardware is detected.

use crate::AxDeviceEnum;
use crate::drivers::DriverProbe;
use axdriver_base::{BaseDriverOps, DevError, DevResult, DeviceType};
use axdriver_block::BlockDriverOps;
use axhal::time::busy_wait;
use cfg_if::cfg_if;
use visionfive2_sd::{SDIo, SleepOps, Vf2SdDriver as InnerDriver};

cfg_if! {
    if #[cfg(block_dev = "visionfive2-sd")] {
        pub struct VisionFive2SdDevice {
            inner: InnerDriver<SdIoImpl, SleepOpsImpl>,
        }
        pub struct VisionFive2SdDriver;

        struct SdIoImpl;
        const SDIO_BASE: usize = 0x16020000;
        impl SDIo for SdIoImpl {
            fn read_data_at(&self, offset: usize) -> u64 {
                let addr = (SDIO_BASE + offset) as *mut u64;
                unsafe { addr.read_volatile() }
            }
            fn read_reg_at(&self, offset: usize) -> u32 {
                let addr = (SDIO_BASE + offset) as *mut u32;
                unsafe { addr.read_volatile() }
            }
            fn write_data_at(&mut self, offset: usize, val: u64) {
                let addr = (SDIO_BASE + offset) as *mut u64;
                unsafe { addr.write_volatile(val) }
            }
            fn write_reg_at(&mut self, offset: usize, val: u32) {
                let addr = (SDIO_BASE + offset) as *mut u32;
                unsafe { addr.write_volatile(val) }
            }
        }

        struct SleepOpsImpl;

        impl SleepOps for SleepOpsImpl {
            fn sleep_ms(ms: usize) {
                busy_wait(core::time::Duration::from_millis(ms as u64));
            }
            fn sleep_ms_until(ms: usize, mut f: impl FnMut() -> bool) {
                let start = axhal::time::current_time_nanos();
                while (axhal::time::current_time_nanos() - start) < (ms as u128 * 1_000_000) {
                    if f() {
                        return;
                    }
                    core::hint::spin_loop();
                }
            }
        }

        impl VisionFive2SdDevice {
            pub fn try_new() -> DevResult<Self> {
                let mut inner = InnerDriver::new(SdIoImpl, SleepOpsImpl);
                if inner.init() {
                    Ok(Self { inner })
                } else {
                    Err(DevError::NotExists)
                }
            }
        }

        impl BaseDriverOps for VisionFive2SdDevice {
            fn device_type(&self) -> DeviceType {
                DeviceType::Block
            }
            fn device_name(&self) -> &str {
                "visionfive2-sd"
            }
        }

        impl BlockDriverOps for VisionFive2SdDevice {
            fn num_blocks(&self) -> u64 {
                self.inner.get_capacity() as u64
            }
            fn block_size(&self) -> usize {
                512
            }
            fn read_block(&mut self, block_id: u64, buf: &mut [u8]) -> DevResult {
                self.inner.read_block(block_id as usize, buf).then_some(()).ok_or(DevError::Io)
            }
            fn write_block(&mut self, block_id: u64, buf: &[u8]) -> DevResult {
                self.inner.write_block(block_id as usize, buf).then_some(()).ok_or(DevError::Io)
            }
            fn flush(&mut self) -> DevResult {
                Ok(())
            }
        }
        impl DriverProbe for VisionFive2SdDriver {
            fn probe_global() -> Option<AxDeviceEnum> {
                debug!("Probing visionfive2-sd...");
                VisionFive2SdDevice::try_new().ok().map(AxDeviceEnum::from_block)
            }
        }
    }
}
