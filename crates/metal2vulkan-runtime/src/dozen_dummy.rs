//! Resources for empty descriptor slots on the experimental Dozen path.
//! A 2D unsigned image and an unsigned texel buffer cover the probe's formats;
//! they do not implement Vulkan's typed null descriptors in general.
use crate::error::Error;
use ash::vk;

pub(super) struct Dummy {
    device: ash::Device,
    image: vk::Image,
    pub(super) image_view: vk::ImageView,
    image_memory: vk::DeviceMemory,
    buffer: vk::Buffer,
    pub(super) texel_view: vk::BufferView,
    buffer_memory: vk::DeviceMemory,
}

impl Dummy {
    pub(super) fn new(
        device: &ash::Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        queue_family: u32,
    ) -> Result<Self, Error> {
        let mut dummy = Self {
            device: device.clone(),
            image: vk::Image::null(),
            image_view: vk::ImageView::null(),
            image_memory: vk::DeviceMemory::null(),
            buffer: vk::Buffer::null(),
            texel_view: vk::BufferView::null(),
            buffer_memory: vk::DeviceMemory::null(),
        };
        let alloc = |req: vk::MemoryRequirements| {
            let index = memory.memory_types_as_slice().iter().enumerate()
                .find(|(i, m)| req.memory_type_bits & (1 << i) != 0
                    && m.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL))
                .map(|(i, _)| i as u32)
                .ok_or_else(|| Error::vulkan("Dozen dummy memory")(vk::Result::ERROR_FEATURE_NOT_PRESENT))?;
            let info = vk::MemoryAllocateInfo::default()
                .allocation_size(req.size).memory_type_index(index);
            unsafe { device.allocate_memory(&info, None) }.map_err(Error::vulkan("vkAllocateMemory (Dozen dummy)"))
        };
        let format = vk::Format::R32_UINT;
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
        // SAFETY: this is called during device setup before GPU work starts.
        unsafe {
            let image = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D).format(format)
                .extent(vk::Extent3D { width: 1, height: 1, depth: 1 })
                .mip_levels(1).array_layers(1).samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_DST);
            dummy.image = device.create_image(&image, None).map_err(Error::vulkan("vkCreateImage (Dozen dummy)"))?;
            dummy.image_memory = alloc(device.get_image_memory_requirements(dummy.image))?;
            device.bind_image_memory(dummy.image, dummy.image_memory, 0).map_err(Error::vulkan("vkBindImageMemory (Dozen dummy)"))?;
            let view = vk::ImageViewCreateInfo::default().image(dummy.image)
                .view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(range);
            dummy.image_view = device.create_image_view(&view, None).map_err(Error::vulkan("vkCreateImageView (Dozen dummy)"))?;

            let buffer = vk::BufferCreateInfo::default().size(256)
                .usage(vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER | vk::BufferUsageFlags::TRANSFER_DST);
            dummy.buffer = device.create_buffer(&buffer, None).map_err(Error::vulkan("vkCreateBuffer (Dozen dummy)"))?;
            dummy.buffer_memory = alloc(device.get_buffer_memory_requirements(dummy.buffer))?;
            device.bind_buffer_memory(dummy.buffer, dummy.buffer_memory, 0).map_err(Error::vulkan("vkBindBufferMemory (Dozen dummy)"))?;
            let view = vk::BufferViewCreateInfo::default().buffer(dummy.buffer).format(format).range(vk::WHOLE_SIZE);
            dummy.texel_view = device.create_buffer_view(&view, None).map_err(Error::vulkan("vkCreateBufferView (Dozen dummy)"))?;

            let info = vk::CommandPoolCreateInfo::default().queue_family_index(queue_family);
            let pool = device.create_command_pool(&info, None).map_err(Error::vulkan("vkCreateCommandPool (Dozen dummy)"))?;
            let init = (|| {
                let info = vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1);
                let commands = device.allocate_command_buffers(&info).map_err(Error::vulkan("vkAllocateCommandBuffers (Dozen dummy)"))?;
                let cmd = commands[0];
                device.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())
                    .map_err(Error::vulkan("vkBeginCommandBuffer (Dozen dummy)"))?;
                let barrier = vk::ImageMemoryBarrier::default().image(dummy.image).subresource_range(range)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED).dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .old_layout(vk::ImageLayout::UNDEFINED).new_layout(vk::ImageLayout::GENERAL)
                    .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
                device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::TRANSFER,
                    vk::DependencyFlags::empty(), &[], &[], &[barrier]);
                device.cmd_clear_color_image(cmd, dummy.image, vk::ImageLayout::GENERAL, &vk::ClearColorValue { uint32: [0; 4] }, &[range]);
                device.cmd_fill_buffer(cmd, dummy.buffer, 0, vk::WHOLE_SIZE, 0);
                let memory = vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE);
                device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::DependencyFlags::empty(), &[memory], &[], &[]);
                device.end_command_buffer(cmd).map_err(Error::vulkan("vkEndCommandBuffer (Dozen dummy)"))?;
                let submit = vk::SubmitInfo::default().command_buffers(&commands);
                let queue = device.get_device_queue(queue_family, 0);
                device.queue_submit(queue, &[submit], vk::Fence::null()).map_err(Error::vulkan("vkQueueSubmit (Dozen dummy)"))?;
                device.queue_wait_idle(queue).map_err(Error::vulkan("vkQueueWaitIdle (Dozen dummy)"))
            })();
            device.destroy_command_pool(pool, None);
            init?;
        }
        Ok(dummy)
    }
}

impl Drop for Dummy {
    fn drop(&mut self) {
        // SAFETY: Arrays owns the resources through destruction of its descriptor pool.
        unsafe {
            self.device.destroy_buffer_view(self.texel_view, None);
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.buffer_memory, None);
            self.device.destroy_image_view(self.image_view, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.image_memory, None);
        }
    }
}
