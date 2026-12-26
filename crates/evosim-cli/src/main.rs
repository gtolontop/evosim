//! The `evosim` command: evolve lizards, then look at them.

mod champion;
mod config;
mod evolution;

use std::{error::Error, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};

use champion::Champion;
use config::Config;
use evolution::{Checkpoint, Simulator};

#[derive(Parser)]
#[command(name = "evosim", version, about = "Evolve lizards that learn to climb")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Evolve a population and save the best lizard of each generation.
    Run {
        /// Settings to use. Without it, the defaults apply.
        #[arg(short, long)]
        config: Option<PathBuf>,
        #[arg(short, long)]
        generations: Option<u32>,
        #[arg(short, long)]
        population: Option<usize>,
        /// Trees each lizard climbs.
        #[arg(short, long)]
        trees: Option<usize>,
        /// The same seed always gives the same evolution.
        #[arg(short, long)]
        seed: Option<u64>,
        /// Where to save the champions.
        #[arg(short, long, default_value = "champions")]
        output: PathBuf,
        /// Replace the champions already saved there.
        #[arg(long)]
        overwrite: bool,
        /// Carry on with a run that was stopped, with the settings it had.
        #[arg(long, conflicts_with_all = ["config", "population", "seed", "overwrite"])]
        resume: bool,
        /// Simulate on the graphics card.
        #[cfg(feature = "gpu")]
        #[arg(long)]
        gpu: bool,
    },
    /// Write the default settings to a file.
    Init {
        #[arg(short, long, default_value = "config.toml")]
        output: PathBuf,
    },
    /// Print the progress of a saved run.
    Inspect {
        #[arg(short, long, default_value = "champions")]
        dir: PathBuf,
        /// Show the body of the best lizard instead of every generation.
        #[arg(long)]
        best: bool,
    },
    /// Watch the champions climb.
    #[cfg(feature = "renderer")]
    Watch {
        #[arg(short, long, default_value = "champions")]
        dir: PathBuf,
        /// Generation to start with, instead of the best one.
        #[arg(short, long)]
        generation: Option<u32>,
        /// Follow a run in progress.
        #[arg(short, long, conflicts_with_all = ["generation", "screenshot"])]
        live: bool,
        /// Show the bones and muscles.
        #[arg(short, long)]
        xray: bool,
        /// Save a picture to this PNG file, then exit.
        #[arg(long)]
        screenshot: Option<PathBuf>,
        /// Moment of the climb to take the picture, in seconds.
        #[arg(long, default_value_t = 5.0, requires = "screenshot")]
        at: f32,
    },
}

fn main() -> ExitCode {
    match execute(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn execute(command: Command) -> Result<(), Box<dyn Error>> {
    match command {
        Command::Run {
            config,
            generations,
            population,
            trees,
            seed,
            output,
            overwrite,
            resume,
            #[cfg(feature = "gpu")]
            gpu,
        } => {
            #[cfg(feature = "gpu")]
            let simulator = if gpu {
                let gpu = evosim_core::gpu::Gpu::new()?;
                println!("{}\n", gpu.name());
                Simulator::GraphicsCard(Box::new(gpu))
            } else {
                Simulator::Processor
            };
            #[cfg(not(feature = "gpu"))]
            let simulator = Simulator::Processor;

            let saved = if resume { Some(Checkpoint::load(&output)?) } else { None };
            let mut config = match (&saved, config) {
                (Some(saved), _) => saved.config.clone(),
                (None, Some(path)) => Config::load(&path)?,
                (None, None) => Config::default(),
            };
            config.generations = generations.unwrap_or(config.generations);
            config.population = population.unwrap_or(config.population);
            config.trees = trees.unwrap_or(config.trees);
            config.seed = seed.unwrap_or(config.seed);
            config.validate()?;
            if !resume {
                champion::prepare_dir(&output, overwrite)?;
            }
            evolution::run(
                &config,
                &simulator,
                saved,
                |champion| champion.save(&output),
                |checkpoint| checkpoint.save(&output),
            )?;
            let dir = output.display();
            println!("\nChampions saved. To see them: evosim watch --dir {dir}");
        }
        Command::Init { output } => {
            Config::write_default(&output)?;
            println!("Default settings written to {}", output.display());
        }
        Command::Inspect { dir, best } => {
            let champions = champion::load_all(&dir)?;
            if best {
                champions[best_index(&champions)].print_body();
            } else {
                champion::print_table(&champions);
            }
        }
        #[cfg(feature = "renderer")]
        Command::Watch { dir, generation, live, xray, screenshot, at } => {
            let champions =
                if live { champion::load_from(&dir, 0) } else { champion::load_all(&dir)? };
            if champions.is_empty() {
                return Err(format!("nothing to follow yet in {}", dir.display()).into());
            }
            let start = match generation {
                Some(wanted) => champions
                    .iter()
                    .position(|c| c.generation == wanted)
                    .ok_or_else(|| format!("generation {wanted} is not in {}", dir.display()))?,
                None if live => champions.len() - 1,
                None => best_index(&champions),
            };
            let mut next = champions[champions.len() - 1].generation + 1;
            let news = move || {
                let born = champion::load_from(&dir, next);
                next += born.len() as u32;
                born.into_iter().map(on_stage).collect()
            };
            evosim_renderer::watch(evosim_renderer::Show {
                champions: champions.into_iter().map(on_stage).collect(),
                start,
                xray,
                news: live.then(|| Box::new(news) as evosim_renderer::News),
                screenshot: screenshot.map(|path| (path, at)),
            });
        }
    }
    Ok(())
}

#[cfg(feature = "renderer")]
fn on_stage(champion: Champion) -> evosim_renderer::Champion {
    let Champion { generation, height, genome, .. } = champion;
    evosim_renderer::Champion { generation, height, genome }
}

fn best_index(champions: &[Champion]) -> usize {
    // Fitness depends on the trees of the moment, height on trees that never change.
    let heights: Vec<f32> = champions.iter().map(|c| c.height).collect();
    evosim_genetics::rank(&heights)[0]
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn command_line_is_valid() {
        super::Cli::command().debug_assert();
    }
}
