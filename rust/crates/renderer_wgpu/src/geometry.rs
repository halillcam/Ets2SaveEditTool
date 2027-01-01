//! Procedural 3D test geometry (shaded cab-over truck silhouette), ground grid, and locator gizmos.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

/// Vertex format for shaded solid geometry.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct LitVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

/// Vertex format for unlit ground grid lines.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct LineVertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
}

/// Indexed solid mesh data.
#[derive(Debug, Clone)]
pub struct SolidMeshData {
    pub vertices: Vec<LitVertex>,
    pub indices: Vec<u32>,
}

/// Builds a stylized, shaded multi-part cab-over test geometry sitting on Y=0.
///
/// No external assets are required. Phase 3 replaces this with parsed SCS `.pmd`/`.pmg` meshes.
pub fn build_test_scene_mesh() -> SolidMeshData {
    let mut mesh = SolidMeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };

    // Main chassis rails.
    push_box(&mut mesh, [0.0, 0.78, 0.0], [1.95, 0.28, 6.2], [0.16, 0.19, 0.23]);
    // Cab lower body.
    push_box(&mut mesh, [0.0, 1.72, 1.85], [2.42, 1.62, 2.35], [0.22, 0.45, 0.82]);
    // Cab upper roof fairing.
    push_box(&mut mesh, [0.0, 2.95, 1.72], [2.36, 0.88, 2.02], [0.28, 0.54, 0.90]);
    // Windshield band (slightly recessed dark slate).
    push_box(&mut mesh, [0.0, 2.18, 3.00], [2.14, 0.64, 0.10], [0.08, 0.11, 0.16]);
    // Front bumper / grille block.
    push_box(&mut mesh, [0.0, 0.74, 3.04], [2.44, 0.46, 0.34], [0.22, 0.25, 0.30]);
    // Fifth-wheel saddle placeholder.
    push_box(&mut mesh, [0.0, 1.06, -1.35], [1.05, 0.24, 0.95], [0.76, 0.49, 0.12]);
    // Side fuel tank blocks.
    push_box(&mut mesh, [-1.02, 0.72, 0.10], [0.46, 0.44, 1.60], [0.56, 0.60, 0.66]);
    push_box(&mut mesh, [1.02, 0.72, 0.10], [0.46, 0.44, 1.60], [0.56, 0.60, 0.66]);

    // Four simple wheel blocks resting cleanly on Y=0.
    let wheel_color = [0.10, 0.11, 0.13];
    let rim_color = [0.68, 0.72, 0.78];
    for (x, z) in [(-1.12, 1.95), (1.12, 1.95), (-1.12, -1.65), (1.12, -1.65)] {
        push_box(&mut mesh, [x, 0.48, z], [0.34, 0.96, 0.96], wheel_color);
        let rim_offset = if x < 0.0 { -0.18 } else { 0.18 };
        push_box(&mut mesh, [x + rim_offset, 0.48, z], [0.04, 0.48, 0.48], rim_color);
    }

    mesh
}

/// Builds a ground grid on Y=0 with distinct X (red) and Z (blue) center axes.
pub fn build_ground_grid(half_extent: i32, step: f32) -> Vec<LineVertex> {
    let mut vertices = Vec::with_capacity(((half_extent * 2 + 1) * 4) as usize);
    let max_coord = half_extent as f32 * step;

    for i in -half_extent..=half_extent {
        let coord = i as f32 * step;
        let is_major = i % 5 == 0;
        let base_color = if is_major {
            [0.24, 0.28, 0.34]
        } else {
            [0.14, 0.17, 0.21]
        };

        // Line parallel to Z axis.
        let z_color = if i == 0 { [0.22, 0.48, 0.85] } else { base_color };
        vertices.push(LineVertex {
            position: [coord, 0.0, -max_coord],
            color: z_color,
        });
        vertices.push(LineVertex {
            position: [coord, 0.0, max_coord],
            color: z_color,
        });

        // Line parallel to X axis.
        let x_color = if i == 0 { [0.82, 0.28, 0.26] } else { base_color };
        vertices.push(LineVertex {
            position: [-max_coord, 0.0, coord],
            color: x_color,
        });
        vertices.push(LineVertex {
            position: [max_coord, 0.0, coord],
            color: x_color,
        });
    }

    vertices
}

/// Vertex format for the analytical soft ground contact shadow quad.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct ShadowVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
}

/// Builds a ground contact shadow quad at `y = 0.004` spanning `[min_xz, max_xz]`
/// plus a soft penumbra border mapped to UV `[-1, 1]`.
pub fn build_contact_shadow_quad(min: Vec3, max: Vec3) -> [ShadowVertex; 6] {
    let pad_x = ((max.x - min.x) * 0.28).max(0.55);
    let pad_z = ((max.z - min.z) * 0.16).max(0.65);
    let x0 = min.x - pad_x;
    let x1 = max.x + pad_x;
    let z0 = min.z - pad_z;
    let z1 = max.z + pad_z;
    let y = 0.004;

    [
        ShadowVertex { position: [x0, y, z0], uv: [-1.0, -1.0] },
        ShadowVertex { position: [x1, y, z0], uv: [1.0, -1.0] },
        ShadowVertex { position: [x1, y, z1], uv: [1.0, 1.0] },
        ShadowVertex { position: [x0, y, z0], uv: [-1.0, -1.0] },
        ShadowVertex { position: [x1, y, z1], uv: [1.0, 1.0] },
        ShadowVertex { position: [x0, y, z1], uv: [-1.0, 1.0] },
    ]
}

/// Builds 3D RGB axis gizmo line segments for a list of world-space locator transforms.
pub fn build_locator_gizmos(transforms: &[Mat4], axis_length: f32) -> Vec<LineVertex> {
    let mut vertices = Vec::with_capacity(transforms.len() * 6);
    let len = axis_length.max(0.02);

    for transform in transforms {
        let origin = transform.transform_point3(Vec3::ZERO);
        let x_end = transform.transform_point3(Vec3::X * len);
        let y_end = transform.transform_point3(Vec3::Y * len);
        let z_end = transform.transform_point3(Vec3::Z * len);

        // X axis (red)
        vertices.push(LineVertex {
            position: origin.to_array(),
            color: [0.95, 0.25, 0.25],
        });
        vertices.push(LineVertex {
            position: x_end.to_array(),
            color: [0.95, 0.25, 0.25],
        });

        // Y axis (green)
        vertices.push(LineVertex {
            position: origin.to_array(),
            color: [0.25, 0.92, 0.35],
        });
        vertices.push(LineVertex {
            position: y_end.to_array(),
            color: [0.25, 0.92, 0.35],
        });

        // Z axis (cyan-blue)
        vertices.push(LineVertex {
            position: origin.to_array(),
            color: [0.25, 0.65, 0.98],
        });
        vertices.push(LineVertex {
            position: z_end.to_array(),
            color: [0.25, 0.65, 0.98],
        });
    }

    vertices
}

fn push_box(mesh: &mut SolidMeshData, center: [f32; 3], size: [f32; 3], color: [f32; 3]) {
    let hx = size[0] * 0.5;
    let hy = size[1] * 0.5;
    let hz = size[2] * 0.5;
    let [cx, cy, cz] = center;

    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        // +Z (front)
        (
            [0.0, 0.0, 1.0],
            [
                [cx - hx, cy - hy, cz + hz],
                [cx + hx, cy - hy, cz + hz],
                [cx + hx, cy + hy, cz + hz],
                [cx - hx, cy + hy, cz + hz],
            ],
        ),
        // -Z (back)
        (
            [0.0, 0.0, -1.0],
            [
                [cx + hx, cy - hy, cz - hz],
                [cx - hx, cy - hy, cz - hz],
                [cx - hx, cy + hy, cz - hz],
                [cx + hx, cy + hy, cz - hz],
            ],
        ),
        // +X (right)
        (
            [1.0, 0.0, 0.0],
            [
                [cx + hx, cy - hy, cz + hz],
                [cx + hx, cy - hy, cz - hz],
                [cx + hx, cy + hy, cz - hz],
                [cx + hx, cy + hy, cz + hz],
            ],
        ),
        // -X (left)
        (
            [-1.0, 0.0, 0.0],
            [
                [cx - hx, cy - hy, cz - hz],
                [cx - hx, cy - hy, cz + hz],
                [cx - hx, cy + hy, cz + hz],
                [cx - hx, cy + hy, cz - hz],
            ],
        ),
        // +Y (top)
        (
            [0.0, 1.0, 0.0],
            [
                [cx - hx, cy + hy, cz + hz],
                [cx + hx, cy + hy, cz + hz],
                [cx + hx, cy + hy, cz - hz],
                [cx - hx, cy + hy, cz - hz],
            ],
        ),
        // -Y (bottom)
        (
            [0.0, -1.0, 0.0],
            [
                [cx - hx, cy - hy, cz - hz],
                [cx + hx, cy - hy, cz - hz],
                [cx + hx, cy - hy, cz + hz],
                [cx - hx, cy - hy, cz + hz],
            ],
        ),
    ];

    for (normal, corners) in faces {
        let base_index = mesh.vertices.len() as u32;
        for position in corners {
            mesh.vertices.push(LitVertex {
                position,
                normal,
                color,
            });
        }
        mesh.indices.extend_from_slice(&[
            base_index,
            base_index + 1,
            base_index + 2,
            base_index,
            base_index + 2,
            base_index + 3,
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scene_mesh_has_valid_indices() {
        let mesh = build_test_scene_mesh();
        assert!(!mesh.vertices.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0);
        let vertex_count = mesh.vertices.len() as u32;
        assert!(mesh.indices.iter().all(|&index| index < vertex_count));
    }

    #[test]
    fn ground_grid_produces_paired_line_vertices() {
        let grid = build_ground_grid(12, 1.0);
        assert_eq!(grid.len(), (25 * 4));
        assert!(grid.iter().all(|v| v.position[1] == 0.0));
    }

    #[test]
    fn contact_shadow_quad_pads_vehicle_footprint() {
        let min = Vec3::new(-1.2, 0.0, -3.5);
        let max = Vec3::new(1.2, 3.8, 3.0);
        let quad = build_contact_shadow_quad(min, max);
        assert_eq!(quad.len(), 6);
        assert!(quad.iter().all(|v| (v.position[1] - 0.004).abs() < 1e-6));
        assert!(quad.iter().any(|v| v.position[0] < min.x));
        assert!(quad.iter().any(|v| v.position[0] > max.x));
        assert!(quad.iter().any(|v| v.position[2] < min.z));
        assert!(quad.iter().any(|v| v.position[2] > max.z));
    }
}
