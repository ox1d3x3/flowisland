/// Damped spring, advanced in small fixed steps so it is stable at any frame rate.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub pos: f32,
    pub vel: f32,
    pub target: f32,
    stiffness: f32,
    damping: f32,
}

impl Spring {
    /// `response`: rough settle time in seconds. `bounce`: 0 (none) to 1.
    pub fn new(pos: f32, response: f32, bounce: f32) -> Self {
        let w = std::f32::consts::TAU / response;
        Self { pos, vel: 0.0, target: pos, stiffness: w * w, damping: 2.0 * w * (1.0 - bounce) }
    }
    pub fn tune(&mut self, response: f32, bounce: f32) {
        let s = Self::new(0.0, response, bounce);
        self.stiffness = s.stiffness;
        self.damping = s.damping;
    }
    pub fn snap(&mut self, v: f32) {
        self.pos = v;
        self.target = v;
        self.vel = 0.0;
    }
    /// Returns true while still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.settled() {
            self.snap(self.target);
            return false;
        }
        let mut left = dt.clamp(0.0, 0.1);
        while left > 0.0 {
            let h = left.min(1.0 / 480.0);
            self.vel += (self.stiffness * (self.target - self.pos) - self.damping * self.vel) * h;
            self.pos += self.vel * h;
            left -= h;
        }
        true
    }
    pub fn settled(&self) -> bool {
        // Tolerances scale down for 0..1 values such as opacity.
        let e = if self.target.abs() <= 1.0 && self.pos.abs() <= 2.0 { 0.002 } else { 0.05 };
        (self.target - self.pos).abs() < e && self.vel.abs() < e * 20.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settles_at_any_frame_rate() {
        for dt in [1.0 / 360.0, 1.0 / 60.0, 0.05, 5.0] {
            let mut s = Spring::new(30.0, 0.4, 0.25);
            s.target = 400.0;
            let mut n = 0;
            while s.step(dt) {
                n += 1;
                assert!(n < 5000 && s.pos.is_finite() && s.pos < 480.0);
            }
            assert_eq!(s.pos, 400.0);
        }
    }
}
