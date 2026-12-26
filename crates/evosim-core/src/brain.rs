//! A small neural network that corrects the gait according to what the lizard
//! sees and feels. Evolution sets its weights; it does not learn during a life.

/// Clock (2), place on the trunk, tilt, next two patches (3 each), whether each
/// foot is over smooth wood (4), and which
/// way to dodge the next branch and how badly.
pub const INPUTS: usize = 16;
pub const HIDDEN: usize = 8;
/// Four shoulders and hips, four elbows and knees, four grips.
pub const OUTPUTS: usize = 12;

const HIDDEN_GENES: usize = HIDDEN * (INPUTS + 1);
pub const BRAIN_GENES: usize = HIDDEN_GENES + OUTPUTS * HIDDEN;

#[derive(Debug, Clone)]
pub struct Brain {
    /// Weights of the inputs, then a bias.
    hidden: [[f32; INPUTS + 1]; HIDDEN],
    output: [[f32; HIDDEN]; OUTPUTS],
}

impl Brain {
    pub fn from_genes(genes: &[f32]) -> Self {
        let (hidden, output) = genes.split_at(HIDDEN_GENES);
        // Cubed, so that most connections start out weak but can grow strong.
        let weight = |gene: f32| 2.0 * gene * gene * gene;
        Self {
            hidden: std::array::from_fn(|h| {
                std::array::from_fn(|i| weight(hidden[h * (INPUTS + 1) + i]))
            }),
            output: std::array::from_fn(|o| {
                std::array::from_fn(|h| weight(output[o * HIDDEN + h]))
            }),
        }
    }

    /// Every weight, those of the hidden layer first.
    #[cfg(feature = "gpu")]
    pub fn weights(&self) -> impl Iterator<Item = f32> + '_ {
        self.hidden.iter().flatten().chain(self.output.iter().flatten()).copied()
    }

    pub fn think(&self, inputs: &[f32; INPUTS]) -> [f32; OUTPUTS] {
        let hidden = self.hidden.map(|weights| {
            let sum: f32 = weights.iter().zip(inputs).map(|(w, x)| w * x).sum();
            (sum + weights[INPUTS]).tanh()
        });
        self.output.map(|weights| weights.iter().zip(hidden).map(|(w, x)| w * x).sum())
    }
}
