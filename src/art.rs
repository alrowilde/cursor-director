use crate::motion::{bezier, Action, Pose, V};
#[path = "styles.rs"]
mod styles;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}
const INK: u32 = 0x70452e;
const CREAM: u32 = 0xffd39c;
const ORANGE: u32 = 0xeaa065;
const PINK: u32 = 0xed927e;
fn paint(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    p.anti_alias = true;
    p
}
struct Canvas<'a> {
    pix: &'a mut Pixmap,
    tx: Transform,
}
impl Canvas<'_> {
    fn fill(&mut self, path: &Path, c: u32) {
        self.pix
            .fill_path(path, &paint(c), FillRule::Winding, self.tx, None);
    }
    fn stroke(&mut self, path: &Path, c: u32, w: f32) {
        let stroke = Stroke {
            width: w,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.pix
            .stroke_path(path, &paint(c), &stroke, self.tx, None);
    }
    fn shape(&mut self, path: &Path, c: u32, w: f32) {
        self.fill(path, c);
        self.stroke(path, INK, w);
    }
    fn line(&mut self, a: V, b: V, c: u32, w: f32) {
        let mut p = PathBuilder::new();
        p.move_to(a.x, a.y);
        p.line_to(b.x, b.y);
        if let Some(p) = p.finish() {
            self.stroke(&p, c, w);
        }
    }
    fn ellipse(&mut self, c: V, rx: f32, ry: f32, color: u32, outline: Option<f32>) {
        if let Some(r) = Rect::from_xywh(c.x - rx, c.y - ry, rx * 2., ry * 2.) {
            if let Some(p) = PathBuilder::from_oval(r) {
                self.fill(&p, color);
                if let Some(w) = outline {
                    self.stroke(&p, INK, w);
                }
            }
        }
    }
}
fn poly(points: &[V]) -> Option<Path> {
    let mut p = PathBuilder::new();
    let first = points.first()?;
    p.move_to(first.x, first.y);
    for a in &points[1..] {
        p.line_to(a.x, a.y);
    }
    p.close();
    p.finish()
}
fn tangent(p: &Pose, t: f32) -> V {
    (bezier(p, (t + 0.012).min(1.)) - bezier(p, (t - 0.012).max(0.))).unit()
}
fn arm_width(p: &Pose, t: f32) -> f32 {
    (19. - t * 8. + (t * std::f32::consts::PI).sin() * 3.) * p.scale * (1. + 0.025 * p.breath)
        / p.stretch
}
fn arm(c: &mut Canvas, p: &Pose) {
    let mut a = Vec::with_capacity(70);
    let mut b = Vec::with_capacity(35);
    for i in 0..=32 {
        let t = i as f32 / 32.;
        let q = bezier(p, t);
        let n = tangent(p, t).normal() * arm_width(p, t);
        a.push(q + n);
        b.push(q - n);
    }
    a.extend(b.into_iter().rev());
    if let Some(path) = poly(&a) {
        c.shape(&path, CREAM, 2.4 * p.scale);
    }
    // Three curved tabby stripes over the long foreleg.
    for t in [0.16_f32, 0.39, 0.64, 0.82] {
        let q = bezier(p, t);
        let n = tangent(p, t).normal();
        let d = tangent(p, t);
        let w = arm_width(p, t);
        let stripe = [
            q + n * w * 0.78 - d * 4. * p.scale,
            q + n * w * 0.15 + d * 3. * p.scale,
            q - n * w * 0.70 - d * 2. * p.scale,
            q - n * w * 0.68 + d * 2. * p.scale,
            q + n * w * 0.15 + d * 10. * p.scale,
            q + n * w * 0.76 + d * 3. * p.scale,
        ];
        if let Some(path) = poly(&stripe) {
            c.fill(&path, ORANGE);
        }
    }
}
fn paw(c: &mut Canvas, center: V, s: f32, angle: f32, impact: f32, drag: bool) {
    let (sn, cs) = angle.sin_cos();
    let sx = s * (1. + impact * 0.13);
    let sy = s * (1. - impact * 0.16) * if drag { 1.06 } else { 1. };
    let q = |x: f32, y: f32| center + V::new(x * sx * cs - y * sy * sn, x * sx * sn + y * sy * cs);
    // Single silhouette with four soft, rounded toe lobes.
    let mut b = PathBuilder::new();
    let a = q(-15., 14.);
    b.move_to(a.x, a.y);
    let mut curve = |a: V, d: V, e: V| b.cubic_to(a.x, a.y, d.x, d.y, e.x, e.y);
    curve(q(-26., 8.), q(-29., -7.), q(-22., -14.));
    curve(q(-22., -23.), q(-13., -28.), q(-7., -20.));
    curve(q(-6., -31.), q(5., -31.), q(8., -21.));
    curve(q(14., -28.), q(24., -22.), q(23., -13.));
    curve(q(32., -8.), q(28., 8.), q(19., 14.));
    curve(q(12., 23.), q(-6., 24.), q(-15., 14.));
    b.close();
    if let Some(path) = b.finish() {
        c.shape(&path, CREAM, 2.4 * s);
    }
    // Small pink toe beans; the face of the palm stays beneath the real cursor.
    for (x, y) in [(-18., -12.), (-6., -19.), (7., -19.), (19., -11.)] {
        c.ellipse(q(x, y), 4.2 * s, 4.8 * s, PINK, None);
    }
    c.ellipse(q(0., 5.), 12. * s, 9. * s, PINK, None);
    c.ellipse(q(-4., 2.), 4.5 * s, 2.2 * s, 0xffb4a0, None);
}
fn spark(c: &mut Canvas, p: &Pose) {
    let i = p.impact;
    if i < 0.12 {
        return;
    }
    let s = p.scale;
    let center = p.rod_point(V::new(
        p.cursor.x,
        p.cursor.y + p.screen.contact_gap() + 11. * s,
    ));
    for (x, y) in [(-1., 0.2), (1., 0.2), (-0.75, 0.9), (0.75, 0.9)] {
        let d = V::new(x, y).unit();
        let a = center + d * ((30. + i * 5.) * s);
        c.line(a, a + d * (9. * i * s), 0xe4a442, 2.4 * s);
    }
}
/// The visual shaft is a segment of the line from the real cursor hotspot
/// through the bottom anchor. Retraction changes length, not direction.
fn cue_geometry(p: &Pose) -> Option<(V, V, V)> {
    let s = p.scale;
    let base = p.root;
    let delta = base - p.cursor;
    let axis = delta.unit();
    if axis.y <= 0.001 {
        return None;
    }
    // Reach the actual hotspot, leaving only the single protected pixel row.
    let clearance = p.screen.contact_gap() / axis.y + 2. * s;
    let pull = if p.action == Action::Drag {
        28. * s
    } else {
        (1. - p.impact) * 10. * s
    };
    let distance = clearance + pull;
    if delta.length() - distance < 10. {
        return None;
    }
    let tip = p.rod_point(p.cursor + axis * distance);
    if (base - tip).length() < 10. {
        return None;
    }
    Some((tip, base, axis))
}
fn cue(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let Some((tip, base, axis)) = cue_geometry(p) else {
        return;
    };
    let n = axis.normal();
    let x = |t: f32| tip.lerp(base, t);
    let shaft = [
        tip + n * 2.5 * s,
        base + n * 9. * s,
        base - n * 9. * s,
        tip - n * 2.5 * s,
    ];
    if let Some(path) = poly(&shaft) {
        c.shape(&path, 0xe3b779, 1.7 * s);
    }
    let grip = [
        x(0.61) + n * 6.5 * s,
        base + n * 9. * s,
        base - n * 9. * s,
        x(0.61) - n * 6.5 * s,
    ];
    if let Some(path) = poly(&grip) {
        c.shape(&path, 0x965638, 1.5 * s);
    }
    for t in [0.68, 0.82, 0.95] {
        let a = x(t);
        c.line(a + n * 7. * s, a - n * 7. * s, 0xe3ac70, 2. * s);
    }
    c.line(tip, tip + axis * 13. * s, 0xf6edda, 5.0 * s);
    c.line(tip, tip + axis * 4.0 * s, 0x458b9c, 5.4 * s);
    // A little cat's paw holds the lower section; no full-screen character.
    let hold = x(0.79) + n * 8. * s;
    let angle = (-axis.x).atan2(axis.y).clamp(-0.7, 0.7);
    paw(
        c,
        hold,
        s * 0.72,
        angle,
        p.impact * 0.35,
        p.action == Action::Drag,
    );
    if p.impact > 0.2 {
        spark(c, p);
    }
}
pub struct Renderer {
    pix: Option<Pixmap>,
}
impl Renderer {
    pub fn new() -> Self {
        Self { pix: None }
    }
    pub fn draw(&mut self, p: &Pose, style: i32) -> Option<(Bounds, &Pixmap)> {
        let s = p.screen;
        // Mouse over the excluded taskbar: show no partial prop in the work area.
        if !s.contains(p.cursor) || p.rod_reach <= 0. {
            return None;
        }
        let margin = 112. * p.scale;
        let xs = [p.tip.x, p.cursor.x, p.root.x, p.c1.x, p.c2.x];
        let l = xs.iter().copied().fold(f32::INFINITY, f32::min) - margin;
        let r = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max) + margin;
        // Quantize horizontal allocation, but never let the native window cover the cursor.
        let x = ((l / 64.).floor() as i32 * 64).max(s.x);
        let right = ((r / 64.).ceil() as i32 * 64).min(s.x + s.w);
        let gap = if matches!(style, 9 | 10) {
            s.cursor_gap()
        } else {
            s.contact_gap()
        };
        let clip_y = (p.cursor.y + gap).ceil() as i32;
        let y = clip_y.max(s.y);
        let bottom = s.y + s.h;
        if bottom <= clip_y || bottom <= y || right <= x {
            return None;
        }
        let bounds = Bounds {
            x,
            y,
            w: (right - x) as u32,
            h: (bottom - y) as u32,
        };
        if self.pix.as_ref().map(|p| (p.width(), p.height())) != Some((bounds.w, bounds.h)) {
            self.pix = Pixmap::new(bounds.w, bounds.h);
        }
        let pix = self.pix.as_mut()?;
        pix.fill(Color::TRANSPARENT);
        let mut c = Canvas {
            pix,
            tx: Transform::from_translate(-x as f32, -y as f32),
        };
        match style {
            1 => cue(&mut c, p),
            2 => styles::tentacle(&mut c, p),
            3 => styles::wand(&mut c, p),
            4 => styles::lollipop(&mut c, p),
            5 => styles::cotton_candy(&mut c, p),
            6 => styles::saw(&mut c, p),
            7 => styles::vintage_blaster(&mut c, p),
            8 => styles::firework(&mut c, p),
            9 => styles::rocket(&mut c, p),
            10 => styles::cannon(&mut c, p),
            11 => styles::ruler(&mut c, p),
            12 => styles::bamboo(&mut c, p),
            _ => {
                arm(&mut c, p);
                let angle = ((p.c2.x - p.tip.x) / (p.c2.y - p.tip.y).abs().max(30.))
                    .atan()
                    .clamp(-0.42, 0.42);
                let center = p.tip;
                paw(
                    &mut c,
                    center,
                    p.scale * (1. + 0.012 * p.breath),
                    angle,
                    p.impact,
                    p.action == Action::Drag,
                );
                spark(&mut c, p);
            }
        }
        Some((bounds, self.pix.as_ref()?))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{Input, Motion, Options, Screen};
    #[test]
    fn cue_axis_always_intersects_actual_cursor() {
        let mut m = Motion::default();
        let s = Screen {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let o = Options {
            style: 1,
            ..Options::default()
        };
        for x in [10., 400., 960., 1500., 1900.] {
            let p = m.update(
                s,
                Input {
                    cursor: V::new(x, 250.),
                    left: false,
                    left_presses: 0,
                    right_presses: 0,
                },
                o,
                0.016,
            );
            let (tip, base, axis) = cue_geometry(&p).unwrap();
            let a = (base - tip).unit();
            let b = (tip - p.cursor).unit();
            assert!((a - b).length() < 0.0001);
            assert!((axis - a).length() < 0.0001);
            assert!(tip.y >= p.cursor.y + s.contact_gap());
        }
    }
    #[test]
    fn click_changes_each_style() {
        let s = Screen {
            x: 0,
            y: 0,
            w: 1280,
            h: 720,
        };
        for style in 0..crate::motion::STYLE_COUNT {
            let mut m = Motion::default();
            let mut r = Renderer::new();
            let o = Options {
                style,
                ..Options::default()
            };
            let mut input = Input {
                cursor: V::new(570., 180.),
                left: false,
                left_presses: 0,
                right_presses: 0,
            };
            let idle = m.update(s, input, o, 0.016);
            let original = r.draw(&idle, style).unwrap().1.data().to_vec();
            input.left = true;
            input.left_presses = 1;
            let mut p = m.update(s, input, o, 0.016);
            for _ in 0..5 {
                p = m.update(s, input, o, 0.016);
            }
            let pressed = r.draw(&p, style).unwrap().1.data();
            assert_ne!(
                &original[..],
                pressed,
                "style {style} needs a visible click animation"
            );
        }
    }
    #[test]
    fn stationary_tips_render_below_hotspot_at_multiple_scales_and_angles() {
        let screen = Screen {
            x: 0,
            y: 0,
            w: 1280,
            h: 720,
        };
        for scale in [0.6, 1.0, 1.5] {
            for x in [110., 640., 1160.] {
                for style in 0..crate::motion::STYLE_COUNT {
                    let mut m = Motion::default();
                    let mut r = Renderer::new();
                    let o = Options {
                        style,
                        scale,
                        idle: false,
                        ..Options::default()
                    };
                    let p = m.update(
                        screen,
                        Input {
                            cursor: V::new(x, 128.),
                            left: false,
                            left_presses: 0,
                            right_presses: 0,
                        },
                        o,
                        0.016,
                    );
                    let (bounds, pix) = r.draw(&p, style).unwrap();
                    assert!(bounds.y > p.cursor.y as i32);
                    assert!(pix.data().chunks_exact(4).any(|px| px[3] > 0));
                }
            }
        }
    }
    #[test]
    fn nonprojectile_clicks_keep_tips_inside_safe_region() {
        let screen = Screen {
            x: 0,
            y: 0,
            w: 1280,
            h: 720,
        };
        for scale in [0.6, 1.5] {
            for x in [150., 640., 1130.] {
                for style in [0, 1, 2, 3, 4, 5, 6, 11, 12] {
                    let mut m = Motion::default();
                    let mut r = Renderer::new();
                    let o = Options {
                        style,
                        scale,
                        idle: false,
                        ..Options::default()
                    };
                    let mut input = Input {
                        cursor: V::new(x, 150.),
                        left: false,
                        left_presses: 0,
                        right_presses: 0,
                    };
                    m.update(screen, input, o, 0.016);
                    input.left = true;
                    input.left_presses = 1;
                    for _ in 0..8 {
                        let p = m.update(screen, input, o, 0.016);
                        let (bounds, pix) = r.draw(&p, style).unwrap();
                        assert!(bounds.y > p.cursor.y as i32);
                        assert!(pix.data().chunks_exact(4).any(|px| px[3] > 0));
                    }
                }
            }
        }
    }
    #[test]
    fn full_reach_strikes_near_actual_hotspot() {
        let screen = Screen {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        for scale in [0.6, 1., 1.5] {
            for x in [180., 960., 1740.] {
                for style in [0, 1, 2, 3, 4, 5, 6, 8, 11, 12] {
                    let mut motion = Motion::default();
                    let mut renderer = Renderer::new();
                    let options = Options {
                        style,
                        scale,
                        ..Options::default()
                    };
                    let mut input = Input {
                        cursor: V::new(x, 220.),
                        left: false,
                        left_presses: 0,
                        right_presses: 0,
                    };
                    motion.update(screen, input, options, 0.016);
                    input.left = true;
                    input.left_presses = 1;
                    let pose = motion.update(screen, input, options, 0.12);
                    let (bounds, pix) = renderer.draw(&pose, style).unwrap();
                    let mut nearest = f32::INFINITY;
                    // Test opaque shape pixels (not merely the nominal center).
                    for yy in 0..20.min(bounds.h as usize) {
                        for (xx, px) in pix.data()
                            [yy * bounds.w as usize * 4..(yy + 1) * bounds.w as usize * 4]
                            .chunks_exact(4)
                            .enumerate()
                        {
                            if px[3] >= 128 {
                                let point = V::new(
                                    bounds.x as f32 + xx as f32 + 0.5,
                                    bounds.y as f32 + yy as f32 + 0.5,
                                );
                                nearest = nearest.min((point - pose.cursor).length());
                            }
                        }
                    }
                    assert!(
                        nearest <= 10.,
                        "style={style} scale={scale} x={x}: nearest pixel {nearest}"
                    );
                    assert!(bounds.y > pose.cursor.y as i32);
                }
            }
        }
    }
    #[test]
    fn taskbar_reserved_areas_never_receive_overlay_pixels() {
        // Work area has a 50px left app bar, 30px top bar and a 48px bottom taskbar.
        let screen = Screen {
            x: 50,
            y: 30,
            w: 1230,
            h: 642,
        };
        let mut m = Motion::default();
        let mut r = Renderer::new();
        for (x, y) in [(10., 200.), (600., 12.), (600., 700.), (1290., 200.)] {
            let p = m.update(
                screen,
                Input {
                    cursor: V::new(x, y),
                    left: false,
                    left_presses: 0,
                    right_presses: 0,
                },
                Options::default(),
                0.016,
            );
            assert!(r.draw(&p, 0).is_none());
        }
        for style in 0..crate::motion::STYLE_COUNT {
            let p = m.update(
                screen,
                Input {
                    cursor: V::new(600., 130.),
                    left: false,
                    left_presses: 0,
                    right_presses: 0,
                },
                Options {
                    style,
                    ..Options::default()
                },
                0.016,
            );
            let (b, _) = r.draw(&p, style).unwrap();
            assert!(b.x >= screen.x && b.y >= screen.y);
            assert!(b.x + b.w as i32 <= screen.x + screen.w);
            assert!(b.y + b.h as i32 <= screen.y + screen.h);
        }
    }
    #[test]
    fn compact_rocket_and_cannon_have_complete_bottom_silhouettes() {
        let screen = Screen {
            x: 0,
            y: 0,
            w: 1280,
            h: 672,
        };
        for style in [9, 10] {
            for scale in [0.6, 1., 1.5] {
                for (x, y) in [(100., 120.), (640., 540.), (1180., 560.)] {
                    let mut m = Motion::default();
                    let mut r = Renderer::new();
                    let p = m.update(
                        screen,
                        Input {
                            cursor: V::new(x, y),
                            left: false,
                            left_presses: 0,
                            right_presses: 0,
                        },
                        Options {
                            style,
                            scale,
                            ..Options::default()
                        },
                        0.016,
                    );
                    let (b, pix) = r.draw(&p, style).unwrap();
                    let row = b.w as usize * 4;
                    assert!(
                        pix.data()[pix.data().len() - row..]
                            .chunks_exact(4)
                            .all(|px| px[3] == 0),
                        "bottom clipping: {style} {scale} {x} {y}"
                    );
                    assert!(
                        pix.data()[..row].chunks_exact(4).all(|px| px[3] == 0),
                        "top clipping: {style} {scale} {x} {y}"
                    );
                    assert!(pix.data().chunks_exact(4).any(|px| px[3] > 0));
                }
            }
        }
    }
    #[test]
    fn shortening_rods_retracts_visible_head_and_zero_hides() {
        let s = Screen {
            x: 0,
            y: 0,
            w: 1280,
            h: 672,
        };
        let input = Input {
            cursor: V::new(600., 100.),
            left: false,
            left_presses: 0,
            right_presses: 0,
        };
        for style in [0, 1, 2, 3, 4, 5, 6, 8, 11, 12] {
            let mut r = Renderer::new();
            let pose = |reach| {
                Motion::default().update(
                    s,
                    input,
                    Options {
                        style,
                        reach,
                        ..Options::default()
                    },
                    0.016,
                )
            };
            let first_y = |b: Bounds, pix: &Pixmap| {
                b.y + pix
                    .data()
                    .chunks_exact(b.w as usize * 4)
                    .position(|row| row.chunks_exact(4).any(|px| px[3] > 0))
                    .expect("visible prop") as i32
            };
            let (b, p) = r.draw(&pose(1.), style).unwrap();
            let full = first_y(b, p);
            let (b, p) = r.draw(&pose(0.5), style).unwrap();
            let half = first_y(b, p);
            assert!(
                half > full + 50,
                "style {style} did not visibly retract: {full}, {half}"
            );
            assert!(r.draw(&pose(0.), style).is_none());
        }
    }
    #[test]
    fn rifle_rocket_and_cannon_body_are_not_scaled_by_reach() {
        let s = Screen {
            x: 0,
            y: 0,
            w: 1280,
            h: 672,
        };
        let input = Input {
            cursor: V::new(600., 100.),
            left: false,
            left_presses: 0,
            right_presses: 0,
        };
        for style in [7, 9, 10] {
            let pose = |reach| {
                Motion::default().update(
                    s,
                    input,
                    Options {
                        style,
                        reach,
                        ..Options::default()
                    },
                    0.016,
                )
            };
            let mut renderer = Renderer::new();
            let (b, p) = renderer.draw(&pose(1.), style).unwrap();
            let full = p.data().to_vec();
            let (b2, p2) = renderer.draw(&pose(0.2), style).unwrap();
            assert_eq!(b, b2);
            assert_eq!(&full[..], p2.data());
            assert_eq!(pose(0.2).shot_reach, if style == 7 { 0.2 } else { 1. });
        }
    }
    #[test]
    fn all_styles_render_below_hotspot() {
        let mut m = Motion::default();
        let s = Screen {
            x: -900,
            y: 100,
            w: 900,
            h: 700,
        };
        let p = m.update(
            s,
            Input {
                cursor: V::new(-400., 250.),
                left: false,
                left_presses: 0,
                right_presses: 0,
            },
            Options::default(),
            0.016,
        );
        let mut r = Renderer::new();
        for style in 0..crate::motion::STYLE_COUNT {
            let (b, pix) = r.draw(&p, style).unwrap();
            assert!(b.y >= (p.cursor.y + p.screen.contact_gap()).ceil() as i32);
            assert!(pix.data().chunks_exact(4).any(|px| px[3] > 0));
        }
    }
}
