use rand::Rng;

use crate::{mutate, Genome, MutationConfig};

/// Indices of the population, from the best fitness to the worst.
pub fn rank(fitnesses: &[f32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..fitnesses.len()).collect();
    order.sort_by(|&a, &b| fitnesses[b].total_cmp(&fitnesses[a]));
    order
}

/// The better half survives, and each survivor has one mutated child.
///
/// `order` comes from [`rank`]. The size of the population does not change.
pub fn next_generation(
    population: &[Genome],
    order: &[usize],
    config: &MutationConfig,
    rng: &mut impl Rng,
) -> Vec<Genome> {
    let survivors = &order[..order.len().div_ceil(2)];
    let children = order.len() - survivors.len();
    let mut next: Vec<Genome> = survivors.iter().map(|&i| population[i].clone()).collect();
    for &parent in &survivors[..children] {
        next.push(mutate(&population[parent], config, rng));
    }
    next
}

#[cfg(test)]
mod tests {
    use rand::{rngs::StdRng, SeedableRng};

    use super::*;

    #[test]
    fn the_better_half_survives() {
        let mut rng = StdRng::seed_from_u64(3);
        for size in [1, 2, 7, 10] {
            let population: Vec<Genome> = (0..size).map(|_| Genome::random(8, &mut rng)).collect();
            let fitnesses: Vec<f32> = (0..size).map(|i| i as f32).collect();
            let order = rank(&fitnesses);
            let next = next_generation(&population, &order, &MutationConfig::default(), &mut rng);
            assert_eq!(next.len(), size);
            for (i, survivor) in next.iter().take(size.div_ceil(2)).enumerate() {
                assert_eq!(*survivor, population[size - 1 - i]);
            }
        }
    }

    #[test]
    fn broken_simulations_come_last() {
        assert_eq!(rank(&[0.0, f32::NEG_INFINITY, 2.0]), [2, 0, 1]);
    }
}
