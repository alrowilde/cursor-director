// Original, purely visual desktop companions. Every item shares the same
// cursor-safe render rectangle and the existing motion state machine.
use super::*;
use std::f32::consts::TAU;

fn outlined(c: &mut Canvas, points: &[V], color: u32, edge: u32, width: f32) {
    if let Some(path) = poly(points) {
        c.fill(&path, color);
        c.stroke(&path, edge, width);
    }
}
fn star(c: &mut Canvas, pos: V, radius: f32, rotation: f32, color: u32, edge: u32) {
    let pts: Vec<_> = (0..10)
        .map(|i| {
            let a = rotation + TAU * i as f32 / 10.;
            let r = if i % 2 == 0 { radius } else { radius * 0.46 };
            pos + V::new(a.cos(), a.sin()) * r
        })
        .collect();
    outlined(c, &pts, color, edge, radius * 0.08);
}
fn oval(c: &mut Canvas, center: V, d: V, n: V, rx: f32, ry: f32, color: u32) {
    let points: Vec<_> = (0..36)
        .map(|i| {
            let angle = TAU * i as f32 / 36.;
            center + n * (rx * angle.cos()) + d * (ry * angle.sin())
        })
        .collect();
    if let Some(path) = poly(&points) {
        c.fill(&path, color);
    }
}
fn mouth(c: &mut Canvas, pos: V, d: V, n: V, radius: f32, rim: u32, dark: u32) {
    oval(c, pos, d, n, radius, radius * 0.43, dark);
    oval(c, pos, d, n, radius * 0.90, radius * 0.39, rim);
    oval(
        c,
        pos + d * radius * 0.04,
        d,
        n,
        radius * 0.64,
        radius * 0.27,
        0x39292e,
    );
    oval(
        c,
        pos + d * radius * 0.12,
        d,
        n,
        radius * 0.48,
        radius * 0.16,
        0x62434a,
    );
}
fn impact_center(p: &Pose) -> (V, f32) {
    let safe = p.cursor.y + p.screen.cursor_gap();
    let avail = (p.screen.bottom() - safe).max(0.);
    let s = p.scale.min(avail / 136.).max(0.05);
    (V::new(p.cursor.x, safe + 65. * s), s)
}
fn comic_explosion(c: &mut Canvas, center: V, s: f32, phase: f32) {
    if !(0. ..=1.).contains(&phase) {
        return;
    }
    let size = (13. + 34. * phase) * s;
    let fade = 1. - phase;
    let points: Vec<_> = (0..24)
        .map(|i| {
            let a = TAU * i as f32 / 24.;
            let r = size * if i % 2 == 0 { 1. } else { 0.62 };
            center + V::new(a.cos(), a.sin()) * r
        })
        .collect();
    if phase < 0.60 {
        outlined(c, &points, 0xffad59, 0xf17d46, 1.6 * s);
        star(c, center, size * 0.60, -TAU / 4., 0xffe38b, 0xfdb95f);
        c.ellipse(center, 6. * s * fade, 6. * s * fade, 0xfff5c7, None);
    }
    for i in 0..8 {
        let angle = TAU * i as f32 / 8.;
        let dir = V::new(angle.cos(), angle.sin());
        let pos = center + dir * ((14. + 45. * phase) * s);
        c.line(
            pos - dir * (8. * s * fade),
            pos,
            if i % 2 == 0 { 0xf2b66e } else { 0xe6a08b },
            2.8 * s * fade.max(0.15),
        );
        if i % 2 == 0 {
            c.ellipse(
                pos,
                3.3 * s * fade + 0.6,
                3.3 * s * fade + 0.6,
                0xf2cfb7,
                None,
            );
        }
    }
}
/// Straight object aimed along the actual hotspot, with a safe vertical gap.
struct Axis {
    head: V,
    base: V,
    d: V,
    n: V,
    length: f32,
}
impl Axis {
    fn new(p: &Pose, gap: f32) -> Option<Self> {
        let delta = p.root - p.cursor;
        let d = delta.unit();
        if d.y < 0.001 {
            return None;
        }
        let dist = (p.screen.cursor_gap() + gap * p.scale) / d.y;
        if delta.length() - dist < 9. {
            return None;
        }
        let head = p.rod_point(p.cursor + d * dist);
        let length = (p.root - head).length();
        if length < 9. {
            return None;
        }
        Some(Self {
            head,
            base: p.root,
            d,
            n: d.normal(),
            length,
        })
    }
    fn contact(p: &Pose, radius: f32, retreat: f32) -> Option<Self> {
        let delta = p.root - p.cursor;
        let d = delta.unit();
        if d.y < 0.001 {
            return None;
        }
        let distance = p.screen.contact_gap() / d.y + (radius + retreat) * p.scale;
        if delta.length() - distance < 9. {
            return None;
        }
        let head = p.rod_point(p.cursor + d * distance);
        let length = (p.root - head).length();
        if length < 9. {
            return None;
        }
        Some(Self {
            head,
            base: p.root,
            d,
            n: d.normal(),
            length,
        })
    }
    fn at(&self, t: f32) -> V {
        self.head.lerp(self.base, t)
    }
    fn local(&self, t: f32, offset: f32) -> V {
        self.at(t) + self.n * offset
    }
    fn move_head(&mut self, by: f32) {
        let by = by.clamp(-self.length * 0.25, self.length * 0.25);
        self.head = self.head + self.d * by;
        self.length -= by;
    }
}
fn rod(c: &mut Canvas, a: &Axis, width: f32, color: u32, edge: u32) {
    c.line(a.base, a.head, edge, width + 2.);
    c.line(a.base, a.head, color, width);
}
fn burst(c: &mut Canvas, center: V, s: f32, phase: f32, colors: &[u32]) {
    if !(0. ..=1.).contains(&phase) {
        return;
    }
    let radius = (10. + 42. * phase) * s;
    for i in 0..12 {
        let angle = TAU * i as f32 / 12.;
        let dir = V::new(angle.cos(), angle.sin());
        let pt = center + dir * radius;
        let color = colors[i % colors.len()];
        c.line(
            pt - dir * (7. * s * (1. - phase)),
            pt,
            color,
            2.2 * s * (1. - phase * 0.75),
        );
        if i % 3 == 0 {
            star(c, pt, 4. * s * (1. - phase * 0.65), angle, color, color);
        }
    }
}

// A fully closed, tapered organic silhouette with a continuous rounded tip.
// Cups are spaced by arc length instead of a fixed count per screen.
pub(super) fn tentacle(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let safe = p.cursor.y + p.screen.contact_gap();
    let available = p.screen.bottom() - safe;
    if available < 8. * s {
        return;
    }
    let end = V::new(
        p.tip.x,
        p.tip.y.min(p.screen.bottom() - 4. * s).max(safe + 5. * s),
    );
    let root = p.root;
    let dy = (root.y - end.y).max(0.);
    let dx = end.x - root.x;
    let c1 = V::new(root.x + dx * 0.15, root.y - dy * 0.39);
    let c2 = V::new(end.x - dx * 0.12, end.y + dy * 0.34);
    let center = |t: f32| {
        let u = 1. - t;
        let q =
            root * (u * u * u) + c1 * (3. * u * u * t) + c2 * (3. * u * t * t) + end * (t * t * t);
        // Curl the last section during an interaction, keeping the aim pinned.
        let curl = (t * std::f32::consts::PI).sin() * t * t * (9. + p.impact * 42.) * s;
        q + V::new(curl, 0.)
    };
    let radius =
        |t: f32| (24. * (1. - t).powf(0.85) + 2.8) * s * (1. + 0.025 * p.breath) / p.stretch;
    let tangent = |t: f32| (center((t + 0.007).min(1.)) - center((t - 0.007).max(0.))).unit();
    let normal = |t: f32| tangent(t).normal();
    let mut outline = Vec::with_capacity(160);
    let mut reverse = Vec::with_capacity(70);
    for i in 0..=72 {
        let t = i as f32 / 72.;
        let q = center(t);
        let n = normal(t) * radius(t);
        outline.push(q + n);
        reverse.push(q - n);
    }
    let end = center(1.);
    let d = tangent(1.);
    let n = d.normal();
    for i in 1..=12 {
        let angle = std::f32::consts::PI * i as f32 / 12.;
        outline.push(end + (n * angle.cos() + d * angle.sin()) * radius(1.));
    }
    outline.extend(reverse.into_iter().rev());
    outlined(c, &outline, 0xb58ad9, 0x60418c, 2.2 * s);
    // A soft highlight stripe stays fully within the silhouette.
    let mut hi = Vec::new();
    let mut hi_back = Vec::new();
    for i in 0..=64 {
        let t = i as f32 / 64.;
        let q = center(t);
        let n = normal(t);
        let r = radius(t);
        hi.push(q - n * r * 0.60);
        hi_back.push(q - n * r * 0.30);
    }
    hi.extend(hi_back.into_iter().rev());
    if let Some(path) = poly(&hi) {
        c.fill(&path, 0xd1aae9);
    }
    // Two staggered rows of suction cups, decreasing smoothly toward the rounded tip.
    let mut last = center(0.);
    let mut distance = 0.;
    for i in 1..=360 {
        let t = i as f32 / 360.;
        let q = center(t);
        distance += (q - last).length();
        last = q;
        let r = radius(t);
        let spacing = (r * 0.85).max(6. * s);
        if distance < spacing || t > 0.985 {
            continue;
        }
        distance = 0.;
        let d = tangent(t);
        let n = d.normal();
        for (offset, shift, size) in [(0.39, 0., 0.31), (-0.13, spacing * 0.40, 0.24)] {
            let pos = q + n * r * offset + d * shift;
            // A darker rim and shaded center make each cup read as a real suction cup.
            oval(c, pos, d, n, r * size, r * size * 0.90, 0x9863b1);
            oval(c, pos, d, n, r * size * 0.78, r * size * 0.68, 0xffd1e3);
            oval(
                c,
                pos + d * r * 0.025,
                d,
                n,
                r * size * 0.43,
                r * size * 0.38,
                0xc487bd,
            );
        }
    }
    if p.impact > 0.3 {
        let q = center(0.94);
        burst(
            c,
            q + V::new(0., 10. * s),
            s * 0.35,
            p.impact * 0.65,
            &[0xe3a4e8, 0xfacdde],
        );
    }
}

pub(super) fn wand(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let Some(a) = Axis::contact(p, 23. * (1. + 0.10 * p.impact), 5. * (1. - p.impact)) else {
        return;
    };
    rod(c, &a, 5.8 * s, 0xb39bff, 0x654c9c);
    c.line(a.at(0.12), a.at(0.85), 0xe5d8ff, 1.6 * s);
    let center = a.head;
    star(
        c,
        center,
        23. * s * (1. + 0.10 * p.impact),
        (-a.d.y).atan2(-a.d.x),
        0xffdf75,
        0xb98036,
    );
    star(
        c,
        center + V::new(-2., -3.) * s,
        10. * s,
        -TAU / 4.,
        0xfff5bb,
        0xffe38a,
    );
    if p.effect >= 0. {
        let safe = p.cursor.y + p.screen.cursor_gap();
        let bs = s.min(((center.y - safe).min(p.screen.bottom() - center.y)).max(0.) / 56.);
        if bs > 0.05 {
            burst(
                c,
                center,
                bs,
                p.effect,
                &[0xf5c45d, 0xfff0b9, 0xb79cf6, 0xf4a6d4],
            );
        }
    }
}

pub(super) fn lollipop(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let Some(a) = Axis::contact(p, 21. * (1. - 0.07 * p.impact), 4. * (1. - p.impact)) else {
        return;
    };
    rod(c, &a, 5. * s, 0xfff3e8, 0xbca590);
    let q = a.head;
    let r = 21. * s * (1. - 0.07 * p.impact);
    c.ellipse(q, r, r, 0xef83aa, Some(2. * s));
    let mut spiral = PathBuilder::new();
    spiral.move_to(q.x, q.y);
    let spin = p.impact * 1.3;
    for i in 1..=110 {
        let t = i as f32 / 110.;
        let angle = t * TAU * 2.4 + spin;
        let pt = q + V::new(angle.cos(), angle.sin()) * (r * t * 0.87);
        spiral.line_to(pt.x, pt.y);
    }
    if let Some(path) = spiral.finish() {
        c.stroke(&path, 0xfff2d5, 4.2 * s);
    }
    c.ellipse(
        q + V::new(-r * 0.42, -r * 0.52),
        r * 0.18,
        r * 0.10,
        0xffcbe0,
        None,
    );
}

pub(super) fn cotton_candy(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let Some(a) = Axis::contact(p, 16. * (1. - 0.12 * p.impact), 4. * (1. - p.impact)) else {
        return;
    };
    rod(c, &a, 4. * s, 0xd9b088, 0x9a7655);
    let q = a.head;
    // Tiny spun-sugar cloud, deliberately far smaller than a real candy floss.
    let w = 14. * s * (1. + p.impact * 0.10 + p.breath * 0.02);
    let h = 13. * s * (1. - p.impact * 0.12);
    for (x, y, rx, ry) in [
        (-0.48, 0.20, 0.65, 0.61),
        (0.47, 0.20, 0.65, 0.61),
        (0., -0.52, 0.72, 0.70),
        (-0.38, -0.27, 0.68, 0.65),
        (0.42, -0.30, 0.65, 0.65),
        (0., 0.25, 0.80, 0.64),
    ] {
        c.ellipse(q + V::new(x * w, y * h), rx * w, ry * h, 0xf4b5d3, None);
    }
    c.ellipse(
        q + V::new(-0.20 * w, -0.34 * h),
        0.58 * w,
        0.43 * h,
        0xffd3e7,
        None,
    );
    c.ellipse(
        q + V::new(-0.37 * w, -0.50 * h),
        0.21 * w,
        0.16 * h,
        0xfff0f7,
        None,
    );
    c.ellipse(
        q + V::new(0.35 * w, 0.31 * h),
        0.43 * w,
        0.26 * h,
        0xeaa0c5,
        None,
    );
}
pub(super) fn saw(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let Some(a) = Axis::contact(p, 2., 7. * (1. - p.impact)) else {
        return;
    };
    let top = a.head;
    let handle = a.at(0.88);
    let mut pts = vec![
        top - a.n * 4. * s,
        handle - a.n * 13. * s,
        handle + a.n * 15. * s,
    ];
    let count = ((a.length * 0.85 / (12. * s)).round() as usize).clamp(6, 65);
    for i in (0..count).rev() {
        let t = i as f32 / count as f32 * 0.88;
        let w = (5. + 10. * t) * s;
        pts.push(a.local(t + 0.88 / count as f32 * 0.6, w + 4. * s));
        pts.push(a.local(t, w));
    }
    outlined(c, &pts, 0xc9d3db, 0x63737f, 1.6 * s);
    c.line(
        a.local(0.08, -2. * s),
        a.local(0.80, -8. * s),
        0xf3f7fa,
        1.5 * s,
    );
    let grip0 = a.at(0.79);
    let grip1 = a.base + a.d * 10. * s;
    c.line(grip0, grip1, 0x593e3a, 26. * s);
    c.line(grip0, grip1, 0xb67e4c, 20. * s);
    c.line(grip0 + a.n * 5. * s, grip1 + a.n * 5. * s, 0xe0ac77, 3. * s);
    if p.impact > 0.25 {
        burst(
            c,
            top + V::new(0., 12. * s),
            s * 0.42,
            p.impact * 0.8,
            &[0xf2d29b, 0xffffff],
        );
    }
}

pub(super) fn vintage_blaster(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let available = (p.root.y - p.cursor.y - p.screen.cursor_gap()).max(0.);
    let gap = (available * 0.41 / s).clamp(23., 145.);
    let Some(mut a) = Axis::new(p, gap) else {
        // Short screen space: retain the silhouette below the hotspot.
        if let Some(b) = Axis::new(p, 42.) {
            rod(c, &b, 8. * s, 0x64747c, 0x35454d);
        }
        return;
    };
    a.move_head(p.impact * 10. * s);
    let head = a.head;
    let stock = a.at(0.73);
    c.line(head, a.at(0.84), 0x34444b, 11. * s);
    c.line(
        head + a.n * 2. * s,
        a.at(0.83) + a.n * 2. * s,
        0x899ca1,
        2. * s,
    );
    let wood = [
        a.local(0.25, -4. * s),
        a.local(0.78, -9. * s),
        a.local(0.95, -18. * s),
        a.base - a.n * 18. * s,
        a.base + a.n * 10. * s,
        a.local(0.72, 13. * s),
        a.local(0.25, 7. * s),
    ];
    outlined(c, &wood, 0xa96b43, 0x68442f, 2. * s);
    c.line(stock, a.base, 0xd4a179, 3. * s);
    c.line(a.at(0.48), a.at(0.68), 0x52656e, 15. * s);
    c.line(a.at(0.48), a.at(0.68), 0x93a2a7, 7. * s);
    // Exaggerated, decorative vintage bolt silhouette and recoil motion.
    let bolt = a.at(0.61) + a.d * (p.impact * 8. * s);
    c.line(bolt, bolt + a.n * 13. * s, 0x43555b, 4. * s);
    c.ellipse(bolt + a.n * 13. * s, 4.5 * s, 4.5 * s, 0x53686e, None);
    if p.effect >= 0. && p.effect < 0.52 {
        let t = (p.effect / 0.52).clamp(0., 1.);
        // Visual-only pellet expires at the selected travel fraction.
        if let Some(shot) = crate::motion::projectile_position(head, p.cursor, t, p.shot_reach) {
            c.line(shot + a.d * (15. * s), shot, 0xf8cf75, 3. * s);
            c.ellipse(shot, 3.2 * s, 3.2 * s, 0xf4d282, None);
        }
        if t < 0.18 {
            star(c, head, 15. * s * (1. - t / 0.18), 0.2, 0xffe09b, 0xe6a54e);
        }
    }
}

pub(super) fn firework(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let Some(a) = Axis::contact(p, 6., 3. * (1. - p.impact)) else {
        return;
    };
    let tip = a.head;
    let bottom_limit = p.screen.bottom() - (13. * s * a.n.y.abs() + 4. * s * a.d.y.abs() + 4.);
    let max_t = ((bottom_limit - tip.y) / (a.base.y - tip.y).max(1.)).clamp(0., 0.72);
    if max_t < 0.05 {
        return;
    }
    let tail = a.at(max_t);
    let tube_point = |t: f32| tip.lerp(tail, t);
    let r = 13. * s;
    // Paper-wrapped cylindrical tube with a separate, narrow wooden guide stick.
    c.line(a.base, tail, 0x9f7954, 6. * s);
    c.line(a.base, tail, 0xd9b483, 3.4 * s);
    let body = [tip - a.n * r, tail - a.n * r, tail + a.n * r, tip + a.n * r];
    outlined(c, &body, 0xd94043, 0x862f35, 2. * s);
    if let Some(path) = poly(&[
        tip + a.n * r * 0.45,
        tail + a.n * r * 0.45,
        tail + a.n * r,
        tip + a.n * r,
    ]) {
        c.fill(&path, 0xb42b35);
    }
    c.line(
        tip - a.n * r * 0.67,
        tail - a.n * r * 0.67,
        0xf77766,
        2.1 * s,
    );
    // Distinct gold collar, exposed dark hollow mouth, and crimped bottom.
    for t in [0.045, 0.14, 0.86, 0.96] {
        let q = tube_point(t);
        c.line(q - a.n * r, q + a.n * r, 0xffce68, 3.7 * s);
        c.line(
            q - a.n * r * 0.90 + a.d * 1.9 * s,
            q + a.n * r * 0.90 + a.d * 1.9 * s,
            0xc08a3a,
            0.9 * s,
        );
    }
    oval(c, tail, a.d, a.n, r, 3.7 * s, 0xa92e35);
    mouth(c, tip, a.d, a.n, r, 0xf6cb70, 0x6e3034);
    for t in [0.31, 0.51, 0.70] {
        let q = tube_point(t);
        star(c, q, 7. * s, TAU / 10., 0xffdc84, 0xfbb953);
        c.ellipse(q + a.n * 8.5 * s, 1.2 * s, 1.2 * s, 0xfbd783, None);
    }
    if p.effect >= 0. && p.effect < 0.44 {
        let t = p.effect / 0.44;
        let target = p.cursor;
        let shot = tip.lerp(target, t);
        c.line(shot + a.d * 23. * s, shot, 0xffa34a, 4. * s);
        c.ellipse(shot, 4. * s, 4. * s, 0xffe79c, None);
        if t < 0.20 {
            star(
                c,
                tip - a.d * 5. * s,
                10. * s * (1. - t / 0.20),
                0.2,
                0xffd67f,
                0xf2ab46,
            );
        }
        for i in 0..3 {
            let q = shot
                + a.d * ((i + 1) as f32 * 9. * s)
                + a.n * (if i % 2 == 0 { 4. } else { -4. }) * s;
            c.ellipse(q, 1.7 * s, 1.7 * s, 0xfeb86b, None);
        }
    } else if p.effect >= 0.44 {
        let (center, bs) = impact_center(p);
        burst(
            c,
            center,
            bs,
            (p.effect - 0.44) / 0.56,
            &[0xffc74d, 0xff6f82, 0x85d7f4, 0xd1a3f8, 0x81d89b],
        );
    }
}

fn rocket_body(c: &mut Canvas, pos: V, axis: V, s: f32, flame: f32) {
    let n = axis.normal();
    let q = |x: f32, y: f32| pos + n * x * s + axis * y * s;
    // Rounded silver capsule, pointed red nose, red fins and blue porthole.
    outlined(
        c,
        &[
            q(-9., -24.),
            q(-10., 20.),
            q(-8., 31.),
            q(8., 31.),
            q(10., 20.),
            q(9., -24.),
        ],
        0xf6f3e9,
        0x64717e,
        1.6 * s,
    );
    outlined(
        c,
        &[
            q(-8., -24.),
            q(-7., -34.),
            q(0., -48.),
            q(7., -34.),
            q(8., -24.),
        ],
        0xe56a68,
        0xa94c55,
        1.6 * s,
    );
    outlined(
        c,
        &[q(-9., 9.), q(-20., 29.), q(-19., 39.), q(-7., 30.)],
        0xe56a68,
        0xa94c55,
        1.6 * s,
    );
    outlined(
        c,
        &[q(9., 9.), q(20., 29.), q(19., 39.), q(7., 30.)],
        0xe56a68,
        0xa94c55,
        1.6 * s,
    );
    oval(c, q(0., -9.), axis, n, 7.8 * s, 9.6 * s, 0x687c91);
    oval(c, q(0., -9.), axis, n, 5.8 * s, 7.3 * s, 0x87cbe9);
    oval(c, q(-1.8, -11.), axis, n, 2.3 * s, 2.8 * s, 0xd9f1fa);
    c.line(q(-5., 5.), q(-5., 23.), 0xffffff, 1.7 * s);
    outlined(
        c,
        &[q(-6.5, 28.), q(6.5, 28.), q(7., 35.), q(-7., 35.)],
        0x788895,
        0x505c67,
        1.2 * s,
    );
    if flame > 0. {
        let f = flame.clamp(0., 1.);
        // Original stylized exhaust, no engine or real-world specifications.
        outlined(
            c,
            &[
                q(-6., 35.),
                q(6., 35.),
                q(8., 43.),
                q(0., 48. + 29. * f),
                q(-8., 43.),
            ],
            0xffaa54,
            0xe87a43,
            1.3 * s,
        );
        if let Some(path) = poly(&[q(-3., 36.), q(3., 36.), q(0., 44. + 16. * f)]) {
            c.fill(&path, 0xffefac);
        }
    }
}
pub(super) fn rocket(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let delta = p.root - p.cursor;
    let axis = delta.unit();
    if axis.y < 0.001 {
        return;
    }
    let safe = p.cursor.y + p.screen.cursor_gap();
    let vertical = (p.screen.bottom() - safe).max(0.);
    if vertical < 14. * s {
        return;
    }
    // Fit the entire rocket silhouette (including fins and the initial exhaust)
    // between the cursor clearance and the work-area bottom.
    let pad = 5.0_f32.min(vertical * 0.10);
    let top_extent = 48. * axis.y + 20. * axis.x.abs();
    let bottom_extent = 79. * axis.y + 20. * axis.x.abs();
    let rs = s.min((vertical - 2. * pad) / (top_extent + bottom_extent + 1.).max(1.));
    if rs < 0.08 {
        return;
    }
    let min_y = safe + pad + top_extent * rs;
    let rest_y = p.screen.bottom() - pad - bottom_extent * rs;
    let min_dist = (min_y - p.cursor.y) / axis.y;
    let resting_dist = (rest_y - p.cursor.y) / axis.y;
    let rest = p.cursor + axis * resting_dist;
    if p.effect < 0. {
        rocket_body(c, rest, axis, rs, 0.);
    } else if p.effect < 0.60 {
        let t = (p.effect / 0.60).clamp(0., 1.);
        let dist = resting_dist + (min_dist - resting_dist) * (t * t);
        let pos = p.cursor + axis * dist;
        rocket_body(c, pos, axis, rs, 0.45 + 0.55 * (t * 18.).sin().abs());
        for i in 0..5 {
            let q = pos
                + axis * ((70. + i as f32 * 14.) * rs)
                + axis.normal() * ((i as f32 * 1.8).sin() * 5. * rs);
            c.ellipse(
                q,
                (3.5 + i as f32 * 1.1) * rs,
                (3. + i as f32) * rs,
                0xe5d8cf,
                None,
            );
        }
    } else {
        let (q, bs) = impact_center(p);
        comic_explosion(c, q, bs, (p.effect - 0.60) / 0.40);
    }
}

pub(super) fn cannon(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let delta = p.root - p.cursor;
    let d = delta.unit();
    let n = d.normal();
    if d.y < 0.001 {
        return;
    }
    let safe = p.cursor.y + p.screen.cursor_gap();
    let usable = (p.screen.bottom() - safe).max(0.);
    if usable < 10. * s {
        return;
    }
    let pad = 5.0_f32.min(usable * 0.10);
    let cs = s.min((usable - 2. * pad) / 125.);
    if cs < 0.08 {
        return;
    }
    let mount_y = p.screen.bottom() - pad - 39. * cs;
    let mount_dist = (mount_y - p.cursor.y) / d.y;
    let mount = p.cursor + d * mount_dist;
    let clearance_y = safe + pad + 20. * cs;
    let clear = (clearance_y - p.cursor.y) / d.y;
    let barrel_length = (mount_dist - clear).min(100. * cs);
    if barrel_length < 8. * cs {
        return;
    }
    let nozzle = mount - d * (barrel_length - p.impact * 7. * cs);
    // Small wooden cartoon gun carriage and two wheels.
    let base = mount + V::new(0., 15. * cs);
    outlined(
        c,
        &[
            base + V::new(-29., -9.) * cs,
            base + V::new(29., -9.) * cs,
            base + V::new(24., 9.) * cs,
            base + V::new(-24., 9.) * cs,
        ],
        0xb47a4f,
        0x795339,
        1.8 * cs,
    );
    for x in [-23., 23.] {
        let q = base + V::new(x, 9.) * cs;
        c.ellipse(q, 13. * cs, 13. * cs, 0x70524a, Some(1.5 * cs));
        c.ellipse(q, 9. * cs, 9. * cs, 0xc19060, None);
        for i in 0..6 {
            let a = TAU * i as f32 / 6.;
            c.line(
                q,
                q + V::new(a.cos(), a.sin()) * 8. * cs,
                0x805943,
                1.3 * cs,
            );
        }
        c.ellipse(q, 3. * cs, 3. * cs, 0xe0b884, None);
    }
    // Solid, flared, visibly hollow cartoon cannon barrel.
    let r = 14. * cs;
    outlined(
        c,
        &[
            nozzle - n * r,
            nozzle + n * r,
            mount + n * 18. * cs,
            mount - n * 18. * cs,
        ],
        0x687c8c,
        0x364653,
        2.2 * cs,
    );
    c.line(
        nozzle - n * 8. * cs,
        mount - n * 12. * cs,
        0xa9bdca,
        3. * cs,
    );
    for t in [0.13, 0.80] {
        let q = nozzle.lerp(mount, t);
        c.line(
            q - n * (r + 2. * cs),
            q + n * (r + 2. * cs),
            0xcfa76b,
            4. * cs,
        );
    }
    mouth(c, nozzle, d, n, r + 2. * cs, 0xc4a46e, 0x38444e);
    c.ellipse(mount, 7. * cs, 7. * cs, 0x8e9ca5, None);
    if p.effect >= 0. && p.effect < 0.46 {
        let t = p.effect / 0.46;
        let q = nozzle.lerp(p.cursor, t);
        c.line(q + d * 18. * cs, q, 0xecc27d, 3. * cs);
        c.ellipse(q, 7. * cs, 7. * cs, 0x46505c, Some(1.4 * cs));
        c.ellipse(
            q - n * 2. * cs - d * 2. * cs,
            2.2 * cs,
            2.2 * cs,
            0xa9b4c0,
            None,
        );
        if t < 0.20 {
            star(
                c,
                nozzle - d * 6. * cs,
                20. * cs * (1. - t / 0.20),
                0.1,
                0xffd278,
                0xf3a657,
            );
        }
    } else if p.effect >= 0.46 {
        let (q, bs) = impact_center(p);
        comic_explosion(c, q, bs, (p.effect - 0.46) / 0.54);
    }
}

pub(super) fn ruler(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let Some(a) = Axis::contact(p, 2., 6. * (1. - p.impact)) else {
        return;
    };
    let w = 12.5 * s;
    outlined(
        c,
        &[
            a.head - a.n * w,
            a.head + a.n * w,
            a.base + a.n * w,
            a.base - a.n * w,
        ],
        0xe9bf80,
        0x9a6a44,
        1.8 * s,
    );
    c.line(
        a.head - a.n * w * 0.64,
        a.base - a.n * w * 0.64,
        0xf9daa1,
        2.4 * s,
    );
    c.line(
        a.head + a.n * w * 0.85,
        a.base + a.n * w * 0.85,
        0xc89556,
        1.6 * s,
    );
    let count = (a.length / (11. * s)).floor().clamp(1., 130.) as usize;
    for i in 1..=count {
        let t = i as f32 / (count + 1) as f32;
        let q = a.local(t, w * 0.94);
        let mark = if i % 5 == 0 {
            13.
        } else if i % 2 == 0 {
            8.
        } else {
            5.
        };
        c.line(q, q - a.n * mark * s, 0xa6794b, 1.2 * s);
    }
    if p.impact > 0.18 {
        spark(c, p);
    }
}

pub(super) fn bamboo(c: &mut Canvas, p: &Pose) {
    let s = p.scale;
    let safe = p.cursor.y + p.screen.contact_gap();
    if p.screen.bottom() - safe < 12. * s {
        return;
    }
    let end = V::new(
        p.tip.x,
        p.tip.y.max(safe + 4. * s).min(p.screen.bottom() - 3. * s),
    );
    let root = p.root;
    let c1 = root.lerp(end, 0.31) + V::new(p.impact * 14. * s, 0.);
    let c2 = root.lerp(end, 0.68) + V::new(p.impact * 24. * s, 0.);
    let at = |t: f32| {
        let u = 1. - t;
        root * (u * u * u) + c1 * (3. * u * u * t) + c2 * (3. * u * t * t) + end * (t * t * t)
    };
    let dir = |t: f32| (at((t + 0.01).min(1.)) - at((t - 0.01).max(0.))).unit();
    let r = |t: f32| (10. - 3. * t) * s;
    let mut left = Vec::new();
    let mut right = Vec::new();
    for i in 0..=64 {
        let t = i as f32 / 64.;
        let q = at(t);
        let n = dir(t).normal();
        left.push(q + n * r(t));
        right.push(q - n * r(t));
    }
    left.extend(right.into_iter().rev());
    outlined(c, &left, 0x80b85d, 0x48764b, 1.8 * s);
    let mut hi = PathBuilder::new();
    let q = at(0.) - dir(0.).normal() * r(0.) * 0.45;
    hi.move_to(q.x, q.y);
    for i in 1..=64 {
        let t = i as f32 / 64.;
        let q = at(t) - dir(t).normal() * r(t) * 0.45;
        hi.line_to(q.x, q.y);
    }
    if let Some(path) = hi.finish() {
        c.stroke(&path, 0xb1d98b, 2.7 * s);
    }
    let count = ((root - end).length() / (72. * s)).round().clamp(2., 24.) as usize;
    for i in 1..=count {
        let t = i as f32 / (count + 1) as f32;
        let q = at(t);
        let d = dir(t);
        let n = d.normal();
        oval(c, q, d, n, r(t) + 2. * s, 3. * s, 0x477d47);
        oval(c, q - d * s, d, n, r(t) + 1.0 * s, 1.5 * s, 0xa3c77a);
    }
    for (t, side) in [(0.73, 1.), (0.86, -1.), (0.92, 1.)] {
        let q = at(t);
        let d = dir(t);
        let n = d.normal() * side;
        let tip = q + n * 29. * s + d * 13. * s;
        let leaf = [
            q,
            q + n * 13. * s + d * 3. * s,
            tip,
            q + n * 15. * s - d * 7. * s,
        ];
        outlined(
            c,
            &leaf,
            if side > 0. { 0x6caa58 } else { 0x8bc36a },
            0x477d47,
            0.9 * s,
        );
        c.line(q, tip, 0x63934f, 0.8 * s);
    }
    oval(c, end, dir(1.), dir(1.).normal(), r(1.), 2.8 * s, 0xe4d6a1);
}
