//! Velocity constraints, solved by repeated correction.
//!
//! Correcting a bone after it has stretched makes it behave like elastic, and
//! an elastic arm cannot pull a body up. Bones and joints therefore correct
//! velocities *before* the particles move.

use glam::Vec2;

/// Share of the remaining position error removed at each substep.
const DRIFT_CORRECTION: f32 = 0.4;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Point {
    pub pos: Vec2,
    pub vel: Vec2,
    /// Zero for a point that holds on to the bark.
    pub inv_mass: f32,
}

/// A bone: keeps two points at a fixed distance.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bone {
    pub a: usize,
    pub b: usize,
    pub length: f32,
}

/// A [`Bone`] made ready for one substep, during which directions do not change.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rod {
    ends: [usize; 2],
    inv_mass: [f32; 2],
    axis: Vec2,
    drift: f32,
    /// Impulse along the bone so far.
    pub impulse: f32,
}

impl Rod {
    /// Starts from the impulse of the previous substep, which is nearly right.
    pub fn new(points: &mut [Point], bone: Bone, impulse: f32, h: f32) -> Self {
        let (a, b) = (points[bone.a], points[bone.b]);
        let delta = b.pos - a.pos;
        let distance = delta.length().max(1e-6);
        let rod = Self {
            ends: [bone.a, bone.b],
            inv_mass: [a.inv_mass, b.inv_mass],
            axis: delta / distance,
            drift: DRIFT_CORRECTION * (distance - bone.length) / h,
            impulse,
        };
        rod.apply(points, impulse);
        rod
    }

    #[inline]
    fn apply(&self, points: &mut [Point], impulse: f32) {
        points[self.ends[0]].vel += self.axis * (impulse * self.inv_mass[0]);
        points[self.ends[1]].vel -= self.axis * (impulse * self.inv_mass[1]);
    }

    #[inline]
    pub fn solve(&mut self, points: &mut [Point]) {
        let relative = points[self.ends[1]].vel - points[self.ends[0]].vel;
        let inv_mass = (self.inv_mass[0] + self.inv_mass[1]).max(1e-9);
        let impulse = (relative.dot(self.axis) + self.drift) / inv_mass;
        self.apply(points, impulse);
        self.impulse += impulse;
    }
}

/// The angle between a bone and the bone it is attached to.
///
/// Every impulse it applies is a pure torque, so it cannot push the body
/// around by itself: the lizard has to hold on to something.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Joint {
    points: [usize; 4],
    jacobian: [Vec2; 4],
    inv_inertia: f32,
    /// Weakest and strongest torque impulse the muscles can give.
    pub limits: [f32; 2],
    /// Angular velocity the muscles aim for.
    pub speed: f32,
    /// Angle left before the lower and upper stops. Negative once past them.
    pub room: [f32; 2],
    /// Torque impulse given by the muscles so far.
    pub motor: f32,
    stop: [f32; 2],
}

impl Joint {
    /// `sign` is +1 when a counter-clockwise turn increases the angle.
    pub fn new(points: &[Point], reference: [usize; 2], bone: [usize; 2], sign: f32) -> Self {
        let lever = |[from, to]: [usize; 2]| {
            let d = points[to].pos - points[from].pos;
            d.perp() * sign / d.length_squared().max(1e-6)
        };
        let (r, b) = (lever(reference), lever(bone));
        let indices = [reference[0], reference[1], bone[0], bone[1]];
        let mut jacobian = [r, -r, -b, b];
        if indices[1] == indices[2] {
            // An elbow or a knee belongs to both bones: count it once.
            jacobian[1] += jacobian[2];
            jacobian[2] = Vec2::ZERO;
        }
        let inv_inertia =
            (0..4).map(|i| points[indices[i]].inv_mass * jacobian[i].length_squared()).sum();
        Self {
            points: indices,
            jacobian,
            inv_inertia,
            limits: [0.0; 2],
            speed: 0.0,
            room: [1.0; 2],
            motor: 0.0,
            stop: [0.0; 2],
        }
    }

    /// Starts from the effort of the previous substep, which is nearly right.
    pub fn resume(&mut self, points: &mut [Point], motor: f32) {
        self.motor = motor.clamp(self.limits[0], self.limits[1]);
        self.apply(points, self.motor);
    }

    #[inline]
    pub fn velocity(&self, points: &[Point]) -> f32 {
        (0..4).map(|i| self.jacobian[i].dot(points[self.points[i]].vel)).sum()
    }

    #[inline]
    fn apply(&self, points: &mut [Point], impulse: f32) {
        for i in 0..4 {
            let p = &mut points[self.points[i]];
            p.vel += self.jacobian[i] * (impulse * p.inv_mass);
        }
    }

    #[inline]
    pub fn solve(&mut self, points: &mut [Point], h: f32) {
        if self.inv_inertia < 1e-9 {
            return;
        }

        let wanted = self.motor + (self.speed - self.velocity(points)) / self.inv_inertia;
        let motor = wanted.clamp(self.limits[0], self.limits[1]);
        self.apply(points, motor - self.motor);
        self.motor = motor;

        // The stops only ever push back inside.
        for (side, direction) in [1.0, -1.0].into_iter().enumerate() {
            let room = self.room[side];
            let allowed = if room > 0.0 { room } else { DRIFT_CORRECTION * room } / h;
            let margin = self.velocity(points) * direction + allowed;
            let stop = (self.stop[side] - margin / self.inv_inertia).max(0.0);
            self.apply(points, (stop - self.stop[side]) * direction);
            self.stop[side] = stop;
        }
    }
}
