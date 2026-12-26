//! The `evosim` command: evolve lizards, then look at them.

mod champion;
mod config;
mod evolution;

use std::{error::Error, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};

use champion::Champion;
use config::Config;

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
        /// The same seed always gives the same evolution.
        #[arg(short, long)]
        seed: Option<u64>,
        /// Where to save the champions.
        #[arg(short, long, default_value = "champions")]
        output: PathBuf,
        /// Replace the champions already saved there.
        #[arg(long)]
        overwrite: bool,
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
        Command::Run { config, generations, population, seed, output, overwrite } => {
            let mut config =
                config.map_or_else(|| Ok(Config::default()), |path| Config::load(&path))?;
            config.generations = generations.unwrap_or(config.generations);
            config.population = population.unwrap_or(config.population);
            config.seed = seed.unwrap_or(config.seed);
            config.validate()?;
            champion::prepare_dir(&output, overwrite)?;
            evolution::run(&config, |champion| champion.save(&output))?;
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
        Command::Watch { dir, generation, xray, screenshot, at } => {
            let champions = champion::load_all(&dir)?;
            let start = match generation {
                Some(wanted) => champions
                    .iter()
                    .position(|c| c.generation == wanted)
                    .ok_or_else(|| format!("generation {wanted} is not in {}", dir.display()))?,
                None => best_index(&champions),
            };
            evosim_renderer::watch(evosim_renderer::Show {
                lizards: champions.into_iter().map(|c| (c.generation, c.genome)).collect(),
                start,
                xray,
                screenshot: screenshot.map(|path| (path, at)),
            });
        }
    }
    Ok(())
}

fn best_index(champions: &[Champion]) -> usize {
    let fitnesses: Vec<f32> = champions.iter().map(|c| c.fitness).collect();
    evosim_genetics::rank(&fitnesses)[0]
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn command_line_is_valid() {
        super::Cli::command().debug_assert();
    }
}
