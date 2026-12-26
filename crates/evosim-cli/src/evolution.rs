//! The evolution loop.

use std::{error::Error, time::Instant};

use evosim_core::{Creature, Evaluation, GENOME_LEN};
use evosim_genetics::{next_generation, rank, survivor_count, Genome};
use rand::{rngs::StdRng, SeedableRng};
use rayon::prelude::*;

use crate::{champion::Champion, config::Config};

/// Evolves a population, handing the champion of each generation to `save`.
pub fn run(
    config: &Config,
    mut save: impl FnMut(&Champion) -> Result<(), String>,
) -> Result<(), Box<dyn Error>> {
    println!(
        "{} lizards, {} generations, seed {}\n",
        config.population, config.generations, config.seed
    );
    println!("{:>4} {:>9} {:>9} {:>9} {:>8}", "gen", "fitness", "best", "median", "time");

    let mut rng = StdRng::seed_from_u64(config.seed);
    let mut population: Vec<Genome> =
        (0..config.population).map(|_| Genome::random(GENOME_LEN, &mut rng)).collect();

    // A life always ends the same way, so only newborns need to be simulated.
    let mut results: Vec<Evaluation> = Vec::new();
    let run_start = Instant::now();

    // Generation 0 is purely random: nothing has been selected yet.
    for generation in 0..=config.generations {
        let start = Instant::now();
        let newborns = &population[results.len()..];
        results.par_extend(newborns.par_iter().map(Creature::evaluate));
        let fitnesses: Vec<f32> = results.iter().map(|r| r.fitness).collect();
        let order = rank(&fitnesses);

        let best = results[order[0]];
        let mut heights: Vec<f32> = results.iter().map(|r| r.height).collect();
        heights.sort_by(f32::total_cmp);
        println!(
            "{generation:>4} {:>9.2} {:>7.1} m {:>7.1} m {:>5} ms",
            best.fitness,
            best.height,
            heights[heights.len() / 2],
            start.elapsed().as_millis(),
        );

        save(&Champion {
            generation,
            fitness: best.fitness,
            height: best.height,
            genome: population[order[0]].clone(),
        })?;
        if generation < config.generations {
            population = next_generation(&population, &order, &config.mutation, &mut rng);
            // The survivors come first in the new population, from best to worst.
            results = order[..survivor_count(order.len())].iter().map(|&i| results[i]).collect();
        }
    }
    println!("\nDone in {:.1} s", run_start.elapsed().as_secs_f32());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evolve() -> Vec<Champion> {
        let config = Config { population: 60, generations: 12, ..Default::default() };
        let mut champions = Vec::new();
        run(&config, |c| {
            champions.push(c.clone());
            Ok(())
        })
        .unwrap();
        champions
    }

    #[test]
    fn champions_improve_and_runs_repeat() {
        let champions = evolve();
        assert_eq!(champions.len(), 13);
        assert!(champions.windows(2).all(|c| c[1].fitness >= c[0].fitness));
        assert!(champions[12].fitness > champions[0].fitness);

        let again = evolve();
        assert!(champions.iter().zip(&again).all(|(a, b)| a.genome == b.genome));
    }
}
