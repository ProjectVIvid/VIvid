// The VIvid mark, drawn in code from its SVG (256 x 256): a violet-black rounded tile, and three slanted bars
// that narrow downward into a V, pink at the top to amber at the bottom. Nothing of it is a stored picture, so
// the repository stays text only. Included by the launcher (window icon), by its build script (the .exe's icon)
// and by vivid.exe's build script.
//
//   <rect x="8" y="8" width="240" height="240" rx="56" fill="#1B1128"/>
//   <polygon points="60,48 220,48 196,96 36,96"/>       gradient #FF5CAA (y 48) to #FCAF17 (y 224)
//   <polygon points="88,112 192,112 168,160 64,160"/>
//   <polygon points="116,176 164,176 140,224 92,224"/>

const TILE: [f32; 3] = [27.0, 17.0, 40.0];
const TOP: [f32; 3] = [255.0, 92.0, 170.0];
const BOTTOM: [f32; 3] = [252.0, 175.0, 23.0];
const BARS: [[(f32, f32); 4]; 3] = [
    [(60.0, 48.0), (220.0, 48.0), (196.0, 96.0), (36.0, 96.0)],
    [(88.0, 112.0), (192.0, 112.0), (168.0, 160.0), (64.0, 160.0)],
    [(116.0, 176.0), (164.0, 176.0), (140.0, 224.0), (92.0, 224.0)],
];

/// The mark as RGBA (not premultiplied), `size` x `size`, antialiased by sampling each pixel 4 x 4 times.
pub fn rgba(size: u32) -> Vec<u8> {
    draw(size, true)
}

/// The bars alone, on nothing: for the launcher's own screens, where the tile would be a box on the dark.
#[allow(dead_code)]
pub fn bars(size: u32) -> Vec<u8> {
    draw(size, false)
}

fn draw(size: u32, tile: bool) -> Vec<u8> {
    let k = 256.0 / size as f32;
    let mut out = vec![0u8; (size * size * 4) as usize];
    const N: u32 = 4;
    for y in 0..size {
        for x in 0..size {
            // premultiplied sums over the samples
            let mut sum = [0.0f32; 4];
            for sy in 0..N {
                for sx in 0..N {
                    // the sample in the SVG's 256 x 256 space
                    let px = (x as f32 + (sx as f32 + 0.5) / N as f32) * k;
                    let py = (y as f32 + (sy as f32 + 0.5) / N as f32) * k;
                    if !in_rounded_rect(px, py, 8.0, 248.0, 56.0) {
                        continue;
                    }
                    let c = if BARS.iter().any(|b| in_quad(px, py, b)) {
                        mix(TOP, BOTTOM, ((py - 48.0) / 176.0).clamp(0.0, 1.0))
                    } else if tile {
                        TILE
                    } else {
                        continue;
                    };
                    sum[0] += c[0];
                    sum[1] += c[1];
                    sum[2] += c[2];
                    sum[3] += 1.0;
                }
            }
            let i = ((y * size + x) * 4) as usize;
            if sum[3] > 0.0 {
                out[i] = (sum[0] / sum[3]).round() as u8;
                out[i + 1] = (sum[1] / sum[3]).round() as u8;
                out[i + 2] = (sum[2] / sum[3]).round() as u8;
                out[i + 3] = (sum[3] / (N * N) as f32 * 255.0).round() as u8;
            }
        }
    }
    out
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Inside the square from `lo` to `hi` with corners of radius `r`.
fn in_rounded_rect(x: f32, y: f32, lo: f32, hi: f32, r: f32) -> bool {
    if x < lo || y < lo || x > hi || y > hi {
        return false;
    }
    let cx = x.clamp(lo + r, hi - r);
    let cy = y.clamp(lo + r, hi - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// Inside a convex quadrilateral given clockwise (on screen).
fn in_quad(x: f32, y: f32, q: &[(f32, f32); 4]) -> bool {
    (0..4).all(|i| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0) >= 0.0
    })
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

#[cfg(test)]
mod tests {
    /// ICON_OUT=<file.ico> cargo test --release -- --ignored write_icon: the icon as Windows gets it, to look at
    #[test]
    #[ignore]
    fn write_icon() {
        std::fs::write(std::env::var("ICON_OUT").expect("ICON_OUT names the file"), super::ico()).unwrap();
    }

    #[test]
    fn corners_are_see_through_and_bars_are_coloured() {
        let px = super::rgba(256);
        let at = |x: usize, y: usize| &px[(y * 256 + x) * 4..(y * 256 + x) * 4 + 4];
        assert_eq!(at(1, 1)[3], 0);
        // 12.8 % of the way from #FF5CAA to #FCAF17
        assert_eq!(at(128, 70), [255, 103, 151, 255]);
        assert_eq!(at(128, 104)[..3], [27, 17, 40]);
    }
}
