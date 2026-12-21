/// A colour as `java.awt.Color` holds it: 8 bits per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const WHITE: Rgba = Rgba::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 255 }
    }

    /// `new Color(int)`: the alpha byte is ignored and the colour is opaque.
    pub const fn from_rgb_int(rgb: u32) -> Rgba {
        Rgba::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
    }

    /// `Color.getRGB()` without the alpha byte.
    pub const fn rgb_int(self) -> u32 {
        (self.r as u32) << 16 | (self.g as u32) << 8 | self.b as u32
    }

    /// `Color.getRGB()` (alpha in the top byte).
    pub const fn argb_int(self) -> u32 {
        (self.a as u32) << 24 | self.rgb_int()
    }

    /// `WrappedColor.hex()`.
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// `WrappedColor.interpolate`: channel-wise blend towards `other`, truncating like Java's `(int)` cast.
    pub fn interpolate(self, other: Rgba, t: f32) -> Rgba {
        let mix = |a: u8, b: u8| (a as f32 * (1.0 - t) + b as f32 * t) as i32 as u8;
        Rgba::rgb(mix(self.r, other.r), mix(self.g, other.g), mix(self.b, other.b))
    }

    pub fn with_alpha(self, a: u8) -> Rgba {
        Rgba { a, ..self }
    }
}

pub const fn rgb(rgb: u32) -> Rgba {
    Rgba::from_rgb_int(rgb)
}
