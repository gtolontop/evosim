//! Reads a [`Genome`] as a lizard: bone lengths, muscles, clock, gait and brain.
//!
//! | Genes  | Meaning                                                       |
//! |--------|---------------------------------------------------------------|
//! | 0..8   | spine, shoulders, hips, upper arm, forearm, thigh, shin, tail |
//! | 8..16  | strength of each muscle group                                 |
//! | 16     | clock period                                                  |
//! | 17..65 | 4 poses, each with 8 joint angles then 4 grips                |
//! | 65..   | connections of the brain                                      |

use std::ops::RangeInclusive;

use evosim_genetics::Genome;

use crate::{
    body::MUSCLE_GROUPS,
    brain::{Brain, BRAIN_GENES},
};

pub const POSES: usize = 4;
const POSE_GENES: usize = 12;
const STRENGTH_GENES: usize = 8;
const CLOCK_GENE: usize = STRENGTH_GENES + MUSCLE_GROUPS;
const FIRST_POSE_GENE: usize = CLOCK_GENE + 1;
/// Genes from this one on belong to the brain.
pub const FIRST_BRAIN_GENE: usize = FIRST_POSE_GENE + POSES * POSE_GENES;
pub const GENOME_LEN: usize = FIRST_BRAIN_GENE + BRAIN_GENES;

/// How far the arm or thigh can go below and above the horizontal, in radians.
pub const ROOT_RANGE: RangeInclusive<f32> = -1.1..=1.2;
/// How far an elbow or knee can bend, in radians.
pub const BEND_RANGE: RangeInclusive<f32> = 0.15..=2.3;

/// What the lizard tries to do during one quarter of its cycle.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    /// Angle of each arm and thigh above the horizontal, in [`LIMBS`] order.
    ///
    /// [`LIMBS`]: crate::body::LIMBS
    pub root: [f32; 4],
    /// Bend of each elbow and knee.
    pub bend: [f32; 4],
    /// Feet with a positive value hold on to the bark.
    pub grip: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct Phenotype {
    pub spine: f32,
    pub shoulder: f32,
    pub hip: f32,
    pub upper_arm: f32,
    pub forearm: f32,
    pub thigh: f32,
    pub shin: f32,
    pub tail: f32,
    /// Share of the maximum torque, per muscle group.
    pub strength: [f32; MUSCLE_GROUPS],
    /// Seconds taken to go through all the poses once.
    pub period: f32,
    pub poses: [Pose; POSES],
    pub(crate) brain: Brain,
}

impl Phenotype {
    /// # Panics
    ///
    /// Panics if the genome does not have [`GENOME_LEN`] genes.
    pub fn from_genome(genome: &Genome) -> Self {
        assert_eq!(genome.len(), GENOME_LEN, "wrong genome length");
        let genes = genome.genes();
        let read = |i: usize, range: RangeInclusive<f32>| {
            range.start() + (genes[i] + 1.0) * 0.5 * (range.end() - range.start())
        };

        let poses = std::array::from_fn(|p| {
            let first = FIRST_POSE_GENE + p * POSE_GENES;
            Pose {
                root: std::array::from_fn(|l| read(first + l, ROOT_RANGE)),
                bend: std::array::from_fn(|l| read(first + 4 + l, BEND_RANGE)),
                grip: std::array::from_fn(|l| genes[first + 8 + l]),
            }
        });

        Self {
            spine: read(0, 0.7..=1.3),
            shoulder: read(1, 0.16..=0.34),
            hip: read(2, 0.14..=0.3),
            upper_arm: read(3, 0.25..=0.6),
            forearm: read(4, 0.25..=0.6),
            thigh: read(5, 0.25..=0.6),
            shin: read(6, 0.25..=0.6),
            tail: read(7, 1.2..=2.0),
            strength: std::array::from_fn(|m| read(STRENGTH_GENES + m, 0.03..=1.0)),
            // Logarithmic, so that speeding up is as easy for a fast lizard as
            // for a slow one.
            period: read(CLOCK_GENE, 0.35_f32.ln()..=5.0_f32.ln()).exp(),
            poses,
            brain: Brain::from_genes(&genes[FIRST_BRAIN_GENE..]),
        }
    }

    /// Total muscle, left and right sides together, from 0 to 16.
    pub fn muscle_mass(&self) -> f32 {
        2.0 * self.strength.iter().sum::<f32>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extreme_genes_stay_in_range() {
        for (gene, period) in [(-1.0, 0.35), (1.0, 5.0)] {
            let p = Phenotype::from_genome(&Genome::new(vec![gene; GENOME_LEN]));
            assert!((p.period - period).abs() < 1e-4);
            assert!(p.strength.iter().all(|s| (0.0..=1.0).contains(s)));
            assert!(p.poses.iter().all(|q| q.grip == [gene; 4]));
        }
    }

    #[test]
    #[should_panic(expected = "wrong genome length")]
    fn genomes_of_another_length_are_rejected() {
        Phenotype::from_genome(&Genome::new(vec![0.0; 52]));
    }
}
