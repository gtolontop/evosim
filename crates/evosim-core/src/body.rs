//! The fixed body plan shared by every lizard.
//!
//! ```text
//!   hand                              hand
//!      \                              /
//!      elbow--shoulder--CHEST--shoulder--elbow
//!                         |
//!                       spine
//!                         |
//!        knee----hip----PELVIS----hip----knee
//!       /                 |                 \
//!    foot                tail               foot
//! ```
//!
//! Evolution changes the lengths, the strengths and the gait, never the plan.

pub const CHEST: usize = 0;
pub const PELVIS: usize = 1;
pub const PARTICLES: usize = 14;
/// The tail hangs from the pelvis. It follows the body without pulling on it.
pub const TAIL_SEGMENTS: usize = 7;

/// One leg: `root` is the shoulder or hip, `mid` the elbow or knee, `end` the
/// hand or foot.
#[derive(Debug, Clone, Copy)]
pub struct Limb {
    pub root: usize,
    pub mid: usize,
    pub end: usize,
    /// -1 on the left, +1 on the right.
    pub side: f32,
    pub is_arm: bool,
}

pub const LIMBS: [Limb; 4] = [
    Limb { root: 2, mid: 4, end: 6, side: -1.0, is_arm: true },
    Limb { root: 3, mid: 5, end: 7, side: 1.0, is_arm: true },
    Limb { root: 8, mid: 10, end: 12, side: -1.0, is_arm: false },
    Limb { root: 9, mid: 11, end: 13, side: 1.0, is_arm: false },
];

/// The eight muscle groups. Each joint has two that work against each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Muscle {
    /// Raises the arm.
    Deltoid,
    /// Pulls the arm down, which lifts the body once the hand holds on.
    Dorsal,
    /// Bends the elbow.
    Biceps,
    /// Straightens the elbow.
    Triceps,
    /// Raises the thigh.
    HipFlexor,
    /// Pushes the thigh down.
    Glute,
    /// Straightens the knee.
    Quadriceps,
    /// Bends the knee.
    Hamstring,
}

pub const MUSCLE_GROUPS: usize = 8;

pub const MUSCLES: [Muscle; MUSCLE_GROUPS] = [
    Muscle::Deltoid,
    Muscle::Dorsal,
    Muscle::Biceps,
    Muscle::Triceps,
    Muscle::HipFlexor,
    Muscle::Glute,
    Muscle::Quadriceps,
    Muscle::Hamstring,
];

impl Muscle {
    pub fn name(self) -> &'static str {
        match self {
            Muscle::Deltoid => "deltoid",
            Muscle::Dorsal => "dorsal",
            Muscle::Biceps => "biceps",
            Muscle::Triceps => "triceps",
            Muscle::HipFlexor => "hip flexor",
            Muscle::Glute => "glute",
            Muscle::Quadriceps => "quadriceps",
            Muscle::Hamstring => "hamstring",
        }
    }
}
