//! Simulates many climbs at once on the graphics card.
//!
//! The physics is the same as in [`creature`](crate::creature), but rounding
//! differs, so a climb does not end at exactly the same height.

use std::fmt::Write;

use evosim_genetics::Genome;
use wgpu::util::DeviceExt;

use crate::{
    body::{LIMBS, PARTICLES},
    brain::{HIDDEN, INPUTS},
    creature::*,
    phenotype::{BEND_RANGE, ROOT_RANGE},
    solver::DRIFT_CORRECTION,
    tree::{Tree, BRANCHES, BRANCH_SIZE, FALL_SPEED, FIRST, PATCHES, SLICE},
};

/// Windows resets a card that stays busy for too long, so lives are cut in parts.
const STEPS_AT_ONCE: u32 = 60;

/// What a lizard is, in this order: strengths, clock period, poses, brain,
/// inverse masses, bone lengths and number of its tree.
const PERIOD: usize = 8;
const POSE: usize = PERIOD + 1;
const BRAIN_HIDDEN: usize = POSE + 48;
const BRAIN_OUTPUT: usize = BRAIN_HIDDEN + HIDDEN * (INPUTS + 1);
const MASSES: usize = BRAIN_OUTPUT + 12 * HIDDEN;
const LENGTHS: usize = MASSES + PARTICLES;
const TREE: usize = LENGTHS + BONES;
const LIFE_LEN: usize = TREE + 1;

/// What changes during a life: position and speed of each point, then these.
const ROD_IMPULSES: usize = PARTICLES * 4;
const JOINT_IMPULSES: usize = ROD_IMPULSES + BONES;
const ENERGY: usize = JOINT_IMPULSES + 8;
const HIGHEST: usize = ENERGY + 1;
const STUNNED: usize = HIGHEST + 1;
const BRANCHES_GONE: usize = STUNNED + 1;
const STEP: usize = BRANCHES_GONE + 1;
const STATE_LEN: usize = STEP + 1;

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    name: String,
}

impl Gpu {
    /// Picks the fastest graphics card.
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = pollster::block_on(instance.request_adapter(&options))
            .ok_or("no graphics card was found")?;
        let name = adapter.get_info().name;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default(), None))
            .map_err(|e| format!("could not use {name}: {e}"))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("climb"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("climb"),
            layout: None,
            module: &module,
            entry_point: Some("climb"),
            compilation_options: Default::default(),
            cache: None,
        });
        Ok(Self { device, queue, pipeline, name })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Simulates whole lives, each given as a genome and the index of its tree.
    pub fn evaluate(&self, trees: &[Tree], lives: &[(&Genome, usize)]) -> Vec<Evaluation> {
        if lives.is_empty() {
            return Vec::new();
        }
        let newborns: Vec<Creature> =
            lives.iter().map(|&(genome, tree)| Creature::new(genome, &trees[tree])).collect();
        let mut fixed: Vec<f32> = Vec::with_capacity(lives.len() * LIFE_LEN);
        let mut states: Vec<f32> = Vec::with_capacity(lives.len() * STATE_LEN);
        for (lizard, &(_, tree)) in newborns.iter().zip(lives) {
            describe(lizard, tree, &mut fixed);
            for particle in 0..PARTICLES {
                let p = lizard.position(particle);
                states.extend([p.x, p.y, 0.0, 0.0]);
            }
            states.resize(states.len() + STATE_LEN - ROD_IMPULSES, 0.0);
        }
        let patches: Vec<f32> = trees
            .iter()
            .flat_map(|tree| {
                assert_eq!(tree.patches().len(), PATCHES as usize, "bare trees are not supported");
                let patches =
                    tree.patches().iter().map(|p| [p.center.x, p.center.y, p.radius.x, p.radius.y]);
                patches.chain(tree.branches(0.0).map(|b| [b.x, b.y, 0.0, 0.0]))
            })
            .flatten()
            .collect();

        self.simulate(&fixed, &states, &patches, lives.len())
            .as_chunks::<2>()
            .0
            .iter()
            .zip(&newborns)
            .map(|(&[height, energy], lizard)| score(lizard.phenotype(), height, energy))
            .collect()
    }

    /// Returns the height and the energy of each lizard, one after the other.
    fn simulate(&self, lives: &[f32], states: &[f32], patches: &[f32], count: usize) -> Vec<f32> {
        let storage = |contents: &[f32]| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(contents),
                usage: wgpu::BufferUsages::STORAGE,
            })
        };
        let size = (count * 2 * size_of::<f32>()) as u64;
        let buffer = |usage| {
            let descriptor =
                wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false };
            self.device.create_buffer(&descriptor)
        };
        let results = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let readable = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);

        let buffers = [&storage(lives), &storage(states), &storage(patches), &results];
        let entries: Vec<wgpu::BindGroupEntry> = buffers
            .iter()
            .zip(0..)
            .map(|(buffer, binding)| wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            })
            .collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });

        for _ in 0..EVAL_STEPS.div_ceil(STEPS_AT_ONCE) {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(count.div_ceil(64) as u32, 1, 1);
            }
            self.queue.submit([encoder.finish()]);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&results, 0, &readable, 0, size);
        self.queue.submit([encoder.finish()]);

        readable.slice(..).map_async(wgpu::MapMode::Read, |result| {
            result.expect("results can be read back");
        });
        self.device.poll(wgpu::Maintain::Wait);
        let bytes = readable.slice(..).get_mapped_range();
        bytemuck::cast_slice(&bytes).to_vec()
    }
}

/// Writes what the shader needs to know about a lizard.
fn describe(lizard: &Creature, tree: usize, out: &mut Vec<f32>) {
    let p = lizard.phenotype();
    out.extend(p.strength);
    out.push(p.period);
    for pose in &p.poses {
        out.extend(pose.root);
        out.extend(pose.bend);
        out.extend(pose.grip);
    }
    out.extend(p.brain.weights());
    out.extend(lizard.inv_mass);
    out.extend(lizard.bones.map(|bone| bone.length));
    out.push(tree as f32);
}

fn shader() -> String {
    let mut code = String::new();
    for (name, value) in [
        ("PARTICLES", PARTICLES),
        ("BONES", BONES),
        ("INPUTS", INPUTS),
        ("HIDDEN", HIDDEN),
        ("PERIOD", PERIOD),
        ("POSE", POSE),
        ("BRAIN_HIDDEN", BRAIN_HIDDEN),
        ("BRAIN_OUTPUT", BRAIN_OUTPUT),
        ("MASSES", MASSES),
        ("LENGTHS", LENGTHS),
        ("TREE", TREE),
        ("LIFE_LEN", LIFE_LEN),
        ("ROD_IMPULSES", ROD_IMPULSES),
        ("JOINT_IMPULSES", JOINT_IMPULSES),
        ("ENERGY", ENERGY),
        ("HIGHEST", HIGHEST),
        ("STUNNED", STUNNED),
        ("BRANCHES_GONE", BRANCHES_GONE),
        ("STEP", STEP),
        ("STATE_LEN", STATE_LEN),
    ] {
        writeln!(code, "const {name}: u32 = {value}u;").unwrap();
    }
    for (name, value) in [
        ("PATCHES", PATCHES as usize),
        ("BRANCHES", BRANCHES as usize),
        ("SUBSTEPS", SUBSTEPS),
        ("ITERATIONS", ITERATIONS),
        ("STEPS_AT_ONCE", STEPS_AT_ONCE as usize),
    ] {
        writeln!(code, "const {name}: i32 = {value}i;").unwrap();
    }
    for (name, value) in [
        ("FIRST", FIRST),
        ("SLICE", SLICE),
        ("DT", DT),
        ("H", DT / SUBSTEPS as f32),
        ("EVAL_STEPS", EVAL_STEPS as f32),
        ("GROUND_Y", GROUND_Y),
        ("TRUNK_HALF_WIDTH", TRUNK_HALF_WIDTH),
        ("FATAL_FALL", FATAL_FALL),
        ("TEARING", TEARING),
        ("TOP_SPEED", TOP_SPEED),
        ("DISQUALIFIED", DISQUALIFIED),
        ("STUN", STUN as f32),
        ("SIGHT", SIGHT),
        ("DANGER_WIDTH", DANGER_WIDTH),
        ("FALL_SPEED", FALL_SPEED),
        ("BRANCH_REACH_X", BRANCH_SIZE.x + GIRTH),
        ("BRANCH_REACH_Y", BRANCH_SIZE.y + GIRTH),
        ("BRAIN_REACH", BRAIN_REACH),
        ("GRAVITY", GRAVITY),
        ("AIR_DRAG", AIR_DRAG),
        ("MAX_TORQUE", MAX_TORQUE),
        ("MAX_JOINT_SPEED", MAX_JOINT_SPEED),
        ("HOLDING_COST", HOLDING_COST),
        ("DRIFT_CORRECTION", DRIFT_CORRECTION),
        ("ROOT_MIN", *ROOT_RANGE.start()),
        ("ROOT_MAX", *ROOT_RANGE.end()),
        ("BEND_MIN", *BEND_RANGE.start()),
        ("BEND_MAX", *BEND_RANGE.end()),
    ] {
        writeln!(code, "const {name}: f32 = {value:?}f;").unwrap();
    }

    // Written out one by one, so that the card can keep every point in its
    // fastest memory: it cannot when an index is only known while running.
    for line in include_str!("gpu.wgsl").lines() {
        let trimmed = line.trim_start();
        if let Some(call) = trimmed.strip_prefix("//@ ") {
            for (i, (a, b)) in bone_ends().into_iter().enumerate() {
                let index = |n: usize| format!("{n}u");
                let call = call
                    .replace("{bone}", &index(i))
                    .replace("{a}", &index(a))
                    .replace("{b}", &index(b));
                writeln!(code, "{call}").unwrap();
            }
        } else if let Some(call) = trimmed.strip_prefix("//# ") {
            for j in 0..8 {
                writeln!(code, "{}", joint_call(call, j)).unwrap();
            }
        } else {
            writeln!(code, "{line}").unwrap();
        }
    }
    code
}

fn joint_call(call: &str, j: usize) -> String {
    let limb = LIMBS[j / 2];
    let is_root = j.is_multiple_of(2);
    let ([a, b], [c, d], sign) = joint_ends(&limb, is_root);
    let [up, down] = opposing_muscles(limb.is_arm, is_root);
    let mut call = call.replace("{is_root}", &is_root.to_string());
    for (name, index) in [
        ("{joint}", j),
        ("{a}", a),
        ("{b}", b),
        ("{c}", c),
        ("{d}", d),
        ("{up}", up),
        ("{down}", down),
    ] {
        call = call.replace(name, &format!("{index}u"));
    }
    call.replace("{side}", &format!("{:?}", limb.side)).replace("{sign}", &format!("{sign:?}"))
}

#[cfg(test)]
mod tests {
    use rand::{rngs::StdRng, SeedableRng};

    use super::*;
    use crate::GENOME_LEN;

    #[test]
    fn lizards_climb_like_on_the_processor() {
        let Ok(gpu) = Gpu::new() else {
            eprintln!("no graphics card: skipped");
            return;
        };
        let mut rng = StdRng::seed_from_u64(5);
        let genomes: Vec<Genome> = (0..300).map(|_| Genome::random(GENOME_LEN, &mut rng)).collect();
        let trees = [Tree::new(1), Tree::new(2)];
        let lives: Vec<_> = genomes.iter().enumerate().map(|(i, g)| (g, i % 2)).collect();

        let on_card = gpu.evaluate(&trees, &lives);
        // Rounding errors grow with time and send a few lizards another way.
        let close = lives
            .iter()
            .zip(&on_card)
            .filter(|(&(genome, tree), result)| {
                let expected = Creature::evaluate(genome, &trees[tree]);
                (expected.fitness - result.fitness).abs() < 0.1
            })
            .count();
        assert!(close > 240, "only {close} of 300 agree");
    }
}
