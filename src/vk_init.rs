use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::Window;

use ash::{vk, Entry, Instance};

use std::ffi::{c_void, CString};
use std::ptr;

use crate::render::{create_command_pool, create_frame_state_soa, FrameState, FrameStateVec};
use crate::utility::tools::str_to_char_array;
use crate::utility::{debug::*, info::*, platform::*};

use crate::buffer::*;
use crate::pipeline::*;
use crate::render::*;
use crate::swapchain::*;

pub struct SurfaceState {
    pub surface_loader: ash::extensions::khr::Surface,
    pub surface: vk::SurfaceKHR,
}
pub struct QueueFamilyIndex {
    pub graphics_family: u32,
    pub present_family: u32,
}

pub struct VulkanState {
    pub entry: Entry,
    pub instance: Instance,
    pub debug_utils: ash::extensions::ext::DebugUtils,
    pub debug_messenger: vk::DebugUtilsMessengerEXT,

    pub physical_device: vk::PhysicalDevice,
    pub device_memory_properties: vk::PhysicalDeviceMemoryProperties,
    pub device: ash::Device,

    pub queue_family_index: QueueFamilyIndex,
    pub graphics_queue: vk::Queue,
    pub present_queue: vk::Queue,

    pub surface: SurfaceState,
    pub swapchain: SwapChainState,
    pub swapchain_image_views: Vec<vk::ImageView>,
    pub swapchain_framebuffers: Vec<vk::Framebuffer>,

    pub render_pass: vk::RenderPass,
    pub descriptor_pool: vk::DescriptorPool,
    pub ubo_layout: vk::DescriptorSetLayout,
    pub pipeline_layout: vk::PipelineLayout,
    pub graphics_pipeline: vk::Pipeline,

    pub command_pool: vk::CommandPool,
    pub frames: FrameStateVec,
    pub current_frame: usize,

    pub is_window_resized: bool,

    pub vertex_buffer: vk::Buffer,
    pub vertex_buffer_memory: vk::DeviceMemory,
    pub index_buffer: vk::Buffer,
    pub index_buffer_memory: vk::DeviceMemory,
}

impl VulkanState {
    pub fn new(window: &Window) -> VulkanState {
        let entry = Entry::linked();
        let instance = create_instance(&entry);
        let (debug_utils, debug_messenger) = setup_debug_utils(&entry, &instance);
        let physical_device = pick_physical_device(&instance);
        let surface = create_surface(&entry, &instance, window);
        let (device, queue_family_index) =
            create_logical_device(&instance, physical_device, &surface);
        let graphics_queue =
            unsafe { device.get_device_queue(queue_family_index.graphics_family, 0) };
        let present_queue =
            unsafe { device.get_device_queue(queue_family_index.present_family, 0) };
        let swapchain = create_swapchain(
            &instance,
            &device,
            physical_device,
            &surface,
            &queue_family_index,
        );
        let swapchain_image_views = create_image_views(
            &device,
            swapchain.swapchain_format,
            &swapchain.swapchain_images,
        );

        let render_pass = create_render_pass(&device, swapchain.swapchain_format);
        let (graphics_pipeline, pipeline_layout, ubo_layout) =
            create_graphics_pipeline(&device, render_pass, swapchain.swapchain_extent);

        let framebuffers = create_framebuffers(
            &device,
            render_pass,
            &swapchain_image_views,
            &swapchain.swapchain_extent,
        );

        let command_pool = create_command_pool(&device, &queue_family_index);

        let device_memory_properties =
            unsafe { instance.get_physical_device_memory_properties(physical_device) };

        let (vertex_buffer, vertex_buffer_memory) = create_vertex_buffer(
            &device,
            &device_memory_properties,
            command_pool,
            graphics_queue,
        );
        let (index_buffer, index_buffer_memory) = create_index_buffer(
            &device,
            &device_memory_properties,
            command_pool,
            graphics_queue,
        );

        let descriptor_pool = create_descriptor_pool(&device, FrameState::MAX_FRAMES_IN_FLIGHT);
        let frames = create_frame_state_soa(
            &device,
            &device_memory_properties,
            descriptor_pool,
            ubo_layout,
            command_pool,
            &framebuffers,
            graphics_pipeline,
            pipeline_layout,
            render_pass,
            swapchain.swapchain_extent,
            vertex_buffer,
            index_buffer,
        );

        VulkanState {
            entry,
            instance,
            debug_utils,
            debug_messenger,

            physical_device,
            device_memory_properties,
            device,

            queue_family_index,
            graphics_queue,
            present_queue,

            surface,
            swapchain,
            swapchain_image_views,
            swapchain_framebuffers: framebuffers,

            render_pass,
            descriptor_pool,
            ubo_layout,
            pipeline_layout,
            graphics_pipeline,

            command_pool,
            frames,
            current_frame: 0,

            is_window_resized: false,

            vertex_buffer,
            vertex_buffer_memory,
            index_buffer,
            index_buffer_memory,
        }
    }

    pub fn shut(&self) {
        unsafe {
            self.device.device_wait_idle().unwrap();
            for frame in self.frames.iter() {
                self.device
                    .destroy_semaphore(*frame.image_available_semaphore, None);
                self.device
                    .destroy_semaphore(*frame.render_finished_semaphore, None);
                self.device.destroy_fence(*frame.in_flight_fence, None);

                self.device.unmap_memory(*frame.uniform_buffer_memory);
                self.device.free_memory(*frame.uniform_buffer_memory, None);
                self.device.destroy_buffer(*frame.uniform_buffer, None);
            }

            self.device.destroy_command_pool(self.command_pool, None);

            self.device.destroy_pipeline(self.graphics_pipeline, None);
            self.device
                .destroy_descriptor_pool(self.descriptor_pool, None);
            self.device
                .destroy_descriptor_set_layout(self.ubo_layout, None);
            self.device
                .destroy_pipeline_layout(self.pipeline_layout, None);
            self.device.destroy_render_pass(self.render_pass, None);

            self.cleanup_swapchain();

            self.device.destroy_buffer(self.vertex_buffer, None);
            self.device.free_memory(self.vertex_buffer_memory, None);
            self.device.destroy_buffer(self.index_buffer, None);
            self.device.free_memory(self.index_buffer_memory, None);

            self.surface
                .surface_loader
                .destroy_surface(self.surface.surface, None);
            self.device.destroy_device(None);
            if VALIDATION.is_enabled {
                self.debug_utils
                    .destroy_debug_utils_messenger(self.debug_messenger, None);
            }
            self.instance.destroy_instance(None);
        }
    }

    pub fn cleanup_swapchain(&self) {
        unsafe {
            for &framebuffer in self.swapchain_framebuffers.iter() {
                self.device.destroy_framebuffer(framebuffer, None);
            }

            for &imageview in self.swapchain_image_views.iter() {
                self.device.destroy_image_view(imageview, None);
            }

            self.swapchain
                .swapchain_loader
                .destroy_swapchain(self.swapchain.swapchain, None);
        }
    }
}

impl Drop for VulkanState {
    fn drop(&mut self) {
        self.shut();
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
        let layer_name = crate::utility::tools::char_array_to_string(&layer.layer_name);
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

    let extention_names = DEVICE_EXTENSIONS
        .names
        .map(|x| str_to_char_array(x).as_ptr());

    let device_create_info = vk::DeviceCreateInfo {
        s_type: vk::StructureType::DEVICE_CREATE_INFO,
        p_next: ptr::null(),
        flags: vk::DeviceCreateFlags::empty(),
        queue_create_info_count: queue_create_infos.len() as u32,
        p_queue_create_infos: queue_create_infos.as_ptr(),
        enabled_extension_count: extention_names.len() as u32,
        pp_enabled_extension_names: extention_names.as_ptr(),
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

impl VulkanState {
    pub fn print_debug_info(&self) {
        println!("Framebuffers count: {}", self.swapchain_framebuffers.len());
        println!("Swapchain extent: {:?}", self.swapchain.swapchain_extent);
    }
}
