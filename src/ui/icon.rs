//! The app icon, drawn from scratch: a steel shield with a green rim and a wrench across it.
//! Shapes are signed-distance functions in a -1..1 square (y down), so one drawing serves every
//! size and the edges are anti-aliased by distance.

type V = (f32, f32);

const SHIELD: [f32; 3] = [0x2a as f32, 0x30 as f32, 0x38 as f32];
const RIM: [f32; 3] = [0x2e as f32, 0x8b as f32, 0x4e as f32];
const OUTLINE: [f32; 3] = [0x15 as f32, 0x18 as f32, 0x1c as f32];
const WRENCH: [f32; 3] = [0xe6 as f32, 0xe9 as f32, 0xec as f32];

fn sub(a: V, b: V) -> V {
    (a.0 - b.0, a.1 - b.1)
}
fn dot(a: V, b: V) -> f32 {
    a.0 * b.0 + a.1 * b.1
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}

/// Distance to a closed polygon, negative inside.
fn polygon(p: V, pts: &[V]) -> f32 {
    let mut d = dot(sub(p, pts[0]), sub(p, pts[0]));
    let mut sign = 1.0;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let e = sub(pts[j], pts[i]);
        let w = sub(p, pts[i]);
        let t = (dot(w, e) / dot(e, e)).clamp(0.0, 1.0);
        let b = sub(w, (e.0 * t, e.1 * t));
        d = d.min(dot(b, b));
        let c = [p.1 >= pts[i].1, p.1 < pts[j].1, e.0 * w.1 > e.1 * w.0];
        if c.iter().all(|&x| x) || c.iter().all(|&x| !x) {
            sign = -sign;
        }
        j = i;
    }
    sign * d.sqrt()
}

/// Distance to a line segment with round ends of radius `r`.
fn capsule(p: V, a: V, b: V, r: f32) -> f32 {
    let pa = sub(p, a);
    let ba = sub(b, a);
    let h = (dot(pa, ba) / dot(ba, ba)).clamp(0.0, 1.0);
    len(sub(pa, (ba.0 * h, ba.1 * h))) - r
}

fn shield(p: V) -> f32 {
    let outline = [
        (-0.70, -0.78),
        (0.70, -0.78),
        (0.70, 0.02),
        (0.0, 0.88),
        (-0.70, 0.02),
    ];
    polygon(p, &outline) - 0.08
}

fn wrench(p: V) -> f32 {
    let head = (0.30, -0.30);
    let handle = capsule(p, (-0.32, 0.34), (0.16, -0.14), 0.10);
    let disk = len(sub(p, head)) - 0.27;
    // The open jaw: a slot from the head's centre out toward the top right.
    let jaw = capsule(p, head, (0.70, -0.70), 0.11);
    handle.min(disk.max(-jaw))
}

/// Straight-alpha RGBA pixels, `size` x `size`.
pub fn rgba(size: u32) -> Vec<u8> {
    let px = 2.0 / size as f32;
    let cover = |d: f32| (0.5 - d / px).clamp(0.0, 1.0);
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let p = ((x as f32 + 0.5) * px - 1.0, (y as f32 + 0.5) * px - 1.0);
            let s = shield(p);
            let w = wrench(p);
            // Premultiplied colour, layered bottom to top.
            let mut c = [0.0f32; 3];
            let mut a = 0.0f32;
            let mut over = |col: [f32; 3], k: f32| {
                for i in 0..3 {
                    c[i] = col[i] * k + c[i] * (1.0 - k);
                }
                a = k + a * (1.0 - k);
            };
            over(RIM, cover(s));
            over(SHIELD, cover(s + 0.08));
            over(OUTLINE, cover(w - 0.06) * cover(s));
            over(WRENCH, cover(w));
            let alpha = a.max(1e-6);
            for v in c {
                out.push((v / alpha).round().clamp(0.0, 255.0) as u8);
            }
            out.push((a * 255.0).round() as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparent_corners_and_solid_middle() {
        let size = 64;
        let img = rgba(size);
        assert_eq!(img.len(), (size * size * 4) as usize);
        let alpha = |x: u32, y: u32| img[((y * size + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(size - 1, size - 1), 0);
        assert_eq!(alpha(size / 2, size / 2), 255);
    }
}
