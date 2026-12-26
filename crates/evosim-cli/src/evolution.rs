//! The evolution loop.

use std::{error::Error, fs, path::Path, time::Instant};

use evosim_core::{Creature, Tree, FIRST_BRAIN_GENE, GENOME_LEN};
use evosim_genetics::{next_generation, survivor_count, Genome};
use rand::{rngs::StdRng, SeedableRng};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{champion::Champion, config::Config};

/// Each tree is replaced after this many generations, one tree at a time, so
/// that lizards cannot learn them by heart.
pub const TREE_LIFE: u64 = 30;
/// Branches only fall on trees that come after this generation: lizards learn to
/// climb first. The exam has them from the start.
const CALM_UNTIL: u64 = 400;
/// Generations between two exchanges among families.
const EXCHANGE: u32 = 50;
const CHECKPOINT: u32 = 50;

#[derive(Clone)]
struct Lizard {
    genome: Genome,
    /// Score on each of the current trees, once known.
    scores: Vec<Option<f32>>,
}

impl Lizard {
    fn new(genome: Genome, trees: usize) -> Self {
        Self { genome, scores: vec![None; trees] }
    }

    fn fitness(&self) -> f32 {
        self.scores.iter().flatten().sum::<f32>() / self.scores.len() as f32
    }
}

/// What the lives are simulated on.
pub enum Simulator {
    Processor,
    #[cfg(feature = "gpu")]
    GraphicsCard(Box<evosim_core::gpu::Gpu>),
}

impl Simulator {
    /// Scores of these lives, each given as a genome and the index of its tree.
    fn scores(&self, trees: &[Tree], lives: &[(&Genome, usize)]) -> Vec<f32> {
        match self {
            Self::Processor => lives
                .par_iter()
                .map(|&(genome, tree)| Creature::evaluate(genome, &trees[tree]).fitness)
                .collect(),
            #[cfg(feature = "gpu")]
            Self::GraphicsCard(gpu) => {
                gpu.evaluate(trees, lives).into_iter().map(|result| result.fitness).collect()
            }
        }
    }
}

/// All it takes to carry on with a run.
#[derive(Serialize, Deserialize)]
pub struct Checkpoint {
    pub config: Config,
    generation: u32,
    families: Vec<Vec<Genome>>,
}

impl Checkpoint {
    const FILE: &str = "checkpoint.json";

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let path = dir.join(Self::FILE);
        let error = |e| format!("could not write {}: {e}", path.display());
        let json = serde_json::to_string(self).expect("checkpoints always fit in JSON");
        // Written aside first: stopping halfway must not lose the previous one.
        let draft = path.with_extension("tmp");
        fs::write(&draft, json).map_err(error)?;
        fs::rename(&draft, &path).map_err(error)
    }

    pub fn load(dir: &Path) -> Result<Self, String> {
        let path = dir.join(Self::FILE);
        let error = |e: &dyn std::fmt::Display| format!("could not read {}: {e}", path.display());
        let json = fs::read_to_string(&path).map_err(|e| error(&e))?;
        let checkpoint: Self = serde_json::from_str(&json).map_err(|e| error(&e))?;
        if checkpoint.families.iter().flatten().any(|g| g.len() != GENOME_LEN) {
            return Err(error(&"it comes from another version of evosim"));
        }
        Ok(checkpoint)
    }
}

/// Evolves a population, from the start or from a checkpoint. Hands over the
/// champion of each generation, and a checkpoint from time to time.
pub fn run(
    config: &Config,
    simulator: &Simulator,
    from: Option<Checkpoint>,
    mut save: impl FnMut(&Champion) -> Result<(), String>,
    mut save_checkpoint: impl FnMut(&Checkpoint) -> Result<(), String>,
) -> Result<(), Box<dyn Error>> {
    println!("{:>5} {:>9} {:>9} {:>8}", "gen", "fitness", "exam", "time");
    let run_start = Instant::now();
    let exams: Vec<Tree> = (0..Tree::EXAMS).map(Tree::exam).collect();

    let (first, genomes) = match from {
        Some(checkpoint) => (checkpoint.generation, checkpoint.families),
        None => (0, first_families(config)),
    };
    let mut families: Vec<Vec<Lizard>> = genomes
        .into_iter()
        .map(|f| f.into_iter().map(|g| Lizard::new(g, config.trees)).collect())
        .collect();

    for generation in first..=config.generations {
        let start = Instant::now();
        if generation % CHECKPOINT == 0 {
            let genomes = |f: &Vec<Lizard>| f.iter().map(|l| l.genome.clone()).collect();
            let families = families.iter().map(genomes).collect();
            save_checkpoint(&Checkpoint { config: config.clone(), generation, families })?;
        }

        live(&mut families, simulator, config, generation);
        let best = families
            .iter()
            .map(|family| &family[0])
            .max_by(|a, b| a.fitness().total_cmp(&b.fitness()))
            .expect("there is at least one family");
        let climbs: Vec<f32> =
            exams.par_iter().map(|tree| Creature::evaluate(&best.genome, tree).height).collect();
        let champion = Champion {
            generation,
            fitness: best.fitness(),
            height: climbs.iter().sum::<f32>() / climbs.len() as f32,
            genome: best.genome.clone(),
        };
        println!(
            "{generation:>5} {:>9.2} {:>7.1} m {:>5} ms",
            champion.fitness,
            champion.height,
            start.elapsed().as_millis(),
        );
        save(&champion)?;

        if generation < config.generations {
            // Seeded again each time, so that a resumed run gives the same result.
            let mut rng = StdRng::seed_from_u64(mix(config.seed, u64::from(generation) + 1));
            if generation % EXCHANGE == EXCHANGE - 1 {
                exchange(&mut families);
            }
            for family in &mut families {
                breed(family, config, &mut rng);
            }
        }
    }
    println!("\nDone in {:.0} s", run_start.elapsed().as_secs_f32());
    Ok(())
}

fn first_families(config: &Config) -> Vec<Vec<Genome>> {
    let mut rng = StdRng::seed_from_u64(config.seed);
    let size = config.population / config.families;
    (0..config.families).map(|_| (0..size).map(|_| newborn(&mut rng)).collect()).collect()
}

/// A random body and gait, with a brain that hardly interferes: it would only
/// make noise.
fn newborn(rng: &mut StdRng) -> Genome {
    let mut genes = Genome::random(GENOME_LEN, rng).genes().to_vec();
    for gene in &mut genes[FIRST_BRAIN_GENE..] {
        *gene *= 0.3;
    }
    Genome::new(genes)
}

/// Gives every lizard its missing scores, then sorts families from best to worst.
fn live(families: &mut [Vec<Lizard>], simulator: &Simulator, config: &Config, generation: u32) {
    // Trees take turns to be replaced.
    let count = config.trees as u64;
    let age = |slot: u64| u64::from(generation) + slot * TREE_LIFE / count;
    let trees: Vec<Tree> = (0..count)
        .map(|slot| {
            let number = age(slot) / TREE_LIFE;
            let tree = Tree::new(mix(!config.seed, number * count + slot));
            if number * TREE_LIFE < CALM_UNTIL {
                tree.calm()
            } else {
                tree
            }
        })
        .collect();
    let is_new: Vec<bool> = (0..count).map(|slot| age(slot).is_multiple_of(TREE_LIFE)).collect();

    let (mut lives, mut missing) = (Vec::new(), Vec::new());
    for Lizard { genome, scores } in families.iter_mut().flatten() {
        for (slot, score) in scores.iter_mut().enumerate() {
            if score.is_none() || is_new[slot] {
                lives.push((&*genome, slot));
                missing.push(score);
            }
        }
    }
    for (score, result) in missing.into_iter().zip(simulator.scores(&trees, &lives)) {
        *score = Some(result);
    }
    for family in families {
        family.sort_by(|a, b| b.fitness().total_cmp(&a.fitness()));
    }
}

/// The best lizard of each family replaces the last survivor of the next one.
fn exchange(families: &mut [Vec<Lizard>]) {
    let count = families.len();
    if count < 2 {
        return;
    }
    let travellers: Vec<Lizard> = families.iter().map(|family| family[0].clone()).collect();
    for (i, traveller) in travellers.into_iter().enumerate() {
        let host = &mut families[(i + 1) % count];
        let last = survivor_count(host.len()) - 1;
        host[last] = traveller;
    }
}

/// Expects a family sorted from best to worst.
fn breed(family: &mut Vec<Lizard>, config: &Config, rng: &mut StdRng) {
    let genomes: Vec<Genome> = family.iter().map(|l| l.genome.clone()).collect();
    let order: Vec<usize> = (0..genomes.len()).collect();
    let survivors = survivor_count(genomes.len());
    let next = next_generation(&genomes, &order, &config.mutation, rng);
    family.truncate(survivors);
    family.extend(next.into_iter().skip(survivors).map(|g| Lizard::new(g, config.trees)));
}

/// Turns two numbers into an unrelated one.
fn mix(a: u64, b: u64) -> u64 {
    let x = (a ^ b.wrapping_mul(0x9e37_79b9_7f4a_7c15)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evolve(from: Option<Checkpoint>) -> (Vec<Champion>, Vec<Checkpoint>) {
        let config = Config {
            population: 200,
            families: 2,
            trees: 3,
            generations: 52,
            ..Default::default()
        };
        let (mut champions, mut checkpoints) = (Vec::new(), Vec::new());
        run(
            &config,
            &Simulator::Processor,
            from,
            |c| {
                champions.push(c.clone());
                Ok(())
            },
            |c| {
                let json = serde_json::to_string(c).unwrap();
                checkpoints.push(serde_json::from_str(&json).unwrap());
                Ok(())
            },
        )
        .unwrap();
        (champions, checkpoints)
    }

    #[test]
    fn champions_improve_and_stopped_runs_carry_on_the_same() {
        let (champions, mut checkpoints) = evolve(None);
        assert_eq!((champions.len(), checkpoints.len()), (53, 2));
        // The trees change, so only the exam can be compared.
        assert!(champions[52].height > champions[0].height + 1.0);

        let (rest, _) = evolve(checkpoints.pop());
        assert_eq!(rest.len(), 3);
        for (resumed, original) in rest.iter().zip(&champions[50..]) {
            assert_eq!(resumed.genome, original.genome);
            assert_eq!(resumed.fitness, original.fitness);
        }
    }
}
