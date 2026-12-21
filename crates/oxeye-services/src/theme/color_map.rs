use super::Rgba;

/// Maps numbers in [0, 1] to colours by interpolating in HSB space (`ColorMap`).
#[derive(Debug, Clone, PartialEq)]
pub struct ColorMap {
    colors: Vec<Rgba>,
}

impl ColorMap {
    pub fn new(colors: Vec<Rgba>) -> Self {
        assert!(!colors.is_empty(), "a colour map needs at least one colour");
        Self { colors }
    }

    /// Out-of-range `t` is clamped to the end colours.
    pub fn get(&self, t: f64) -> Rgba {
        let n = (self.colors.len() - 1) as i32;
        let t = t * n as f64;
        let i0 = (t.floor() as i32).clamp(0, n);
        let i1 = (t.ceil() as i32).clamp(0, n);
        interpolated((t - t.floor()) as f32, self.colors[i0 as usize], self.colors[i1 as usize])
    }
}

fn interpolated(t: f32, c0: Rgba, c1: Rgba) -> Rgba {
    let mut hsv0 = rgb_to_hsb(c0);
    let mut hsv1 = rgb_to_hsb(c1);
    let mut h;
    if (hsv1[0] - hsv0[0]).abs() < 0.5 {
        h = hsv1[0] * t + hsv0[0] * (1.0 - t);
    } else {
        if hsv1[0] < hsv0[0] {
            hsv1[0] += 1.0;
        } else {
            hsv0[0] += 1.0;
        }
        h = hsv1[0] * t + hsv0[0] * (1.0 - t);
        if h > 1.0 {
            h -= 1.0;
        }
    }
    let s = hsv1[1] * t + hsv0[1] * (1.0 - t);
    let v = hsv1[2] * t + hsv0[2] * (1.0 - t);
    hsb_to_rgb(h, s, v)
}

/// `Color.RGBtoHSB`.
pub fn rgb_to_hsb(c: Rgba) -> [f32; 3] {
    let (r, g, b) = (c.r as i32, c.g as i32, c.b as i32);
    let cmax = r.max(g).max(b);
    let cmin = r.min(g).min(b);
    let brightness = cmax as f32 / 255.0;
    let saturation = if cmax != 0 { (cmax - cmin) as f32 / cmax as f32 } else { 0.0 };
    let hue = if saturation == 0.0 {
        0.0
    } else {
        let range = (cmax - cmin) as f32;
        let redc = (cmax - r) as f32 / range;
        let greenc = (cmax - g) as f32 / range;
        let bluec = (cmax - b) as f32 / range;
        let mut hue = if r == cmax {
            bluec - greenc
        } else if g == cmax {
            2.0 + redc - bluec
        } else {
            4.0 + greenc - redc
        };
        hue /= 6.0;
        if hue < 0.0 {
            hue += 1.0;
        }
        hue
    };
    [hue, saturation, brightness]
}

/// `Color.getHSBColor`.
pub fn hsb_to_rgb(hue: f32, saturation: f32, brightness: f32) -> Rgba {
    let to_byte = |x: f32| (x * 255.0 + 0.5) as i32 as u8;
    if saturation == 0.0 {
        let v = to_byte(brightness);
        return Rgba::rgb(v, v, v);
    }
    let h = (hue - (hue as f64).floor() as f32) * 6.0;
    let f = h - (h as f64).floor() as f32;
    let p = brightness * (1.0 - saturation);
    let q = brightness * (1.0 - saturation * f);
    let t = brightness * (1.0 - (saturation * (1.0 - f)));
    let (r, g, b) = match h as i32 {
        0 => (brightness, t, p),
        1 => (q, brightness, p),
        2 => (p, brightness, t),
        3 => (p, q, brightness),
        4 => (t, p, brightness),
        5 => (brightness, p, q),
        _ => (0.0, 0.0, 0.0),
    };
    Rgba::rgb(to_byte(r), to_byte(g), to_byte(b))
}
