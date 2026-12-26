//! Physics of the climbing lizards: no graphics, fully deterministic.
//!
//! The trunk is seen from the front. The lizard lies flat against it, and its
//! four feet can hold on to the bark, but not to its smooth patches.

pub mod body;
mod brain;
pub mod creature;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod phenotype;
mod solver;
pub mod tree;

pub use creature::{Creature, Evaluation, DT, EVAL_STEPS, GROUND_Y, TRUNK_HALF_WIDTH};
pub use phenotype::{Phenotype, FIRST_BRAIN_GENE, GENOME_LEN};
pub use tree::Tree;
