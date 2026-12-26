// The climb of many lizards at once: the same physics as creature.rs and
// solver.rs, one lizard per thread. gpu.rs adds the constants, and replaces the
// lines starting with //@ by one call per bone or joint.

// See `Life` in gpu.rs for the layout of each lizard.
@group(0) @binding(0) var<storage, read> lives: array<f32>;
@group(0) @binding(1) var<storage, read_write> states: array<f32>;
// Tree after tree: centre and radius of every patch, then starting point of
// every branch.
@group(0) @binding(2) var<storage, read> trees: array<vec4f>;
// Height and energy.
@group(0) @binding(3) var<storage, read_write> results: array<vec2f>;

var<private> life: u32;
var<private> tree: u32;

var<private> pos: array<vec2f, PARTICLES>;
var<private> vel: array<vec2f, PARTICLES>;
var<private> inv_mass: array<f32, PARTICLES>;
var<private> energy: f32;

var<private> rod_axis: array<vec2f, BONES>;
var<private> rod_drift: array<f32, BONES>;
var<private> rod_mass: array<f32, BONES>;
var<private> rod_impulse: array<f32, BONES>;

// Levers of the bone a joint hangs from, then of the bone it moves.
var<private> lever_from: array<vec2f, 8>;
var<private> lever_to: array<vec2f, 8>;
var<private> inv_inertia: array<f32, 8>;
var<private> inertia: array<f32, 8>;
var<private> limits: array<vec2f, 8>;
var<private> wanted_speed: array<f32, 8>;
var<private> max_speed: array<vec2f, 8>;
var<private> motor: array<f32, 8>;
var<private> stops: array<vec2f, 8>;

// Steps left before the lizard can hold on again, and branches it is done with.
var<private> stunned: f32;
var<private> branches_gone: i32;

var<private> pose_angle: array<f32, 8>;
var<private> pose_grip: array<f32, 4>;

fn perp(v: vec2f) -> vec2f {
    return vec2f(-v.y, v.x);
}

fn angle_between(a: vec2f, b: vec2f) -> f32 {
    return atan2(a.x * b.y - a.y * b.x, dot(a, b));
}

fn patch_at(index: i32) -> vec4f {
    return trees[tree + u32(index)];
}

fn branch_at(index: i32, time: f32) -> vec2f {
    return trees[tree + u32(PATCHES + index)].xy - vec2f(0.0, FALL_SPEED * time);
}

fn is_smooth(p: vec2f) -> bool {
    let index = i32(floor((p.y - FIRST) / SLICE));
    if index < 0 || index >= PATCHES {
        return false;
    }
    let smooth_patch = patch_at(index);
    let away = (p - smooth_patch.xy) / smooth_patch.zw;
    return dot(away, away) < 1.0;
}

// The brain

fn set_pose(time: f32) {
    let turns = fract(time / lives[life + PERIOD]);
    let first = life + POSE + (u32(turns * 4.0) % 4u) * 12u;

    let chest = pos[0];
    var inputs: array<f32, INPUTS>;
    inputs[0] = sin(turns * 6.2831853);
    inputs[1] = cos(turns * 6.2831853);
    inputs[2] = chest.x / TRUNK_HALF_WIDTH;
    let spine = chest - pos[1];
    inputs[3] = spine.x / max(length(spine), 1e-9);

    var next = max(i32(floor((pos[1].y - FIRST) / SLICE)), 0);
    if next < PATCHES {
        let nearest = patch_at(next);
        if nearest.y + nearest.w < pos[1].y {
            next += 1;
        }
    }
    for (var i = 0; i < 2; i++) {
        if next + i < PATCHES {
            let seen = patch_at(next + i);
            inputs[4 + i * 3] = (seen.x - chest.x) / 2.0;
            inputs[5 + i * 3] = (seen.y - chest.y) / 3.0;
            inputs[6 + i * 3] = seen.z;
        }
    }
    inputs[10] = f32(is_smooth(pos[6]));
    inputs[11] = f32(is_smooth(pos[7]));
    inputs[12] = f32(is_smooth(pos[12]));
    inputs[13] = f32(is_smooth(pos[13]));
    for (var i = 0; i < BRANCHES; i++) {
        let branch = branch_at(i, time);
        if branch.y > pos[1].y {
            let closeness = clamp(1.0 - (branch.y - chest.y) / SIGHT, 0.0, 1.0);
            let aside = chest.x - branch.x;
            let danger = closeness * max(1.0 - abs(aside) / DANGER_WIDTH, 0.0);
            inputs[14] = select(danger, -danger, aside < 0.0);
            inputs[15] = danger;
            break;
        }
    }

    var hidden: array<f32, HIDDEN>;
    for (var h = 0u; h < HIDDEN; h++) {
        let weights = life + BRAIN_HIDDEN + h * (INPUTS + 1u);
        var sum = lives[weights + INPUTS];
        for (var i = 0u; i < INPUTS; i++) {
            sum += lives[weights + i] * inputs[i];
        }
        // tanh overflows on some cards when given large numbers.
        hidden[h] = tanh(clamp(sum, -20.0, 20.0));
    }
    for (var o = 0u; o < 12u; o++) {
        let weights = life + BRAIN_OUTPUT + o * HIDDEN;
        var sum = 0.0;
        for (var h = 0u; h < HIDDEN; h++) {
            sum += lives[weights + h] * hidden[h];
        }
        let gait = lives[first + o];
        if o < 4u {
            // Joints alternate: shoulder or hip, then elbow or knee.
            pose_angle[o * 2u] = clamp(gait + sum * BRAIN_REACH, ROOT_MIN, ROOT_MAX);
        } else if o < 8u {
            pose_angle[(o - 4u) * 2u + 1u] = clamp(gait + sum * BRAIN_REACH, BEND_MIN, BEND_MAX);
        } else {
            pose_grip[o - 8u] = gait + sum;
        }
    }
}

// Falling branches

fn touches(p: vec2f, branch: vec2f) -> bool {
    let away = abs(p - branch);
    return away.x < BRANCH_REACH_X && away.y < BRANCH_REACH_Y;
}

fn meet_branches(time: f32) {
    stunned = max(stunned - 1.0, 0.0);
    let chest = pos[0];
    let pelvis = pos[1];
    let head = chest + (chest - pelvis) * 0.5;
    for (var i = branches_gone; i < BRANCHES; i++) {
        let branch = branch_at(i, time);
        if touches(head, branch) || touches(chest, branch)
            || touches((chest + pelvis) * 0.5, branch) || touches(pelvis, branch) {
            stunned = STUN;
            branches_gone = i + 1;
            break;
        }
    }
}

// Grips

fn is_torn(bone: u32, a: u32, b: u32) -> bool {
    return abs(distance(pos[a], pos[b]) - lives[life + LENGTHS + bone]) > TEARING;
}

fn hold(limb: u32, foot: u32, slips: bool) {
    let p = pos[foot];
    let on_trunk = abs(p.x) <= TRUNK_HALF_WIDTH && p.y > GROUND_Y;
    if !slips && pose_grip[limb] > 0.0 && on_trunk && !is_smooth(p) {
        vel[foot] = vec2f(0.0);
        inv_mass[foot] = 0.0;
    } else {
        inv_mass[foot] = lives[life + MASSES + foot];
    }
}

fn update_grips() {
    var torn = false;
    //@ torn = is_torn({bone}, {a}, {b}) || torn;
    let slips = torn || stunned > 0.0;
    hold(0u, 6u, slips);
    hold(1u, 7u, slips);
    hold(2u, 12u, slips);
    hold(3u, 13u, slips);
}

// Bones

fn push_rod(i: u32, a: u32, b: u32, impulse: f32) {
    vel[a] += rod_axis[i] * (impulse * inv_mass[a]);
    vel[b] -= rod_axis[i] * (impulse * inv_mass[b]);
}

fn prepare_rod(i: u32, a: u32, b: u32) {
    let delta = pos[b] - pos[a];
    let size = max(length(delta), 1e-6);
    rod_axis[i] = delta / size;
    rod_drift[i] = DRIFT_CORRECTION * (size - lives[life + LENGTHS + i]) / H;
    rod_mass[i] = 1.0 / max(inv_mass[a] + inv_mass[b], 1e-9);
    push_rod(i, a, b, rod_impulse[i]);
}

fn solve_rod(i: u32, a: u32, b: u32) {
    let impulse = (dot(vel[b] - vel[a], rod_axis[i]) + rod_drift[i]) * rod_mass[i];
    push_rod(i, a, b, impulse);
    rod_impulse[i] += impulse;
}

// Joints. The bone from `a` to `b` carries the bone from `c` to `d`. An elbow or
// a knee belongs to both, in which case `b` and `c` are the same point.

fn joint_velocity(j: u32, a: u32, b: u32, c: u32, d: u32) -> f32 {
    return dot(lever_from[j], vel[a] - vel[b]) + dot(lever_to[j], vel[d] - vel[c]);
}

fn push_joint(j: u32, a: u32, b: u32, c: u32, d: u32, impulse: f32) {
    let near = lever_from[j] * impulse;
    let far = lever_to[j] * impulse;
    vel[a] += near * inv_mass[a];
    vel[b] -= near * inv_mass[b];
    vel[c] -= far * inv_mass[c];
    vel[d] += far * inv_mass[d];
}

fn lever(d: vec2f, sign: f32) -> vec2f {
    return perp(d) * sign / max(dot(d, d), 1e-6);
}

fn prepare_joint(
    j: u32, a: u32, b: u32, c: u32, d: u32,
    side: f32, sign: f32, is_root: bool, up: u32, down: u32,
) {
    let reference = pos[b] - pos[a];
    let bone = pos[d] - pos[c];
    let near = lever(reference, sign);
    let far = lever(bone, sign);
    lever_from[j] = near;
    lever_to[j] = far;
    var total = inv_mass[a] * dot(near, near) + inv_mass[d] * dot(far, far);
    if b == c {
        total += inv_mass[b] * dot(near + far, near + far);
    } else {
        total += inv_mass[b] * dot(near, near) + inv_mass[c] * dot(far, far);
    }
    inv_inertia[j] = total;
    inertia[j] = select(1.0 / max(total, 1e-9), 0.0, total < 1e-9);

    var angle: f32;
    var range: vec2f;
    if is_root {
        angle = angle_between(-perp(reference) * side, bone) * side;
        range = vec2f(ROOT_MIN, ROOT_MAX);
    } else {
        angle = angle_between(reference, bone) * sign;
        range = vec2f(BEND_MIN, BEND_MAX);
    }
    let torque = MAX_TORQUE * H;
    limits[j] = vec2f(-lives[life + down], lives[life + up]) * torque;
    wanted_speed[j] =
        clamp((pose_angle[j] - angle) * 12.0, -MAX_JOINT_SPEED, MAX_JOINT_SPEED);
    let room = vec2f(angle - range.x + 0.1, range.y + 0.1 - angle);
    max_speed[j] = select(room * DRIFT_CORRECTION, room, room > vec2f(0.0)) / H;
}

fn resume_joint(j: u32, a: u32, b: u32, c: u32, d: u32) {
    motor[j] = clamp(motor[j], limits[j].x, limits[j].y);
    stops[j] = vec2f(0.0);
    push_joint(j, a, b, c, d, motor[j]);
}

fn solve_joint(j: u32, a: u32, b: u32, c: u32, d: u32) {
    var speed = joint_velocity(j, a, b, c, d);
    let before = motor[j] + stops[j].x - stops[j].y;

    let wanted = motor[j] + (wanted_speed[j] - speed) * inertia[j];
    let effort = clamp(wanted, limits[j].x, limits[j].y);
    speed += (effort - motor[j]) * inv_inertia[j];
    motor[j] = effort;

    let lower = max(stops[j].x - (speed + max_speed[j].x) * inertia[j], 0.0);
    speed += (lower - stops[j].x) * inv_inertia[j];
    let upper = max(stops[j].y - (max_speed[j].y - speed) * inertia[j], 0.0);
    stops[j] = vec2f(lower, upper);

    push_joint(j, a, b, c, d, effort + lower - upper - before);
}

fn spend(j: u32, a: u32, b: u32, c: u32, d: u32) {
    let torque = motor[j] / H;
    let work = abs(torque * joint_velocity(j, a, b, c, d));
    energy += (work + abs(torque) * HOLDING_COST) * H;
}

fn substep() {
    for (var i = 0u; i < PARTICLES; i++) {
        if inv_mass[i] > 0.0 {
            vel[i] = (vel[i] + vec2f(0.0, GRAVITY * H)) * (1.0 - AIR_DRAG * H);
        }
    }

    //# prepare_joint({joint}, {a}, {b}, {c}, {d}, {side}, {sign}, {is_root}, {up}, {down});
    //@ prepare_rod({bone}, {a}, {b});
    //# resume_joint({joint}, {a}, {b}, {c}, {d});

    for (var i = 0; i < ITERATIONS; i++) {
        //# solve_joint({joint}, {a}, {b}, {c}, {d});
        //@ solve_rod({bone}, {a}, {b});
        for (var k = 0u; k < PARTICLES; k++) {
            vel[k].y = max(vel[k].y, (GROUND_Y - pos[k].y) / H);
        }
    }
    //# spend({joint}, {a}, {b}, {c}, {d});

    for (var i = 0u; i < PARTICLES; i++) {
        pos[i] += vel[i] * H;
        if pos[i].y < GROUND_Y + 0.001 {
            vel[i].x *= 0.8;
        }
    }
}

@compute @workgroup_size(64)
fn climb(@builtin(global_invocation_id) id: vec3u) {
    let lizard = id.x;
    if lizard >= arrayLength(&results) {
        return;
    }
    life = lizard * LIFE_LEN;
    tree = u32(lives[life + TREE]) * u32(PATCHES + BRANCHES);
    let state = lizard * STATE_LEN;

    var step = states[state + STEP];
    var highest = states[state + HIGHEST];
    energy = states[state + ENERGY];
    stunned = states[state + STUNNED];
    branches_gone = i32(states[state + BRANCHES_GONE]);
    var height = 0.0;
    if step >= EVAL_STEPS {
        return;
    }
    for (var i = 0u; i < PARTICLES; i++) {
        pos[i] = vec2f(states[state + i * 4u], states[state + i * 4u + 1u]);
        vel[i] = vec2f(states[state + i * 4u + 2u], states[state + i * 4u + 3u]);
        inv_mass[i] = lives[life + MASSES + i];
    }
    for (var i = 0u; i < BONES; i++) {
        rod_impulse[i] = states[state + ROD_IMPULSES + i];
    }
    for (var i = 0u; i < 8u; i++) {
        motor[i] = states[state + JOINT_IMPULSES + i];
    }

    height = (pos[0].y + pos[1].y) * 0.5;
    for (var n = 0; n < STEPS_AT_ONCE; n++) {
        set_pose(step * DT);
        meet_branches(step * DT);
        for (var s = 0; s < SUBSTEPS; s++) {
            update_grips();
            substep();
        }
        step += 1.0;
        let before = height;
        height = (pos[0].y + pos[1].y) * 0.5;
        if height - before > TOP_SPEED * DT {
            energy = DISQUALIFIED;
        }
        highest = max(highest, height);
        if height < highest - FATAL_FALL || energy >= DISQUALIFIED {
            step = EVAL_STEPS;
        }
        if step >= EVAL_STEPS {
            break;
        }
    }

    results[lizard] = vec2f(height, energy);
    states[state + STEP] = step;
    states[state + HIGHEST] = highest;
    states[state + ENERGY] = energy;
    states[state + STUNNED] = stunned;
    states[state + BRANCHES_GONE] = f32(branches_gone);
    for (var i = 0u; i < PARTICLES; i++) {
        states[state + i * 4u] = pos[i].x;
        states[state + i * 4u + 1u] = pos[i].y;
        states[state + i * 4u + 2u] = vel[i].x;
        states[state + i * 4u + 3u] = vel[i].y;
    }
    for (var i = 0u; i < BONES; i++) {
        states[state + ROD_IMPULSES + i] = rod_impulse[i];
    }
    for (var i = 0u; i < 8u; i++) {
        states[state + JOINT_IMPULSES + i] = motor[i];
    }
}
