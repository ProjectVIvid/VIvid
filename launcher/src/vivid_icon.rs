// The VIvid mark, drawn in code: a gradient V on a dark rounded square. Nothing of it is a stored picture,
// so the repository stays text only. Included by the launcher (window icon), by its build script (the .exe's
// icon) and by vivid.exe's build script.

/// The mark as RGBA, `size` x `size`, antialiased by sampling each pixel 4 x 4 times.
pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut out = vec![0u8; (size * size * 4) as usize];
    let margin = s * 0.03;
    let radius = s * 0.11;
    let pen = s * 0.08;
    let (a, b, c) = ((s * 0.27, s * 0.27), (s * 0.5, s * 0.74), (s * 0.73, s * 0.27));
    const N: u32 = 4;
    for y in 0..size {
        for x in 0..size {
            let (mut cover_bg, mut cover_v) = (0.0f32, 0.0f32);
            for sy in 0..N {
                for sx in 0..N {
                    let px = x as f32 + (sx as f32 + 0.5) / N as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / N as f32;
                    if in_rounded_square(px, py, margin, s - margin, radius) {
                        cover_bg += 1.0;
                        if distance_to_segment(px, py, a, b).min(distance_to_segment(px, py, b, c)) <= pen {
                            cover_v += 1.0;
                        }
                    }
                }
            }
            let total = (N * N) as f32;
            let (bg, v) = (cover_bg / total, cover_v / total);
            // the square: a dark violet, lighter at the top left
            let t = (x + y) as f32 / (2.0 * s);
            let back = mix([30.0, 24.0, 44.0], [12.0, 10.0, 18.0], t);
            // the V: pink at the top to orange at the bottom
            let tv = ((y as f32 / s) - 0.08) / 0.84;
            let front = mix([255.0, 92.0, 170.0], [252.0, 175.0, 23.0], tv.clamp(0.0, 1.0));
            let k = if bg > 0.0 { v / bg } else { 0.0 };
            let col = mix(back, front, k);
            let i = ((y * size + x) * 4) as usize;
            out[i] = col[0] as u8;
            out[i + 1] = col[1] as u8;
            out[i + 2] = col[2] as u8;
            out[i + 3] = (bg * 255.0).round() as u8;
        }
    }
    out
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn in_rounded_square(x: f32, y: f32, lo: f32, hi: f32, r: f32) -> bool {
    if x < lo || y < lo || x > hi || y > hi {
        return false;
    }
    let cx = x.clamp(lo + r, hi - r);
    let cy = y.clamp(lo + r, hi - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

fn distance_to_segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt()
}

/// A Windows .ico with the mark at the sizes Windows asks for, as uncompressed 32-bit images.
#[allow(dead_code)]
pub fn ico() -> Vec<u8> {
    let sizes = [256u32, 64, 48, 32, 24, 16];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| dib(s)).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (s, img) in sizes.iter().zip(&images) {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[b, b, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend_from_slice(&img);
    }
    out
}

/// One icon image: a BITMAPINFOHEADER, the BGRA rows bottom up, and an empty AND mask.
fn dib(size: u32) -> Vec<u8> {
    let px = rgba(size);
    let mut out = Vec::new();
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for y in (0..size).rev() {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            out.extend_from_slice(&[px[i + 2], px[i + 1], px[i], px[i + 3]]);
        }
    }
    let mask_row = size.div_ceil(32) * 4;
    out.extend(std::iter::repeat_n(0u8, (mask_row * size) as usize));
    out
}
