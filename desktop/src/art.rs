use eframe::egui::{epaint::Mesh, *};
use std::f32::consts::PI;

pub const INK: Color32 = rgb(21, 47, 62);
pub const MUTED: Color32 = rgb(90, 113, 129);
pub const PALE: Color32 = rgb(225, 234, 239);
pub const TEAL: Color32 = rgb(0, 128, 112);
pub const WHITE: Color32 = Color32::WHITE;
pub const MINT: Color32 = rgb(104, 242, 207);
pub const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn text(p: &Painter, point: Pos2, align: Align2, s: impl ToString, size: f32, color: Color32) {
    p.text(point, align, s, FontId::proportional(size), color);
}
pub fn card(p: &Painter, r: Rect) {
    p.rect_filled(r.translate(vec2(0., 2.)), 15, Color32::from_black_alpha(5));
    p.rect(r, 15, WHITE, Stroke::new(1_f32, PALE), StrokeKind::Inside);
}
pub fn logo(p: &Painter, c: Pos2) {
    p.rect_filled(Rect::from_center_size(c, vec2(35., 35.)), 11, TEAL);
    let pts = [
        (-10., -7.),
        (0., -11.),
        (10., -7.),
        (9., 2.),
        (6., 7.),
        (0., 11.),
        (-6., 7.),
        (-9., 2.),
    ];
    p.add(Shape::convex_polygon(
        pts.map(|(x, y)| c + vec2(x, y)).to_vec(),
        WHITE,
        Stroke::NONE,
    ));
    p.line_segment(
        [c + vec2(-5., -1.), c + vec2(-1., 3.)],
        Stroke::new(2.5_f32, TEAL),
    );
    p.line_segment(
        [c + vec2(-1., 3.), c + vec2(6., -4.)],
        Stroke::new(2.5_f32, TEAL),
    );
}
fn arc(p: &Painter, c: Pos2, r: f32, a: f32, b: f32, s: Stroke) {
    let pts: Vec<_> = (0..=48)
        .map(|i| c + Vec2::angled(a + (b - a) * (i as f32 / 48.)) * r)
        .collect();
    p.circle_filled(pts[0], s.width / 2., s.color);
    p.circle_filled(pts[48], s.width / 2., s.color);
    p.add(Shape::line(pts, s));
}

pub fn icon(p: &Painter, c: Pos2, i: usize, col: Color32) {
    let s = Stroke::new(1.6_f32, col);
    let line = |x, y, a, b| {
        p.line_segment([c + vec2(x, y), c + vec2(a, b)], s);
    };
    match i {
        0 => {
            p.circle_stroke(c, 8., s);
            line(-8., 0., 8., 0.);
            p.add(epaint::EllipseShape::stroke(c, vec2(3.6, 8.), s));
        }
        1 => {
            p.circle_stroke(c, 8., s);
            line(0., -5., 0., 0.);
            line(0., 0., 4., 2.);
        }
        _ => {
            arc(p, c, 7., -PI * 0.9, -0.12, s);
            arc(p, c, 7., PI * 0.1, PI - 0.12, s);
            line(7., 0., 7., -5.);
            line(7., 0., 3., -2.);
            line(-7., 0., -7., 5.);
            line(-7., 0., -3., 2.);
        }
    }
}

fn hash(x: u32) -> f32 {
    let v = x.wrapping_mul(2654435761);
    (v ^ (v >> 15)).wrapping_mul(2246822519) as f32 / u32::MAX as f32
}
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |a: u8, b: u8| (a as f32 * (1. - t) + b as f32 * t) as u8;
    rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
fn strip(mesh: &mut Mesh, top: Pos2, bottom: Pos2, col: Color32, n: usize) {
    let j = mesh.vertices.len() as u32;
    mesh.colored_vertex(top, col);
    mesh.colored_vertex(bottom, col);
    if n > 0 {
        mesh.add_triangle(j - 2, j - 1, j);
        mesh.add_triangle(j, j - 1, j + 1);
    }
}
pub fn sky(p: &Painter, r: Rect) {
    let p = &p.with_clip_rect(r);
    let mut mesh = Mesh::default();
    for i in 0..=80 {
        let t = i as f32 / 80.;
        let x = r.left() + t * r.width();
        let light = (1. - ((t - 0.73) * 1.4).abs()).max(0.).powi(2);
        let a = lerp_color(rgb(12, 37, 60), rgb(14, 77, 95), light);
        let b = lerp_color(rgb(13, 59, 75), rgb(81, 191, 176), light);
        strip(&mut mesh, pos2(x, r.top()), pos2(x, r.bottom()), a, i);
        mesh.vertices.last_mut().unwrap().color = b;
    }
    p.add(mesh);
    for i in 1..105 {
        let x = hash(i) * r.width();
        if x < 230. {
            continue;
        }
        let c = r.min + vec2(x, hash(i + 322) * r.height() * 0.75);
        p.circle_filled(
            c,
            0.4 + hash(i + 111) * 0.95,
            Color32::from_white_alpha((hash(i + 523) * 145.) as u8 + 30),
        );
    }
    // Layered ridges and a foreground tree line.
    let colors = [
        (rgb(18, 62, 80), rgb(50, 131, 139)),
        (rgb(12, 51, 71), rgb(23, 94, 108)),
        (rgb(10, 41, 62), rgb(15, 68, 83)),
        (rgb(8, 34, 52), rgb(9, 49, 65)),
    ];
    for (k, (a, b)) in colors.into_iter().enumerate() {
        let mut m = Mesh::default();
        let f = k as f32;
        let mut jitter = 0.;
        for i in 0..=400 {
            let t = i as f32 / 400.;
            let x = r.left() + r.width() * t;
            jitter = jitter * 0.90 + (hash(i as u32 + 700 * k as u32) - 0.5) * 4.;
            let h = 0.24 - 0.059 * f
                + 0.065 * (t * 12. + f * 2.).cos()
                + 0.026 * (t * 31. + f).sin()
                + 0.32 * (t - 0.30).max(0.);
            let y = r.bottom() - h * r.height() - jitter;
            let col = lerp_color(a, b, t);
            strip(&mut m, pos2(x, y), pos2(x, r.bottom() + 2.), col, i);
            if k >= 2 && i % 2 == 0 {
                let tall = hash(i as u32 + 31 * k as u32) * 18. * (f - 1.) + 3.;
                for level in 0..3 {
                    let top = y - tall * (1. - level as f32 * 0.25);
                    let w = tall * (0.09 + level as f32 * 0.025);
                    p.add(Shape::convex_polygon(
                        vec![
                            pos2(x, top),
                            pos2(x - w, top + tall * 0.55),
                            pos2(x + w, top + tall * 0.55),
                        ],
                        col,
                        Stroke::NONE,
                    ));
                }
            }
        }
        p.add(m);
    }
    // Mask the corner pixels where the gradient mesh meets the page.
    let bg = rgb(244, 248, 250);
    for (corner, x, y) in [
        (r.left_top(), 1., 1.),
        (r.right_top(), -1., 1.),
        (r.left_bottom(), 1., -1.),
        (r.right_bottom(), -1., -1.),
    ] {
        let mut m = Mesh::default();
        m.colored_vertex(corner, bg);
        for i in 0..=18 {
            let theta = i as f32 * PI / 36.;
            m.colored_vertex(
                corner + vec2(x * (1. - theta.cos()), y * (1. - theta.sin())) * 18.,
                bg,
            );
            if i > 0 {
                m.add_triangle(0, i, i + 1);
            }
        }
        p.add(m);
    }
}
pub fn power(p: &Painter, c: Pos2, hover: bool, active: bool, busy: bool, time: f32) {
    for (radius, opacity) in [(100., 30), (83., 60), (66., 100)] {
        p.circle_stroke(
            c,
            radius,
            Stroke::new(1_f32, Color32::from_white_alpha(opacity)),
        );
    }
    p.circle_filled(c, 66., Color32::from_white_alpha(24));
    p.circle_filled(c, 57., Color32::from_black_alpha(26));
    let fg = if active { MINT } else { WHITE };
    p.circle_filled(c, if hover { 56. } else { 53. }, fg);
    let s = Stroke::new(4.6_f32, rgb(10, 82, 83));
    arc(
        p,
        c + vec2(0., 3.),
        19.,
        -PI / 2. + 0.64,
        PI * 1.5 - 0.64,
        s,
    );
    p.line_segment([c + vec2(0., -21.), c], s);
    p.circle_filled(c + vec2(0., -21.), 2.3, s.color);
    p.circle_filled(c, 2.3, s.color);
    if busy {
        arc(
            p,
            c,
            66.,
            time * 3.,
            time * 3. + 2.1,
            Stroke::new(3_f32, MINT),
        );
    } else {
        p.circle_filled(c + Vec2::angled(-0.64) * 83., 3., MINT);
    }
}
