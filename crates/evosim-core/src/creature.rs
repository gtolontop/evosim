//! A living lizard: its body, its clock and its score.

use std::{f32::consts::TAU, ops::RangeInclusive};

use glam::Vec2;

use evosim_genetics::Genome;

use crate::{
    body::{Limb, Muscle, CHEST, LIMBS, MUSCLE_GROUPS, PARTICLES, PELVIS, TAIL_SEGMENTS},
    brain::INPUTS,
    phenotype::{Phenotype, Pose, BEND_RANGE, POSES, ROOT_RANGE},
    solver::{Bone, Joint, Point, Rod},
    tree::{Patch, Tree, BRANCH_SIZE},
};

/// Length of one step, in seconds.
pub const DT: f32 = 1.0 / 60.0;
/// Each lizard has ten seconds to climb.
pub const EVAL_STEPS: u32 = 600;

/// Lizards start at height 0, ten metres above the ground.
pub const GROUND_Y: f32 = -10.0;
/// Past the edge of the trunk there is nothing to hold on to.
pub const TRUNK_HALF_WIDTH: f32 = 2.0;

/// Lizards that drop this far below their highest point are dead.
pub(crate) const FATAL_FALL: f32 = 3.0;
/// No muscle can throw a lizard up faster than this, in metres per second. One
/// that does is abusing the physics, by straining against itself until the
/// simulation blows up.
pub(crate) const TOP_SPEED: f32 = if cfg!(feature = "cheat") { 1e9 } else { 12.0 };
/// Energy given to cheaters, so that they come last.
pub(crate) const DISQUALIFIED: f32 = 1e30;
/// Feet slip when they pull a bone this far out of shape, in metres.
pub(crate) const TEARING: f32 = 0.03;
/// Steps during which a lizard hit by a branch cannot hold on.
pub(crate) const STUN: u32 = 60;
/// Half the width of a lizard, without its legs.
pub(crate) const GIRTH: f32 = 0.12;
/// How far up lizards see branches coming, in metres.
pub(crate) const SIGHT: f32 = 10.0;
/// Branches further than this to the side are no danger, in metres.
pub(crate) const DANGER_WIDTH: f32 = 1.3;
/// How far a unit of brain output turns a joint, in radians.
pub(crate) const BRAIN_REACH: f32 = 1.1;

pub(crate) const SUBSTEPS: usize = 4;
pub(crate) const ITERATIONS: usize = 6;
pub(crate) const GRAVITY: f32 = -9.81;
pub(crate) const AIR_DRAG: f32 = 0.3;
/// Torque of a muscle at full strength.
pub(crate) const MAX_TORQUE: f32 = 22.0;
/// Fastest a joint can turn, in radians per second.
pub(crate) const MAX_JOINT_SPEED: f32 = 14.0;
const BONE_DENSITY: f32 = 0.35;
const MUSCLE_DENSITY: f32 = 0.12;

/// Metres of climb lost per unit of energy, and per unit of muscle.
const ENERGY_COST: f32 = 0.001;
const MUSCLE_COST: f32 = 0.03;
/// Energy burnt per second by one unit of torque that moves nothing.
pub(crate) const HOLDING_COST: f32 = 0.02;

const TAIL_INERTIA: f32 = 0.75;
const TAIL_STIFFNESS: f32 = 0.35;

/// Bones of the trunk come first, then those of the limbs.
const TRUNK_BONES: usize = 11;
pub(crate) const BONES: usize = TRUNK_BONES + 8;

/// What a lizard has achieved so far.
#[derive(Debug, Clone, Copy)]
pub struct Evaluation {
    /// Climb, minus what it cost in energy and muscle.
    pub fitness: f32,
    /// Metres climbed. Negative after a fall.
    pub height: f32,
    pub energy: f32,
}

#[derive(Debug, Clone)]
pub struct Creature {
    phenotype: Phenotype,
    tree: Tree,
    points: [Point; PARTICLES],
    /// Weight of each particle, kept aside while a foot holds on.
    pub(crate) inv_mass: [f32; PARTICLES],
    pub(crate) bones: [Bone; BONES],
    /// Last impulses along the bones and around the joints.
    bone_impulses: [f32; BONES],
    joint_impulses: [f32; 8],
    /// Current and previous position of each tail joint.
    tail: [[Vec2; 2]; TAIL_SEGMENTS],
    holding: [bool; 4],
    activation: [[f32; MUSCLE_GROUPS]; 2],
    energy: f32,
    highest: f32,
    /// Steps left before it can hold on again.
    stunned: u32,
    /// Branches that have already hit it, or fallen before one that did.
    branches_gone: usize,
    steps: u32,
}

impl Creature {
    /// Places a lizard on the trunk, already in its first pose.
    pub fn new(genome: &Genome, tree: &Tree) -> Self {
        let phenotype = Phenotype::from_genome(genome);
        let pos = initial_positions(&phenotype);
        let bones = connect(&pos);
        let segment = phenotype.tail / TAIL_SEGMENTS as f32;
        let tail = std::array::from_fn(|i| [pos[PELVIS] - Vec2::Y * segment * (i + 1) as f32; 2]);
        let inv_mass = inverse_masses(&phenotype, &bones);
        Self {
            phenotype,
            tree: tree.clone(),
            points: std::array::from_fn(|i| Point {
                pos: pos[i],
                vel: Vec2::ZERO,
                inv_mass: inv_mass[i],
            }),
            inv_mass,
            bones,
            bone_impulses: [0.0; BONES],
            joint_impulses: [0.0; 8],
            tail,
            holding: [false; 4],
            activation: [[0.0; MUSCLE_GROUPS]; 2],
            energy: 0.0,
            highest: 0.0,
            stunned: 0,
            branches_gone: 0,
            steps: 0,
        }
    }

    /// Simulates a life, until time runs out or a deadly fall, and returns the score.
    pub fn evaluate(genome: &Genome, tree: &Tree) -> Evaluation {
        let mut creature = Self::new(genome, tree);
        while !creature.is_finished() && !creature.is_dead() {
            creature.step();
        }
        creature.evaluation()
    }

    pub fn evaluation(&self) -> Evaluation {
        score(&self.phenotype, self.height(), self.energy)
    }

    /// Advances the lizard by [`DT`].
    pub fn step(&mut self) {
        let before = self.height();
        let turns = self.time() / self.phenotype.period;
        let mut pose = self.phenotype.poses[(turns.fract() * POSES as f32) as usize % POSES];
        self.correct(&mut pose, turns);
        self.meet_branches();
        self.activation = [[0.0; MUSCLE_GROUPS]; 2];
        for _ in 0..SUBSTEPS {
            self.update_grips(&pose);
            self.substep(&pose, DT / SUBSTEPS as f32);
        }
        self.swing_tail();
        if self.height() - before > TOP_SPEED * DT {
            self.energy = DISQUALIFIED;
        }
        self.highest = self.highest.max(self.height());
        self.steps += 1;
    }

    /// Lets the brain adapt the pose to the surroundings.
    fn correct(&self, pose: &mut Pose, turns: f32) {
        let (chest, pelvis) = (self.points[CHEST].pos, self.points[PELVIS].pos);
        let (sin, cos) = (turns.fract() * TAU).sin_cos();
        let mut inputs = [0.0; INPUTS];
        inputs[..4].copy_from_slice(&[
            sin,
            cos,
            chest.x / TRUNK_HALF_WIDTH,
            (chest - pelvis).normalize_or_zero().x,
        ]);
        for (input, patch) in inputs[4..].chunks_mut(3).zip(self.seen()) {
            if let Some(patch) = patch {
                let away = patch.center - chest;
                input.copy_from_slice(&[away.x / 2.0, away.y / 3.0, patch.radius.x]);
            }
        }
        for (input, limb) in inputs[10..].iter_mut().zip(LIMBS) {
            *input = f32::from(self.tree.is_smooth(self.points[limb.end].pos));
        }
        if let Some(branch) = self.tree.branches(self.time()).find(|b| b.y > pelvis.y) {
            let aside = chest.x - branch.x;
            let closeness = (1.0 - (branch.y - chest.y) / SIGHT).clamp(0.0, 1.0);
            let danger = closeness * (1.0 - aside.abs() / DANGER_WIDTH).max(0.0);
            inputs[14] = if aside < 0.0 { -danger } else { danger };
            inputs[15] = danger;
        }

        let output = self.phenotype.brain.think(&inputs);
        let turn = |angle: f32, by: f32, range: RangeInclusive<f32>| {
            (angle + by * BRAIN_REACH).clamp(*range.start(), *range.end())
        };
        for l in 0..4 {
            pose.root[l] = turn(pose.root[l], output[l], ROOT_RANGE);
            pose.bend[l] = turn(pose.bend[l], output[4 + l], BEND_RANGE);
            pose.grip[l] += output[8 + l];
        }
    }

    /// A branch stuns the lizard when it falls on its back or its head.
    fn meet_branches(&mut self) {
        self.stunned = self.stunned.saturating_sub(1);
        let (chest, pelvis) = (self.points[CHEST].pos, self.points[PELVIS].pos);
        let head = chest + (chest - pelvis) * 0.5;
        let reach = BRANCH_SIZE + Vec2::splat(GIRTH);
        for (i, branch) in self.tree.branches(self.time()).enumerate().skip(self.branches_gone) {
            let touches = |p: Vec2| (p - branch).abs().cmplt(reach).all();
            if [head, chest, (chest + pelvis) * 0.5, pelvis].into_iter().any(touches) {
                self.stunned = STUN;
                self.branches_gone = i + 1;
                break;
            }
        }
    }

    pub fn is_stunned(&self) -> bool {
        self.stunned > 0
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The smooth patches the lizard is looking at.
    pub fn seen(&self) -> [Option<&Patch>; 2] {
        self.tree.ahead(self.points[PELVIS].pos.y)
    }

    fn update_grips(&mut self, pose: &Pose) {
        let torn = self.bones.iter().any(|bone| {
            let length = self.points[bone.a].pos.distance(self.points[bone.b].pos);
            (length - bone.length).abs() > TEARING
        });
        let slips = torn || self.stunned > 0;
        for (l, limb) in LIMBS.iter().enumerate() {
            let point = &mut self.points[limb.end];
            let on_trunk = point.pos.x.abs() <= TRUNK_HALF_WIDTH && point.pos.y > GROUND_Y;
            self.holding[l] =
                !slips && pose.grip[l] > 0.0 && on_trunk && !self.tree.is_smooth(point.pos);
            if self.holding[l] {
                point.vel = Vec2::ZERO;
                point.inv_mass = 0.0;
            } else {
                point.inv_mass = self.inv_mass[limb.end];
            }
        }
    }

    fn substep(&mut self, pose: &Pose, h: f32) {
        for p in self.points.iter_mut().filter(|p| p.inv_mass > 0.0) {
            p.vel.y += GRAVITY * h;
            p.vel *= 1.0 - AIR_DRAG * h;
        }

        let mut joints: [Joint; 8] =
            std::array::from_fn(|j| self.joint(j / 2, j % 2 == 0, pose, h));
        let mut rods: [Rod; BONES] = std::array::from_fn(|i| {
            Rod::new(&mut self.points, self.bones[i], self.bone_impulses[i], h)
        });
        for (joint, impulse) in joints.iter_mut().zip(self.joint_impulses) {
            joint.resume(&mut self.points, impulse, h);
        }
        // Falling faster than this would go through the ground.
        let lowest_speed = self.points.map(|p| (GROUND_Y - p.pos.y) / h);
        for _ in 0..ITERATIONS {
            for joint in &mut joints {
                joint.solve(&mut self.points);
            }
            for rod in &mut rods {
                rod.solve(&mut self.points);
            }
            for (p, lowest) in self.points.iter_mut().zip(lowest_speed) {
                p.vel.y = p.vel.y.max(lowest);
            }
        }

        self.bone_impulses = rods.map(|rod| rod.impulse);
        self.joint_impulses = joints.map(|joint| joint.motor);

        for (j, joint) in joints.iter().enumerate() {
            let limb = LIMBS[j / 2];
            let torque = joint.motor / h;
            let work = (torque * joint.velocity(&self.points)).abs();
            self.energy += (work + torque.abs() * HOLDING_COST) * h;

            let group = opposing_muscles(limb.is_arm, j % 2 == 0)[usize::from(torque < 0.0)];
            let effort = torque.abs() / (MAX_TORQUE * self.phenotype.strength[group]);
            self.activation[usize::from(limb.side > 0.0)][group] += effort / SUBSTEPS as f32;
        }

        for p in &mut self.points {
            p.pos += p.vel * h;
            if p.pos.y < GROUND_Y + 0.001 {
                p.vel.x *= 0.8;
            }
        }
    }

    fn swing_tail(&mut self) {
        let length = self.phenotype.tail / TAIL_SEGMENTS as f32;
        let mut above = self.points[PELVIS].pos;
        let mut along = (above - self.points[CHEST].pos).normalize_or(-Vec2::Y);
        for joint in &mut self.tail {
            let [now, before] = *joint;
            let free = now + (now - before) * TAIL_INERTIA + Vec2::Y * GRAVITY * DT * DT;
            // A little stiffness makes it bend in a curve instead of folding.
            let bent = free.lerp(above + along * length, TAIL_STIFFNESS);
            along = (bent - above).normalize_or(along);
            let hung = above + along * length;
            *joint = [Vec2::new(hung.x, hung.y.max(GROUND_Y)), now];
            above = joint[0];
        }
    }

    /// Prepares the shoulder or hip (`is_root`), or the elbow or knee, of limb `l`.
    fn joint(&self, l: usize, is_root: bool, pose: &Pose, h: f32) -> Joint {
        let limb = LIMBS[l];
        let direction = |a: usize, b: usize| self.points[b].pos - self.points[a].pos;
        let upper = direction(limb.root, limb.mid);

        let (reference, bone, sign) = joint_ends(&limb, is_root);
        let (angle, target, range) = if is_root {
            // Straight out to the side of the body is zero.
            let out = -direction(PELVIS, CHEST).perp() * limb.side;
            let angle = out.angle_to(upper) * limb.side;
            (angle, pose.root[l], ROOT_RANGE)
        } else {
            let angle = upper.angle_to(direction(limb.mid, limb.end)) * sign;
            (angle, pose.bend[l], BEND_RANGE)
        };

        let [up, down] = opposing_muscles(limb.is_arm, is_root);
        let torque = |group: usize| self.phenotype.strength[group] * MAX_TORQUE * h;
        let mut joint = Joint::new(&self.points, reference, bone, sign);
        joint.limits = [-torque(down), torque(up)];
        joint.speed = ((target - angle) * 12.0).clamp(-MAX_JOINT_SPEED, MAX_JOINT_SPEED);
        joint.room = [angle - range.start() + 0.1, range.end() + 0.1 - angle];
        joint
    }

    pub fn phenotype(&self) -> &Phenotype {
        &self.phenotype
    }

    pub fn position(&self, particle: usize) -> Vec2 {
        self.points[particle].pos
    }

    /// Joints of the tail, from the pelvis to the tip.
    pub fn tail(&self) -> [Vec2; TAIL_SEGMENTS] {
        self.tail.map(|[now, _]| now)
    }

    /// Whether each limb holds on to the bark, in [`LIMBS`] order.
    pub fn holding(&self) -> [bool; 4] {
        self.holding
    }

    /// How hard a muscle group works, from 0 to 1. Side 0 is the left.
    pub fn activation(&self, side: usize, muscle: Muscle) -> f32 {
        self.activation[side][muscle as usize].min(1.0)
    }

    pub fn time(&self) -> f32 {
        self.steps as f32 * DT
    }

    pub fn is_finished(&self) -> bool {
        self.steps >= EVAL_STEPS
    }

    pub fn is_dead(&self) -> bool {
        self.height() < self.highest - FATAL_FALL || self.energy >= DISQUALIFIED
    }

    /// Height of the middle of the back above the starting point.
    pub fn height(&self) -> f32 {
        (self.points[CHEST].pos.y + self.points[PELVIS].pos.y) * 0.5
    }
}

pub(crate) fn score(phenotype: &Phenotype, height: f32, energy: f32) -> Evaluation {
    // A simulation that blew up has no height at all.
    let height = if height.is_finite() { height } else { GROUND_Y };
    let fitness = height - energy * ENERGY_COST - phenotype.muscle_mass() * MUSCLE_COST;
    Evaluation {
        // A simulation that blew up must never win.
        fitness: if fitness.is_finite() { fitness } else { f32::NEG_INFINITY },
        height,
        energy,
    }
}

fn initial_positions(p: &Phenotype) -> [Vec2; PARTICLES] {
    let mut pos = [Vec2::ZERO; PARTICLES];
    pos[CHEST] = Vec2::new(0.0, p.spine * 0.5);
    pos[PELVIS] = -pos[CHEST];
    for (l, limb) in LIMBS.iter().enumerate() {
        let (centre, half_width, upper, lower, bend_sign) = if limb.is_arm {
            (pos[CHEST], p.shoulder, p.upper_arm, p.forearm, 1.0)
        } else {
            (pos[PELVIS], p.hip, p.thigh, p.shin, -1.0)
        };
        let towards = |angle: f32| Vec2::new(angle.cos() * limb.side, angle.sin());
        let (root, bend) = (p.poses[0].root[l], p.poses[0].bend[l]);
        pos[limb.root] = centre + Vec2::new(half_width * limb.side, 0.0);
        pos[limb.mid] = pos[limb.root] + towards(root) * upper;
        pos[limb.end] = pos[limb.mid] + towards(root + bend * bend_sign) * lower;
    }
    pos
}

/// The bone a joint hangs from, the bone it moves, and +1 when a
/// counter-clockwise turn increases its angle.
pub(crate) fn joint_ends(limb: &Limb, is_root: bool) -> ([usize; 2], [usize; 2], f32) {
    if is_root {
        ([PELVIS, CHEST], [limb.root, limb.mid], limb.side)
    } else {
        // Elbows bend towards the head, knees towards the tail.
        let sign = if limb.is_arm { limb.side } else { -limb.side };
        ([limb.root, limb.mid], [limb.mid, limb.end], sign)
    }
}

fn connect(pos: &[Vec2; PARTICLES]) -> [Bone; BONES] {
    bone_ends().map(|(a, b)| Bone { a, b, length: pos[a].distance(pos[b]) })
}

pub(crate) fn bone_ends() -> [(usize, usize); BONES] {
    let [left_arm, right_arm, left_leg, right_leg] = LIMBS.map(|limb| limb.root);
    let trunk: [(usize, usize); TRUNK_BONES] = [
        (CHEST, PELVIS),
        (CHEST, left_arm),
        (CHEST, right_arm),
        (PELVIS, left_leg),
        (PELVIS, right_leg),
        // Invisible braces that keep shoulders and hips square to the spine.
        (left_arm, right_arm),
        (left_arm, PELVIS),
        (right_arm, PELVIS),
        (left_leg, right_leg),
        (left_leg, CHEST),
        (right_leg, CHEST),
    ];
    std::array::from_fn(|i| {
        if i < TRUNK_BONES {
            trunk[i]
        } else {
            let i = i - TRUNK_BONES;
            let limb = LIMBS[i / 2];
            if i % 2 == 0 {
                (limb.root, limb.mid)
            } else {
                (limb.mid, limb.end)
            }
        }
    })
}

/// Longer bones and bigger muscles weigh more.
fn inverse_masses(p: &Phenotype, bones: &[Bone; BONES]) -> [f32; PARTICLES] {
    let mut mass = [0.05_f32; PARTICLES];
    for bone in bones[..5].iter().chain(&bones[TRUNK_BONES..]) {
        mass[bone.a] += bone.length * BONE_DENSITY;
        mass[bone.b] += bone.length * BONE_DENSITY;
    }
    for limb in LIMBS {
        let first = if limb.is_arm { Muscle::Deltoid } else { Muscle::HipFlexor } as usize;
        let muscle: f32 = p.strength[first..first + 4].iter().sum();
        mass[limb.root] += muscle * MUSCLE_DENSITY * 0.7;
        mass[limb.mid] += muscle * MUSCLE_DENSITY * 0.3;
    }
    mass.map(f32::recip)
}

/// The muscle groups that increase, then decrease, the angle of a joint.
pub(crate) fn opposing_muscles(is_arm: bool, is_root: bool) -> [usize; 2] {
    let [up, down] = match (is_arm, is_root) {
        (true, true) => [Muscle::Deltoid, Muscle::Dorsal],
        (true, false) => [Muscle::Biceps, Muscle::Triceps],
        (false, true) => [Muscle::HipFlexor, Muscle::Glute],
        (false, false) => [Muscle::Hamstring, Muscle::Quadriceps],
    };
    [up as usize, down as usize]
}

#[cfg(test)]
mod tests {
    use rand::{rngs::StdRng, SeedableRng};

    use super::*;
    use crate::phenotype::GENOME_LEN;

    fn random_genomes(count: usize) -> Vec<Genome> {
        let mut rng = StdRng::seed_from_u64(7);
        (0..count).map(|_| Genome::random(GENOME_LEN, &mut rng)).collect()
    }

    #[test]
    fn bones_keep_their_length() {
        for genome in random_genomes(60) {
            let mut lizard = Creature::new(&genome, &Tree::new(1));
            while !lizard.is_finished() && !lizard.is_dead() {
                lizard.step();
                for bone in &lizard.bones {
                    let now = lizard.position(bone.a).distance(lizard.position(bone.b));
                    let error = (now - bone.length).abs();
                    assert!(error < 0.06, "bone {}-{} is off by {error}", bone.a, bone.b);
                }
            }
        }
    }

    #[test]
    fn letting_go_means_falling() {
        let lizard = Creature::evaluate(&Genome::new(vec![-0.1; GENOME_LEN]), &Tree::bare());
        assert!(lizard.height < -FATAL_FALL, "ended at {}", lizard.height);
    }

    #[test]
    fn muscles_cannot_move_a_body_in_mid_air() {
        // Without a grip, the centre of mass falls the same way whatever the gait.
        let fall = |angle_gene: f32| {
            let mut genes = vec![-0.1; GENOME_LEN];
            genes[16] = -1.0;
            for pose in 1..POSES {
                genes[17 + pose * 12..25 + pose * 12].fill(angle_gene);
            }
            let mut lizard = Creature::new(&Genome::new(genes), &Tree::bare());
            for _ in 0..40 {
                lizard.step();
            }
            let masses = lizard.inv_mass.map(f32::recip);
            let weighted: f32 = lizard.points.iter().zip(masses).map(|(p, m)| p.pos.y * m).sum();
            weighted / masses.iter().sum::<f32>()
        };
        assert!((fall(-0.9) - fall(0.9)).abs() < 0.02, "{} and {}", fall(-0.9), fall(0.9));
    }

    #[test]
    fn branches_stun_each_time_once() {
        // Hanging still, right under the first branch.
        let tree = (0..).map(Tree::new).find(|t| t.branches(0.0).next().unwrap().x.abs() < 0.3);
        let mut lizard = Creature::new(&Genome::new(vec![0.1; GENOME_LEN]), &tree.unwrap());
        let mut stuns = 0;
        while lizard.time() < 3.0 && !lizard.is_dead() {
            let before = lizard.is_stunned();
            lizard.step();
            stuns += u32::from(lizard.is_stunned() && !before);
            assert!(!lizard.is_stunned() || lizard.holding() == [false; 4]);
        }
        assert_eq!(stuns, 1);
    }

    #[test]
    fn a_life_is_reproducible() {
        for genome in random_genomes(5) {
            let lives = [1, 1].map(|seed| Creature::evaluate(&genome, &Tree::new(seed)));
            assert_eq!(lives[0].fitness, lives[1].fitness);
        }
    }
}
