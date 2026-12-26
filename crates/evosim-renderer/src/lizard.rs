//! Draws a lizard: skin, or bones and muscles.

use bevy::prelude::*;
use evosim_core::{
    body::{Limb, Muscle, CHEST, LIMBS, PELVIS},
    Creature,
};

use crate::paint::{rgb, smooth, Painter};

const SKIN_LIGHT: u32 = 0x6cc42f;
const SKIN_DARK: u32 = 0x4fa31f;
const LEG: u32 = 0x57ad24;
const TOE: u32 = 0x3f8a1c;
const TOE_HOLDING: u32 = 0xe9f09a;
const BONE: u32 = 0xf7efdc;
const MUSCLE_REST: u32 = 0xf4727a;
const MUSCLE_WORKING: u32 = 0xd3122f;

pub fn draw(painter: &mut Painter, lizard: &Creature, xray: bool) {
    for (limb, holding) in LIMBS.iter().zip(lizard.holding()) {
        draw_leg(painter, lizard, limb, holding);
    }
    draw_body(painter, lizard);
    if xray {
        draw_muscles(painter, lizard);
        draw_bones(painter, lizard);
        draw_gaze(painter, lizard);
    }
}

/// What the brain is looking at.
fn draw_gaze(painter: &mut Painter, lizard: &Creature) {
    for patch in lizard.seen().into_iter().flatten() {
        painter.line(lizard.position(CHEST), patch.center, 0.018, rgb(BONE).with_alpha(0.5));
        painter.circle(patch.center, 0.06, rgb(BONE));
    }
    let pelvis = lizard.position(PELVIS).y;
    if let Some(branch) = lizard.tree().branches(lizard.time()).find(|b| b.y > pelvis) {
        painter.line(lizard.position(CHEST), branch, 0.018, rgb(MUSCLE_WORKING).with_alpha(0.6));
    }
}

fn draw_body(painter: &mut Painter, lizard: &Creature) {
    let p = lizard.phenotype();
    let (chest, pelvis) = (lizard.position(CHEST), lizard.position(PELVIS));
    let up = (chest - pelvis).normalize_or(Vec2::Y);
    let at = |distance: f32| chest + up * distance;

    let mut path = vec![
        (at(0.56), 0.02),
        (at(0.51), 0.075),
        (at(0.36), 0.145),
        (at(0.22), 0.135),
        (at(0.11), 0.105),
        (chest, p.shoulder * 0.62),
        (chest.lerp(pelvis, 0.45), p.shoulder * 0.5 + 0.07),
        (pelvis, p.hip * 0.62),
    ];
    let tail = lizard.tail();
    for (i, joint) in tail.into_iter().enumerate() {
        let left = 1.0 - (i + 1) as f32 / tail.len() as f32;
        path.push((joint, 0.012 + 0.1 * left));
    }
    // The path goes from head to tail, so its left is our right.
    painter.ribbon(&smooth(&path), rgb(SKIN_DARK), rgb(SKIN_LIGHT));

    for side in [-1.0, 1.0] {
        let eye = at(0.33) + up.perp() * side * 0.125;
        if lizard.is_stunned() {
            for tilt in [0.8, -0.8] {
                let arm = Vec2::from_angle(up.to_angle() + tilt) * 0.06;
                painter.line(eye - arm, eye + arm, 0.026, rgb(0x14180f));
            }
            continue;
        }
        painter.ellipse(eye, Vec2::new(0.065, 0.034), up.to_angle() + side * 0.12, rgb(0x14180f));
        painter.circle(eye + up * 0.025, 0.012, rgb(0xffffff));
    }
}

fn draw_leg(painter: &mut Painter, lizard: &Creature, limb: &Limb, holding: bool) {
    let [root, mid, end] = [limb.root, limb.mid, limb.end].map(|i| lizard.position(i));
    let leg = [(root, 0.1), (root.lerp(mid, 0.5), 0.085), (mid, 0.07), (end, 0.045)];
    painter.circle(root, 0.1, rgb(LEG));
    painter.ribbon(&smooth(&leg), rgb(LEG), rgb(LEG));

    let forward = (end - mid).to_angle();
    for toe in -2..=2 {
        let reach = if toe == 0 { 0.17 } else { 0.15 };
        let tip = end + Vec2::from_angle(forward + toe as f32 * 0.62) * reach;
        painter.line(end, tip, 0.032, rgb(LEG));
        painter.circle(tip, 0.034, rgb(if holding { TOE_HOLDING } else { TOE }));
    }
    painter.circle(end, 0.055, rgb(LEG));
}

fn draw_bones(painter: &mut Painter, lizard: &Creature) {
    let mut bone = |a: usize, b: usize| {
        painter.line(lizard.position(a), lizard.position(b), 0.03, rgb(BONE));
    };
    bone(CHEST, PELVIS);
    for limb in LIMBS {
        bone(if limb.is_arm { CHEST } else { PELVIS }, limb.root);
        bone(limb.root, limb.mid);
        bone(limb.mid, limb.end);
    }
    for limb in LIMBS {
        painter.circle(lizard.position(limb.root), 0.032, rgb(BONE));
        painter.circle(lizard.position(limb.mid), 0.034, rgb(BONE));
        painter.circle(lizard.position(limb.end), 0.026, rgb(BONE));
    }
    painter.circle(lizard.position(CHEST), 0.05, rgb(BONE));
    painter.circle(lizard.position(PELVIS), 0.05, rgb(BONE));
}

fn draw_muscles(painter: &mut Painter, lizard: &Creature) {
    let strength = |muscle: Muscle| lizard.phenotype().strength[muscle as usize];
    let (chest, pelvis) = (lizard.position(CHEST), lizard.position(PELVIS));

    for limb in LIMBS {
        let color = |muscle: Muscle| {
            let effort = lizard.activation(usize::from(limb.side > 0.0), muscle);
            rgb(MUSCLE_REST).mix(&rgb(MUSCLE_WORKING), effort)
        };
        let [root, mid] = [limb.root, limb.mid].map(|i| lizard.position(i));
        // Side of the limb facing the head when it sticks out.
        let front = (mid - root).normalize_or_zero().perp() * limb.side;

        // Muscles that flank the bone: raising ones in front, lowering ones behind.
        let mut spindle = |muscle: Muscle, from: Vec2, to: Vec2, side: f32| {
            let half = 0.018 + 0.05 * strength(muscle);
            let bulge = front * side * half * 0.75;
            let path = [
                (from, 0.012),
                (from.lerp(to, 0.3) + bulge, half * 0.85),
                (from.lerp(to, 0.6) + bulge, half * 0.8),
                (to, 0.01),
            ];
            painter.ribbon(&smooth(&path), color(muscle), color(muscle));
        };

        // The big triangles of the back, one half per side, as wide as they are strong.
        if limb.is_arm {
            let tip = chest.lerp(pelvis, 0.2 + 0.3 * strength(Muscle::Dorsal));
            spindle(Muscle::Triceps, root.lerp(mid, 0.1), mid, -1.0);
            spindle(Muscle::Biceps, root.lerp(mid, 0.2), mid, 1.0);
            spindle(Muscle::Deltoid, root.lerp(chest, 0.3), root.lerp(mid, 0.5), 1.0);
            painter.triangle([chest, root, tip], color(Muscle::Dorsal));
        } else {
            let tip = pelvis.lerp(chest, 0.2 + 0.3 * strength(Muscle::HipFlexor));
            spindle(Muscle::Quadriceps, root.lerp(mid, 0.1), mid, 1.0);
            spindle(Muscle::Hamstring, root.lerp(mid, 0.2), mid, -1.0);
            spindle(Muscle::Glute, root.lerp(pelvis, 0.4), root.lerp(mid, 0.55), -1.0);
            painter.triangle([pelvis, root, tip], color(Muscle::HipFlexor));
        }
    }
}
