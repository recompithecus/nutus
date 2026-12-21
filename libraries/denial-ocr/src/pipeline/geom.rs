//! Plane geometry the detector's post-processing needs: convex hull, the
//! minimum-area rectangle (OpenCV's `minAreaRect`), corner order and a point
//! test. Points are `[x, y]` in pixels.

pub type Pt = [f32; 2];

fn cross(o: Pt, a: Pt, b: Pt) -> f32 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Andrew's monotone chain; counter-clockwise in a y-down image, no
/// collinear points.
pub fn convex_hull(points: &[Pt]) -> Vec<Pt> {
    let mut p: Vec<Pt> = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let mut hull: Vec<Pt> = Vec::with_capacity(p.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &Pt>> = if pass == 0 {
            Box::new(p.iter())
        } else {
            Box::new(p.iter().rev())
        };
        for &q in iter {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], q) <= 0.0
            {
                hull.pop();
            }
            hull.push(q);
        }
        hull.pop();
    }
    hull
}

/// A rotated rectangle: centre, side lengths along `axis` and its normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotRect {
    pub centre: Pt,
    pub w: f32,
    pub h: f32,
    /// Unit vector along `w`.
    pub axis: Pt,
}

impl RotRect {
    pub fn short_side(&self) -> f32 {
        self.w.min(self.h)
    }

    /// The same rectangle grown by `d` on every side.
    pub fn grown(&self, d: f32) -> Self {
        Self {
            w: self.w + 2.0 * d,
            h: self.h + 2.0 * d,
            ..*self
        }
    }

    pub fn corners(&self) -> [Pt; 4] {
        let (ux, uy) = (self.axis[0] * self.w / 2.0, self.axis[1] * self.w / 2.0);
        let (vx, vy) = (-self.axis[1] * self.h / 2.0, self.axis[0] * self.h / 2.0);
        let [cx, cy] = self.centre;
        [
            [cx - ux - vx, cy - uy - vy],
            [cx + ux - vx, cy + uy - vy],
            [cx + ux + vx, cy + uy + vy],
            [cx - ux + vx, cy - uy + vy],
        ]
    }
}

/// The smallest-area rectangle around the points (rotating calipers over
/// the hull's edges). `None` for no points.
pub fn min_area_rect(points: &[Pt]) -> Option<RotRect> {
    let hull = convex_hull(points);
    match hull.len() {
        0 => return None,
        1 => {
            return Some(RotRect {
                centre: hull[0],
                w: 0.0,
                h: 0.0,
                axis: [1.0, 0.0],
            });
        }
        _ => {}
    }
    let mut best: Option<(f32, RotRect)> = None;
    for i in 0..hull.len() {
        let a = hull[i];
        let b = hull[(i + 1) % hull.len()];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len == 0.0 {
            continue;
        }
        let u = [dx / len, dy / len];
        let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &hull {
            let pu = p[0] * u[0] + p[1] * u[1];
            let pv = -p[0] * u[1] + p[1] * u[0];
            u0 = u0.min(pu);
            u1 = u1.max(pu);
            v0 = v0.min(pv);
            v1 = v1.max(pv);
        }
        let area = (u1 - u0) * (v1 - v0);
        if best.is_none_or(|(a, _)| area < a) {
            let (cu, cv) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
            let centre = [cu * u[0] - cv * u[1], cu * u[1] + cv * u[0]];
            best = Some((
                area,
                RotRect {
                    centre,
                    w: u1 - u0,
                    h: v1 - v0,
                    axis: u,
                },
            ));
        }
    }
    best.map(|(_, r)| r)
}

/// Corners in reading order, as PaddleOCR's `get_mini_boxes`: the two with
/// the smallest x are the left side (top first), the others the right.
pub fn reading_order(c: [Pt; 4]) -> [Pt; 4] {
    let mut p = c;
    p.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let (mut l, mut r) = ([p[0], p[1]], [p[2], p[3]]);
    l.sort_by(|a, b| a[1].total_cmp(&b[1]));
    r.sort_by(|a, b| a[1].total_cmp(&b[1]));
    [l[0], r[0], r[1], l[1]]
}

/// True when `p` lies inside or on the convex quad `q` (either winding).
pub fn in_convex_quad(q: &[Pt; 4], p: Pt) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let c = cross(q[i], q[(i + 1) % 4], p);
        if c != 0.0 {
            if sign != 0.0 && c.signum() != sign {
                return false;
            }
            sign = c.signum();
        }
    }
    true
}

pub fn dist(a: Pt, b: Pt) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// A convex polygon (integer corners) offset outward by `delta` with round
/// joins, as Clipper 6's `ClipperOffset` (pyclipper, ArcTolerance 0.25)
/// emits it: the arc steps it takes and its points rounded to integers.
/// PaddleOCR's unclip takes the minimum rectangle of exactly this point set.
pub fn offset_round(poly: &[Pt], delta: f32) -> Vec<Pt> {
    let n = poly.len();
    if n < 3 || delta <= 0.0 {
        return poly.to_vec();
    }
    let mut src: Vec<[f64; 2]> = poly.iter().map(|p| [p[0] as f64, p[1] as f64]).collect();
    // Clipper's Orientation(): Area >= 0 with its sign convention; a path
    // the other way round is reversed first, so normals point outward.
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (src[(i + n - 1) % n], src[i]);
            (a[0] + b[0]) * (a[1] - b[1])
        })
        .sum::<f64>()
        * -0.5;
    if area < 0.0 {
        src.reverse();
    }
    let d = delta as f64;
    let y = if 0.25 > d * 0.25 { d * 0.25 } else { 0.25 };
    let mut steps = std::f64::consts::PI / (1.0 - y / d).acos();
    if steps > d * std::f64::consts::PI {
        steps = d * std::f64::consts::PI;
    }
    let tau = 2.0 * std::f64::consts::PI;
    let (sin, cos, per_rad) = ((tau / steps).sin(), (tau / steps).cos(), steps / tau);
    let normals: Vec<[f64; 2]> = (0..n)
        .map(|j| {
            let (a, b) = (src[j], src[(j + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let f = 1.0 / (dx * dx + dy * dy).sqrt().max(1e-12);
            [dy * f, -dx * f]
        })
        .collect();
    // Clipper's Round: half away from zero.
    let point = |x: f64, y: f64| [x.round() as f32, y.round() as f32];
    let mut out = Vec::new();
    let mut k = n - 1;
    for j in 0..n {
        let (nk, nj, s) = (normals[k], normals[j], src[j]);
        let sin_a = (nk[0] * nj[1] - nj[0] * nk[1]).clamp(-1.0, 1.0);
        let cos_a = nk[0] * nj[0] + nk[1] * nj[1];
        if (sin_a * d).abs() < 1.0 && cos_a > 0.0 {
            out.push(point(s[0] + nk[0] * d, s[1] + nk[1] * d));
        } else if sin_a * d < 0.0 {
            out.push(point(s[0] + nk[0] * d, s[1] + nk[1] * d));
            out.push(point(s[0], s[1]));
            out.push(point(s[0] + nj[0] * d, s[1] + nj[1] * d));
        } else {
            let a = sin_a.atan2(cos_a);
            let count = ((per_rad * a.abs()).round() as i64).max(1);
            let (mut x, mut yv) = (nk[0], nk[1]);
            for _ in 0..count {
                out.push(point(s[0] + x * d, s[1] + yv * d));
                let x2 = x;
                x = x * cos - sin * yv;
                yv = x2 * sin + yv * cos;
            }
            out.push(point(s[0] + nj[0] * d, s[1] + nj[1] * d));
        }
        k = j;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_offset_grows_either_way_round() {
        let sq = [[10.0, 10.0], [30.0, 10.0], [30.0, 20.0], [10.0, 20.0]];
        for poly in [sq.to_vec(), sq.iter().rev().copied().collect::<Vec<_>>()] {
            let out = offset_round(&poly, 3.0);
            let r = min_area_rect(&out).unwrap();
            // 20 x 10 grown by 3 a side, to the nearest pixel.
            assert!(
                (r.w.max(r.h) - 26.0).abs() <= 1.0 && (r.short_side() - 16.0).abs() <= 1.0,
                "{r:?}"
            );
            assert!(
                out.iter()
                    .all(|p| p[0] == p[0].round() && p[1] == p[1].round())
            );
        }
    }

    #[test]
    fn hull_of_a_square_with_inner_points() {
        let pts = [
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 4.0],
            [0.0, 4.0],
            [2.0, 2.0],
            [2.0, 0.0],
        ];
        let h = convex_hull(&pts);
        assert_eq!(h.len(), 4);
    }

    #[test]
    fn min_rect_of_an_axis_box_and_a_tilted_box() {
        let pts: Vec<Pt> = (0..=10)
            .flat_map(|x| (0..=3).map(move |y| [x as f32, y as f32]))
            .collect();
        let r = min_area_rect(&pts).unwrap();
        assert!((r.w.max(r.h) - 10.0).abs() < 1e-4 && (r.short_side() - 3.0).abs() < 1e-4);
        // The same box turned 30 degrees keeps its sides.
        let (s, c) = (30f32.to_radians().sin(), 30f32.to_radians().cos());
        let turned: Vec<Pt> = pts
            .iter()
            .map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c])
            .collect();
        let r = min_area_rect(&turned).unwrap();
        assert!((r.w.max(r.h) - 10.0).abs() < 1e-3, "{r:?}");
        assert!((r.short_side() - 3.0).abs() < 1e-3);
    }

    #[test]
    fn reading_order_and_growth() {
        let r = RotRect {
            centre: [5.0, 2.0],
            w: 10.0,
            h: 4.0,
            axis: [1.0, 0.0],
        };
        let q = reading_order(r.grown(1.0).corners());
        assert_eq!(q, [[-1.0, -1.0], [11.0, -1.0], [11.0, 5.0], [-1.0, 5.0]]);
        assert!(in_convex_quad(&q, [0.0, 0.0]));
        assert!(!in_convex_quad(&q, [12.0, 0.0]));
    }
}
