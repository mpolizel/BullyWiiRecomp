//! AMD Anti-Lag (`VK_AMD_anti_lag`): the driver holds each frame back until just before the
//! graphics card can take it, so what the player does shows sooner. Low latency on Linux with an
//! AMD card, where Mesa's RADV has it (Mesa 26.3 and newer).
//!
//! ash 0.38 predates the extension (Vulkan 1.3.291), so its types and its one function are
//! declared here, as the Vulkan headers have them.

use ash::vk;
use std::ffi::{CStr, c_void};

pub const NAME: &CStr = c"VK_AMD_anti_lag";

const PHYSICAL_DEVICE_ANTI_LAG_FEATURES: vk::StructureType = vk::StructureType::from_raw(1_000_476_000);
const ANTI_LAG_DATA: vk::StructureType = vk::StructureType::from_raw(1_000_476_001);
const ANTI_LAG_PRESENTATION_INFO: vk::StructureType = vk::StructureType::from_raw(1_000_476_002);

/// `VkAntiLagModeAMD`.
const MODE_ON: i32 = 1;
const MODE_OFF: i32 = 2;

/// `VkAntiLagStageAMD`: where in the frame the call is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Stage {
    /// Before the frame reads what the player does: the driver sleeps here as long as it sees fit.
    Input = 0,
    /// Just before the frame is presented.
    Present = 1,
}

/// `VkPhysicalDeviceAntiLagFeaturesAMD`.
#[repr(C)]
pub struct Features {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    pub anti_lag: vk::Bool32,
}

impl Default for Features {
    fn default() -> Self {
        Features { s_type: PHYSICAL_DEVICE_ANTI_LAG_FEATURES, p_next: std::ptr::null_mut(), anti_lag: vk::FALSE }
    }
}

impl Features {
    /// The feature turned on, for making the device with.
    pub fn on() -> Self {
        Features { anti_lag: vk::TRUE, ..Features::default() }
    }
}

unsafe impl vk::ExtendsPhysicalDeviceFeatures2 for Features {}
unsafe impl vk::ExtendsDeviceCreateInfo for Features {}

/// `VkAntiLagPresentationInfoAMD`.
#[repr(C)]
struct PresentationInfo {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    stage: Stage,
    frame_index: u64,
}

/// `VkAntiLagDataAMD`.
#[repr(C)]
struct Data {
    s_type: vk::StructureType,
    p_next: *const c_void,
    mode: i32,
    max_fps: u32,
    presentation_info: *const PresentationInfo,
}

type UpdateFn = unsafe extern "system" fn(device: vk::Device, data: *const Data);

/// The device's `vkAntiLagUpdateAMD`.
#[derive(Clone, Copy)]
pub struct AntiLag {
    device: vk::Device,
    update: UpdateFn,
}

impl AntiLag {
    /// The function, from a device made with the extension and its feature on.
    pub fn new(instance: &ash::Instance, device: &ash::Device) -> Option<AntiLag> {
        let handle = device.handle();
        let found = unsafe { instance.get_device_proc_addr(handle, c"vkAntiLagUpdateAMD".as_ptr()) }?;
        // SAFETY: the function the driver gives for this name has this signature.
        let update = unsafe { std::mem::transmute::<unsafe extern "system" fn(), UpdateFn>(found) };
        Some(AntiLag { device: handle, update })
    }

    /// Anti-Lag on, at `stage` of frame `frame` (the same number for both stages of one frame).
    /// At [`Stage::Input`] it may sleep. No frame-rate cap: the game's own does that.
    pub fn mark(&self, stage: Stage, frame: u64) {
        let info = PresentationInfo { s_type: ANTI_LAG_PRESENTATION_INFO, p_next: std::ptr::null_mut(), stage, frame_index: frame };
        let data = Data { s_type: ANTI_LAG_DATA, p_next: std::ptr::null(), mode: MODE_ON, max_fps: 0, presentation_info: &info };
        unsafe { (self.update)(self.device, &data) };
    }

    /// Anti-Lag off, from now on (until the next [`AntiLag::mark`]).
    pub fn off(&self) {
        let data = Data { s_type: ANTI_LAG_DATA, p_next: std::ptr::null(), mode: MODE_OFF, max_fps: 0, presentation_info: std::ptr::null() };
        unsafe { (self.update)(self.device, &data) };
    }
}
