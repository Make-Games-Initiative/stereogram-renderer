use glam::{Mat4, Vec3};

pub struct Player {
    pub position: Vec3,
    pub yaw: f32,   // Horizontal rotation in radians
    pub pitch: f32, // Vertical rotation in radians (clamped)

    // Movement settings
    pub move_speed: f32,
    pub look_sensitivity: f32,
    pub height: f32,
    pub radius: f32, // For collision

    // Input state
    forward: bool,
    backward: bool,
    left: bool,
    right: bool,
}

impl Player {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            yaw: 0.0,
            pitch: 0.0,
            move_speed: 2.0, // Slow movement for horror atmosphere
            look_sensitivity: 0.003,
            height: 1.7,
            radius: 0.3,
            forward: false,
            backward: false,
            left: false,
            right: false,
        }
    }

    pub fn eye_position(&self) -> Vec3 {
        self.position + Vec3::new(0.0, self.height, 0.0)
    }

    pub fn forward_dir(&self) -> Vec3 {
        Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
        .normalize()
    }

    pub fn right_dir(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin()).normalize()
    }

    pub fn view_matrix(&self) -> Mat4 {
        let eye = self.eye_position();
        let target = eye + self.forward_dir();
        let up = Vec3::Y;
        Mat4::look_at_rh(eye, target, up)
    }

    pub fn projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        Mat4::perspective_rh(
            60.0_f32.to_radians(), // FOV
            aspect_ratio,
            0.1,  // Near plane
            100.0, // Far plane
        )
    }

    pub fn view_projection(&self, aspect_ratio: f32) -> Mat4 {
        self.projection_matrix(aspect_ratio) * self.view_matrix()
    }

    pub fn handle_key(&mut self, key: winit::keyboard::KeyCode, pressed: bool) {
        use winit::keyboard::KeyCode;
        match key {
            KeyCode::KeyW => self.forward = pressed,
            KeyCode::KeyS => self.backward = pressed,
            KeyCode::KeyA => self.left = pressed,
            KeyCode::KeyD => self.right = pressed,
            _ => {}
        }
    }

    pub fn handle_mouse_motion(&mut self, delta_x: f64, delta_y: f64) {
        self.yaw += delta_x as f32 * self.look_sensitivity;
        self.pitch -= delta_y as f32 * self.look_sensitivity;

        // Clamp pitch to prevent gimbal lock
        let max_pitch = 89.0_f32.to_radians();
        self.pitch = self.pitch.clamp(-max_pitch, max_pitch);
    }

    pub fn update(&mut self, dt: f32, level: &super::Level) {
        // Calculate movement direction (on XZ plane only)
        let mut move_dir = Vec3::ZERO;

        let forward_xz = Vec3::new(self.yaw.sin(), 0.0, -self.yaw.cos()).normalize();
        let right_xz = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin()).normalize();

        if self.forward {
            move_dir += forward_xz;
        }
        if self.backward {
            move_dir -= forward_xz;
        }
        if self.right {
            move_dir += right_xz;
        }
        if self.left {
            move_dir -= right_xz;
        }

        if move_dir.length_squared() > 0.0 {
            move_dir = move_dir.normalize();
        }

        // Apply movement
        let velocity = move_dir * self.move_speed * dt;
        let new_position = self.position + velocity;

        // Simple collision detection
        if level.can_move_to(new_position, self.radius) {
            self.position = new_position;
        } else {
            // Try sliding along walls
            let new_x = Vec3::new(new_position.x, self.position.y, self.position.z);
            if level.can_move_to(new_x, self.radius) {
                self.position = new_x;
            }

            let new_z = Vec3::new(self.position.x, self.position.y, new_position.z);
            if level.can_move_to(new_z, self.radius) {
                self.position = new_z;
            }
        }
    }
}
