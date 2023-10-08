use ash::vk::{make_api_version, API_VERSION_1_3};

pub const WINDOW_TITLE: &'static str = "01";
pub const WINDOW_WIDTH: u32 = 800;
pub const WINDOW_HEIGHT: u32 = 600;

pub const APPLICATION_VERSION: u32 = make_api_version(0, 1, 0, 0);
pub const ENGINE_VERSION: u32 = make_api_version(0, 1, 0, 0);
pub const API_VERSION: u32 = API_VERSION_1_3;

pub struct DeviceExtension {
    pub names: [&'static str; 1],
}

pub const DEVICE_EXTENSIONS: DeviceExtension = DeviceExtension {
    names: ["VK_KHR_swapchain\0"],
};
