#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn parse(s: &str) -> Result<Rgb, String> {
        let h = s.strip_prefix('#').ok_or("must start with #")?;
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("{s:?} is not #rrggbb"));
        }
        let n = u32::from_str_radix(h, 16).unwrap();
        Ok(Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
    /// Windows stores many colours as 0xAABBGGRR.
    pub fn abgr(self, alpha: u8) -> u32 {
        (alpha as u32) << 24 | (self.2 as u32) << 16 | (self.1 as u32) << 8 | self.0 as u32
    }
    /// 0xAARRGGBB, used by DWM's ColorizationColor.
    pub fn argb(self, alpha: u8) -> u32 {
        (alpha as u32) << 24 | (self.0 as u32) << 16 | (self.1 as u32) << 8 | self.2 as u32
    }
    /// t = 1 gives self, t = 0 gives other.
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let m = |a: u8, b: u8| (a as f32 * t + b as f32 * (1.0 - t)).round().clamp(0.0, 255.0) as u8;
        Rgb(m(self.0, other.0), m(self.1, other.1), m(self.2, other.2))
    }
    /// Relative luminance (0 = black, 1 = white), WCAG formula.
    pub fn luminance(self) -> f32 {
        let c = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * c(self.0) + 0.7152 * c(self.1) + 0.0722 * c(self.2)
    }
    pub fn contrast(self, other: Rgb) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    /// Black or white, whichever reads better on this colour.
    pub fn ink(self) -> Rgb {
        if self.contrast(Rgb(0, 0, 0)) >= self.contrast(Rgb(255, 255, 255)) { Rgb(0, 0, 0) } else { Rgb(255, 255, 255) }
    }
}

/// The 8-colour accent palette Windows keeps in Explorer\Accent\AccentPalette,
/// lightest first: three lighter shades, the accent, three darker, then grey.
pub fn accent_palette(base: Rgb) -> [Rgb; 8] {
    let w = Rgb(255, 255, 255);
    let k = Rgb(0, 0, 0);
    [
        base.mix(w, 0.40),
        base.mix(w, 0.60),
        base.mix(w, 0.80),
        base,
        base.mix(k, 0.80),
        base.mix(k, 0.60),
        base.mix(k, 0.40),
        Rgb(0x88, 0x88, 0x88),
    ]
}

/// AccentPalette as Windows stores it: R, G, B, 0 for each of the 8 colours.
pub fn accent_palette_bytes(base: Rgb) -> Vec<u8> {
    accent_palette(base).iter().flat_map(|c| [c.0, c.1, c.2, 0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_back() {
        let c = Rgb::parse("#ff8a4c").unwrap();
        assert_eq!(c, Rgb(255, 138, 76));
        assert_eq!(c.hex(), "#ff8a4c");
        assert!(Rgb::parse("ff8a4c").is_err());
        assert!(Rgb::parse("#ff8a4").is_err());
    }
    #[test]
    fn windows_orders() {
        let c = Rgb(0x11, 0x22, 0x33);
        assert_eq!(c.abgr(0xff), 0xff332211);
        assert_eq!(c.argb(0xc4), 0xc4112233);
    }
    #[test]
    fn palette_has_accent_in_the_middle() {
        let b = Rgb(0x81, 0xa1, 0xc1);
        let p = accent_palette(b);
        assert_eq!(p[3], b);
        assert!(p[0].luminance() > p[3].luminance());
        assert!(p[6].luminance() < p[3].luminance());
        assert_eq!(accent_palette_bytes(b).len(), 32);
    }
    #[test]
    fn ink_reads() {
        assert_eq!(Rgb(255, 255, 255).ink(), Rgb(0, 0, 0));
        assert_eq!(Rgb(20, 20, 30).ink(), Rgb(255, 255, 255));
    }
}
