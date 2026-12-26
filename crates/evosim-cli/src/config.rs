//! Settings of a run, read from a TOML file.

use std::{fs, io::Write, path::Path};

use evosim_genetics::MutationConfig;
use serde::{Deserialize, Serialize};

use crate::evolution::TREE_LIFE;

const DEFAULT_FILE: &str = include_str!("default_config.toml");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub population: usize,
    pub families: usize,
    pub trees: usize,
    pub generations: u32,
    pub seed: u64,
    pub mutation: MutationConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            population: 1000,
            families: 10,
            trees: 10,
            generations: 1000,
            seed: 1,
            mutation: MutationConfig::default(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("could not read {}: {e}", path.display()))?;
        toml::from_str(&text).map_err(|e| format!("{} is not valid: {e}", path.display()))
    }

    /// Writes the default settings, but never over an existing file.
    pub fn write_default(path: &Path) -> Result<(), String> {
        fs::File::create_new(path)
            .and_then(|mut file| file.write_all(DEFAULT_FILE.as_bytes()))
            .map_err(|e| format!("could not write {}: {e}", path.display()))
    }

    pub fn validate(&self) -> Result<(), String> {
        let MutationConfig { rate, strength, reset_rate } = self.mutation;
        if self.families == 0 || self.population / self.families < 2 {
            return Err("every family needs at least 2 lizards".into());
        }
        if self.trees == 0 || self.trees as u64 > TREE_LIFE {
            return Err(format!("lizards climb 1 to {TREE_LIFE} trees"));
        }
        if !(0.0..=1.0).contains(&rate) || !(0.0..=1.0).contains(&reset_rate) {
            return Err("mutation rates go from 0 to 1".into());
        }
        if !(0.0..=2.0).contains(&strength) {
            return Err("mutation strength goes from 0 to 2".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_matches_the_defaults() {
        assert_eq!(toml::from_str::<Config>(DEFAULT_FILE).unwrap(), Config::default());
    }

    #[test]
    fn missing_settings_use_the_defaults() {
        let config: Config = toml::from_str("population = 50\n[mutation]\nrate = 0.5").unwrap();
        assert_eq!((config.population, config.generations), (50, 1000));
        assert_eq!((config.mutation.rate, config.mutation.strength), (0.5, 0.4));
    }

    #[test]
    fn typos_and_nonsense_are_refused() {
        assert!(toml::from_str::<Config>("populaton = 50").is_err());
        let config = Config { population: 1, ..Default::default() };
        assert!(config.validate().is_err());
    }
}
