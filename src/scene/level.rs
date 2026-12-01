use crate::renderer::depth_pass::Vertex;
use glam::Vec3;
use wgpu::util::DeviceExt;

pub struct Level {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,

    // Simple AABB for walls (for collision)
    walls: Vec<Aabb>,
    floor_y: f32,
}

#[derive(Clone, Copy)]
struct Aabb {
    min: Vec3,
    max: Vec3,
}

impl Aabb {
    fn contains_xz(&self, pos: Vec3, radius: f32) -> bool {
        pos.x + radius > self.min.x
            && pos.x - radius < self.max.x
            && pos.z + radius > self.min.z
            && pos.z - radius < self.max.z
    }
}

impl Level {
    /// Create a simple test room
    pub fn simple_room() -> Self {
        let room_width = 10.0;
        let room_depth = 12.0;
        let room_height = 3.0;
        let wall_thickness = 0.3;

        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut walls = Vec::new();

        // Floor
        let floor_verts = [
            Vertex { position: [-room_width / 2.0, 0.0, -room_depth / 2.0], normal: [0.0, 1.0, 0.0] },
            Vertex { position: [room_width / 2.0, 0.0, -room_depth / 2.0], normal: [0.0, 1.0, 0.0] },
            Vertex { position: [room_width / 2.0, 0.0, room_depth / 2.0], normal: [0.0, 1.0, 0.0] },
            Vertex { position: [-room_width / 2.0, 0.0, room_depth / 2.0], normal: [0.0, 1.0, 0.0] },
        ];
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&floor_verts);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);

        // Back wall (far from spawn)
        let back_wall = create_wall(
            Vec3::new(-room_width / 2.0, 0.0, -room_depth / 2.0),
            Vec3::new(room_width / 2.0, room_height, -room_depth / 2.0 + wall_thickness),
            Vec3::new(0.0, 0.0, 1.0),
        );
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&back_wall.0);
        indices.extend(back_wall.1.iter().map(|i| i + base));
        walls.push(Aabb {
            min: Vec3::new(-room_width / 2.0, 0.0, -room_depth / 2.0),
            max: Vec3::new(room_width / 2.0, room_height, -room_depth / 2.0 + wall_thickness),
        });

        // Front wall (behind spawn) - with doorway
        let front_wall = create_wall(
            Vec3::new(-room_width / 2.0, 0.0, room_depth / 2.0 - wall_thickness),
            Vec3::new(room_width / 2.0, room_height, room_depth / 2.0),
            Vec3::new(0.0, 0.0, -1.0),
        );
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&front_wall.0);
        indices.extend(front_wall.1.iter().map(|i| i + base));
        walls.push(Aabb {
            min: Vec3::new(-room_width / 2.0, 0.0, room_depth / 2.0 - wall_thickness),
            max: Vec3::new(room_width / 2.0, room_height, room_depth / 2.0),
        });

        // Left wall
        let left_wall = create_wall(
            Vec3::new(-room_width / 2.0, 0.0, -room_depth / 2.0),
            Vec3::new(-room_width / 2.0 + wall_thickness, room_height, room_depth / 2.0),
            Vec3::new(1.0, 0.0, 0.0),
        );
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&left_wall.0);
        indices.extend(left_wall.1.iter().map(|i| i + base));
        walls.push(Aabb {
            min: Vec3::new(-room_width / 2.0, 0.0, -room_depth / 2.0),
            max: Vec3::new(-room_width / 2.0 + wall_thickness, room_height, room_depth / 2.0),
        });

        // Right wall
        let right_wall = create_wall(
            Vec3::new(room_width / 2.0 - wall_thickness, 0.0, -room_depth / 2.0),
            Vec3::new(room_width / 2.0, room_height, room_depth / 2.0),
            Vec3::new(-1.0, 0.0, 0.0),
        );
        let base = vertices.len() as u32;
        vertices.extend_from_slice(&right_wall.0);
        indices.extend(right_wall.1.iter().map(|i| i + base));
        walls.push(Aabb {
            min: Vec3::new(room_width / 2.0 - wall_thickness, 0.0, -room_depth / 2.0),
            max: Vec3::new(room_width / 2.0, room_height, room_depth / 2.0),
        });

        // Add some pillars for depth variation
        let pillar_positions = [
            Vec3::new(-3.0, 0.0, -3.0),
            Vec3::new(3.0, 0.0, -3.0),
            Vec3::new(-3.0, 0.0, 2.0),
            Vec3::new(3.0, 0.0, 2.0),
        ];

        for pos in pillar_positions {
            let pillar = create_pillar(pos, 0.4, room_height);
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&pillar.0);
            indices.extend(pillar.1.iter().map(|i| i + base));
            walls.push(Aabb {
                min: pos - Vec3::new(0.4, 0.0, 0.4),
                max: pos + Vec3::new(0.4, room_height, 0.4),
            });
        }

        Self {
            vertices,
            indices,
            walls,
            floor_y: 0.0,
        }
    }

    pub fn create_buffers(&self, device: &wgpu::Device) -> (wgpu::Buffer, wgpu::Buffer) {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Level Vertex Buffer"),
            contents: bytemuck::cast_slice(&self.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Level Index Buffer"),
            contents: bytemuck::cast_slice(&self.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        (vertex_buffer, index_buffer)
    }

    pub fn can_move_to(&self, position: Vec3, radius: f32) -> bool {
        // Check floor bounds
        if position.y < self.floor_y {
            return false;
        }

        // Check wall collisions
        for wall in &self.walls {
            if wall.contains_xz(position, radius) {
                return false;
            }
        }

        true
    }
}

fn create_wall(min: Vec3, max: Vec3, normal: Vec3) -> (Vec<Vertex>, Vec<u32>) {
    let n = normal.to_array();

    // Create a quad facing the normal direction
    let vertices = if normal.x.abs() > 0.5 {
        // YZ plane wall
        vec![
            Vertex { position: [min.x, min.y, min.z], normal: n },
            Vertex { position: [min.x, max.y, min.z], normal: n },
            Vertex { position: [min.x, max.y, max.z], normal: n },
            Vertex { position: [min.x, min.y, max.z], normal: n },
        ]
    } else {
        // XY plane wall (front/back)
        vec![
            Vertex { position: [min.x, min.y, min.z], normal: n },
            Vertex { position: [max.x, min.y, min.z], normal: n },
            Vertex { position: [max.x, max.y, min.z], normal: n },
            Vertex { position: [min.x, max.y, min.z], normal: n },
        ]
    };

    let indices = if normal.x > 0.0 || normal.z > 0.0 {
        vec![0, 1, 2, 0, 2, 3]
    } else {
        vec![0, 2, 1, 0, 3, 2]
    };

    (vertices, indices)
}

fn create_pillar(center: Vec3, radius: f32, height: f32) -> (Vec<Vertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // Simple box pillar (4 sides)
    let faces = [
        (Vec3::new(1.0, 0.0, 0.0), [1.0, 0.0, 0.0]),   // +X
        (Vec3::new(-1.0, 0.0, 0.0), [-1.0, 0.0, 0.0]), // -X
        (Vec3::new(0.0, 0.0, 1.0), [0.0, 0.0, 1.0]),   // +Z
        (Vec3::new(0.0, 0.0, -1.0), [0.0, 0.0, -1.0]), // -Z
    ];

    for (dir, normal) in faces {
        let base = vertices.len() as u32;

        let tangent = if dir.x.abs() > 0.5 {
            Vec3::new(0.0, 0.0, radius)
        } else {
            Vec3::new(radius, 0.0, 0.0)
        };

        let p0 = center + dir * radius - tangent;
        let p1 = center + dir * radius + tangent;
        let p2 = center + dir * radius + tangent + Vec3::new(0.0, height, 0.0);
        let p3 = center + dir * radius - tangent + Vec3::new(0.0, height, 0.0);

        vertices.push(Vertex { position: p0.to_array(), normal });
        vertices.push(Vertex { position: p1.to_array(), normal });
        vertices.push(Vertex { position: p2.to_array(), normal });
        vertices.push(Vertex { position: p3.to_array(), normal });

        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    (vertices, indices)
}
