use std::{
    mem::{self, offset_of, size_of},
    ptr,
};

use ash::{
    vk::{self, VertexInputRate},
    Device, Instance,
};
use glam::{vec2, vec3, Vec2, Vec3};

pub struct Vertex {
    pub pos: Vec2,
    pub color: Vec3,
}

pub const VERTICES: [Vertex; 4] = [
    Vertex {
        pos: vec2(-0.5, -0.5),
        color: vec3(1.0, 0.0, 0.0),
    },
    Vertex {
        pos: vec2(0.5, -0.5),
        color: vec3(0.0, 1.0, 0.0),
    },
    Vertex {
        pos: vec2(0.5, 0.5),
        color: vec3(0.0, 0.0, 1.0),
    },
    Vertex {
        pos: vec2(-0.5, 0.5),
        color: vec3(1.0, 1.0, 1.0),
    },
];
pub const INDICES: [u32; 6] = [0, 1, 2, 2, 3, 0];

impl Vertex {
    pub fn get_binding_description() -> vk::VertexInputBindingDescription {
        vk::VertexInputBindingDescription {
            binding: 0,
            stride: size_of::<Vertex>() as u32,
            input_rate: VertexInputRate::VERTEX,
        }
    }

    pub fn get_attribute_descriptions() -> [vk::VertexInputAttributeDescription; 2] {
        [
            vk::VertexInputAttributeDescription {
                location: 0,
                binding: 0,
                format: vk::Format::R32G32_SFLOAT,
                offset: offset_of!(Vertex, pos) as u32,
            },
            vk::VertexInputAttributeDescription {
                location: 1,
                binding: 0,
                format: vk::Format::R32G32B32_SFLOAT,
                offset: offset_of!(Vertex, color) as u32,
            },
        ]
    }
}

fn create_buffer(
    device: &Device,
    size: vk::DeviceSize,
    usage: vk::BufferUsageFlags,
    required_memory_properties: vk::MemoryPropertyFlags,
    device_memory_properties: &vk::PhysicalDeviceMemoryProperties,
) -> (vk::Buffer, vk::DeviceMemory) {
    let create_info = vk::BufferCreateInfo {
        s_type: vk::StructureType::BUFFER_CREATE_INFO,
        p_next: ptr::null(),
        flags: vk::BufferCreateFlags::empty(),
        size,
        usage,
        sharing_mode: vk::SharingMode::EXCLUSIVE,
        queue_family_index_count: 0,
        p_queue_family_indices: ptr::null(),
    };
    let vertex_buffer = unsafe {
        device
            .create_buffer(&create_info, None)
            .expect("Failed to create buffer")
    };

    let mem_requirements = unsafe { device.get_buffer_memory_requirements(vertex_buffer) };

    let memory_type = 'to: {
        let type_filter = mem_requirements.memory_type_bits;
        for (i, memory_type) in device_memory_properties.memory_types.iter().enumerate() {
            if (type_filter & (1 << i)) > 0
                && memory_type
                    .property_flags
                    .contains(required_memory_properties)
            {
                break 'to i as u32;
            }
        }
        panic!("Failed to find suitable memory type!")
    };

    let allocate_info = vk::MemoryAllocateInfo {
        s_type: vk::StructureType::MEMORY_ALLOCATE_INFO,
        p_next: ptr::null(),
        allocation_size: mem_requirements.size,
        memory_type_index: memory_type,
    };

    let vertex_buffer_memory = unsafe {
        device
            .allocate_memory(&allocate_info, None)
            .expect("Failed to allocate vertex buffer memory!")
    };

    (vertex_buffer, vertex_buffer_memory)
}

fn transfer_data_using_staging_buffer<T: Sized>(
    device: &ash::Device,
    submit_queue: vk::Queue,
    command_pool: vk::CommandPool,
    device_memory_properties: &vk::PhysicalDeviceMemoryProperties,
    dst_buffer: vk::Buffer,
    data: &[T],
) {
    let data_size = mem::size_of_val(data) as vk::DeviceSize;

    let (staging_buffer, staging_buffer_memory) = create_buffer(
        device,
        data_size,
        vk::BufferUsageFlags::TRANSFER_SRC,
        vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        &device_memory_properties,
    );
    unsafe {
        device
            .bind_buffer_memory(staging_buffer, staging_buffer_memory, 0)
            .expect("Failed to bind Buffer");

        let data_ptr = device
            .map_memory(
                staging_buffer_memory,
                0,
                data_size,
                vk::MemoryMapFlags::empty(),
            )
            .expect("Failed to Map Memory") as *mut T;

        data_ptr.copy_from_nonoverlapping(data.as_ptr(), data.len());

        device.unmap_memory(staging_buffer_memory);
    }

    copy_buffer(
        device,
        submit_queue,
        command_pool,
        staging_buffer,
        dst_buffer,
        data_size,
    );

    unsafe {
        device.free_memory(staging_buffer_memory, None);
        device.destroy_buffer(staging_buffer, None);
    }
}

fn copy_buffer(
    device: &ash::Device,
    submit_queue: vk::Queue,
    command_pool: vk::CommandPool,
    src_buffer: vk::Buffer,
    dst_buffer: vk::Buffer,
    size: vk::DeviceSize,
) {
    let allocate_info = vk::CommandBufferAllocateInfo {
        s_type: vk::StructureType::COMMAND_BUFFER_ALLOCATE_INFO,
        p_next: ptr::null(),
        command_buffer_count: 1,
        command_pool,
        level: vk::CommandBufferLevel::PRIMARY,
    };

    let command_buffers = unsafe {
        device
            .allocate_command_buffers(&allocate_info)
            .expect("Failed to allocate Command Buffer")
    };
    let command_buffer = command_buffers[0];

    let begin_info = vk::CommandBufferBeginInfo {
        s_type: vk::StructureType::COMMAND_BUFFER_BEGIN_INFO,
        p_next: ptr::null(),
        flags: vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT,
        p_inheritance_info: ptr::null(),
    };

    unsafe {
        device
            .begin_command_buffer(command_buffer, &begin_info)
            .expect("Failed to begin Command Buffer");

        let copy_regions = [vk::BufferCopy {
            src_offset: 0,
            dst_offset: 0,
            size,
        }];

        device.cmd_copy_buffer(command_buffer, src_buffer, dst_buffer, &copy_regions);

        device
            .end_command_buffer(command_buffer)
            .expect("Failed to end Command Buffer");
    }

    let submit_info = [vk::SubmitInfo {
        s_type: vk::StructureType::SUBMIT_INFO,
        p_next: ptr::null(),
        wait_semaphore_count: 0,
        p_wait_semaphores: ptr::null(),
        p_wait_dst_stage_mask: ptr::null(),
        command_buffer_count: 1,
        p_command_buffers: &command_buffer,
        signal_semaphore_count: 0,
        p_signal_semaphores: ptr::null(),
    }];

    unsafe {
        device
            .queue_submit(submit_queue, &submit_info, vk::Fence::null())
            .expect("Failed to Submit Queue.");
        device
            .queue_wait_idle(submit_queue)
            .expect("Failed to wait Queue idle");

        device.free_command_buffers(command_pool, &command_buffers);
    }
}

pub fn create_vertex_buffer(
    instance: &Instance,
    device: &Device,
    physical_device: vk::PhysicalDevice,
    command_pool: vk::CommandPool,
    submit_queue: vk::Queue,
) -> (vk::Buffer, vk::DeviceMemory) {
    let device_memory_properties =
        unsafe { instance.get_physical_device_memory_properties(physical_device) };

    let buffer_size = std::mem::size_of_val(&VERTICES) as u64;
    let (vertex_buffer, vertex_buffer_memory) = create_buffer(
        device,
        buffer_size,
        vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
        vk::MemoryPropertyFlags::DEVICE_LOCAL,
        &device_memory_properties,
    );

    unsafe {
        device
            .bind_buffer_memory(vertex_buffer, vertex_buffer_memory, 0)
            .expect("Failed to bind Buffer");
    }

    transfer_data_using_staging_buffer(
        device,
        submit_queue,
        command_pool,
        &device_memory_properties,
        vertex_buffer,
        &VERTICES,
    );

    (vertex_buffer, vertex_buffer_memory)
}

pub fn create_index_buffer(
    instance: &Instance,
    device: &Device,
    physical_device: vk::PhysicalDevice,
    command_pool: vk::CommandPool,
    submit_queue: vk::Queue,
) -> (vk::Buffer, vk::DeviceMemory) {
    let device_memory_properties =
        unsafe { instance.get_physical_device_memory_properties(physical_device) };

    let buffer_size = std::mem::size_of_val(&VERTICES) as u64;
    let (index_buffer, index_buffer_memory) = create_buffer(
        device,
        buffer_size,
        vk::BufferUsageFlags::INDEX_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
        vk::MemoryPropertyFlags::DEVICE_LOCAL,
        &device_memory_properties,
    );

    unsafe {
        device
            .bind_buffer_memory(index_buffer, index_buffer_memory, 0)
            .expect("Failed to bind Buffer");
    }

    transfer_data_using_staging_buffer(
        device,
        submit_queue,
        command_pool,
        &device_memory_properties,
        index_buffer,
        &INDICES,
    );

    (index_buffer, index_buffer_memory)
}
