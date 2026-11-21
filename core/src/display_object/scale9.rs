//! Scale9Grid as Scaleform GFx renders it (NWindow.dll 140): Scale9GridInfo `sub_100934E0`,
//! vertex map `sub_10092800`, image 9-grid `sub_10094330`, fill adjust `sub_10051D10`.
//!
//! Geometry is produced in the shape's own space, so it is drawn with the usual transform
//! stack: screen = parents * M[cell] * chain(p), where `chain` maps the shape into the
//! scale9 sprite and M[cell] maps a sprite-local cell onto the sprite's parent space.

use ruffle_render::matrix::Matrix;
use ruffle_render::shape_utils::{DistilledShape, DrawCommand, DrawPath};
use swf::{CharacterId, FillStyle, Fixed16, LineStyle, Point, Rectangle, Twips};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aff {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Aff {
    #[cfg(test)]
    pub const IDENTITY: Self = Self { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y + self.tx, self.b * x + self.d * y + self.ty)
    }

    /// `self * rhs`: apply `rhs` first.
    pub fn then(&self, rhs: &Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            tx: self.a * rhs.tx + self.c * rhs.ty + self.tx,
            ty: self.b * rhs.tx + self.d * rhs.ty + self.ty,
        }
    }

    pub fn inverse(&self) -> Option<Self> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-12 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Self { a, b, c, d, tx: -(a * self.tx + c * self.ty), ty: -(b * self.tx + d * self.ty) })
    }

    pub fn is_axis_aligned(&self) -> bool {
        self.b.abs() < 1e-9 && self.c.abs() < 1e-9
    }

    /// Maps the rectangle (x0,y0)-(x1,y1) onto the parallelogram with corners p0 at (x0,y0),
    /// p1 at (x1,y0) and p3 at (x0,y1).
    pub fn rect_to_parallelogram(
        (x0, y0, x1, y1): (f64, f64, f64, f64),
        p0: (f64, f64),
        p1: (f64, f64),
        p3: (f64, f64),
    ) -> Self {
        let w = if (x1 - x0).abs() < 1e-9 { 1e-9 } else { x1 - x0 };
        let h = if (y1 - y0).abs() < 1e-9 { 1e-9 } else { y1 - y0 };
        let (a, b) = ((p1.0 - p0.0) / w, (p1.1 - p0.1) / w);
        let (c, d) = ((p3.0 - p0.0) / h, (p3.1 - p0.1) / h);
        Self { a, b, c, d, tx: p0.0 - a * x0 - c * y0, ty: p0.1 - b * x0 - d * y0 }
    }

    pub fn to_swf(self) -> swf::Matrix {
        swf::Matrix {
            a: Fixed16::from_f64(self.a),
            b: Fixed16::from_f64(self.b),
            c: Fixed16::from_f64(self.c),
            d: Fixed16::from_f64(self.d),
            tx: Twips::new(self.tx.round() as i32),
            ty: Twips::new(self.ty.round() as i32),
        }
    }
}

impl From<Matrix> for Aff {
    fn from(m: Matrix) -> Self {
        Self {
            a: m.a as f64,
            b: m.b as f64,
            c: m.c as f64,
            d: m.d as f64,
            tx: m.tx.get() as f64,
            ty: m.ty.get() as f64,
        }
    }
}

impl From<swf::Matrix> for Aff {
    fn from(m: swf::Matrix) -> Self {
        Self {
            a: m.a.to_f64(),
            b: m.b.to_f64(),
            c: m.c.to_f64(),
            d: m.d.to_f64(),
            tx: m.tx.get() as f64,
            ty: m.ty.get() as f64,
        }
    }
}

/// Cell of a point by `(x>x2) | (y>y2)<<1 | (x<x1)<<2 | (y<y1)<<3`, table at 0x10863F58.
/// Cells are numbered TL, T, TR, L, C, R, BL, B, BR.
const CELL_OF_CODE: [usize; 16] = [4, 5, 7, 8, 3, 0, 6, 0, 1, 2, 0, 0, 0, 0, 0, 0];

pub struct Grid {
    rect: (f64, f64, f64, f64),
    cells: [Aff; 9],
}

impl Grid {
    /// `rect` and `bounds` are in the sprite's local space, `s9g` is the sprite's own matrix.
    pub fn new(rect: Rectangle<Twips>, bounds: Rectangle<Twips>, s9g: Aff) -> Self {
        let tw = |t: Twips| t.get() as f64;
        let r = (tw(rect.x_min), tw(rect.y_min), tw(rect.x_max), tw(rect.y_max));
        let (mut bx1, mut by1, mut bx2, mut by2) =
            (tw(bounds.x_min), tw(bounds.y_min), tw(bounds.x_max), tw(bounds.y_max));
        if r.0 <= bx1 {
            bx1 = r.0 - 0.9;
        }
        if r.1 <= by1 {
            by1 = r.1 - 0.9;
        }
        // GFx uses x1/y1 here, not x2/y2 (checked in the asm); kept for the same output.
        if r.2 >= bx2 {
            bx2 = r.0 + 0.9;
        }
        if r.3 >= by2 {
            by2 = r.1 + 0.9;
        }
        let p0 = s9g.apply(bx1, by1);
        let p1 = s9g.apply(bx2, by1);
        let p2 = s9g.apply(bx2, by2);
        let p3 = s9g.apply(bx1, by2);
        let len = |a: (f64, f64), b: (f64, f64)| {
            let l = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            if l == 0.0 { 0.001 } else { l }
        };
        let (w, h) = (len(p0, p1), len(p1, p2));
        let collapse = |k1: f64, k2: f64| {
            if k1 + k2 > 1.0 {
                let s = k1 + k2 + 0.05;
                (k1 / s, k2 / s)
            } else {
                (k1, k2)
            }
        };
        let (kx1, kx2) = collapse((r.0 - bx1) / w, (bx2 - r.2) / w);
        let (ky1, ky2) = collapse((r.1 - by1) / h, (by2 - r.3) / h);
        let xs = [bx1, r.0, r.2, bx2];
        let ys = [by1, r.1, r.3, by2];
        let us = [0.0, kx1, 1.0 - kx2, 1.0];
        let vs = [0.0, ky1, 1.0 - ky2, 1.0];
        let at = |u: f64, v: f64| {
            (p0.0 + u * (p1.0 - p0.0) + v * (p3.0 - p0.0), p0.1 + u * (p1.1 - p0.1) + v * (p3.1 - p0.1))
        };
        let cells = std::array::from_fn(|i| {
            let (col, row) = (i % 3, i / 3);
            Aff::rect_to_parallelogram(
                (xs[col], ys[row], xs[col + 1], ys[row + 1]),
                at(us[col], vs[row]),
                at(us[col + 1], vs[row]),
                at(us[col], vs[row + 1]),
            )
        });
        Self { rect: r, cells }
    }

    fn cell(&self, x: f64, y: f64) -> &Aff {
        let (x1, y1, x2, y2) = self.rect;
        let code = (x > x2) as usize | ((y > y2) as usize) << 1 | ((x < x1) as usize) << 2 | ((y < y1) as usize) << 3;
        &self.cells[CELL_OF_CODE[code]]
    }

    /// Sprite-local point to the sprite's parent space.
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        self.cell(x, y).apply(x, y)
    }
}

/// What a scale9 shape is drawn from: transforms of the shape and of the scale9 sprite.
pub struct Placement<'a> {
    pub grid: &'a Grid,
    /// Shape space to sprite space.
    pub chain: Aff,
    /// Sprite parent space back to shape space.
    pub back: Aff,
    /// Scale of the full transform to the screen (strokes keep their screen width).
    pub world_scale: f64,
}

impl Placement<'_> {
    fn vertex(&self, p: Point<Twips>) -> Point<Twips> {
        let (qx, qy) = self.chain.apply(p.x.get() as f64, p.y.get() as f64);
        let (px, py) = self.grid.map(qx, qy);
        let (gx, gy) = self.back.apply(px, py);
        Point::new(Twips::new(gx.round() as i32), Twips::new(gy.round() as i32))
    }

    fn vertex_f(&self, x: f64, y: f64) -> (f64, f64) {
        let (qx, qy) = self.chain.apply(x, y);
        let (px, py) = self.grid.map(qx, qy);
        self.back.apply(px, py)
    }
}

enum OwnedPath {
    Fill(FillStyle, Vec<DrawCommand>),
    Stroke(LineStyle, bool, Vec<DrawCommand>),
}

/// A distilled shape rebuilt for the grid; borrow it with [`Scale9Shape::distilled`].
pub struct Scale9Shape {
    paths: Vec<OwnedPath>,
    bounds: Rectangle<Twips>,
    stroke_pad: Twips,
    id: CharacterId,
}

impl Scale9Shape {
    pub fn distilled(&self) -> DistilledShape<'_> {
        let winding_rule = ruffle_render::shape_utils::FillRule::EvenOdd;
        DistilledShape {
            paths: self
                .paths
                .iter()
                .map(|p| match p {
                    OwnedPath::Fill(style, commands) => {
                        DrawPath::Fill { style, commands: commands.clone(), winding_rule }
                    }
                    OwnedPath::Stroke(style, is_closed, commands) => {
                        DrawPath::Stroke { style, is_closed: *is_closed, commands: commands.clone() }
                    }
                })
                .collect(),
            shape_bounds: self.bounds.grow(self.stroke_pad),
            edge_bounds: self.bounds,
            id: self.id,
        }
    }
}

fn command_points(c: &DrawCommand) -> impl Iterator<Item = Point<Twips>> {
    let pts: [Option<Point<Twips>>; 3] = match *c {
        DrawCommand::MoveTo(p) | DrawCommand::LineTo(p) => [Some(p), None, None],
        DrawCommand::QuadraticCurveTo { control, anchor } => [Some(control), Some(anchor), None],
        DrawCommand::CubicCurveTo { control_a, control_b, anchor } => {
            [Some(control_a), Some(control_b), Some(anchor)]
        }
    };
    pts.into_iter().flatten()
}

fn bbox<'a>(commands: impl Iterator<Item = &'a DrawCommand>) -> Option<(f64, f64, f64, f64)> {
    let mut r: Option<(f64, f64, f64, f64)> = None;
    for p in commands.flat_map(command_points) {
        let (x, y) = (p.x.get() as f64, p.y.get() as f64);
        r = Some(match r {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    r
}

fn sign(v: f64) -> f64 {
    if v > 1e-6 {
        1.0
    } else if v < -1e-6 {
        -1.0
    } else {
        0.0
    }
}

/// Image 9-grid (`sub_10051710` flag 1 / `sub_1004F6D0` flag 2): one bitmap fill that clamps,
/// not rotated, no strokes; or exactly 9 fills of the same bitmap. The path is replaced by its
/// bounding box, cut along the grid lines, and the whole bitmap is mapped onto that box; only
/// flips and quarter turns of the fill matrix are kept.
fn image_grid(
    shape: &DistilledShape<'_>,
    place: &Placement<'_>,
    bitmap_size: &dyn Fn(CharacterId) -> Option<(u32, u32)>,
) -> Option<Vec<OwnedPath>> {
    let fills: Vec<_> = shape
        .paths
        .iter()
        .map(|p| match p {
            DrawPath::Fill { style, commands, .. } => Some((*style, commands)),
            DrawPath::Stroke { .. } => None,
        })
        .collect::<Option<_>>()?;
    let (id, matrix, smoothed, rect) = match fills.as_slice() {
        [(FillStyle::Bitmap { id, matrix, is_smoothed, is_repeating: false }, commands)] => {
            let m = Aff::from(*matrix);
            if m.a.abs() > 1e-6 && m.b.abs() > 1e-6 {
                return None;
            }
            (*id, m, *is_smoothed, bbox(commands.iter())?)
        }
        [(FillStyle::Bitmap { id, matrix, is_smoothed, .. }, _), rest @ ..] if rest.len() == 8 => {
            let same = rest.iter().all(|(s, _)| matches!(s, FillStyle::Bitmap { id: i, .. } if i == id));
            if !same {
                return None;
            }
            let b = shape.shape_bounds;
            let r = (b.x_min.get() as f64, b.y_min.get() as f64, b.x_max.get() as f64, b.y_max.get() as f64);
            (*id, Aff::from(*matrix), *is_smoothed, r)
        }
        _ => return None,
    };
    if !place.chain.is_axis_aligned() {
        return None;
    }
    let (w, h) = bitmap_size(id)?;
    let (ax, ay) = place.chain.apply(rect.0, rect.1);
    let (bx, by) = place.chain.apply(rect.2, rect.3);
    let (x0, y0, x1, y1) = (ax.min(bx), ay.min(by), ax.max(bx), ay.max(by));
    let (gx1, gy1, gx2, gy2) = place.grid.rect;
    let splits = |lo: f64, hi: f64, g1: f64, g2: f64| {
        let mut v = vec![lo];
        v.extend([g1, g2].into_iter().filter(|&g| lo < g && g < hi));
        v.push(hi);
        v
    };
    let xs = splits(x0, x1, gx1, gx2);
    let ys = splits(y0, y1, gy1, gy2);
    let unit_to_box = Aff { a: x1 - x0, b: 0.0, c: 0.0, d: y1 - y0, tx: x0, ty: y0 };
    let (sa, sb, sc, sd) = (sign(matrix.a), sign(matrix.b), sign(matrix.c), sign(matrix.d));
    let flip = Aff { a: sa, b: sb, c: sc, d: sd, tx: 0.5 - 0.5 * (sa + sc), ty: 0.5 - 0.5 * (sb + sd) };
    let texel_to_unit = flip.inverse()?.then(&Aff { a: 1.0 / w as f64, b: 0.0, c: 0.0, d: 1.0 / h as f64, tx: 0.0, ty: 0.0 });
    let mut out = Vec::with_capacity(9);
    for j in 0..ys.len() - 1 {
        for i in 0..xs.len() - 1 {
            let (cx0, cx1, cy0, cy1) = (xs[i], xs[i + 1], ys[j], ys[j + 1]);
            let cell = place.grid.cell((cx0 + cx1) * 0.5, (cy0 + cy1) * 0.5);
            let to_shape = place.back.then(cell);
            let corner = |x: f64, y: f64| {
                let (gx, gy) = to_shape.apply(x, y);
                Point::new(Twips::new(gx.round() as i32), Twips::new(gy.round() as i32))
            };
            let p00 = corner(cx0, cy0);
            let commands = vec![
                DrawCommand::MoveTo(p00),
                DrawCommand::LineTo(corner(cx1, cy0)),
                DrawCommand::LineTo(corner(cx1, cy1)),
                DrawCommand::LineTo(corner(cx0, cy1)),
                DrawCommand::LineTo(p00),
            ];
            let fill_matrix = to_shape.then(&unit_to_box).then(&texel_to_unit).to_swf();
            out.push(OwnedPath::Fill(
                FillStyle::Bitmap { id, matrix: fill_matrix, is_smoothed: smoothed, is_repeating: false },
                commands,
            ));
        }
    }
    Some(out)
}

/// Every vertex and control point goes through its cell (`sub_10092800`); curves are not cut at
/// grid lines. Bitmap and gradient fills get one affine stretch over their box (`sub_10051D10`).
fn vertex_grid(shape: &DistilledShape<'_>, place: &Placement<'_>) -> Vec<OwnedPath> {
    let map_commands = |commands: &[DrawCommand]| -> Vec<DrawCommand> {
        commands
            .iter()
            .map(|c| match *c {
                DrawCommand::MoveTo(p) => DrawCommand::MoveTo(place.vertex(p)),
                DrawCommand::LineTo(p) => DrawCommand::LineTo(place.vertex(p)),
                DrawCommand::QuadraticCurveTo { control, anchor } => DrawCommand::QuadraticCurveTo {
                    control: place.vertex(control),
                    anchor: place.vertex(anchor),
                },
                DrawCommand::CubicCurveTo { control_a, control_b, anchor } => DrawCommand::CubicCurveTo {
                    control_a: place.vertex(control_a),
                    control_b: place.vertex(control_b),
                    anchor: place.vertex(anchor),
                },
            })
            .collect()
    };
    let adjust = |commands: &[DrawCommand], m: swf::Matrix| -> swf::Matrix {
        let Some((x0, y0, x1, y1)) = bbox(commands.iter()) else {
            return m;
        };
        let tl = place.vertex_f(x0, y0);
        let tr = place.vertex_f(x1, y0);
        let br = place.vertex_f(x1, y1);
        let bl = (tl.0 + br.0 - tr.0, tl.1 + br.1 - tr.1);
        Aff::rect_to_parallelogram((x0, y0, x1, y1), tl, tr, bl).then(&Aff::from(m)).to_swf()
    };
    shape
        .paths
        .iter()
        .map(|p| match p {
            DrawPath::Fill { style, commands, .. } => {
                let style = match (*style).clone() {
                    FillStyle::Bitmap { id, matrix, is_smoothed, is_repeating } => {
                        FillStyle::Bitmap { id, matrix: adjust(commands, matrix), is_smoothed, is_repeating }
                    }
                    FillStyle::LinearGradient(mut g) => {
                        g.matrix = adjust(commands, g.matrix);
                        FillStyle::LinearGradient(g)
                    }
                    FillStyle::RadialGradient(mut g) => {
                        g.matrix = adjust(commands, g.matrix);
                        FillStyle::RadialGradient(g)
                    }
                    FillStyle::FocalGradient { mut gradient, focal_point } => {
                        gradient.matrix = adjust(commands, gradient.matrix);
                        FillStyle::FocalGradient { gradient, focal_point }
                    }
                    s @ FillStyle::Color(_) => s,
                };
                OwnedPath::Fill(style, map_commands(commands))
            }
            DrawPath::Stroke { style, is_closed, commands } => {
                let width = Twips::new((style.width().get() as f64 / place.world_scale.max(1e-6)).round() as i32);
                OwnedPath::Stroke((*style).clone().with_width(width), *is_closed, map_commands(commands))
            }
        })
        .collect()
}

pub fn build(
    shape: &DistilledShape<'_>,
    place: &Placement<'_>,
    bitmap_size: &dyn Fn(CharacterId) -> Option<(u32, u32)>,
) -> Scale9Shape {
    let paths = image_grid(shape, place, bitmap_size).unwrap_or_else(|| vertex_grid(shape, place));
    let mut stroke_pad = Twips::ZERO;
    let mut b: Option<(f64, f64, f64, f64)> = None;
    for p in &paths {
        let commands = match p {
            OwnedPath::Fill(_, c) => c,
            OwnedPath::Stroke(s, _, c) => {
                stroke_pad = stroke_pad.max(s.width() / 2);
                c
            }
        };
        if let Some((x0, y0, x1, y1)) = bbox(commands.iter()) {
            b = Some(match b {
                None => (x0, y0, x1, y1),
                Some(o) => (o.0.min(x0), o.1.min(y0), o.2.max(x1), o.3.max(y1)),
            });
        }
    }
    let (x0, y0, x1, y1) = b.unwrap_or_default();
    let tw = |v: f64| Twips::new(v.round() as i32);
    Scale9Shape {
        paths,
        bounds: Rectangle { x_min: tw(x0), y_min: tw(y0), x_max: tw(x1), y_max: tw(y1) },
        stroke_pad,
        id: shape.id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rectangle<Twips> {
        Rectangle { x_min: Twips::new(x0), y_min: Twips::new(y0), x_max: Twips::new(x1), y_max: Twips::new(y1) }
    }

    #[test]
    fn corners_keep_size_under_horizontal_scale() {
        let s9g = Aff { a: 2.0, ..Aff::IDENTITY };
        let g = Grid::new(rect(100, 100, 900, 600), rect(0, 0, 1000, 700), s9g);
        assert_eq!(g.map(0.0, 0.0), (0.0, 0.0));
        let (x, _) = g.map(100.0, 0.0);
        assert!((x - 100.0).abs() < 1e-9);
        let (x, _) = g.map(1000.0, 0.0);
        assert!((x - 2000.0).abs() < 1e-9);
        let (x, _) = g.map(900.0, 0.0);
        assert!((x - 1900.0).abs() < 1e-9);
    }

    #[test]
    fn collapse_when_corners_exceed_size() {
        let s9g = Aff { a: 0.1, ..Aff::IDENTITY };
        let g = Grid::new(rect(400, 0, 600, 1000), rect(0, 0, 1000, 1000), s9g);
        let (left, _) = g.map(400.0, 500.0);
        let (right, _) = g.map(600.0, 500.0);
        assert!(left < right && right <= 100.0 + 1e-9);
    }
}
