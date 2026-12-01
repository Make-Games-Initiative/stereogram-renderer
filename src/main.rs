mod scene;
mod renderer;

use scene::{Level, Player};
use glam::Vec3;
use renderer::Renderer;
use std::sync::Arc;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{DeviceEvent, ElementState, KeyEvent, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Window, WindowId},
};

struct App {
    window: Option<Arc<Window>>,
    state: Option<State>,
}

struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    size: PhysicalSize<u32>,

    renderer: Renderer,
    player: Player,
    level: Level,
    level_vertex_buffer: wgpu::Buffer,
    level_index_buffer: wgpu::Buffer,
    num_indices: u32,

    start_time: Instant,
    last_frame: Instant,

    cursor_grabbed: bool,
    debug_depth_view: bool,

    // Horror face state
    face_emergence: f32,
    face_active: bool,
    face_frame_timer: f32,
}

impl State {
    async fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let surface = instance.create_surface(window.clone()).unwrap();

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .unwrap();

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: None,
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .unwrap();

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let mut renderer = Renderer::new(&device, &config);

        // Try to load face assets
        let face_path = std::path::Path::new("assets/face");
        if face_path.exists() {
            match renderer.load_face_assets(&device, &queue, face_path) {
                Ok(_) => log::info!("Face assets loaded successfully"),
                Err(e) => log::warn!("Failed to load face assets: {}", e),
            }
        } else {
            log::info!("No face assets found at assets/face/");
        }

        let player = Player::new(Vec3::new(0.0, 0.0, 4.0));
        let level = Level::simple_room();
        let (level_vertex_buffer, level_index_buffer) = level.create_buffers(&device);
        let num_indices = level.indices.len() as u32;

        let now = Instant::now();

        Self {
            surface,
            device,
            queue,
            config,
            size,
            renderer,
            player,
            level,
            level_vertex_buffer,
            level_index_buffer,
            num_indices,
            start_time: now,
            last_frame: now,
            cursor_grabbed: false,
            debug_depth_view: false,
            face_emergence: 0.0,
            face_active: false,
            face_frame_timer: 0.0,
        }
    }

    fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.size = new_size;
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
            self.renderer.resize(&self.device, &self.config);
            // Update shader params with new screen dimensions
            self.renderer.update_params_after_resize(&self.queue);
        }
    }

    fn update(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;

        self.player.update(dt, &self.level);

        // Update camera uniform
        let aspect = self.size.width as f32 / self.size.height as f32;
        let view_proj = self.player.view_projection(aspect);
        self.renderer
            .depth_pass
            .update_camera(&self.queue, view_proj, self.player.eye_position());

        // Update stereogram and background params
        self.renderer.stereogram_pass.update_params(&self.queue);
        self.renderer.background.update_params(&self.queue);

        // Handle face emergence
        if self.face_active {
            // Ramp up emergence
            self.face_emergence = (self.face_emergence + dt * 2.0).min(1.0);

            // Advance face animation frames (10x speed = ~100fps playback)
            self.face_frame_timer += dt;
            if self.face_frame_timer > 0.01 {
                self.face_frame_timer = 0.0;
                self.renderer.advance_face_frame(&self.queue);
            }
        } else if self.face_emergence > 0.0 {
            // Fade out when released
            self.face_emergence = (self.face_emergence - dt * 3.0).max(0.0);
        }
    }

    fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let aspect = self.size.width as f32 / self.size.height as f32;
        let view_proj = self.player.view_projection(aspect);
        let time = self.start_time.elapsed().as_secs_f32();

        self.renderer.render(
            &self.device,
            &self.queue,
            &view,
            &self.level_vertex_buffer,
            &self.level_index_buffer,
            self.num_indices,
            view_proj,
            self.player.eye_position(),
            time,
            self.debug_depth_view,
            self.face_emergence,
        );

        output.present();
        Ok(())
    }

    fn grab_cursor(&mut self, window: &Window) {
        if !self.cursor_grabbed {
            let _ = window.set_cursor_grab(CursorGrabMode::Confined)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Locked));
            window.set_cursor_visible(false);
            self.cursor_grabbed = true;
        }
    }

    fn release_cursor(&mut self, window: &Window) {
        if self.cursor_grabbed {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            window.set_cursor_visible(true);
            self.cursor_grabbed = false;
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let window_attributes = Window::default_attributes()
                .with_title("Stereogram Renderer")
                .with_inner_size(PhysicalSize::new(1280, 720));

            let window = Arc::new(event_loop.create_window(window_attributes).unwrap());
            self.window = Some(window.clone());

            let state = pollster::block_on(State::new(window));
            self.state = Some(state);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let (Some(window), Some(state)) = (&self.window, &mut self.state) else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }

            WindowEvent::Resized(physical_size) => {
                state.resize(physical_size);
            }

            WindowEvent::KeyboardInput {
                event: KeyEvent {
                    physical_key: PhysicalKey::Code(key_code),
                    state: key_state,
                    ..
                },
                ..
            } => {
                let pressed = key_state == ElementState::Pressed;

                match key_code {
                    KeyCode::Escape => {
                        if pressed {
                            state.release_cursor(window);
                        }
                    }
                    KeyCode::KeyW | KeyCode::KeyA | KeyCode::KeyS | KeyCode::KeyD => {
                        state.player.handle_key(key_code, pressed);
                    }
                    KeyCode::BracketLeft => {
                        if pressed {
                            // Decrease pattern width
                            let new_width = (state.renderer.background.pattern_width() - 10.0).max(60.0);
                            state.renderer.background.set_pattern_width(new_width);
                            state.renderer.stereogram_pass.params.pattern_width = new_width;
                            log::info!("Pattern width: {}", new_width);
                        }
                    }
                    KeyCode::BracketRight => {
                        if pressed {
                            // Increase pattern width
                            let new_width = (state.renderer.background.pattern_width() + 10.0).min(200.0);
                            state.renderer.background.set_pattern_width(new_width);
                            state.renderer.stereogram_pass.params.pattern_width = new_width;
                            log::info!("Pattern width: {}", new_width);
                        }
                    }
                    KeyCode::KeyB => {
                        if pressed {
                            // Cycle through background styles
                            state.renderer.background.cycle_style();
                        }
                    }
                    KeyCode::Digit1 => {
                        if pressed {
                            // Previous pattern (for calm depth shader)
                            state.renderer.background.calm_depth.prev_pattern();
                        }
                    }
                    KeyCode::Digit2 => {
                        if pressed {
                            // Next pattern (for calm depth shader)
                            state.renderer.background.calm_depth.next_pattern();
                        }
                    }
                    KeyCode::Digit3 => {
                        if pressed {
                            // Decrease pattern overlay strength
                            state.renderer.background.calm_depth.params.noise_strength =
                                (state.renderer.background.calm_depth.params.noise_strength - 0.05).max(0.0);
                            log::info!("Pattern strength: {:.2}", state.renderer.background.calm_depth.params.noise_strength);
                        }
                    }
                    KeyCode::Digit4 => {
                        if pressed {
                            // Increase pattern overlay strength
                            state.renderer.background.calm_depth.params.noise_strength =
                                (state.renderer.background.calm_depth.params.noise_strength + 0.05).min(1.0);
                            log::info!("Pattern strength: {:.2}", state.renderer.background.calm_depth.params.noise_strength);
                        }
                    }
                    KeyCode::F11 => {
                        if pressed {
                            // Toggle fullscreen
                            let fullscreen = window.fullscreen();
                            if fullscreen.is_some() {
                                window.set_fullscreen(None);
                            } else {
                                window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
                            }
                        }
                    }
                    KeyCode::Tab => {
                        if pressed {
                            // Toggle debug depth view
                            state.debug_depth_view = !state.debug_depth_view;
                            log::info!("Debug depth view: {}", state.debug_depth_view);
                        }
                    }
                    KeyCode::KeyF => {
                        // Hold F to trigger face emergence
                        state.face_active = pressed;
                    }
                    // Light controls (arrow keys)
                    KeyCode::ArrowLeft => {
                        if pressed {
                            state.renderer.horror_face_pass.params.light_x -= 0.1;
                            log::info!("Light X: {:.2}", state.renderer.horror_face_pass.params.light_x);
                        }
                    }
                    KeyCode::ArrowRight => {
                        if pressed {
                            state.renderer.horror_face_pass.params.light_x += 0.1;
                            log::info!("Light X: {:.2}", state.renderer.horror_face_pass.params.light_x);
                        }
                    }
                    KeyCode::ArrowUp => {
                        if pressed {
                            state.renderer.horror_face_pass.params.light_y -= 0.1;
                            log::info!("Light Y: {:.2}", state.renderer.horror_face_pass.params.light_y);
                        }
                    }
                    KeyCode::ArrowDown => {
                        if pressed {
                            state.renderer.horror_face_pass.params.light_y += 0.1;
                            log::info!("Light Y: {:.2}", state.renderer.horror_face_pass.params.light_y);
                        }
                    }
                    // Shade strength (+ / -)
                    KeyCode::Equal => {
                        if pressed {
                            state.renderer.horror_face_pass.params.shade_strength =
                                (state.renderer.horror_face_pass.params.shade_strength + 0.2).min(3.0);
                            log::info!("Shade strength: {:.2}", state.renderer.horror_face_pass.params.shade_strength);
                        }
                    }
                    KeyCode::Minus => {
                        if pressed {
                            state.renderer.horror_face_pass.params.shade_strength =
                                (state.renderer.horror_face_pass.params.shade_strength - 0.2).max(0.0);
                            log::info!("Shade strength: {:.2}", state.renderer.horror_face_pass.params.shade_strength);
                        }
                    }
                    _ => {}
                }
            }

            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: winit::event::MouseButton::Left,
                ..
            } => {
                state.grab_cursor(window);
            }

            WindowEvent::RedrawRequested => {
                state.update();

                match state.render() {
                    Ok(_) => {}
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        state.resize(state.size);
                    }
                    Err(wgpu::SurfaceError::OutOfMemory) => event_loop.exit(),
                    Err(e) => log::error!("Render error: {:?}", e),
                }

                window.request_redraw();
            }

            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if let Some(state) = &mut self.state {
            if state.cursor_grabbed {
                if let DeviceEvent::MouseMotion { delta } = event {
                    state.player.handle_mouse_motion(delta.0, delta.1);
                }
            }
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn main() {
    env_logger::init();

    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = App {
        window: None,
        state: None,
    };

    event_loop.run_app(&mut app).unwrap();
}
