#[path = "../src/art.rs"]
mod art;
#[path = "../src/motion.rs"]
mod motion;
use motion::{Input, Motion, Options, Screen, V};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};
fn color(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    p.anti_alias = true;
    p
}
fn rect(p: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: u32) {
    p.fill_rect(
        Rect::from_xywh(x, y, w, h).unwrap(),
        &color(c),
        Transform::identity(),
        None,
    );
}
fn pointer(p: &mut Pixmap, x: f32, y: f32) {
    let mut b = PathBuilder::new();
    b.move_to(x, y);
    b.line_to(x + 1., y + 24.);
    b.line_to(x + 7., y + 17.);
    b.line_to(x + 12., y + 26.);
    b.line_to(x + 16., y + 24.);
    b.line_to(x + 11., y + 15.);
    b.line_to(x + 21., y + 15.);
    b.close();
    if let Some(b) = b.finish() {
        p.fill_path(
            &b,
            &color(0x292d39),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        p.stroke_path(
            &b,
            &color(0xffffff),
            &tiny_skia::Stroke {
                width: 1.2,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }
}
fn main() {
    let mut sheet = Pixmap::new(2240, 1520).unwrap();
    sheet.fill(tiny_skia::Color::from_rgba8(223, 216, 207, 255));
    // Thirteen styles plus three secondary phases from launch animations.
    let frames = [
        (0, 7),
        (1, 7),
        (2, 7),
        (3, 12),
        (4, 7),
        (5, 7),
        (6, 7),
        (7, 8),
        (8, 39),
        (9, 20),
        (10, 39),
        (11, 7),
        (12, 7),
        (8, 0),
        (9, 52),
        (10, 11),
    ];
    for (i, (style, count)) in frames.into_iter().enumerate() {
        let i = i as i32;
        let mut panel = Pixmap::new(552, 372).unwrap();
        panel.fill(tiny_skia::Color::from_rgba8(248, 244, 236, 255));
        // Stylized mock desktop content; the art itself is the exact runtime renderer.
        rect(&mut panel, 15., 15., 522., 342., 0xffffff);
        rect(&mut panel, 15., 15., 522., 34., 0xf0e5da);
        for (j, c) in [0xe89d8a, 0xefc682, 0xa9c6a7].iter().enumerate() {
            rect(&mut panel, 28. + j as f32 * 13., 27., 7., 7., *c);
        }
        rect(&mut panel, 36., 68., 142., 13., 0xe4d9ca);
        for j in 0..9 {
            rect(
                &mut panel,
                36.,
                96. + j as f32 * 22.,
                if j % 3 == 0 { 420. } else { 342. },
                5.,
                0xebe8e1,
            );
        }
        let mut m = Motion::default();
        let s = Screen {
            x: 0,
            y: 0,
            w: 552,
            h: 372,
        };
        let options = Options {
            scale: 1.18,
            style,
            ..Options::default()
        };
        let mut input = Input {
            cursor: V::new(
                if i % 3 == 0 {
                    170.
                } else if i % 3 == 1 {
                    390.
                } else {
                    265.
                },
                68.,
            ),
            left: false,
            left_presses: 0,
            right_presses: 0,
        };
        let mut pose = m.update(s, input, options, 0.016);
        for _ in 0..160 {
            pose = m.update(s, input, options, 0.016);
        }
        if count > 0 {
            input.left = true;
            input.left_presses = 1;
            for _ in 0..count {
                pose = m.update(s, input, options, 0.016);
            }
        }
        let mut renderer = art::Renderer::new();
        if let Some((b, pix)) = renderer.draw(&pose, options.style) {
            panel.draw_pixmap(
                b.x,
                b.y,
                pix.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        pointer(&mut panel, input.cursor.x, input.cursor.y);
        sheet.draw_pixmap(
            (i % 4) * 560 + 4,
            (i / 4) * 380 + 4,
            panel.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "preview.png".into());
    sheet.save_png(path).unwrap();
}
