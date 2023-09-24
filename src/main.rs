#![allow(unused_imports)]
#![feature(offset_of)]

use winit::event::{ElementState, Event, KeyboardInput, VirtualKeyCode, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::Window;

use ash::{vk, Entry, Instance};

use std::ffi::{c_void, CString};
use std::ptr;
use std::time::Instant;

mod buffer;
mod pipeline;
mod render;
mod swapchain;
mod utility;
mod vk_init;
use render::*;
use utility::{debug::*, info::*, platform::*};
use vk_init::*;

pub fn main_loop(event_loop: EventLoop<()>, window: Window, mut vk: VulkanState) {
    let mut prev_time = Instant::now();
    event_loop.run(move |event, _, control_flow| {
        let time_elapsed = prev_time.elapsed();
        prev_time = Instant::now();
        let delta_time = time_elapsed.as_secs_f32();
        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    control_flow.set_exit();
                }
                WindowEvent::Resized(_size) => {
                    vk.is_window_resized = true;
                }

                WindowEvent::KeyboardInput { input, .. } => match input {
                    KeyboardInput {
                        virtual_keycode,
                        state,
                        ..
                    } => match (virtual_keycode, state) {
                        (Some(VirtualKeyCode::Escape), ElementState::Pressed) => {
                            dbg!();
                            control_flow.set_exit();
                        }

                        _ => {}
                    },
                },

                _ => {}
            },

            Event::MainEventsCleared => {
                //
                window.request_redraw();
            }

            Event::RedrawRequested(_window_id) => {
                vk.render(delta_time);
                vk.current_frame = (vk.current_frame + 1) % FrameState::MAX_FRAMES_IN_FLIGHT;
            }

            Event::LoopDestroyed => {
                // unsafe {
                //     vk.device.device_wait_idle()
                //         .expect("Failed to wait device idle!")
                // };
            }
            _ => (),
        }
    })
}

pub fn init_window(event_loop: &EventLoop<()>) -> Window {
    winit::window::WindowBuilder::new()
        .with_title(WINDOW_TITLE)
        .with_inner_size(winit::dpi::LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .with_resizable(false)
        .build(event_loop)
        .expect("Failed to create window.")
}

fn main() {
    let event_loop = EventLoop::new();
    let window = init_window(&event_loop);

    let vk = VulkanState::new(&window);
    vk.print_debug_info();
    main_loop(event_loop, window, vk);

    // vk.shut();
}
