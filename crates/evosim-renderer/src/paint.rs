//! Flat shapes gathered into a single coloured mesh.

use std::f32::consts::TAU;

use bevy::{
    prelude::*,
    render::{mesh::PrimitiveTopology, render_asset::RenderAssetUsages},
};

pub fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Collects triangles. Later shapes are drawn over earlier ones.
#[derive(Default)]
pub struct Painter {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Painter {
    pub fn into_mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }

    pub fn triangle(&mut self, corners: [Vec2; 3], color: Color) {
        let color = color.to_linear().to_f32_array();
        for corner in corners {
            self.positions.push([corner.x, corner.y, 0.0]);
            self.colors.push(color);
        }
    }

    pub fn quad(&mut self, [a, b, c, d]: [Vec2; 4], color: Color) {
        self.triangle([a, b, c], color);
        self.triangle([a, c, d], color);
    }

    pub fn rect(&mut self, min: Vec2, max: Vec2, color: Color) {
        self.quad([min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)], color);
    }

    /// Fills an outline in which every corner is visible from the first one.
    pub fn fan(&mut self, outline: &[Vec2], color: Color) {
        for pair in outline[1..].windows(2) {
            self.triangle([outline[0], pair[0], pair[1]], color);
        }
    }

    pub fn ellipse(&mut self, center: Vec2, radius: Vec2, angle: f32, color: Color) {
        let outline: Vec<Vec2> = (0..20)
            .map(|i| {
                let on_circle = Vec2::from_angle(i as f32 / 20.0 * TAU) * radius;
                center + Vec2::from_angle(angle).rotate(on_circle)
            })
            .collect();
        self.fan(&outline, color);
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, color: Color) {
        self.ellipse(center, Vec2::splat(radius), 0.0, color);
    }

    pub fn line(&mut self, from: Vec2, to: Vec2, width: f32, color: Color) {
        let side = (to - from).normalize_or_zero().perp() * width * 0.5;
        self.quad([from - side, to - side, to + side, from + side], color);
    }

    /// A strip along `path`, given as points with a half width. Its left and
    /// right halves have their own colour.
    pub fn ribbon(&mut self, path: &[(Vec2, f32)], left: Color, right: Color) {
        let sides: Vec<Vec2> = (0..path.len())
            .map(|i| {
                let before = path[i.saturating_sub(1)].0;
                let after = path[(i + 1).min(path.len() - 1)].0;
                (after - before).normalize_or_zero().perp() * path[i].1
            })
            .collect();
        for i in 1..path.len() {
            let (a, b) = (path[i - 1].0, path[i].0);
            self.quad([a, b, b + sides[i], a + sides[i - 1]], left);
            self.quad([a, b, b - sides[i], a - sides[i - 1]], right);
        }
    }
}

/// Rounds the corners of a path of points and half widths.
pub fn smooth(path: &[(Vec2, f32)]) -> Vec<(Vec2, f32)> {
    const STEPS: usize = 6;
    let at = |i: isize| path[i.clamp(0, path.len() as isize - 1) as usize];
    let mut result = Vec::with_capacity(path.len() * STEPS);
    for i in 0..path.len() as isize - 1 {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for step in 0..STEPS {
            let t = step as f32 / STEPS as f32;
            // Catmull-Rom spline.
            let w = [
                ((-t + 2.0) * t - 1.0) * t * 0.5,
                ((3.0 * t - 5.0) * t * t + 2.0) * 0.5,
                ((-3.0 * t + 4.0) * t + 1.0) * t * 0.5,
                (t - 1.0) * t * t * 0.5,
            ];
            result.push((
                p0.0 * w[0] + p1.0 * w[1] + p2.0 * w[2] + p3.0 * w[3],
                (p0.1 * w[0] + p1.1 * w[1] + p2.1 * w[2] + p3.1 * w[3]).max(0.0),
            ));
        }
    }
    result.extend(path.last());
    result
}
