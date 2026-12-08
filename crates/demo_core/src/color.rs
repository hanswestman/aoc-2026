/// RGBA color with components in 0.0..=1.0.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color::new(0.0, 0.0, 0.0, 0.0);
    pub const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);
    pub const BLACK: Color = Color::rgb(0.0, 0.0, 0.0);
    pub const GRAY: Color = Color::rgb(0.5, 0.5, 0.5);
    pub const LIGHT_GRAY: Color = Color::rgb(0.75, 0.75, 0.75);
    pub const DARK_GRAY: Color = Color::rgb(0.2, 0.2, 0.2);
    pub const RED: Color = Color::rgb(0.9, 0.2, 0.2);
    pub const GREEN: Color = Color::rgb(0.2, 0.8, 0.3);
    pub const BLUE: Color = Color::rgb(0.2, 0.4, 0.95);
    pub const YELLOW: Color = Color::rgb(0.98, 0.85, 0.2);
    pub const ORANGE: Color = Color::rgb(1.0, 0.6, 0.1);
    pub const PURPLE: Color = Color::rgb(0.6, 0.3, 0.9);
    pub const CYAN: Color = Color::rgb(0.2, 0.85, 0.9);
    pub const MAGENTA: Color = Color::rgb(0.9, 0.2, 0.8);

    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::new(r, g, b, 1.0)
    }

    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0)
    }

    /// `Color::hex(0x3fa7ff)`
    pub fn hex(rgb: u32) -> Self {
        Self::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
    }

    /// Hue in degrees (0..360), saturation and value in 0..=1. Handy for color-coding visualizations.
    pub fn hsv(h: f32, s: f32, v: f32) -> Self {
        let h = h.rem_euclid(360.0) / 60.0;
        let c = v * s;
        let x = c * (1.0 - (h % 2.0 - 1.0).abs());
        let (r, g, b) = match h as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = v - c;
        Self::rgb(r + m, g + m, b + m)
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub fn lerp(self, other: Color, t: f32) -> Self {
        Self::new(
            self.r + (other.r - self.r) * t,
            self.g + (other.g - self.g) * t,
            self.b + (other.b - self.b) * t,
            self.a + (other.a - self.a) * t,
        )
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_hsv() {
        assert_eq!(Color::hex(0xff0000), Color::rgb(1.0, 0.0, 0.0));
        let c = Color::hsv(120.0, 1.0, 1.0);
        assert!((c.g - 1.0).abs() < 1e-6 && c.r.abs() < 1e-6 && c.b.abs() < 1e-6);
    }
}
