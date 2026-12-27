//! sRGB colors used by widgets and the software renderer.

use crate::error::{Error, Result};

/// 8-bit straight sRGB color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha. 255 is opaque.
    pub a: u8,
}

impl Color {
    /// Opaque white.
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    /// Opaque black.
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    /// Fully transparent.
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    /// Opaque RGB.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// RGBA.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Parse `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA`.
    pub fn hex(input: &str) -> Result<Self> {
        let hex = input.trim();
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        // Also guarantees that the byte slicing below stays on char boundaries.
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Native(format!("invalid color '{input}'")));
        }
        let expand = |c: u8| c * 17;
        let byte = |s: &str| {
            u8::from_str_radix(s, 16).map_err(|_| Error::Native(format!("invalid color '{input}'")))
        };
        match hex.len() {
            3 | 4 => {
                let chars: Vec<char> = hex.chars().collect();
                let nibble = |c: char| {
                    c.to_digit(16)
                        .map(|v| expand(v as u8))
                        .ok_or_else(|| Error::Native(format!("invalid color '{input}'")))
                };
                Ok(Self {
                    r: nibble(chars[0])?,
                    g: nibble(chars[1])?,
                    b: nibble(chars[2])?,
                    a: if chars.len() == 4 {
                        nibble(chars[3])?
                    } else {
                        255
                    },
                })
            }
            6 | 8 => Ok(Self {
                r: byte(&hex[0..2])?,
                g: byte(&hex[2..4])?,
                b: byte(&hex[4..6])?,
                a: if hex.len() == 8 {
                    byte(&hex[6..8])?
                } else {
                    255
                },
            }),
            _ => Err(Error::Native(format!("invalid color '{input}'"))),
        }
    }

    /// Mix toward `other`. `t` is clamped to 0..=1.
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Self {
            r: m(self.r, other.r),
            g: m(self.g, other.g),
            b: m(self.b, other.b),
            a: m(self.a, other.a),
        }
    }

    /// Darken toward black.
    pub fn darken(self, amount: f32) -> Self {
        self.mix(Self::rgb(0, 0, 0), amount)
    }

    /// Lighten toward white.
    pub fn lighten(self, amount: f32) -> Self {
        self.mix(Self::WHITE, amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex() {
        assert_eq!(Color::hex("#0f1419").unwrap(), Color::rgb(15, 20, 25));
        assert_eq!(Color::hex("fff").unwrap(), Color::WHITE);
        assert!(Color::hex("zz").is_err());
    }
}
