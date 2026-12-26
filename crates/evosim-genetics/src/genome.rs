use rand::Rng;
use serde::{Deserialize, Serialize};

/// A list of genes between -1 and 1. Their meaning is up to the reader.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Genome {
    genes: Vec<f32>,
}

impl Genome {
    pub fn new(genes: Vec<f32>) -> Self {
        Self { genes }
    }

    pub fn random(len: usize, rng: &mut impl Rng) -> Self {
        Self { genes: (0..len).map(|_| rng.gen_range(-1.0..=1.0)).collect() }
    }

    pub fn len(&self) -> usize {
        self.genes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.genes.is_empty()
    }

    pub fn genes(&self) -> &[f32] {
        &self.genes
    }
}
