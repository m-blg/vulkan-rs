use ash::{extensions::khr::Swapchain, vk, Device};
use std::ptr;

use crate::buffer::{INDICES, VERTICES};
use crate::swapchain::SwapChainState;
use crate::vk_init::{QueueFamilyIndex, VulkanState};

pub struct FrameState {
    pub command_buffer: vk::CommandBuffer,
    pub in_flight_fence: vk::Fence,
    pub image_available_semaphore: vk::Semaphore,
    pub render_finished_semaphore: vk::Semaphore,
}
impl FrameState {
    pub const MAX_FRAMES_IN_FLIGHT: usize = 2;
}
impl VulkanState {
    pub fn render(&mut self) {
        let device: &Device = &self.device;
        let frame: &mut FrameState = &mut self.frames[self.current_frame];
        let swapchain: &SwapChainState = &self.swapchain;
        let graphics_pipeline: vk::Pipeline = self.graphics_pipeline;
        let graphics_queue: vk::Queue = self.graphics_queue;
        let present_queue: vk::Queue = self.present_queue;
        let framebuffers: &Vec<vk::Framebuffer> = &self.swapchain_framebuffers;
        let render_pass: vk::RenderPass = self.render_pass;

        let wait_fences = [frame.in_flight_fence];

        let (image_index, _is_sub_optimal) = unsafe {
            device
                .wait_for_fences(&[frame.in_flight_fence], true, u64::MAX)
                .expect("Failed to wait for fence");
            let result = swapchain.swapchain_loader.acquire_next_image(
                swapchain.swapchain,
                u64::MAX,
                frame.image_available_semaphore,
                vk::Fence::null(),
            );

            match result {
                Ok(image_index) => image_index,
                Err(vk_result) => match vk_result {
                    vk::Result::ERROR_OUT_OF_DATE_KHR => {
                        self.recreate_swapchain();
                        return;
                    }
                    _ => panic!("Failed to acquire Swap Chain Image!"),
                },
            }
        };

        let wait_semaphores = [frame.image_available_semaphore];
        let wait_stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
        let signal_semaphores = [frame.render_finished_semaphore];

        record_command_buffer(
            device,
            frame.command_buffer,
            graphics_pipeline,
            framebuffers[image_index as usize],
            render_pass,
            swapchain.swapchain_extent,
            self.vertex_buffer,
            self.index_buffer,
        );

        let submit_infos = [vk::SubmitInfo {
            s_type: vk::StructureType::SUBMIT_INFO,
            p_next: ptr::null(),
            wait_semaphore_count: wait_semaphores.len() as u32,
            p_wait_semaphores: wait_semaphores.as_ptr(),
            p_wait_dst_stage_mask: wait_stages.as_ptr(),
            command_buffer_count: 1,
            p_command_buffers: &frame.command_buffer,
            signal_semaphore_count: signal_semaphores.len() as u32,
            p_signal_semaphores: signal_semaphores.as_ptr(),
        }];

        unsafe {
            device
                .reset_fences(&wait_fences)
                .expect("Failed to reset Fence!");

            device
                .queue_submit(graphics_queue, &submit_infos, frame.in_flight_fence)
                .expect("Failed to execute queue submit.");
        }

        let swapchains = [swapchain.swapchain];

        let present_info = vk::PresentInfoKHR {
            s_type: vk::StructureType::PRESENT_INFO_KHR,
            p_next: ptr::null(),
            wait_semaphore_count: 1,
            p_wait_semaphores: signal_semaphores.as_ptr(),
            swapchain_count: 1,
            p_swapchains: swapchains.as_ptr(),
            p_image_indices: &image_index,
            p_results: ptr::null_mut(),
        };

        let result = unsafe {
            swapchain
                .swapchain_loader
                .queue_present(present_queue, &present_info)
        };

        let is_resized = match result {
            Ok(_) => self.is_window_resized,
            Err(vk_result) => match vk_result {
                vk::Result::ERROR_OUT_OF_DATE_KHR | vk::Result::SUBOPTIMAL_KHR => true,
                _ => panic!("Failed to execute queue present."),
            },
        };
        if is_resized {
            self.is_window_resized = false;
            self.recreate_swapchain();
        }
    }
}

pub fn create_command_pool(device: &Device, queue_families: &QueueFamilyIndex) -> vk::CommandPool {
    let create_info = vk::CommandPoolCreateInfo {
        s_type: vk::StructureType::COMMAND_POOL_CREATE_INFO,
        p_next: ptr::null(),
        flags: vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
        queue_family_index: queue_families.graphics_family,
    };

    unsafe {
        device
            .create_command_pool(&create_info, None)
            .expect("Failed to create command pool")
    }
}

pub fn record_command_buffer(
    device: &ash::Device,
    command_buffer: vk::CommandBuffer,
    graphics_pipeline: vk::Pipeline,
    framebuffer: vk::Framebuffer,
    render_pass: vk::RenderPass,
    surface_extent: vk::Extent2D,
    vertex_buffer: vk::Buffer,
    index_buffer: vk::Buffer,
) {
    let command_buffer_begin_info = vk::CommandBufferBeginInfo {
        s_type: vk::StructureType::COMMAND_BUFFER_BEGIN_INFO,
        p_next: ptr::null(),
        p_inheritance_info: ptr::null(),
        flags: vk::CommandBufferUsageFlags::SIMULTANEOUS_USE,
    };
    unsafe {
        device
            .reset_command_buffer(command_buffer, vk::CommandBufferResetFlags::empty())
            .expect("Failed to reset command buffer");
        device
            .begin_command_buffer(command_buffer, &command_buffer_begin_info)
            .expect("Failed to begin recording Command Buffer at beginning!");
    }

    let clear_values = [vk::ClearValue {
        color: vk::ClearColorValue {
            float32: [0.0, 0.0, 0.0, 1.0],
        },
    }];

    let render_pass_begin_info = vk::RenderPassBeginInfo {
        s_type: vk::StructureType::RENDER_PASS_BEGIN_INFO,
        p_next: ptr::null(),
        render_pass,
        framebuffer,
        render_area: vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent: surface_extent,
        },
        clear_value_count: clear_values.len() as u32,
        p_clear_values: clear_values.as_ptr(),
    };

    unsafe {
        device.cmd_begin_render_pass(
            command_buffer,
            &render_pass_begin_info,
            vk::SubpassContents::INLINE,
        );
        device.cmd_bind_pipeline(
            command_buffer,
            vk::PipelineBindPoint::GRAPHICS,
            graphics_pipeline,
        );

        device.cmd_bind_vertex_buffers(command_buffer, 0, &[vertex_buffer], &[0]);
        device.cmd_bind_index_buffer(command_buffer, index_buffer, 0, vk::IndexType::UINT32);
        // device.cmd_draw(command_buffer, VERTICES.len() as u32, 1, 0, 0);
        device.cmd_draw_indexed(command_buffer, INDICES.len() as u32, 1, 0, 0, 0);

        device.cmd_end_render_pass(command_buffer);

        device
            .end_command_buffer(command_buffer)
            .expect("Failed to record Command Buffer at Ending!");
    }
}

impl FrameState {
    pub fn new(
        device: &ash::Device,
        command_pool: vk::CommandPool,
        graphics_pipeline: vk::Pipeline,
        framebuffer: vk::Framebuffer,
        render_pass: vk::RenderPass,
        surface_extent: vk::Extent2D,
        vertex_buffer: vk::Buffer,
        index_buffer: vk::Buffer,
    ) -> Self {
        let allocate_info = vk::CommandBufferAllocateInfo {
            s_type: vk::StructureType::COMMAND_BUFFER_ALLOCATE_INFO,
            p_next: ptr::null(),
            command_buffer_count: 1,
            command_pool,
            level: vk::CommandBufferLevel::PRIMARY,
        };
        let command_buffer = unsafe {
            device
                .allocate_command_buffers(&allocate_info)
                .expect("Failed to allocate command buffer")[0]
        };
        record_command_buffer(
            device,
            command_buffer,
            graphics_pipeline,
            framebuffer,
            render_pass,
            surface_extent,
            vertex_buffer,
            index_buffer,
        );
        let (in_flight_fence, image_available_semaphore, render_finished_semaphore) =
            create_frame_sync_objects(&device);
        FrameState {
            command_buffer,
            in_flight_fence,
            image_available_semaphore,
            render_finished_semaphore,
        }
    }
}

pub fn create_frame_states(
    device: &ash::Device,
    command_pool: vk::CommandPool,
    framebuffers: &Vec<vk::Framebuffer>,
    graphics_pipeline: vk::Pipeline,
    render_pass: vk::RenderPass,
    surface_extent: vk::Extent2D,
    vertex_buffer: vk::Buffer,
    index_buffer: vk::Buffer,
) -> Vec<FrameState> {
    (0..FrameState::MAX_FRAMES_IN_FLIGHT)
        .map(|i| {
            FrameState::new(
                device,
                command_pool,
                graphics_pipeline,
                framebuffers[i],
                render_pass,
                surface_extent,
                vertex_buffer,
                index_buffer,
            )
        })
        .collect()
}

pub fn create_frame_sync_objects(device: &Device) -> (vk::Fence, vk::Semaphore, vk::Semaphore) {
    let semaphore_create_info = vk::SemaphoreCreateInfo {
        s_type: vk::StructureType::SEMAPHORE_CREATE_INFO,
        p_next: ptr::null(),
        flags: vk::SemaphoreCreateFlags::empty(),
    };

    let fence_create_info = vk::FenceCreateInfo {
        s_type: vk::StructureType::FENCE_CREATE_INFO,
        p_next: ptr::null(),
        flags: vk::FenceCreateFlags::SIGNALED,
    };

    unsafe {
        let image_available_semaphore = device
            .create_semaphore(&semaphore_create_info, None)
            .expect("Failed to create Semaphore Object!");
        let render_finished_semaphore = device
            .create_semaphore(&semaphore_create_info, None)
            .expect("Failed to create Semaphore Object!");
        let in_flight_fence = device
            .create_fence(&fence_create_info, None)
            .expect("Failed to create Fence Object!");

        (
            in_flight_fence,
            image_available_semaphore,
            render_finished_semaphore,
        )
    }
}
