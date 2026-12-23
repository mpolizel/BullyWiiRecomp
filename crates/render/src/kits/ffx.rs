//! AMD FidelityFX SDK 2.4.0's upscaler (FSR 3.1) and frame generation (FSR 3) through its API
//! (`ffx_api.h`, `ffx_api_types.h`, `vk/ffx_api_vk.h`, `ffx_upscale.h`, `ffx_framegeneration.h`,
//! `vk/ffx_api_framegeneration_vk.h`), declared as those headers lay it out. The loader
//! (`amd_fidelityfx_loader_vk.dll`) finds the effects' own programs beside itself.
//!
//! Frame generation on Vulkan comes with a swapchain of FidelityFX's own: it makes the real one
//! and hands back a stand-in handle (not a Vulkan object), whose every call (images, acquire,
//! present, HDR metadata, made again, destroyed) goes through the functions it gives
//! ([`Replacements`]). It presents from a queue of its own, on threads of its own, and paces the
//! generated pictures between the game's.

use super::Library;
use ash::vk;
use ash::vk::Handle;
use std::ffi::c_void;

/// The program the game loads; it loads the effects' own programs from its folder.
#[cfg(windows)]
pub(crate) const LOADER: &str = "amd_fidelityfx_loader_vk.dll";
/// Linux: FidelityFX's API library with the FSR 3.1 upscaler, built from AMD's open-source SDK
/// 1.1.4 (its last with Vulkan) as ported to Linux, the Vulkan backend beside it.
#[cfg(not(windows))]
pub(crate) const LOADER: &str = sb4_hd::FSR_LINUX_LIBRARY;

const RETURN_OK: u32 = 0;

// Descriptor types.
#[cfg(windows)]
const CREATE_BACKEND_VK: u64 = 0x0100_0003;
/// (SDK 1.1.4's number, Linux's library being built from it.)
#[cfg(not(windows))]
const CREATE_BACKEND_VK: u64 = 0x0000_0003;
const CREATE_UPSCALE: u64 = 0x0001_0000;
const DISPATCH_UPSCALE: u64 = 0x0001_0001;
const CONFIGURE_UPSCALE: u64 = 0x0001_0007;
const CREATE_UPSCALE_VERSION: u64 = 0x0001_000b;
const QUERY_VERSIONS: u64 = 4;
const OVERRIDE_VERSION: u64 = 5;
const QUERY_PROVIDER_VERSION: u64 = 6;
// Frame generation (`FFX_API_EFFECT_ID_FRAMEGENERATION`, 0x0002_0000) and its Vulkan swapchain
// (`FFX_API_EFFECT_ID_FRAMEGENERATIONSWAPCHAIN_VK`, 0x0004_0000).
const CREATE_FRAMEGENERATION: u64 = 0x0002_0001;
const CONFIGURE_FRAMEGENERATION: u64 = 0x0002_0002;
const DISPATCH_FRAMEGENERATION_PREPARE_V2: u64 = 0x0002_000c;
const CREATE_FRAMEGENERATION_VERSION: u64 = 0x0002_000e;
const CREATE_FGSWAPCHAIN_VK: u64 = 0x0004_0001;
const QUERY_FGSWAPCHAIN_FUNCTIONS_VK: u64 = 0x0004_0005;
const DISPATCH_FGSWAPCHAIN_WAIT_FOR_PRESENTS_VK: u64 = 0x0004_0007;
const CREATE_FGSWAPCHAIN_VERSION_VK: u64 = 0x0004_000a;

/// The frame generation API version these declarations follow (4.0.2:
/// `FFX_FRAMEGENERATION_MAKE_VERSION`), and its Vulkan swapchain's (4.0.0).
const FRAMEGENERATION_VERSION: u32 = (4 << 22) | 2;
const FGSWAPCHAIN_VK_VERSION: u32 = 4 << 22;

// `FfxApiCreateContextFramegenerationFlags`.
const FG_ENABLE_HIGH_DYNAMIC_RANGE: u32 = 1 << 5;
const FG_ENABLE_DEBUG_CHECKING: u32 = 1 << 6;

/// The upscaler API version these declarations follow (4.1.2: `FFX_UPSCALER_MAKE_VERSION`).
const UPSCALER_VERSION: u32 = (4 << 22) | (1 << 12) | 2;

// `FfxApiCreateContextUpscaleFlags`.
const ENABLE_DEBUG_CHECKING: u32 = 1 << 7;
const ENABLE_NON_LINEAR_COLORSPACE: u32 = 1 << 8;
// `FfxApiDispatchFsrUpscaleFlags`.
const FLAG_NON_LINEAR_COLOR_SRGB: u32 = 1 << 1;

// `FfxApiResourceState`.
const STATE_UNORDERED_ACCESS: u32 = 1 << 1;
const STATE_PIXEL_COMPUTE_READ: u32 = (1 << 2) | (1 << 3);
// `FfxApiResourceUsage`.
const USAGE_READ_ONLY: u32 = 0;
const USAGE_UAV: u32 = 1 << 1;
const USAGE_DEPTHTARGET: u32 = 1 << 2;
// `FfxApiResourceType`.
const TYPE_TEXTURE2D: u32 = 2;

#[repr(C)]
struct Header {
    kind: u64,
    next: *mut Header,
}

impl Header {
    fn of(kind: u64) -> Header {
        Header { kind, next: std::ptr::null_mut() }
    }
}

#[repr(C)]
struct DeviceContext {
    device: vk::Device,
    physical: vk::PhysicalDevice,
    get_device_proc_addr: vk::PFN_vkGetDeviceProcAddr,
}

#[repr(C)]
struct CreateBackendVk {
    header: Header,
    device: DeviceContext,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Dimensions {
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Coords {
    x: f32,
    y: f32,
}

type Message = unsafe extern "C" fn(kind: u32, text: *const super::WideChar);

#[repr(C)]
struct CreateUpscale {
    header: Header,
    flags: u32,
    max_render_size: Dimensions,
    max_upscale_size: Dimensions,
    message: Option<Message>,
}

#[repr(C)]
struct CreateUpscaleVersion {
    header: Header,
    version: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ResourceDescription {
    kind: u32,
    format: u32,
    width: u32,
    height: u32,
    depth: u32,
    mip_count: u32,
    flags: u32,
    usage: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Resource {
    resource: *mut c_void,
    description: ResourceDescription,
    state: u32,
}

impl Resource {
    /// None: an input not given.
    fn none() -> Resource {
        let description = ResourceDescription { kind: 0, format: 0, width: 0, height: 0, depth: 0, mip_count: 0, flags: 0, usage: 0 };
        Resource { resource: std::ptr::null_mut(), description, state: 0 }
    }
}

#[repr(C)]
struct DispatchUpscale {
    header: Header,
    command_list: *mut c_void,
    color: Resource,
    depth: Resource,
    motion_vectors: Resource,
    exposure: Resource,
    reactive: Resource,
    transparency_and_composition: Resource,
    output: Resource,
    jitter_offset: Coords,
    motion_vector_scale: Coords,
    render_size: Dimensions,
    upscale_size: Dimensions,
    enable_sharpening: bool,
    sharpness: f32,
    frame_time_delta: f32,
    pre_exposure: f32,
    reset: bool,
    camera_near: f32,
    camera_far: f32,
    camera_fov_angle_vertical: f32,
    view_space_to_meters_factor: f32,
    flags: u32,
}

#[repr(C)]
struct QueryProviderVersion {
    header: Header,
    version_id: u64,
    version_name: *const std::ffi::c_char,
}

/// Which versions of an effect FidelityFX has for this card: their number in, and out, and
/// their ids and names, the newest first.
#[repr(C)]
struct QueryVersions {
    header: Header,
    create_kind: u64,
    /// (Direct3D's; none with Vulkan.)
    device: *mut c_void,
    count: *mut u64,
    ids: *mut u64,
    names: *mut *const std::ffi::c_char,
}

/// Which of them a context is made with.
#[repr(C)]
struct OverrideVersion {
    header: Header,
    version_id: u64,
}

/// A setting of the upscaler's (`FfxApiConfigureUpscaleKey`) and where its value is.
#[repr(C)]
struct ConfigureUpscale {
    header: Header,
    key: u64,
    word: u64,
    value: *const c_void,
}


/// `VkQueueInfoFFXAPI`: a queue frame generation's swapchain uses, and its family.
#[repr(C)]
#[derive(Clone, Copy)]
struct QueueInfo {
    queue: vk::Queue,
    family_index: u32,
    /// For queues others submit to at the same time (none here: each is the game's alone).
    submit: Option<unsafe extern "C" fn(count: u32, submits: *const vk::SubmitInfo<'static>, fence: vk::Fence) -> vk::Result>,
}

impl QueueInfo {
    fn of(queue: Option<(u32, vk::Queue)>) -> QueueInfo {
        let (family_index, queue) = queue.unwrap_or((0, vk::Queue::null()));
        QueueInfo { queue, family_index, submit: None }
    }
}

/// `ffxCreateContextDescFrameGenerationSwapChainVK`.
#[repr(C)]
struct CreateFgSwapchainVk {
    header: Header,
    physical: vk::PhysicalDevice,
    device: vk::Device,
    /// The swapchain it replaces (destroyed), or none; the stand-in on return.
    swapchain: *mut vk::SwapchainKHR,
    allocator: *const c_void,
    create_info: vk::SwapchainCreateInfoKHR<'static>,
    game_queue: QueueInfo,
    async_compute_queue: QueueInfo,
    present_queue: QueueInfo,
    image_acquire_queue: QueueInfo,
}

/// `ffxCreateContextDescFrameGenerationSwapChainVersionVK` and `ffxCreateContextDescFrameGenerationVersion`.
#[repr(C)]
struct Version {
    header: Header,
    version: u32,
}

type CreateSwapchainFfx = unsafe extern "system" fn(
    device: vk::Device,
    info: *const vk::SwapchainCreateInfoKHR<'_>,
    allocator: *const c_void,
    swapchain: *mut vk::SwapchainKHR,
    context: *mut c_void,
) -> vk::Result;
type DestroySwapchainFfx = unsafe extern "system" fn(device: vk::Device, swapchain: vk::SwapchainKHR, allocator: *const c_void, context: *mut c_void);

/// `ffxQueryDescSwapchainReplacementFunctionsVK`: what the stand-in swapchain's every call goes
/// through.
#[repr(C)]
struct QueryReplacements {
    header: Header,
    create_swapchain: Option<CreateSwapchainFfx>,
    destroy_swapchain: Option<DestroySwapchainFfx>,
    get_swapchain_images: Option<vk::PFN_vkGetSwapchainImagesKHR>,
    acquire_next_image: Option<vk::PFN_vkAcquireNextImageKHR>,
    queue_present: Option<vk::PFN_vkQueuePresentKHR>,
    set_hdr_metadata: Option<vk::PFN_vkSetHdrMetadataEXT>,
    last_present_count: Option<unsafe extern "C" fn(vk::SwapchainKHR) -> u64>,
}

/// The stand-in swapchain's functions in place of Vulkan's own.
#[derive(Clone, Copy)]
pub(crate) struct Replacements {
    create_swapchain: CreateSwapchainFfx,
    destroy_swapchain: DestroySwapchainFfx,
    pub get_swapchain_images: vk::PFN_vkGetSwapchainImagesKHR,
    pub acquire_next_image: vk::PFN_vkAcquireNextImageKHR,
    pub queue_present: vk::PFN_vkQueuePresentKHR,
    pub set_hdr_metadata: vk::PFN_vkSetHdrMetadataEXT,
    /// How many pictures it has shown, generated ones with the game's.
    pub shown: Option<unsafe extern "C" fn(vk::SwapchainKHR) -> u64>,
}

/// `ffxCreateContextDescFrameGeneration`.
#[repr(C)]
struct CreateFrameGeneration {
    header: Header,
    flags: u32,
    display_size: Dimensions,
    max_render_size: Dimensions,
    back_buffer_format: u32,
}

/// `FfxApiRect2D`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

/// `FfxApiFrameGenerationDispatchFunc`: called by the swapchain as it presents, to record the
/// generated picture's work (`ffxDispatchDescFrameGeneration`) through the context.
type GenerateCallback = unsafe extern "C" fn(params: *mut Header, user: *mut c_void) -> u32;

/// `ffxConfigureDescFrameGeneration`.
#[repr(C)]
struct ConfigureFrameGeneration {
    header: Header,
    swapchain: *mut c_void,
    present_callback: *const c_void,
    present_callback_user: *mut c_void,
    generate_callback: Option<GenerateCallback>,
    generate_callback_user: *mut c_void,
    enabled: bool,
    allow_async_workloads: bool,
    hudless_color: Resource,
    flags: u32,
    only_present_generated: bool,
    generation_rect: Rect,
    frame_id: u64,
}

/// `ffxDispatchDescFrameGenerationPrepareV2`.
#[repr(C)]
struct PrepareV2 {
    header: Header,
    frame_id: u64,
    flags: u32,
    command_list: *mut c_void,
    render_size: Dimensions,
    jitter_offset: Coords,
    motion_vector_scale: Coords,
    frame_time_delta: f32,
    reset: bool,
    camera_near: f32,
    camera_far: f32,
    camera_fov_angle_vertical: f32,
    view_space_to_meters_factor: f32,
    depth: Resource,
    motion_vectors: Resource,
    camera_position: [f32; 3],
    camera_up: [f32; 3],
    camera_right: [f32; 3],
    camera_forward: [f32; 3],
}

type CreateContext = unsafe extern "C" fn(context: *mut *mut c_void, desc: *mut Header, mem: *const c_void) -> u32;
type DestroyContext = unsafe extern "C" fn(context: *mut *mut c_void, mem: *const c_void) -> u32;
type Configure = unsafe extern "C" fn(context: *mut *mut c_void, desc: *const Header) -> u32;
type Query = unsafe extern "C" fn(context: *mut *mut c_void, desc: *mut Header) -> u32;
type Dispatch = unsafe extern "C" fn(context: *mut *mut c_void, desc: *const Header) -> u32;

/// FidelityFX's format for a Vulkan one, among those the game hands it (the pictures, the
/// window's).
fn surface_format(format: vk::Format) -> Option<u32> {
    Some(match format {
        vk::Format::R16G16B16A16_SFLOAT => 4,
        vk::Format::R8G8B8A8_UNORM => 10,
        vk::Format::B8G8R8A8_UNORM => 14,
        vk::Format::A2B10G10R10_UNORM_PACK32 => 17,
        vk::Format::R16G16_SFLOAT => 18,
        vk::Format::R8_UNORM => 25,
        vk::Format::R32_SFLOAT | vk::Format::D32_SFLOAT => 28,
        _ => return None,
    })
}

/// Frame generation can show pictures of this format: the window's 8-bit, HDR10 and scRGB ones
/// (not 10-bit with red last, which FidelityFX has no format for).
pub(crate) fn generates_for(format: vk::Format) -> bool {
    matches!(format, vk::Format::B8G8R8A8_UNORM | vk::Format::R8G8B8A8_UNORM | vk::Format::A2B10G10R10_UNORM_PACK32 | vk::Format::R16G16B16A16_SFLOAT)
}

/// An image FidelityFX is given: its handle, format and size, how it may be used and the
/// layout it is in (as FidelityFX's resource state).
#[derive(Clone, Copy)]
pub(crate) struct Image {
    pub image: vk::Image,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
}

impl Image {
    fn resource(self, usage: u32, state: u32) -> Result<Resource, String> {
        let format = surface_format(self.format).ok_or_else(|| format!("FSR takes no {:?} image", self.format))?;
        let depth = if self.format == vk::Format::D32_SFLOAT { USAGE_DEPTHTARGET } else { 0 };
        let description = ResourceDescription {
            kind: TYPE_TEXTURE2D,
            format,
            width: self.extent.width,
            height: self.extent.height,
            depth: 1,
            mip_count: 1,
            flags: 0,
            usage: usage | depth,
        };
        Ok(Resource { resource: self.image.as_raw() as *mut c_void, description, state })
    }
}

unsafe extern "C" fn message(kind: u32, text: *const super::WideChar) {
    let kind = if kind == 0 { "error" } else { "warning" };
    eprintln!("[render] FSR {kind}: {}", super::wide_text(text));
}

/// The FidelityFX loader, loaded.
pub(crate) struct Ffx {
    create: CreateContext,
    destroy: DestroyContext,
    configure: Configure,
    query: Query,
    dispatch: Dispatch,
    _library: Library,
}

impl Ffx {
    pub(crate) fn load(path: &std::path::Path) -> Result<Ffx, String> {
        let library = Library::open(path)?;
        unsafe {
            Ok(Ffx {
                create: library.function(c"ffxCreateContext")?,
                destroy: library.function(c"ffxDestroyContext")?,
                configure: library.function(c"ffxConfigure")?,
                query: library.function(c"ffxQuery")?,
                dispatch: library.function(c"ffxDispatch")?,
                _library: library,
            })
        }
    }

    /// An upscaler for pictures up to `max_render` drawn, shown at up to `max_upscale`; with
    /// `debug`, FidelityFX checks what it is given and says what it finds.
    pub(crate) fn upscaler(
        &self,
        instance: &ash::Instance,
        device: vk::Device,
        physical: vk::PhysicalDevice,
        max_render: vk::Extent2D,
        max_upscale: vk::Extent2D,
        debug: bool,
    ) -> Result<Context, String> {
        let mut backend = CreateBackendVk {
            header: Header::of(CREATE_BACKEND_VK),
            device: DeviceContext { device, physical, get_device_proc_addr: instance.fp_v1_0().get_device_proc_addr },
        };
        let mut version = CreateUpscaleVersion { header: Header::of(CREATE_UPSCALE_VERSION), version: UPSCALER_VERSION };
        version.header.next = &mut backend.header;
        // FSR 3.1 by name, where FidelityFX has several: left to itself it takes the newest the
        // card can run, which on recent Radeons is FSR 4, a network that takes a multiple of the time.
        let began = std::time::Instant::now();
        let versions = self.versions(&mut backend);
        let found = began.elapsed();
        let wanted = std::env::var("SB4_FSR").unwrap_or_else(|_| "3.".into());
        let mut chosen = OverrideVersion { header: Header::of(OVERRIDE_VERSION), version_id: 0 };
        if let Some((id, _)) = versions.iter().find(|(_, name)| name.starts_with(&wanted)) {
            chosen.version_id = *id;
            chosen.header.next = version.header.next;
            version.header.next = &mut chosen.header;
        }
        let mut create = CreateUpscale {
            header: Header::of(CREATE_UPSCALE),
            flags: ENABLE_NON_LINEAR_COLORSPACE | if debug { ENABLE_DEBUG_CHECKING } else { 0 },
            max_render_size: Dimensions { width: max_render.width, height: max_render.height },
            max_upscale_size: Dimensions { width: max_upscale.width, height: max_upscale.height },
            message: Some(message),
        };
        // SDK 1.1.4 (Linux's) has no upscaler version to ask for: its FSR 3.1 is the one it has.
        create.header.next = if cfg!(windows) { &mut version.header } else { version.header.next };
        let mut context: *mut c_void = std::ptr::null_mut();
        let code = unsafe { (self.create)(&mut context, &mut create.header, std::ptr::null()) };
        if code != RETURN_OK || context.is_null() {
            return Err(format!("FSR could not be started (FidelityFX code {code})"));
        }
        let mut context = Context { context: context as usize };
        // Which of its upscalers FidelityFX picked for this card.
        let mut provider = QueryProviderVersion { header: Header::of(QUERY_PROVIDER_VERSION), version_id: 0, version_name: std::ptr::null() };
        let code = unsafe { (self.query)(context.raw(), &mut provider.header) };
        if code == RETURN_OK && !provider.version_name.is_null() {
            let name = unsafe { std::ffi::CStr::from_ptr(provider.version_name) }.to_string_lossy();
            eprintln!(
                "[render] FSR: FidelityFX upscaler {name}, {}x{} drawn, {}x{} shown (versions asked in {} ms, made in {} ms)",
                max_render.width,
                max_render.height,
                max_upscale.width,
                max_upscale.height,
                found.as_millis(),
                (began.elapsed() - found).as_millis()
            );
        }
        // Development aid: `SB4_FSR_SET=<key>=<value>,...` sets its settings by number.
        for (key, value) in std::env::var("SB4_FSR_SET").iter().flat_map(|all| all.split(',')).filter_map(|one| one.split_once('=')) {
            if let (Ok(key), Ok(value)) = (key.trim().parse(), value.trim().parse()) {
                self.configure(&mut context, key, value);
            }
        }
        Ok(context)
    }

    /// Sets one of the upscaler's settings (a newer or older one than has it says no, and goes on
    /// as it is).
    fn configure(&self, context: &mut Context, key: u64, value: f32) {
        let desc = ConfigureUpscale { header: Header::of(CONFIGURE_UPSCALE), key, word: 0, value: (&value as *const f32).cast() };
        let code = unsafe { (self.configure)(context.raw(), &desc.header) };
        if code != RETURN_OK {
            eprintln!("[render] FSR: setting {key} to {value} was refused (FidelityFX code {code})");
        }
    }

    /// The upscalers FidelityFX has for the card `backend` names: their ids and names.
    fn versions(&self, backend: &mut CreateBackendVk) -> Vec<(u64, String)> {
        let mut count = 0u64;
        let mut query = QueryVersions {
            header: Header::of(QUERY_VERSIONS),
            create_kind: CREATE_UPSCALE,
            device: std::ptr::null_mut(),
            count: &mut count,
            ids: std::ptr::null_mut(),
            names: std::ptr::null_mut(),
        };
        query.header.next = &mut backend.header;
        if unsafe { (self.query)(std::ptr::null_mut(), &mut query.header) } != RETURN_OK || count == 0 {
            return Vec::new();
        }
        let (mut ids, mut names) = (vec![0u64; count as usize], vec![std::ptr::null(); count as usize]);
        (query.ids, query.names) = (ids.as_mut_ptr(), names.as_mut_ptr());
        if unsafe { (self.query)(std::ptr::null_mut(), &mut query.header) } != RETURN_OK {
            return Vec::new();
        }
        let name = |n: *const std::ffi::c_char| if n.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(n) }.to_string_lossy().into_owned() };
        let versions: Vec<(u64, String)> = ids.into_iter().zip(names.into_iter().map(name)).take(count as usize).collect();
        eprintln!("[render] FSR: FidelityFX has {}", versions.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", "));
        versions
    }

    /// Records the upscaling of one picture into `cmd`. The inputs are in
    /// `SHADER_READ_ONLY_OPTIMAL`, the output in `GENERAL`, and left so.
    pub(crate) fn dispatch(&self, context: &Context, cmd: vk::CommandBuffer, frame: &Frame) -> Result<(), String> {
        let read = |image: Image| image.resource(USAGE_READ_ONLY, STATE_PIXEL_COMPUTE_READ);
        let camera = frame.camera;
        let desc = DispatchUpscale {
            header: Header::of(DISPATCH_UPSCALE),
            command_list: cmd.as_raw() as *mut c_void,
            color: read(frame.color)?,
            depth: read(frame.depth)?,
            motion_vectors: read(frame.motion)?,
            exposure: match frame.exposure {
                Some(exposure) => read(exposure)?,
                None => Resource::none(),
            },
            reactive: read(frame.reactive)?,
            transparency_and_composition: Resource::none(),
            output: frame.output.resource(USAGE_UAV, STATE_UNORDERED_ACCESS)?,
            // Both as the game has them: the shift of every draw, and motion, in pixels.
            jitter_offset: Coords { x: frame.jitter[0], y: frame.jitter[1] },
            motion_vector_scale: Coords { x: 1.0, y: 1.0 },
            render_size: Dimensions { width: frame.render.width, height: frame.render.height },
            upscale_size: Dimensions { width: frame.output.extent.width, height: frame.output.extent.height },
            enable_sharpening: false,
            sharpness: 0.0,
            frame_time_delta: frame.frame_time.max(1.0),
            pre_exposure: 1.0,
            reset: frame.reset,
            camera_near: camera.near,
            camera_far: camera.far,
            camera_fov_angle_vertical: camera.fov_y,
            // The game's units are about a centimetre.
            view_space_to_meters_factor: 0.01,
            flags: FLAG_NON_LINEAR_COLOR_SRGB,
        };
        let mut handle = context.context as *mut c_void;
        let code = unsafe { (self.dispatch)(&mut handle, &desc.header) };
        if code != RETURN_OK {
            return Err(format!("FSR could not upscale (FidelityFX code {code})"));
        }
        Ok(())
    }

    /// Lets go of `context`, with the GPU done with it.
    pub(crate) fn destroy(&self, mut context: Context) {
        let code = unsafe { (self.destroy)(context.raw(), std::ptr::null()) };
        if code != RETURN_OK {
            eprintln!("[render] FidelityFX could not let go of a context (code {code})");
        }
    }

    /// Frame generation's swapchain in place of `old` (destroyed, if there is one), made as
    /// `info` says, presenting from `queues`: its context, the stand-in swapchain handle and the
    /// functions to call it through.
    pub(crate) fn frame_generation_swapchain(
        &self,
        device: vk::Device,
        physical: vk::PhysicalDevice,
        info: &vk::SwapchainCreateInfoKHR<'_>,
        old: vk::SwapchainKHR,
        queues: &Queues,
    ) -> Result<(Context, vk::SwapchainKHR, Replacements), String> {
        let mut swapchain = old;
        let mut version = Version { header: Header::of(CREATE_FGSWAPCHAIN_VERSION_VK), version: FGSWAPCHAIN_VK_VERSION };
        // (The structure is copied as it is; `old_swapchain` must be `old` or none.)
        let create_info: vk::SwapchainCreateInfoKHR<'static> = unsafe { std::mem::transmute_copy(info) };
        let mut create = CreateFgSwapchainVk {
            header: Header::of(CREATE_FGSWAPCHAIN_VK),
            physical,
            device,
            swapchain: &mut swapchain,
            allocator: std::ptr::null(),
            create_info: vk::SwapchainCreateInfoKHR { old_swapchain: old, ..create_info },
            game_queue: QueueInfo::of(Some(queues.game)),
            async_compute_queue: QueueInfo::of(queues.compute),
            present_queue: QueueInfo::of(Some(queues.present)),
            image_acquire_queue: QueueInfo::of(Some(queues.acquire)),
        };
        create.header.next = &mut version.header;
        let mut context: *mut c_void = std::ptr::null_mut();
        let code = unsafe { (self.create)(&mut context, &mut create.header, std::ptr::null()) };
        if code != RETURN_OK || context.is_null() || swapchain == vk::SwapchainKHR::null() {
            // (A context made with no swapchain to it is let go of: each try anew, at a resize or
            // a change of VSync, would have kept another, with its threads.)
            if code == RETURN_OK && !context.is_null() {
                self.destroy(Context { context: context as usize });
            }
            return Err(format!("FSR frame generation's swapchain could not be made (FidelityFX code {code})"));
        }
        let mut context = Context { context: context as usize };
        let mut query = QueryReplacements {
            header: Header::of(QUERY_FGSWAPCHAIN_FUNCTIONS_VK),
            create_swapchain: None,
            destroy_swapchain: None,
            get_swapchain_images: None,
            acquire_next_image: None,
            queue_present: None,
            set_hdr_metadata: None,
            last_present_count: None,
        };
        let code = unsafe { (self.query)(context.raw(), &mut query.header) };
        let functions = match query {
            QueryReplacements {
                create_swapchain: Some(create_swapchain),
                destroy_swapchain: Some(destroy_swapchain),
                get_swapchain_images: Some(get_swapchain_images),
                acquire_next_image: Some(acquire_next_image),
                queue_present: Some(queue_present),
                set_hdr_metadata: Some(set_hdr_metadata),
                last_present_count: shown,
                ..
            } if code == RETURN_OK => Replacements {
                create_swapchain,
                destroy_swapchain,
                get_swapchain_images,
                acquire_next_image,
                queue_present,
                set_hdr_metadata,
                shown,
            },
            _ => {
                // Nothing to call it through: let go of what was made.
                self.destroy(context);
                return Err(format!("FSR frame generation's swapchain gave no functions to use it by (FidelityFX code {code})"));
            }
        };
        Ok((context, swapchain, functions))
    }

    /// Frame generation's swapchain made again in place, as `info` says (a new size, vsync).
    pub(crate) fn remake_swapchain(&self, functions: &Replacements, device: vk::Device, swapchain: vk::SwapchainKHR, info: &vk::SwapchainCreateInfoKHR<'_>) -> Result<(), String> {
        let mut same = swapchain;
        // (Its old swapchain is itself, which it knows.)
        let info = vk::SwapchainCreateInfoKHR { old_swapchain: vk::SwapchainKHR::null(), ..*info };
        let made = unsafe { (functions.create_swapchain)(device, &info, std::ptr::null(), &mut same, swapchain.as_raw() as *mut c_void) };
        match made {
            vk::Result::SUCCESS => Ok(()),
            e => Err(format!("FSR frame generation's swapchain could not be made again: {e}")),
        }
    }

    /// Waits until frame generation's swapchain has shown all it was given.
    pub(crate) fn wait_for_presents(&self, context: &Context) {
        self.wait_for_presents_of(context.id());
    }

    /// [`Ffx::wait_for_presents`] for the context known by `id` ([`Context::id`]).
    pub(crate) fn wait_for_presents_of(&self, id: usize) {
        let wait = Header::of(DISPATCH_FGSWAPCHAIN_WAIT_FOR_PRESENTS_VK);
        let mut handle = id as *mut c_void;
        unsafe { (self.dispatch)(&mut handle, &wait) };
    }

    /// Lets go of frame generation's swapchain: its context first, then the swapchain, with the
    /// GPU done with both (and its presents waited for).
    pub(crate) fn destroy_swapchain(&self, context: Context, functions: &Replacements, device: vk::Device, swapchain: vk::SwapchainKHR) {
        self.wait_for_presents(&context);
        self.destroy(context);
        unsafe { (functions.destroy_swapchain)(device, swapchain, std::ptr::null(), std::ptr::null_mut()) };
    }

    /// Frame generation for pictures shown at `display` in `format` (`hdr`: an HDR signal),
    /// drawn at up to `max_render`; with `debug`, FidelityFX checks what it is given and says.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn frame_generation(
        &self,
        instance: &ash::Instance,
        device: vk::Device,
        physical: vk::PhysicalDevice,
        display: vk::Extent2D,
        max_render: vk::Extent2D,
        format: vk::Format,
        hdr: bool,
        debug: bool,
    ) -> Result<Context, String> {
        let back_buffer_format = surface_format(format).filter(|_| generates_for(format)).ok_or_else(|| format!("FSR frame generation takes no {format:?} pictures"))?;
        let mut backend = CreateBackendVk {
            header: Header::of(CREATE_BACKEND_VK),
            device: DeviceContext { device, physical, get_device_proc_addr: instance.fp_v1_0().get_device_proc_addr },
        };
        let mut version = Version { header: Header::of(CREATE_FRAMEGENERATION_VERSION), version: FRAMEGENERATION_VERSION };
        version.header.next = &mut backend.header;
        let mut create = CreateFrameGeneration {
            header: Header::of(CREATE_FRAMEGENERATION),
            flags: if hdr { FG_ENABLE_HIGH_DYNAMIC_RANGE } else { 0 } | if debug { FG_ENABLE_DEBUG_CHECKING } else { 0 },
            display_size: Dimensions { width: display.width, height: display.height },
            max_render_size: Dimensions { width: max_render.width, height: max_render.height },
            back_buffer_format,
        };
        create.header.next = &mut version.header;
        let mut context: *mut c_void = std::ptr::null_mut();
        let code = unsafe { (self.create)(&mut context, &mut create.header, std::ptr::null()) };
        if code != RETURN_OK || context.is_null() {
            return Err(format!("FSR frame generation could not be started (FidelityFX code {code})"));
        }
        let mut context = Context { context: context as usize };
        let mut provider = QueryProviderVersion { header: Header::of(QUERY_PROVIDER_VERSION), version_id: 0, version_name: std::ptr::null() };
        let code = unsafe { (self.query)(context.raw(), &mut provider.header) };
        if code == RETURN_OK && !provider.version_name.is_null() {
            let name = unsafe { std::ffi::CStr::from_ptr(provider.version_name) }.to_string_lossy();
            eprintln!("[render] FSR frame generation {name}, {}x{} shown", display.width, display.height);
        }
        Ok(context)
    }

    /// Readies the picture being drawn for frame generation: what the swapchain is to do as it
    /// presents it (configured), and its depth and motion taken in (recorded into `cmd`, the
    /// inputs in `SHADER_READ_ONLY_OPTIMAL`). `generator` must stay where it is until the
    /// swapchain is told otherwise.
    pub(crate) fn prepare(&self, context: &Context, generator: &Generator, swapchain: vk::SwapchainKHR, cmd: vk::CommandBuffer, frame: &FgFrame) -> Result<(), String> {
        let read = |image: Image| image.resource(USAGE_READ_ONLY, STATE_PIXEL_COMPUTE_READ);
        let (x, y, width, height) = frame.rect;
        let configure = ConfigureFrameGeneration {
            header: Header::of(CONFIGURE_FRAMEGENERATION),
            swapchain: swapchain.as_raw() as *mut c_void,
            present_callback: std::ptr::null(),
            present_callback_user: std::ptr::null_mut(),
            generate_callback: Some(generate),
            generate_callback_user: generator as *const Generator as *mut c_void,
            enabled: frame.enabled,
            allow_async_workloads: false,
            hudless_color: frame.hudless.map(read).transpose()?.unwrap_or(Resource::none()),
            flags: 0,
            only_present_generated: false,
            generation_rect: Rect { left: x, top: y, width, height },
            frame_id: frame.frame_id,
        };
        let mut handle = context.context as *mut c_void;
        let code = unsafe { (self.configure)(&mut handle, &configure.header) };
        if code != RETURN_OK {
            return Err(format!("FSR frame generation could not be set up (FidelityFX code {code})"));
        }
        let camera = frame.camera;
        let prepare = PrepareV2 {
            header: Header::of(DISPATCH_FRAMEGENERATION_PREPARE_V2),
            frame_id: frame.frame_id,
            flags: 0,
            command_list: cmd.as_raw() as *mut c_void,
            render_size: Dimensions { width: frame.render.width, height: frame.render.height },
            // As the upscaler is given them: the shift of every draw, and motion, in pixels.
            jitter_offset: Coords { x: frame.jitter[0], y: frame.jitter[1] },
            motion_vector_scale: Coords { x: 1.0, y: 1.0 },
            frame_time_delta: frame.frame_time.max(1.0),
            reset: frame.reset,
            camera_near: camera.near,
            camera_far: camera.far,
            camera_fov_angle_vertical: camera.fov_y,
            view_space_to_meters_factor: 0.01,
            depth: read(frame.depth)?,
            motion_vectors: read(frame.motion)?,
            // The game's draws carry no world: the camera as it sees itself. (Used only by
            // AMD's machine-learnt frame generation, not FSR 3's.)
            camera_position: [0.0; 3],
            camera_up: [0.0, 1.0, 0.0],
            camera_right: [1.0, 0.0, 0.0],
            camera_forward: [0.0, 0.0, -1.0],
        };
        let code = unsafe { (self.dispatch)(&mut handle, &prepare.header) };
        if code != RETURN_OK {
            return Err(format!("FSR frame generation could not take the picture in (FidelityFX code {code})"));
        }
        Ok(())
    }

    /// Tells the swapchain to present only the pictures drawn, with no frame generation (before
    /// its context is let go).
    pub(crate) fn stop_generating(&self, context: &Context, swapchain: vk::SwapchainKHR, frame_id: u64) {
        let configure = ConfigureFrameGeneration {
            header: Header::of(CONFIGURE_FRAMEGENERATION),
            swapchain: swapchain.as_raw() as *mut c_void,
            present_callback: std::ptr::null(),
            present_callback_user: std::ptr::null_mut(),
            generate_callback: None,
            generate_callback_user: std::ptr::null_mut(),
            enabled: false,
            allow_async_workloads: false,
            hudless_color: Resource::none(),
            flags: 0,
            only_present_generated: false,
            generation_rect: Rect::default(),
            frame_id,
        };
        let mut handle = context.context as *mut c_void;
        unsafe { (self.configure)(&mut handle, &configure.header) };
    }
}

/// What the swapchain's call to make a generated picture goes to: the frame generation context
/// and the loader's dispatch.
pub(crate) struct Generator {
    dispatch: Dispatch,
    context: usize,
}

impl Generator {
    pub(crate) fn new(ffx: &Ffx, context: &Context) -> Generator {
        Generator { dispatch: ffx.dispatch, context: context.context }
    }
}

/// The swapchain's call, from the thread presenting, to record a generated picture's work.
unsafe extern "C" fn generate(params: *mut Header, user: *mut c_void) -> u32 {
    let Some(generator) = (unsafe { (user as *const Generator).as_ref() }) else { return 1 };
    let mut handle = generator.context as *mut c_void;
    unsafe { (generator.dispatch)(&mut handle, params) }
}

/// The queues frame generation's swapchain uses, each with its family: the game's (where it
/// presents), one to present from, one to take the window's images with, and one for
/// compute work beside the game's, if any. All different queues.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Queues {
    pub game: (u32, vk::Queue),
    pub present: (u32, vk::Queue),
    pub acquire: (u32, vk::Queue),
    pub compute: Option<(u32, vk::Queue)>,
}

/// One picture's inputs to frame generation, and its facts.
pub(crate) struct FgFrame {
    /// The size drawn, from the inputs' top left corner (they may be larger).
    pub render: vk::Extent2D,
    pub depth: Image,
    pub motion: Image,
    /// What the window will show, without the interface: the generated picture has that as it is
    /// and not as the world moves under it. In the window's own format and size.
    pub hudless: Option<Image>,
    pub jitter: [f32; 2],
    /// Milliseconds since the picture before.
    pub frame_time: f32,
    pub reset: bool,
    pub camera: crate::upscale::Camera,
    /// Where on the window the picture is (left, top, width, height): the rest is bars.
    pub rect: (i32, i32, i32, i32),
    /// Pictures are generated (else only the game's are shown).
    pub enabled: bool,
    /// One more for each picture: a gap starts frame generation over.
    pub frame_id: u64,
}

/// An FSR upscaler of one size.
pub(crate) struct Context {
    context: usize,
}

impl Context {
    /// What the context is known by, to wait for its presents where it is not at hand.
    pub(crate) fn id(&self) -> usize {
        self.context
    }

    fn raw(&mut self) -> *mut *mut c_void {
        &mut self.context as *mut usize as *mut *mut c_void
    }
}

/// One picture's inputs and output, and its facts.
pub(crate) struct Frame {
    /// The size of the picture drawn, from the inputs' top left corner (they may be larger).
    pub render: vk::Extent2D,
    pub color: Image,
    /// A 1x1 exposure, if given.
    pub exposure: Option<Image>,
    pub depth: Image,
    pub motion: Image,
    pub reactive: Image,
    pub output: Image,
    pub jitter: [f32; 2],
    pub frame_time: f32,
    pub reset: bool,
    pub camera: crate::upscale::Camera,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The structures FidelityFX reads are laid out as its headers lay them out (x64).
    #[test]
    fn the_structures_are_laid_out_as_the_headers_say() {
        assert_eq!(size_of::<Header>(), 16);
        assert_eq!(size_of::<Resource>(), 48);
        assert_eq!(std::mem::offset_of!(DispatchUpscale, color), 24);
        assert_eq!(std::mem::offset_of!(DispatchUpscale, output), 24 + 6 * 48);
        assert_eq!(std::mem::offset_of!(DispatchUpscale, jitter_offset), 360);
        assert_eq!(std::mem::offset_of!(DispatchUpscale, enable_sharpening), 392);
        assert_eq!(std::mem::offset_of!(DispatchUpscale, sharpness), 396);
        assert_eq!(std::mem::offset_of!(DispatchUpscale, reset), 408);
        assert_eq!(std::mem::offset_of!(DispatchUpscale, camera_near), 412);
        assert_eq!(std::mem::offset_of!(DispatchUpscale, flags), 428);
        assert_eq!(size_of::<DispatchUpscale>(), 432);
        assert_eq!(size_of::<CreateUpscale>(), 16 + 4 + 8 + 8 + 4 + 8);
        assert_eq!(std::mem::offset_of!(CreateUpscale, message), 40);
        assert_eq!(size_of::<CreateBackendVk>(), 16 + 24);
        // `FFX_API_MAKE_BACKEND_SUB_ID(FFX_API_BACKEND_ID_VK, 0x03)` and the effect's sub-ids
        // (SDK 1.1.4, Linux's, numbers the backend 0x03 alone).
        #[cfg(windows)]
        assert_eq!(CREATE_BACKEND_VK, (0x0100_0000 & 0xff00_0000) | (0x03 & !0xff00_0000));
        #[cfg(not(windows))]
        assert_eq!(CREATE_BACKEND_VK, 0x03);
        assert_eq!(DISPATCH_UPSCALE, (0x0001_0000 & 0x00ff_0000) | (0x01 & !0x00ff_0000));
    }

    /// Frame generation's structures, laid out as `ffx_framegeneration.h` and
    /// `vk/ffx_api_framegeneration_vk.h` lay them out (x64).
    #[test]
    fn frame_generations_structures_are_laid_out_as_the_headers_say() {
        assert_eq!(size_of::<QueueInfo>(), 24);
        assert_eq!(size_of::<vk::SwapchainCreateInfoKHR<'static>>(), 104);
        assert_eq!(std::mem::offset_of!(CreateFgSwapchainVk, swapchain), 32);
        assert_eq!(std::mem::offset_of!(CreateFgSwapchainVk, create_info), 48);
        assert_eq!(std::mem::offset_of!(CreateFgSwapchainVk, game_queue), 152);
        assert_eq!(std::mem::offset_of!(CreateFgSwapchainVk, image_acquire_queue), 224);
        assert_eq!(size_of::<CreateFgSwapchainVk>(), 248);
        assert_eq!(size_of::<Version>(), 24);
        assert_eq!(size_of::<QueryReplacements>(), 16 + 7 * 8);
        assert_eq!(size_of::<CreateFrameGeneration>(), 40);
        assert_eq!(std::mem::offset_of!(CreateFrameGeneration, back_buffer_format), 36);
        assert_eq!(std::mem::offset_of!(ConfigureFrameGeneration, enabled), 56);
        assert_eq!(std::mem::offset_of!(ConfigureFrameGeneration, allow_async_workloads), 57);
        assert_eq!(std::mem::offset_of!(ConfigureFrameGeneration, hudless_color), 64);
        assert_eq!(std::mem::offset_of!(ConfigureFrameGeneration, flags), 112);
        assert_eq!(std::mem::offset_of!(ConfigureFrameGeneration, only_present_generated), 116);
        assert_eq!(std::mem::offset_of!(ConfigureFrameGeneration, generation_rect), 120);
        assert_eq!(std::mem::offset_of!(ConfigureFrameGeneration, frame_id), 136);
        assert_eq!(size_of::<ConfigureFrameGeneration>(), 144);
        assert_eq!(std::mem::offset_of!(PrepareV2, frame_id), 16);
        assert_eq!(std::mem::offset_of!(PrepareV2, command_list), 32);
        assert_eq!(std::mem::offset_of!(PrepareV2, render_size), 40);
        assert_eq!(std::mem::offset_of!(PrepareV2, frame_time_delta), 64);
        assert_eq!(std::mem::offset_of!(PrepareV2, reset), 68);
        assert_eq!(std::mem::offset_of!(PrepareV2, camera_near), 72);
        assert_eq!(std::mem::offset_of!(PrepareV2, view_space_to_meters_factor), 84);
        assert_eq!(std::mem::offset_of!(PrepareV2, depth), 88);
        assert_eq!(std::mem::offset_of!(PrepareV2, motion_vectors), 136);
        assert_eq!(std::mem::offset_of!(PrepareV2, camera_position), 184);
        assert_eq!(std::mem::offset_of!(PrepareV2, camera_forward), 220);
        assert_eq!(size_of::<PrepareV2>(), 232);
        // `FFX_API_MAKE_EFFECT_SUB_ID` of the two effects.
        let sub = |effect: u64, n: u64| (effect & 0x00ff_0000) | (n & !0x00ff_0000);
        assert_eq!(CREATE_FRAMEGENERATION, sub(0x0002_0000, 0x01));
        assert_eq!(DISPATCH_FRAMEGENERATION_PREPARE_V2, sub(0x0002_0000, 0x0c));
        assert_eq!(CREATE_FGSWAPCHAIN_VERSION_VK, sub(0x0004_0000, 0x0a));
        assert_eq!(FRAMEGENERATION_VERSION, (4 << 22) | (0 << 12) | 2);
        // The window's formats it takes.
        assert!(generates_for(vk::Format::B8G8R8A8_UNORM) && generates_for(vk::Format::A2B10G10R10_UNORM_PACK32));
        assert!(!generates_for(vk::Format::A2R10G10B10_UNORM_PACK32));
    }
}
