//! The tree to climb: rough bark, with smooth patches where no foot can hold,
//! and branches that fall along the trunk.

use glam::Vec2;

/// Height of the lowest patch, so that every climb starts on good bark.
pub(crate) const FIRST: f32 = 3.0;
/// Each patch has its own slice of the trunk.
pub(crate) const SLICE: f32 = 2.4;
pub(crate) const PATCHES: u32 = 36;
/// Patches stop growing after this many.
const HARDEST: f32 = 12.0;

pub(crate) const BRANCHES: u32 = 10;
/// Height the first branch falls from, and distance between two branches.
const FIRST_BRANCH: f32 = 9.0;
const BRANCH_GAP: f32 = 12.0;
/// In metres per second.
pub const FALL_SPEED: f32 = 4.0;
/// Half the length and half the thickness of a branch.
pub const BRANCH_SIZE: Vec2 = Vec2::new(0.7, 0.14);

/// An ellipse of smooth wood.
#[derive(Debug, Clone, Copy)]
pub struct Patch {
    pub center: Vec2,
    pub radius: Vec2,
}

#[derive(Debug, Clone, Default)]
pub struct Tree {
    patches: Vec<Patch>,
    /// Where each branch is when the climb starts, from the lowest to the highest.
    branches: Vec<Vec2>,
}

impl Tree {
    /// Trees kept for measuring progress. Lizards never train on them.
    pub const EXAMS: u32 = 12;

    /// A tree without any trap.
    pub fn bare() -> Self {
        Self::default()
    }

    /// The same seed always grows the same tree.
    pub fn new(seed: u64) -> Self {
        let patches = (0..PATCHES).map(|i| {
            let noise = |salt: u64| noise(seed, u64::from(i) * 4 + salt);
            let growth = (i as f32 / HARDEST).min(1.0);
            let size = 0.85 + 0.3 * noise(0);
            let middle = FIRST + SLICE * (i as f32 + 0.5);
            Patch {
                center: Vec2::new(3.0 * noise(1) - 1.5, middle + 0.6 * noise(2) - 0.3),
                radius: Vec2::new(0.5 + 0.55 * growth, 0.35 + 0.4 * growth) * size,
            }
        });
        let branches = (0..BRANCHES).map(|i| {
            // Numbers that the patches do not use.
            let noise = |salt: u64| noise(seed, 1000 + u64::from(i) * 2 + salt);
            let height = FIRST_BRANCH + BRANCH_GAP * i as f32 + 6.0 * noise(1) - 3.0;
            Vec2::new(3.2 * noise(0) - 1.6, height)
        });
        Self { patches: patches.collect(), branches: branches.collect() }
    }

    /// The same tree, with its branches already on the ground.
    pub fn calm(mut self) -> Self {
        self.branches.fill(Vec2::new(0.0, -1000.0));
        self
    }

    pub fn exam(number: u32) -> Self {
        Self::new(u64::MAX - u64::from(number % Self::EXAMS))
    }

    pub fn patches(&self) -> &[Patch] {
        &self.patches
    }

    /// Where the branches are at this time of the climb, from the lowest up.
    pub fn branches(&self, time: f32) -> impl Iterator<Item = Vec2> + '_ {
        self.branches.iter().map(move |b| Vec2::new(b.x, b.y - FALL_SPEED * time))
    }

    pub fn is_smooth(&self, point: Vec2) -> bool {
        slice(point.y)
            .and_then(|i| self.patches.get(i))
            .is_some_and(|p| ((point - p.center) / p.radius).length_squared() < 1.0)
    }

    /// The next two patches that are not entirely below this height.
    pub fn ahead(&self, height: f32) -> [Option<&Patch>; 2] {
        let mut next = slice(height).unwrap_or(0);
        if self.patches.get(next).is_some_and(|p| p.center.y + p.radius.y < height) {
            next += 1;
        }
        [self.patches.get(next), self.patches.get(next + 1)]
    }
}

fn slice(height: f32) -> Option<usize> {
    (height >= FIRST).then_some(((height - FIRST) / SLICE) as usize)
}

/// Repeatable noise between 0 and 1.
fn noise(seed: u64, index: u64) -> f32 {
    let mut x = seed ^ index.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1_u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_patch_stays_in_its_slice() {
        for seed in 0..50 {
            let tree = Tree::new(seed);
            for (i, patch) in tree.patches().iter().enumerate() {
                assert!(tree.is_smooth(patch.center));
                assert_eq!(slice(patch.center.y - patch.radius.y * 0.99), Some(i));
                assert_eq!(slice(patch.center.y + patch.radius.y * 0.99), Some(i));
            }
        }
    }

    #[test]
    fn lizards_look_at_what_comes_next() {
        let tree = Tree::new(4);
        let [first, second] = tree.ahead(0.0).map(|p| p.unwrap().center);
        assert_eq!((first, second), (tree.patches()[0].center, tree.patches()[1].center));
        assert_eq!(tree.ahead(first.y + 1.0)[0].unwrap().center, second);
        assert!(tree.ahead(1000.0)[0].is_none());
    }
}
