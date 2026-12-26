use rand::Rng;

use crate::{cross, mutate, Genome, MutationConfig};

/// Indices of the population, from the best fitness to the worst.
pub fn rank(fitnesses: &[f32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..fitnesses.len()).collect();
    order.sort_by(|&a, &b| fitnesses[b].total_cmp(&fitnesses[a]));
    order
}

/// How many lizards of a population live on: the better half.
pub fn survivor_count(population: usize) -> usize {
    population.div_ceil(2)
}

/// The better half survives, and each survivor has one mutated child, half of
/// the time with another survivor.
///
/// `order` comes from [`rank`]. The survivors come first, from best to worst, and
/// the size of the population does not change.
pub fn next_generation(
    population: &[Genome],
    order: &[usize],
    config: &MutationConfig,
    rng: &mut impl Rng,
) -> Vec<Genome> {
    let survivors = &order[..survivor_count(order.len())];
    let children = order.len() - survivors.len();
    let mut next: Vec<Genome> = survivors.iter().map(|&i| population[i].clone()).collect();
    for &parent in &survivors[..children] {
        let mut child = population[parent].clone();
        if rng.gen() {
            let other = survivors[rng.gen_range(0..survivors.len())];
            child = cross(&child, &population[other], rng);
        }
        let config = config.tempered(rng);
        next.push(mutate(&child, &config, rng));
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
