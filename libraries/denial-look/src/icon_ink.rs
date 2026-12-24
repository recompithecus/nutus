//! Whether a theme's drawing can be seen: one that is read but shows nothing,
//! or only faint parts, would hide what a button does, so it counts as missing. It is
//! worked out from the shapes, not from a picture of them, and the shell has
//! the same rule in `shell_icon_ink.dart`; `theme_icons/blank` holds both.

use crate::icon_file::Shape;

type Point = (f64, f64);

/// A subpath's points; closed ones join their ends.
struct Line {
    points: Vec<Point>,
    closed: bool,
}

const GRID: f64 = 24.;
/// A part fainter than this is only seen beside a stronger one.
const FAINTEST: f64 = 0.5;
/// How far a flattened curve may lie from the curve, in units of the grid.
const TOLERANCE: f64 = 0.012;
/// Lines across the grid, a quarter of a unit apart, that look for a fill.
const ACROSS: usize = 96;
/// A fill that covers less than this of every line is nothing.
const LEAST: f64 = 1e-6;

/// Whether `shape` can be seen on the grid with a stroke `width` wide.
pub(crate) fn is_seen(shape: &Shape, width: f64) -> bool {
    if shape.opacity < FAINTEST || !(shape.stroked || shape.filled) {
        return false;
    }
    let lines = flattened(shape);
    (shape.stroked && lines.iter().any(|line| line.reaches(width / 2.)))
        || (shape.filled && (covers(&lines, |at| at) || covers(&lines, |(x, y)| (y, x))))
}

impl Line {
    /// Whether a stroke `half` to each side of the line meets the grid.
    fn reaches(&self, half: f64) -> bool {
        let ends = self.points.iter().zip(self.points.iter().skip(1));
        let (first, last) = (self.points[0], self.points[self.points.len() - 1]);
        let joined = self.closed || self.points.len() == 1;
        ends.map(|(a, b)| (*a, *b))
            .chain(joined.then_some((last, first)))
            .any(|(a, b)| from_grid(a, b) < half)
    }
}

/// How far the line from `a` to `b` lies from the grid; 0 on it.
fn from_grid(a: Point, b: Point) -> f64 {
    let way = (b.0 - a.0, b.1 - a.1);
    // What part of the way lies between the grid's sides.
    let (mut from, mut to) = (0_f64, 1_f64);
    let mut beside = false;
    for (at, way) in [(a.0, way.0), (a.1, way.1)] {
        if way == 0. {
            beside |= !(0. ..=GRID).contains(&at);
            continue;
        }
        let (one, two) = (-at / way, (GRID - at) / way);
        (from, to) = (from.max(one.min(two)), to.min(one.max(two)));
    }
    if !beside && from <= to {
        return 0.;
    }
    let outside = |(x, y): Point| (x - x.clamp(0., GRID)).hypot(y - y.clamp(0., GRID));
    let length = way.0 * way.0 + way.1 * way.1;
    let corner = |(x, y): Point| {
        let along = match length {
            0. => 0.,
            _ => (((x - a.0) * way.0 + (y - a.1) * way.1) / length).clamp(0., 1.),
        };
        (a.0 + way.0 * along - x).hypot(a.1 + way.1 * along - y)
    };
    let corners = [(0., 0.), (GRID, 0.), (0., GRID), (GRID, GRID)];
    let near = corners.into_iter().map(corner);
    near.fold(outside(a).min(outside(b)), f64::min)
}

/// Whether `lines` filled by the nonzero rule cover any of the lines across
/// the grid, the way `turn` lays it.
fn covers(lines: &[Line], turn: impl Fn(Point) -> Point) -> bool {
    let mut crossed: Vec<Vec<(f64, i32)>> = vec![Vec::new(); ACROSS];
    let apart = GRID / ACROSS as f64;
    for line in lines {
        let next = line.points.iter().cycle().skip(1);
        for (a, b) in line.points.iter().zip(next) {
            let (a, b) = (turn(*a), turn(*b));
            let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
            let row = |y: f64| (y / apart - 0.5).ceil().clamp(0., ACROSS as f64) as usize;
            for (row, crossed) in crossed
                .iter_mut()
                .enumerate()
                .take(row(bottom))
                .skip(row(top))
            {
                let y = (row as f64 + 0.5) * apart;
                let x = a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1);
                crossed.push((x, if a.1 < b.1 { 1 } else { -1 }));
            }
        }
    }
    crossed.iter_mut().any(|crossed| {
        crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut winding, mut covered) = (0, 0.);
        for pair in crossed.windows(2) {
            winding += pair[0].1;
            if winding != 0 {
                covered += pair[1].0.clamp(0., GRID) - pair[0].0.clamp(0., GRID);
            }
        }
        covered > LEAST
    })
}

/// The points of the shape's path, its curves as short lines.
fn flattened(shape: &Shape) -> Vec<Line> {
    let mut path = Path::default();
    for (letter, numbers) in &shape.commands {
        path.follow(*letter, numbers);
    }
    path.end(false);
    path.lines
}

#[derive(Default)]
struct Path {
    lines: Vec<Line>,
    points: Vec<Point>,
    /// A move alone draws nothing; a line to where it stands draws a dot.
    drawn: bool,
    at: Point,
    start: Point,
    /// The last curve's control point, for S and T.
    cubic: Option<Point>,
    quadratic: Option<Point>,
}

impl Path {
    fn end(&mut self, closed: bool) {
        let points = std::mem::take(&mut self.points);
        if self.drawn || closed {
            self.lines.push(Line { points, closed });
        }
        self.drawn = false;
    }

    fn line(&mut self, to: Point) {
        self.points.push(to);
        self.at = to;
        self.drawn = true;
    }

    fn curve(&mut self, a: Point, b: Point, to: Point) {
        let from = self.at;
        let bend =
            |a: Point, b: Point, c: Point| (a.0 - 2. * b.0 + c.0).hypot(a.1 - 2. * b.1 + c.1);
        let bend = bend(from, a, b).max(bend(a, b, to));
        let steps = (0.75 * bend / TOLERANCE).sqrt().ceil().max(1.) as usize;
        for step in 1..steps {
            let t = step as f64 / steps as f64;
            let u = 1. - t;
            let on = |from: f64, a: f64, b: f64, to: f64| {
                from * u * u * u + a * 3. * u * u * t + b * 3. * u * t * t + to * t * t * t
            };
            self.line((on(from.0, a.0, b.0, to.0), on(from.1, a.1, b.1, to.1)));
        }
        self.line(to);
    }

    fn follow(&mut self, letter: char, numbers: &[f64]) {
        let kind = letter.to_ascii_uppercase();
        if kind == 'Z' {
            self.end(true);
            self.at = self.start;
            self.points.push(self.start);
            (self.cubic, self.quadratic) = (None, None);
            return;
        }
        for (index, n) in numbers
            .chunks_exact(crate::icon_file::takes(letter))
            .enumerate()
        {
            let from = self.at;
            let base = if letter == kind { (0., 0.) } else { from };
            let pair = |of: usize| (n[of] + base.0, n[of + 1] + base.1);
            let mirrored = |control: Option<Point>| {
                let control = control.unwrap_or(from);
                (2. * from.0 - control.0, 2. * from.1 - control.1)
            };
            let (mut cubic, mut quadratic) = (None, None);
            match kind {
                'M' if index == 0 => {
                    self.end(false);
                    (self.at, self.start) = (pair(0), pair(0));
                    self.points.push(self.at);
                }
                'M' | 'L' => self.line(pair(0)),
                'H' => self.line((n[0] + base.0, from.1)),
                'V' => self.line((from.0, n[0] + base.1)),
                'C' => {
                    cubic = Some(pair(2));
                    self.curve(pair(0), pair(2), pair(4));
                }
                'S' => {
                    cubic = Some(pair(0));
                    self.curve(mirrored(self.cubic), pair(0), pair(2));
                }
                'Q' | 'T' => {
                    let (control, to) = match kind {
                        'Q' => (pair(0), pair(2)),
                        _ => (mirrored(self.quadratic), pair(0)),
                    };
                    quadratic = Some(control);
                    let toward = |end: Point| {
                        let part = 2. / 3.;
                        (
                            end.0 + (control.0 - end.0) * part,
                            end.1 + (control.1 - end.1) * part,
                        )
                    };
                    self.curve(toward(from), toward(to), to);
                }
                _ => self.arc(n, pair(5)),
            }
            (self.cubic, self.quadratic) = (cubic, quadratic);
        }
    }

    /// An arc by the conversion SVG's implementation notes give (F.6.5).
    fn arc(&mut self, n: &[f64], to: Point) {
        let from = self.at;
        let (mut rx, mut ry) = (n[0].abs(), n[1].abs());
        if from == to {
            return;
        }
        if rx == 0. || ry == 0. {
            return self.line(to);
        }
        let (large, clockwise) = (n[3] == 1., n[4] == 1.);
        let (sin, cos) = n[2].to_radians().sin_cos();
        let half = ((from.0 - to.0) / 2., (from.1 - to.1) / 2.);
        let (x, y) = (cos * half.0 + sin * half.1, cos * half.1 - sin * half.0);
        let reach = x * x / (rx * rx) + y * y / (ry * ry);
        if reach > 1. {
            rx *= reach.sqrt();
            ry *= reach.sqrt();
        }
        let a = rx * rx * y * y + ry * ry * x * x;
        let side = if large == clockwise { -1. } else { 1. };
        let scale = ((rx * rx * ry * ry - a) / a).max(0.).sqrt() * side;
        let (cx, cy) = (scale * rx * y / ry, -scale * ry * x / rx);
        let middle = (
            (from.0 + to.0) / 2. + cos * cx - sin * cy,
            (from.1 + to.1) / 2. + sin * cx + cos * cy,
        );
        let first = ((y - cy) / ry).atan2((x - cx) / rx);
        let mut sweep = ((-y - cy) / ry).atan2((-x - cx) / rx) - first;
        if clockwise && sweep < 0. {
            sweep += std::f64::consts::TAU;
        }
        if !clockwise && sweep > 0. {
            sweep -= std::f64::consts::TAU;
        }
        let turn = 2. * (1. - TOLERANCE / rx.max(ry).max(4. * TOLERANCE)).acos();
        let steps = (sweep.abs() / turn).ceil().max(1.) as usize;
        for step in 1..steps {
            let (sin_at, cos_at) = (first + sweep * step as f64 / steps as f64).sin_cos();
            let (px, py) = (rx * cos_at, ry * sin_at);
            self.line((
                middle.0 + cos * px - sin * py,
                middle.1 + sin * px + cos * py,
            ));
        }
        self.line(to);
    }
}
