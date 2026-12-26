//! Mouse cursors in the theme's accent colour, written as Windows .cur files.
//! Each file holds 32, 48 and 64 px images so cursors stay sharp at any size.
use crate::Rgb;
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Arrow,
    Hand,
    Text,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Arrow, Shape::Hand, Shape::Text];
    /// The value names under HKCU\Control Panel\Cursors that use this shape.
    pub fn registry_names(self) -> &'static [&'static str] {
        match self {
            Shape::Arrow => &["Arrow"],
            Shape::Hand => &["Hand"],
            Shape::Text => &["IBeam"],
        }
    }
    pub fn file_name(self) -> &'static str {
        match self {
            Shape::Arrow => "arrow.cur",
            Shape::Hand => "hand.cur",
            Shape::Text => "text.cur",
        }
    }
    /// Hot spot in a 32-unit box.
    fn hotspot(self) -> (f32, f32) {
        match self {
            Shape::Arrow => (2.0, 2.0),
            Shape::Hand => (11.0, 2.5),
            Shape::Text => (16.0, 16.0),
        }
    }
}

fn path(shape: Shape) -> tiny_skia::Path {
    let mut pb = PathBuilder::new();
    match shape {
        Shape::Arrow => {
            pb.move_to(2.0, 2.0);
            pb.line_to(2.0, 23.0);
            pb.line_to(7.5, 18.0);
            pb.line_to(11.0, 26.5);
            pb.line_to(14.5, 25.0);
            pb.line_to(11.0, 16.5);
            pb.line_to(18.0, 16.5);
            pb.close();
        }
        Shape::Hand => {
            // pointing finger
            pb.move_to(9.0, 4.5);
            pb.cubic_to(9.0, 1.5, 13.0, 1.5, 13.0, 4.5);
            pb.line_to(13.0, 12.0);
            // knuckles
            pb.cubic_to(13.0, 10.0, 16.5, 10.0, 16.5, 12.5);
            pb.cubic_to(16.5, 10.5, 20.0, 10.5, 20.0, 13.0);
            pb.cubic_to(20.0, 11.5, 23.5, 11.5, 23.5, 14.0);
            pb.line_to(23.5, 21.0);
            pb.cubic_to(23.5, 26.0, 20.5, 29.0, 16.0, 29.0);
            pb.line_to(14.0, 29.0);
            pb.cubic_to(11.0, 29.0, 9.5, 27.5, 8.0, 25.5);
            // thumb
            pb.line_to(4.5, 20.5);
            pb.cubic_to(3.0, 18.5, 5.5, 16.0, 7.5, 17.5);
            pb.line_to(9.0, 19.0);
            pb.close();
        }
        Shape::Text => {
            pb.move_to(12.0, 4.0);
            pb.line_to(14.0, 4.0);
            pb.cubic_to(15.0, 4.0, 16.0, 5.0, 16.0, 6.0);
            pb.cubic_to(16.0, 5.0, 17.0, 4.0, 18.0, 4.0);
            pb.line_to(20.0, 4.0);
            pb.move_to(16.0, 6.0);
            pb.line_to(16.0, 26.0);
            pb.move_to(12.0, 28.0);
            pb.line_to(14.0, 28.0);
            pb.cubic_to(15.0, 28.0, 16.0, 27.0, 16.0, 26.0);
            pb.cubic_to(16.0, 27.0, 17.0, 28.0, 18.0, 28.0);
            pb.line_to(20.0, 28.0);
        }
    }
    pb.finish().unwrap()
}

fn paint(c: Rgb) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(c.0, c.1, c.2, 255));
    p.anti_alias = true;
    p
}

/// Draws one cursor image, size x size, returned as straight (not premultiplied) RGBA.
pub fn render(shape: Shape, fill: Rgb, size: u32) -> Vec<u8> {
    let mut pm = Pixmap::new(size, size).unwrap();
    let s = size as f32 / 32.0;
    let tr = Transform::from_scale(s, s);
    // a dark outline with a thin light halo shows on any wallpaper, light or dark
    let (outline, halo) = (Rgb(18, 18, 22), Rgb(255, 255, 255));
    let p = path(shape);
    let round = |w: f32| Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    match shape {
        Shape::Text => {
            pm.stroke_path(&p, &paint(halo), &round(6.0), tr, None);
            pm.stroke_path(&p, &paint(outline), &round(4.5), tr, None);
            pm.stroke_path(&p, &paint(fill), &round(2.0), tr, None);
        }
        _ => {
            pm.stroke_path(&p, &paint(halo), &round(4.2), tr, None);
            pm.stroke_path(&p, &paint(outline), &round(2.6), tr, None);
            pm.fill_path(&p, &paint(fill), FillRule::Winding, tr, None);
            // a fine inner line keeps the shape readable on any background
            pm.stroke_path(&p, &paint(outline), &round(0.9), tr, None);
        }
    }
    pm.pixels().iter().flat_map(|c| { let d = c.demultiply(); [d.red(), d.green(), d.blue(), d.alpha()] }).collect()
}

/// A .cur file (ICONDIR with type 2) holding 32-bit DIB images.
pub fn cur_file(shape: Shape, fill: Rgb) -> Vec<u8> {
    let sizes = [32u32, 48, 64];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&n| dib(&render(shape, fill, n), n)).collect();
    let mut out = Vec::new();
    out.extend(0u16.to_le_bytes());
    out.extend(2u16.to_le_bytes()); // cursor
    out.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    let (hx, hy) = shape.hotspot();
    for (n, img) in sizes.iter().zip(&images) {
        let k = *n as f32 / 32.0;
        out.push(if *n >= 256 { 0 } else { *n as u8 });
        out.push(if *n >= 256 { 0 } else { *n as u8 });
        out.push(0);
        out.push(0);
        out.extend(((hx * k).round() as u16).to_le_bytes());
        out.extend(((hy * k).round() as u16).to_le_bytes());
        out.extend((img.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend(img);
    }
    out
}

/// BITMAPINFOHEADER + bottom-up BGRA pixels + AND mask (set where transparent).
fn dib(rgba: &[u8], n: u32) -> Vec<u8> {
    let mask_row = ((n + 31) / 32 * 4) as usize;
    let mut out = Vec::new();
    out.extend(40u32.to_le_bytes());
    out.extend((n as i32).to_le_bytes());
    out.extend((n as i32 * 2).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(((n * n * 4) as u32 + (mask_row as u32 * n)).to_le_bytes());
    out.extend([0u8; 16]);
    for y in (0..n as usize).rev() {
        for x in 0..n as usize {
            let i = (y * n as usize + x) * 4;
            out.extend([rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    for y in (0..n as usize).rev() {
        let mut row = vec![0u8; mask_row];
        for x in 0..n as usize {
            if rgba[(y * n as usize + x) * 4 + 3] == 0 {
                row[x / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend(row);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cur_header_is_right() {
        for s in Shape::ALL {
            let f = cur_file(s, Rgb(0xff, 0x8a, 0x4c));
            assert_eq!(&f[0..6], &[0, 0, 2, 0, 3, 0]);
            let first = u32::from_le_bytes(f[18..22].try_into().unwrap()) as usize;
            assert_eq!(first, 6 + 48);
            let len0 = u32::from_le_bytes(f[14..18].try_into().unwrap()) as usize;
            assert_eq!(len0, 40 + 32 * 32 * 4 + 4 * 32);
            // something was drawn
            let px = render(s, Rgb(0xff, 0x8a, 0x4c), 32);
            assert!(px.chunks(4).filter(|p| p[3] > 0).count() > 40, "{s:?} is empty");
        }
    }
}
