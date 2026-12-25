use egui::Color32;

/// Critically-damped / under-damped Hooke's Law spring physics running at native monitor Hz.
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness,
            damping,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Sub-stepped semi-implicit Euler integration — unconditionally stable at any refresh rate.
    pub fn step(&mut self, dt: f32) -> bool {
        let clamped_dt = dt.clamp(0.0005, 0.05);
        let substeps = 2;
        let h = clamped_dt / substeps as f32;
        for _ in 0..substeps {
            let force = (self.target - self.value) * self.stiffness;
            let drag = -self.velocity * self.damping;
            self.velocity += (force + drag) * h;
            self.value += self.velocity * h;
        }
        if (self.target - self.value).abs() < 0.0008 && self.velocity.abs() < 0.004 {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Exponential frame-rate-independent smooth damping (0ms input lag, silky convergence).
#[inline]
pub fn exp_smooth(cur: f32, target: f32, speed: f32, dt: f32) -> f32 {
    let k = 1.0 - (-speed * dt.clamp(0.0005, 0.05)).exp();
    cur + (target - cur) * k
}

#[inline]
pub fn smooth_rgb(cur: [f32; 3], target: [f32; 3], speed: f32, dt: f32) -> [f32; 3] {
    let k = 1.0 - (-speed * dt.clamp(0.0005, 0.05)).exp();
    [
        cur[0] + (target[0] - cur[0]) * k,
        cur[1] + (target[1] - cur[1]) * k,
        cur[2] + (target[2] - cur[2]) * k,
    ]
}

#[inline]
pub fn rgb_to_color32(rgb: [f32; 3], alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        alpha,
    )
}

#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * t).round() as u8,
    )
}

#[inline]
pub fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

#[inline]
pub const fn hex_rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    ]
}
