//! Physics of the climbing lizards: no graphics, fully deterministic.
//!
//! The trunk is seen from the front. The lizard lies flat against it, and its
//! four feet can hold on to any point of the bark.

pub mod body;
pub mod creature;
pub mod phenotype;
mod solver;

pub use creature::{Creature, Evaluation, DT, EVAL_STEPS, GROUND_Y, TRUNK_HALF_WIDTH};
pub use phenotype::{Phenotype, GENOME_LEN};
