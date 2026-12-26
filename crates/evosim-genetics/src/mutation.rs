use rand::Rng;
use rand_distr::{Distribution, Normal};
use serde::{Deserialize, Serialize};

use crate::Genome;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MutationConfig {
    /// Highest chance for each gene to shift.
    pub rate: f32,
    /// Largest standard deviation of that shift. Genes go from -1 to 1.
    pub strength: f32,
    /// Chance for each gene to be drawn again from scratch: rare, large jumps.
    pub reset_rate: f32,
}

impl MutationConfig {
    /// Lowers the rate and the strength, each by its own random amount: big
    /// changes find new ideas, small ones polish them.
    pub fn tempered(&self, rng: &mut impl Rng) -> Self {
        let mut share = || 0.05_f32.powf(rng.gen());
        Self { rate: self.rate * share(), strength: self.strength * share(), ..*self }
    }
}

impl Default for MutationConfig {
    fn default() -> Self {
        Self { rate: 0.15, strength: 0.4, reset_rate: 0.003 }
    }
}

/// Returns a child that takes each gene from one of its two parents.
pub fn cross(a: &Genome, b: &Genome, rng: &mut impl Rng) -> Genome {
    let genes = a.genes().iter().zip(b.genes());
    Genome::new(genes.map(|(&a, &b)| if rng.gen() { a } else { b }).collect())
}

/// Returns a copy of `genome` with random changes.
///
/// # Panics
///
/// Panics if `config.strength` is not finite.
pub fn mutate(genome: &Genome, config: &MutationConfig, rng: &mut impl Rng) -> Genome {
    let shift = Normal::new(0.0, config.strength).expect("mutation strength must be finite");
    let genes = genome.genes().iter().map(|&gene| {
        let roll: f32 = rng.gen();
        if roll < config.reset_rate {
            rng.gen_range(-1.0..=1.0)
        } else if roll < config.reset_rate + config.rate {
            (gene + shift.sample(rng)).clamp(-1.0, 1.0)
        } else {
            gene
        }
    });
    Genome::new(genes.collect())
}

#[cfg(test)]
mod tests {
    use rand::{rngs::StdRng, SeedableRng};

    use super::*;

    #[test]
    fn mutants_stay_close_and_in_range() {
        let mut rng = StdRng::seed_from_u64(1);
        let parent = Genome::random(1000, &mut rng);
        let child = mutate(&parent, &MutationConfig::default(), &mut rng);
        let changed = parent.genes().iter().zip(child.genes()).filter(|(a, b)| a != b).count();
        assert!((90..220).contains(&changed), "{changed} genes changed");
        assert!(child.genes().iter().all(|g| (-1.0..=1.0).contains(g)));
    }

    #[test]
    fn zero_rates_make_a_clone() {
        let mut rng = StdRng::seed_from_u64(1);
        let parent = Genome::random(50, &mut rng);
        let config = MutationConfig { rate: 0.0, reset_rate: 0.0, ..Default::default() };
        assert_eq!(parent, mutate(&parent, &config, &mut rng));
    }
}
