use winit::event::{ElementState, Event, KeyboardInput, VirtualKeyCode, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::Window;

use ash::{vk, Entry, Instance};

use std::ffi::{c_void, CString};
use std::ptr;

use crate::utility::{debug::*, info::*, platform::*};

pub struct SurfaceState {
    surface_loader: ash::extensions::khr::Surface,
    surface: vk::SurfaceKHR,
}
pub struct QueueFamilyIndex {
    graphics_family: u32,
    present_family: u32,
}

pub struct SwapChainStuff {
    swapchain_loader: ash::extensions::khr::Swapchain,
    swapchain: vk::SwapchainKHR,
    swapchain_images: Vec<vk::Image>,
    swapchain_format: vk::Format,
    swapchain_extent: vk::Extent2D,
}

pub struct SwapChainSupportDetail {
    capabilities: vk::SurfaceCapabilitiesKHR,
    formats: Vec<vk::SurfaceFormatKHR>,
    present_modes: Vec<vk::PresentModeKHR>,
}

pub struct VulkanState {
    entry: Entry,
    instance: Instance,
    debug_utils: ash::extensions::ext::DebugUtils,
    debug_messenger: vk::DebugUtilsMessengerEXT,
    physical_device: vk::PhysicalDevice,
    device: ash::Device,
    graphics_queue: vk::Queue,
    present_queue: vk::Queue,

    surface_state: SurfaceState,
}

impl VulkanState {
    pub fn new(window: &Window) -> VulkanState {
        let entry = Entry::linked();
        let instance = create_instance(&entry);
        let (debug_utils, debug_messenger) = setup_debug_utils(&entry, &instance);
        let pd = pick_physical_device(&instance);
        let surface_state = create_surface(&entry, &instance, window);
        let (device, queue_family_index) = create_logical_device(
            &instance,
            pd,
            &surface_state,
        );
        let graphics_queue = unsafe {device.get_device_queue(queue_family_index.graphics_family, 0)};
        let present_queue = unsafe {device.get_device_queue(queue_family_index.present_family, 0)};

        VulkanState {
            entry,
            instance,
            debug_utils,
            debug_messenger,
            physical_device: pd,
            device,
            graphics_queue,
            present_queue,

            surface_state,
        }
    }

    pub fn shut(self) {
        unsafe {
            self.surface_state.surface_loader.destroy_surface(self.surface_state.surface, None);
            self.device.destroy_device(None);
            if VALIDATION.is_enabled {
                self.debug_utils
                    .destroy_debug_utils_messenger(self.debug_messenger, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

pub fn create_instance(entry: &ash::Entry) -> ash::Instance {
    if VALIDATION.is_enabled && check_validation_layer_support(entry) == false {
        panic!("Validation layers requested, but not available!");
    }

    let app_name = CString::new(WINDOW_TITLE).unwrap();
    let engine_name = CString::new("Vulkan Engine").unwrap();
    let app_info = vk::ApplicationInfo {
        p_application_name: app_name.as_ptr(),
        s_type: vk::StructureType::APPLICATION_INFO,
        p_next: ptr::null(),
        application_version: APPLICATION_VERSION,
        p_engine_name: engine_name.as_ptr(),
        engine_version: ENGINE_VERSION,
        api_version: API_VERSION, // set api_version to vk_make_version!(2, 0, 92) to test if the p_next field in vk::InstanceCreateInfo works.
    };

    // This create info used to debug issues in vk::createInstance and vk::destroyInstance.
    let debug_utils_create_info = populate_debug_messenger_create_info();

    // VK_EXT debug utils has been requested here.
    let extension_names = crate::utility::platform::required_extension_names();

    let requred_validation_layer_raw_names: Vec<CString> = VALIDATION
        .required_validation_layers
        .iter()
        .map(|layer_name| CString::new(*layer_name).unwrap())
        .collect();
    let enable_layer_names: Vec<*const i8> = requred_validation_layer_raw_names
        .iter()
        .map(|layer_name| layer_name.as_ptr())
        .collect();

    let create_info = vk::InstanceCreateInfo {
        s_type: vk::StructureType::INSTANCE_CREATE_INFO,
        p_next: if VALIDATION.is_enabled {
            &debug_utils_create_info as *const vk::DebugUtilsMessengerCreateInfoEXT as *const c_void
        } else {
            ptr::null()
        },
        flags: vk::InstanceCreateFlags::empty(),
        p_application_info: &app_info,
        pp_enabled_layer_names: if VALIDATION.is_enabled {
            enable_layer_names.as_ptr()
        } else {
            ptr::null()
        },
        enabled_layer_count: if VALIDATION.is_enabled {
            enable_layer_names.len()
        } else {
            0
        } as u32,
        pp_enabled_extension_names: extension_names.as_ptr(),
        enabled_extension_count: extension_names.len() as u32,
    };

    let instance: ash::Instance = unsafe {
        entry
            .create_instance(&create_info, None)
            .expect("Failed to create Instance!")
    };

    instance
}

pub fn check_validation_layer_support(entry: &Entry) -> bool {
    let layer_properties = entry
        .enumerate_instance_layer_properties()
        .expect("Failed to enumerate Instance Layers Properties!");

    if layer_properties.len() <= 0 {
        eprintln!("No available layers.");
        return false;
    }
    println!("Instance Available Layers: ");
    for layer in layer_properties.iter() {
        let layer_name = crate::utility::tools::vk_to_string(&layer.layer_name);
        println!("\t{}", layer_name);
    }

    return true;
}

pub fn pick_physical_device(instance: &Instance) -> vk::PhysicalDevice {
    let pds = unsafe {
        instance
            .enumerate_physical_devices()
            .expect("Failed to enumerate Physical Devices!")
    };

    for &pd in pds.iter() {
        dump_physical_device_info(instance, pd);
    }

    pds[0]
}

pub fn create_logical_device(
    instance: &ash::Instance,
    physical_device: vk::PhysicalDevice,
    surface_state: &SurfaceState,
) -> (ash::Device, QueueFamilyIndex) {
    let queue_family = find_queue_family(instance, physical_device, surface_state)
        .expect("No sutable queue family found");

        use std::collections::HashSet;
        let mut unique_queue_families = HashSet::new();
        unique_queue_families.insert(queue_family.graphics_family);
        unique_queue_families.insert(queue_family.present_family);

        let queue_priorities = [1.0_f32];
        let mut queue_create_infos = vec![];
        for &queue_family in unique_queue_families.iter() {
            let queue_create_info = vk::DeviceQueueCreateInfo {
                s_type: vk::StructureType::DEVICE_QUEUE_CREATE_INFO,
                p_next: ptr::null(),
                flags: vk::DeviceQueueCreateFlags::empty(),
                queue_family_index: queue_family,
                p_queue_priorities: queue_priorities.as_ptr(),
                queue_count: queue_priorities.len() as u32,
            };
            queue_create_infos.push(queue_create_info);
        }

    let physical_device_features = vk::PhysicalDeviceFeatures {
        ..Default::default() // default just enable no feature.
    };

    let device_create_info = vk::DeviceCreateInfo {
        s_type: vk::StructureType::DEVICE_CREATE_INFO,
        p_next: ptr::null(),
        flags: vk::DeviceCreateFlags::empty(),
        queue_create_info_count: queue_create_infos.len() as u32,
        p_queue_create_infos: queue_create_infos.as_ptr(),
        enabled_extension_count: 0,
        pp_enabled_extension_names: ptr::null(),
        p_enabled_features: &physical_device_features,
        ..Default::default()
    };

    let device: ash::Device = unsafe {
        instance
            .create_device(physical_device, &device_create_info, None)
            .expect("Failed to create logical Device!")
    };

    (device, queue_family)
}


pub fn find_queue_family(
    instance: &ash::Instance,
    physical_device: vk::PhysicalDevice,
    surface_state: &SurfaceState,
) -> Result<QueueFamilyIndex, ()> {
    let queue_families =
        unsafe { instance.get_physical_device_queue_family_properties(physical_device) };

    let mut graphics_family = None;
    let mut present_family = None;
    for i in 0..queue_families.len() {
        let qf = queue_families[i];

        let is_present_supported = unsafe {
            surface_state
                .surface_loader
                .get_physical_device_surface_support(
                    physical_device,
                    i as u32,
                    surface_state.surface,
                )
                .unwrap()
        };
        // println!("{}",is_present_supported); // @debug

        if graphics_family.is_none()
            && qf.queue_count > 0
            && qf.queue_flags.contains(vk::QueueFlags::GRAPHICS)
        {
            graphics_family = Some(i as u32);
        }

        if present_family.is_none() && qf.queue_count > 0 && is_present_supported {
            present_family = Some(i as u32);
        }

        if graphics_family.is_some() && present_family.is_some() {
            return Ok(QueueFamilyIndex {
                graphics_family: graphics_family.unwrap(),
                present_family: present_family.unwrap(),
            });
        }
    }
    Err(())
}

pub fn init_window(event_loop: &EventLoop<()>) -> Window {
    winit::window::WindowBuilder::new()
        .with_title(WINDOW_TITLE)
        .with_inner_size(winit::dpi::LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .with_resizable(false)
        .build(event_loop)
        .expect("Failed to create window.")
}

pub fn create_surface(
    entry: &ash::Entry,
    instance: &ash::Instance,
    window: &winit::window::Window,
) -> SurfaceState {
    let surface = unsafe {
        crate::utility::platform::create_surface(entry, instance, window)
            .expect("Failed to create surface.")
    };
    let surface_loader = ash::extensions::khr::Surface::new(entry, instance);

    SurfaceState {
        surface_loader,
        surface,
    }
}