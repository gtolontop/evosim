//! The best lizard of each generation, saved as `gen_0042.json`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use evosim_core::{body::MUSCLES, Phenotype, GENOME_LEN};
use evosim_genetics::Genome;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Champion {
    pub generation: u32,
    pub fitness: f32,
    /// Metres climbed in ten seconds, on average over the exam trees.
    pub height: f32,
    #[serde(rename = "genes")]
    pub genome: Genome,
}

impl Champion {
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let path = path(dir, self.generation);
        let json = serde_json::to_string(self).expect("champions always fit in JSON");
        fs::write(&path, json).map_err(|e| format!("could not write {}: {e}", path.display()))
    }

    fn load(path: &Path) -> Result<Self, String> {
        let error = |e: &dyn std::fmt::Display| format!("could not read {}: {e}", path.display());
        let json = fs::read_to_string(path).map_err(|e| error(&e))?;
        let champion: Self = serde_json::from_str(&json).map_err(|e| error(&e))?;
        if champion.genome.len() != GENOME_LEN {
            return Err(error(&"it comes from another version of evosim"));
        }
        Ok(champion)
    }

    pub fn print_body(&self) {
        let p = Phenotype::from_genome(&self.genome);
        println!("Generation {}: {:.1} m in 10 s on average", self.generation, self.height);
        println!("One cycle every {:.2} s\n", p.period);
        for (name, length) in [
            ("spine", p.spine),
            ("upper arm", p.upper_arm),
            ("forearm", p.forearm),
            ("thigh", p.thigh),
            ("shin", p.shin),
            ("tail", p.tail),
        ] {
            println!("{name:<11} {length:>5.2} m");
        }
        println!();
        for (muscle, strength) in MUSCLES.iter().zip(p.strength) {
            let bar = "#".repeat((strength * 20.0).round() as usize);
            println!("{:<11} {:>4.0} %  {bar}", muscle.name(), strength * 100.0);
        }
    }
}

fn path(dir: &Path, generation: u32) -> PathBuf {
    dir.join(format!("gen_{generation:04}.json"))
}

/// Loads the champions saved so far, starting from this generation. One that is
/// still being written is left for the next call.
#[cfg(feature = "renderer")]
pub fn load_from(dir: &Path, generation: u32) -> Vec<Champion> {
    (generation..).map_while(|g| Champion::load(&path(dir, g)).ok()).collect()
}

/// Makes sure `dir` exists and holds no champion from another run.
pub fn prepare_dir(dir: &Path, overwrite: bool) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let old = files(dir)?;
    if !old.is_empty() && !overwrite {
        return Err(format!(
            "{} already holds a run. Use --overwrite to replace it, or --output to keep both",
            dir.display()
        ));
    }
    for path in old {
        fs::remove_file(&path).map_err(|e| format!("could not remove {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Loads a whole run, from the first generation to the last. Never empty.
pub fn load_all(dir: &Path) -> Result<Vec<Champion>, String> {
    let mut champions: Vec<Champion> =
        files(dir)?.iter().map(|path| Champion::load(path)).collect::<Result<_, _>>()?;
    if champions.is_empty() {
        return Err(format!("no champion in {}. Run `evosim run` first", dir.display()));
    }
    champions.sort_by_key(|c| c.generation);
    Ok(champions)
}

pub fn print_table(champions: &[Champion]) {
    println!("{:>4} {:>9} {:>9}", "gen", "fitness", "height");
    for c in champions {
        println!("{:>4} {:>9.2} {:>7.1} m", c.generation, c.fitness, c.height);
    }
}

fn files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("could not read {}: {e}", dir.display()))?;
    Ok(entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("gen_") && name.ends_with(".json")
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_runs_are_protected_and_read_back() {
        let dir = std::env::temp_dir().join(format!("evosim-test-{}", std::process::id()));
        prepare_dir(&dir, false).unwrap();
        assert!(load_all(&dir).is_err());

        for generation in [2, 0, 1] {
            let genome = Genome::new(vec![0.25; GENOME_LEN]);
            Champion { generation, fitness: 1.5, height: 2.0, genome }.save(&dir).unwrap();
        }
        let loaded = load_all(&dir).unwrap();
        assert_eq!(loaded.iter().map(|c| c.generation).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(loaded[0].genome.genes()[0], 0.25);

        assert!(prepare_dir(&dir, false).is_err());
        prepare_dir(&dir, true).unwrap();
        assert!(files(&dir).unwrap().is_empty());
        fs::remove_dir(&dir).unwrap();
    }
}
