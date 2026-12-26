//! The jungle, drawn once at startup.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use evosim_core::{GROUND_Y, TRUNK_HALF_WIDTH};

use crate::paint::{rgb, smooth, Painter};

/// Height of the trees, well above what a lizard can climb in ten seconds.
const TOP: f32 = 90.0;

type Draw = fn(&mut Painter);

/// Part of the scenery that follows the camera by `follow`: 0 stands still in
/// the world, 1 is infinitely far away.
#[derive(Component)]
pub struct Layer {
    pub follow: f32,
}

pub fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let material = materials.add(Color::WHITE);
    let layers: [(f32, f32, Draw); 5] = [
        (-50.0, 1.0, sky),
        (-40.0, 0.9, far_trees),
        (-30.0, 0.8, near_trees),
        (-20.0, 0.0, ground),
        (-10.0, 0.0, tree),
    ];
    for (z, follow, draw) in layers {
        let mut painter = Painter::default();
        draw(&mut painter);
        commands.spawn((
            Layer { follow },
            Mesh2d(meshes.add(painter.into_mesh())),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, z),
        ));
    }

    for height in (-5..TOP as i32).step_by(5) {
        commands.spawn((
            Text2d::new(format!("{height} m")),
            TextFont { font_size: 40.0, ..default() },
            TextColor(rgb(0xf3d9c4).with_alpha(0.55)),
            Transform::from_xyz(TRUNK_HALF_WIDTH - 0.55, height as f32 + 0.2, -5.0)
                .with_scale(Vec3::splat(0.006)),
        ));
    }
}

/// Repeatable noise between 0 and 1.
fn noise(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) & 0xffff) as f32 / 65535.0
}

fn sky(painter: &mut Painter) {
    let (high, low) = (rgb(0x86c79a), rgb(0xf4e6b8));
    let bands = 40;
    for i in 0..bands {
        let y = |i: i32| -7.0 + 14.0 * i as f32 / bands as f32;
        let color = low.mix(&high, (i as f32 / bands as f32).powf(0.8));
        painter.rect(Vec2::new(-30.0, y(i)), Vec2::new(30.0, y(i + 1) + 0.01), color);
    }
    for (x, y, length) in [(-7.5, 2.6, 3.2), (5.0, 1.5, 2.6), (8.5, 3.6, 3.8), (-3.8, 0.4, 1.8)] {
        let cloud =
            [(x, 0.0), (x + length * 0.3, 0.2), (x + length, 0.08), (x + length * 0.9, 0.0)];
        painter.fan(&cloud.map(|(x, dy)| Vec2::new(x, y + dy)), rgb(0xfbf5d8));
    }
}

fn far_trees(painter: &mut Painter) {
    let color = rgb(0xa9cda4);
    hills(painter, GROUND_Y + 3.0, 1.1, 11, color);
    for i in 0..15 {
        let x = -17.0 + i as f32 * 2.4 + noise(i) * 1.4;
        let y = GROUND_Y + 4.8 + noise(i + 50) * 1.6;
        painter.line(Vec2::new(x, y - 4.0), Vec2::new(x, y), 0.16, color);
        crown(painter, Vec2::new(x, y), 1.0 + noise(i + 90) * 0.8, i, [color; 3]);
    }
}

fn near_trees(painter: &mut Painter) {
    let color = rgb(0x7fa86f);
    let base = GROUND_Y + 1.0;
    hills(painter, base, 0.9, 23, color);
    for i in 0..11 {
        let x = -17.0 + i as f32 * 3.4 + noise(i + 7) * 1.6;
        let height = 2.8 + noise(i + 31) * 2.2;
        if i % 2 == 0 {
            palm(painter, Vec2::new(x, base), height, noise(i + 3) - 0.5, [color; 3]);
        } else {
            let top = Vec2::new(x, base + height + 0.6);
            painter.line(Vec2::new(x, base), top, 0.35, color);
            crown(painter, top, 1.9, i + 40, [color; 3]);
        }
    }
}

fn hills(painter: &mut Painter, y: f32, swell: f32, seed: u32, color: Color) {
    let top = |i: u32| Vec2::new(-20.0 + i as f32 * 2.0, y + noise(seed + i) * swell);
    for i in 0..20 {
        let (a, b) = (top(i), top(i + 1));
        painter.quad([Vec2::new(a.x, y - 14.0), Vec2::new(b.x, y - 14.0), b, a], color);
    }
}

/// Foliage as a few flat facets: `[shade, middle, light]`.
fn crown(
    painter: &mut Painter,
    center: Vec2,
    size: f32,
    seed: u32,
    [shade, middle, light]: [Color; 3],
) {
    let outline = |scale: Vec2, shift: Vec2, salt: u32| -> Vec<Vec2> {
        (0..11)
            .map(|i| {
                let radius = 0.82 + noise(seed * 31 + i + salt) * 0.3;
                center
                    + shift * size
                    + Vec2::from_angle(i as f32 / 11.0 * TAU) * radius * scale * size
            })
            .collect()
    };
    let centered = |painter: &mut Painter, points: Vec<Vec2>, color: Color| {
        let middle = points.iter().sum::<Vec2>() / points.len() as f32;
        let mut fan = vec![middle];
        fan.extend(&points);
        fan.push(points[0]);
        painter.fan(&fan, color);
    };
    centered(painter, outline(Vec2::new(1.45, 0.62), Vec2::new(0.0, -0.1), 0), shade);
    centered(painter, outline(Vec2::new(1.38, 0.5), Vec2::new(0.0, 0.08), 0), middle);
    centered(painter, outline(Vec2::new(0.62, 0.2), Vec2::new(-0.35, 0.26), 17), light);
    centered(painter, outline(Vec2::new(0.24, 0.1), Vec2::new(0.62, 0.05), 29), shade);
}

/// `[trunk, dark leaf, light leaf]`.
fn palm(
    painter: &mut Painter,
    base: Vec2,
    height: f32,
    lean: f32,
    [bark, dark, light]: [Color; 3],
) {
    let top = base + Vec2::new(lean * height * 0.5, height);
    let middle = base.lerp(top, 0.5) - Vec2::X * lean * 0.35;
    let width = 0.05 + height * 0.022;
    painter.ribbon(
        &smooth(&[(base, width * 1.4), (middle, width), (top, width * 0.9)]),
        bark,
        bark,
    );
    for i in 0..9 {
        let angle = PI * (-0.12 + 1.24 * i as f32 / 8.0);
        let length = height * (0.42 + 0.08 * noise(i + 60));
        let along =
            |t: f32| top + Vec2::from_angle(angle) * length * t - Vec2::Y * length * 0.55 * t * t;
        let leaf = [
            (top, 0.02),
            (along(0.35), length * 0.11),
            (along(0.7), length * 0.1),
            (along(1.0), 0.0),
        ];
        painter.ribbon(&smooth(&leaf), dark, light);
    }
}

/// A tuft of pointed leaves.
fn agave(painter: &mut Painter, base: Vec2, size: f32, dark: Color, light: Color) {
    for i in [0, 8, 1, 7, 2, 6, 3, 5, 4] {
        let angle = PI * (0.06 + 0.88 * i as f32 / 8.0);
        let length = size * (0.72 + 0.28 * angle.sin());
        let tip = base + Vec2::from_angle(angle) * length;
        let middle = base.lerp(tip, 0.45) + Vec2::Y * size * 0.05;
        painter.ribbon(&[(base, size * 0.05), (middle, size * 0.09), (tip, 0.0)], dark, light);
    }
}

fn ground(painter: &mut Painter) {
    let bark = rgb(0x6d4a2c);
    let leaves = [rgb(0x4d6b1c), rgb(0x86a024), rgb(0xa9bf35)];

    // Slim trees on both sides, with foliage all the way up.
    for (x, seed) in [(-9.0, 1), (9.6, 2)] {
        painter.rect(Vec2::new(x - 0.55, GROUND_Y), Vec2::new(x + 0.1, TOP), bark);
        painter.rect(Vec2::new(x + 0.1, GROUND_Y), Vec2::new(x + 0.55, TOP), rgb(0x573820));
        for i in 0..22 {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let y = GROUND_Y + 6.0 + i as f32 * 3.9 + noise(i * 7 + seed) * 1.6;
            branch(painter, Vec2::new(x, y), side * 1.9, 0.85, i + seed * 100, leaves);
        }
    }

    palm(
        painter,
        Vec2::new(5.4, GROUND_Y),
        5.2,
        0.12,
        [rgb(0x8a4a2f), rgb(0x3e6428), rgb(0x7fa52f)],
    );
    palm(
        painter,
        Vec2::new(-5.6, GROUND_Y),
        3.6,
        -0.3,
        [rgb(0x7d452d), rgb(0x365b27), rgb(0x6f962c)],
    );

    // Earth, then grass with a ragged lower edge.
    painter.rect(Vec2::new(-30.0, GROUND_Y - 8.0), Vec2::new(30.0, GROUND_Y), rgb(0x74402b));
    for i in 0..46 {
        let x = -23.0 + i as f32 + noise(i + 5) * 0.6;
        let (top, bottom) = (GROUND_Y - 0.3, GROUND_Y - 1.0 - noise(i + 77) * 1.6);
        let streak = [Vec2::new(x, top), Vec2::new(x + 0.45, top), Vec2::new(x + 0.2, bottom)];
        painter.triangle(streak, rgb(0x5f3323));
    }
    painter.rect(
        Vec2::new(-30.0, GROUND_Y - 0.32),
        Vec2::new(30.0, GROUND_Y + 0.12),
        rgb(0x86a024),
    );
    painter.rect(
        Vec2::new(-30.0, GROUND_Y + 0.04),
        Vec2::new(30.0, GROUND_Y + 0.12),
        rgb(0xb0c63c),
    );
    for i in 0..80 {
        let x = -24.0 + i as f32 * 0.6;
        let depth = 0.12 + noise(i + 200) * 0.26;
        let y = GROUND_Y - 0.32;
        let tooth = [Vec2::new(x, y), Vec2::new(x + 0.6, y), Vec2::new(x + 0.3, y - depth)];
        painter.triangle(tooth, rgb(0x86a024));
    }

    for (x, size) in [(-7.2, 1.5), (-3.9, 0.9), (3.7, 1.1), (7.6, 1.6), (-10.6, 1.2), (11.0, 1.3)] {
        agave(painter, Vec2::new(x, GROUND_Y + 0.05), size, rgb(0x335a2a), rgb(0x6d9630));
    }
    for (x, size) in [(-5.0, 0.24), (3.0, 0.2), (6.7, 0.28)] {
        let at = |dx: f32, dy: f32| Vec2::new(x + dx * size, GROUND_Y + 0.08 + dy * size);
        painter.fan(
            &[at(-1.0, 0.0), at(1.0, 0.0), at(0.8, 0.8), at(0.0, 1.15), at(-0.8, 0.7)],
            rgb(0x8d5a41),
        );
        painter.fan(&[at(-0.8, 0.7), at(0.1, 0.5), at(0.8, 0.8), at(0.0, 1.15)], rgb(0xb27a59));
    }
}

/// A branch growing sideways from `from`, holding a crown of leaves.
fn branch(painter: &mut Painter, from: Vec2, reach: f32, size: f32, seed: u32, leaves: [Color; 3]) {
    let elbow = from + Vec2::new(reach * 0.75, reach.abs() * 0.3);
    let top = elbow + Vec2::new(reach * 0.12, 0.9 * size);
    painter.ribbon(
        &[(from, 0.2 * size), (elbow, 0.15 * size), (top, 0.12 * size)],
        rgb(0x6d4a2c),
        rgb(0x573820),
    );
    for i in 0..3 {
        let x = top.x + (i as f32 - 1.0 + noise(seed + i) * 0.6) * size * 0.8;
        let length = size * (0.8 + noise(seed + i + 9) * 1.3);
        painter.line(Vec2::new(x, top.y), Vec2::new(x, top.y - length), 0.045, leaves[0]);
    }
    crown(painter, top, size, seed, leaves);
}

/// The tree the lizards climb.
fn tree(painter: &mut Painter) {
    const COLUMNS: u32 = 4;
    const ROW_HEIGHT: f32 = 1.5;
    let rows = ((TOP - GROUND_Y) / ROW_HEIGHT) as u32;

    for i in 0..9 {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let from = Vec2::new(side * TRUNK_HALF_WIDTH, 1.5 + i as f32 * 8.0);
        branch(
            painter,
            from,
            side * 2.9,
            1.5,
            i + 300,
            [rgb(0x5d7a1d), rgb(0x9fb728), rgb(0xc4d640)],
        );
    }

    let corner = |column: u32, row: u32| {
        let seed = row * 16 + column;
        let across = column as f32 / COLUMNS as f32 * 2.0 - 1.0;
        let flare = 1.0 + 0.35 * (-(row as f32) * 0.9).exp();
        // Outer edges and the foot of the tree stay straight.
        let inside = column > 0 && column < COLUMNS && row > 0;
        let jitter = |salt: u32| if inside { noise(seed + salt) - 0.5 } else { 0.0 };
        Vec2::new(
            (across * (TRUNK_HALF_WIDTH + 0.15) + jitter(1000) * 0.7) * flare,
            GROUND_Y + (row as f32 + jitter(2000) * 0.8) * ROW_HEIGHT,
        )
    };
    let (light, dark) = (rgb(0xa9593a), rgb(0x74382a));
    for row in 0..rows {
        for column in 0..COLUMNS {
            let [a, b, c, d] =
                [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(x, y)| corner(column + x, row + y));
            for (half, triangle) in [[a, b, c], [a, c, d]].into_iter().enumerate() {
                // Light comes from the left.
                let across = triangle.iter().map(|p| p.x).sum::<f32>() / 3.0 / TRUNK_HALF_WIDTH;
                let grain = noise(row * 64 + column * 2 + half as u32 + 5000) - 0.5;
                let shade = (0.5 + across * 0.42 + grain * 0.34).clamp(0.0, 1.0);
                painter.triangle(triangle, light.mix(&dark, shade));
            }
        }
    }

    for height in (-5..TOP as i32).step_by(5) {
        let y = height as f32;
        let from = Vec2::new(TRUNK_HALF_WIDTH - 0.95, y);
        painter.line(from, Vec2::new(TRUNK_HALF_WIDTH + 0.15, y), 0.03, rgb(0xcf8f6e));
    }
    for x in [-2.7, -2.1, 1.9, 2.6] {
        agave(painter, Vec2::new(x, GROUND_Y + 0.05), 0.5, rgb(0x5f8426), rgb(0x9bb832));
    }
}
