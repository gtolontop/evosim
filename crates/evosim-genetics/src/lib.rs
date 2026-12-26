//! Genomes, mutations and natural selection. Knows nothing about lizards.

mod genome;
mod mutation;
mod selection;

pub use genome::Genome;
pub use mutation::{cross, mutate, MutationConfig};
pub use selection::{next_generation, rank, survivor_count};
