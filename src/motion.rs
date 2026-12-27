use std::ops::{Add, Mul, Sub};
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V {
    pub x: f32,
    pub y: f32,
}
impl V {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }
    pub fn unit(self) -> Self {
        self * (1.0 / self.length().max(0.001))
    }
    pub fn normal(self) -> Self {
        Self::new(-self.y, self.x)
    }
    pub fn lerp(self, b: Self, t: f32) -> Self {
        self + (b - self) * t
    }
}
impl Add for V {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        Self::new(self.x + r.x, self.y + r.y)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        Self::new(self.x - r.x, self.y - r.y)
    }
}
impl Mul<f32> for V {
    type Output = Self;
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
/// The active monitor working rectangle, excluding reserved taskbars.
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Screen {
    pub fn anchor(self, n: f32) -> f32 {
        self.x as f32 + self.w as f32 * n.clamp(0.25, 0.75)
    }
    pub fn bottom(self) -> f32 {
        (self.y + self.h) as f32
    }
    pub fn contains(self, p: V) -> bool {
        p.x >= self.x as f32
            && p.x < (self.x + self.w) as f32
            && p.y >= self.y as f32
            && p.y < (self.y + self.h) as f32
    }
    pub fn contact_gap(self) -> f32 {
        1.
    }
    pub fn cursor_gap(self) -> f32 {
        (26. * self.h as f32 / 1080.).clamp(26., 42.)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub enabled: bool,
    pub style: i32,
    pub scale: f32,
    pub opacity: f32,
    pub follow_speed: f32,
    pub reach: f32,
    pub idle: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: true,
            style: 0,
            scale: 1.,
            opacity: 0.90,
            follow_speed: 1.,
            reach: 1.,
            idle: true,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Follow,
    Press,
    Drag,
    Release,
    Idle,
    RightTap,
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub cursor: V,
    pub left: bool,
    pub left_presses: u64,
    pub right_presses: u64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub screen: Screen,
    pub cursor: V,
    pub root: V,
    pub tip: V,
    pub c1: V,
    pub c2: V,
    pub scale: f32,
    pub action: Action,
    pub impact: f32,
    pub stretch: f32,
    pub breath: f32,
    pub effect: f32,
    pub rod_reach: f32,
    pub shot_reach: f32,
}
/// Interpolate the visible extension, using the intersection with the work-area
/// bottom rather than the hidden part of the root.
fn reach_point(root: V, full: V, screen: Screen, fraction: f32) -> V {
    let fraction = fraction.clamp(0., 1.);
    if fraction >= 1. {
        return full;
    }
    let dy = root.y - full.y;
    if dy <= 0.001 {
        return full;
    }
    let bottom = root.lerp(full, ((root.y - screen.bottom()) / dy).clamp(0., 1.));
    bottom.lerp(full, fraction)
}
impl Pose {
    pub fn rod_point(&self, full: V) -> V {
        reach_point(self.root, full, self.screen, self.rod_reach)
    }
}
/// Virtual pellet: keep the previous speed, but terminate its on-screen
/// animation at the selected fraction of the muzzle-to-cursor distance.
pub fn projectile_position(origin: V, target: V, progress: f32, range: f32) -> Option<V> {
    let range = range.clamp(0., 1.);
    if progress < 0. || progress >= range {
        return None;
    }
    Some(origin.lerp(target, progress))
}
pub const STYLE_COUNT: i32 = 13;
fn effect_duration(style: i32) -> f32 {
    match style {
        3 | 7 => 0.72,
        8 => 0.90,
        9 => 1.05,
        10 => 0.94,
        _ => 0.,
    }
}
pub struct Motion {
    screen: Option<Screen>,
    cursor: V,
    anchor: f32,
    stationary: f32,
    press_pos: V,
    held: f32,
    was_left: bool,
    drag: bool,
    release: f32,
    strike: f32,
    right: f32,
    effect_left: f32,
    effect_style: i32,
    left_count: u64,
    right_count: u64,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            screen: None,
            cursor: V::default(),
            anchor: 0.5,
            stationary: 0.,
            press_pos: V::default(),
            held: 0.,
            was_left: false,
            drag: false,
            release: 0.,
            strike: 0.,
            right: 0.,
            effect_left: 0.,
            effect_style: -1,
            left_count: 0,
            right_count: 0,
        }
    }
}
fn ease(dt: f32, rate: f32) -> f32 {
    1. - (-dt * rate).exp()
}
impl Motion {
    pub fn sync_buttons(&mut self, left: bool, left_count: u64, right_count: u64) {
        self.was_left = left;
        self.left_count = left_count;
        self.right_count = right_count;
        self.drag = false;
        self.strike = 0.;
        self.effect_left = 0.;
    }
    pub fn update(&mut self, s: Screen, input: Input, opt: Options, dt: f32) -> Pose {
        let dt = dt.clamp(0.001, 0.1);
        let p = input.cursor;
        // Compress the cursor's full horizontal range into the middle half of
        // the active screen. A move to the right always pulls the root right.
        let normalized = ((p.x - s.x as f32) / s.w.max(1) as f32).clamp(0., 1.);
        let target = 0.25 + normalized * 0.5;
        if self.screen != Some(s) {
            self.screen = Some(s);
            self.cursor = p;
            self.anchor = target;
            self.stationary = 0.22;
            self.press_pos = p;
        }
        let moved = p != self.cursor;
        self.stationary = if moved { 0. } else { self.stationary + dt };
        self.cursor = p;
        // No autonomous wandering. Allow only a short inertial settling window
        // after a real mouse movement, then freeze the root exactly.
        if moved || self.stationary <= 0.22 {
            self.anchor += (target - self.anchor) * ease(dt, 14. * opt.follow_speed.clamp(0.5, 2.));
            self.anchor = self.anchor.clamp(0.25, 0.75);
        }
        if self.effect_style != opt.style {
            self.effect_style = opt.style;
            self.effect_left = 0.;
        }
        let pressed = input.left_presses != self.left_count || (input.left && !self.was_left);
        let right = input.right_presses != self.right_count;
        self.left_count = input.left_presses;
        self.right_count = input.right_presses;
        if pressed {
            self.held = 0.;
            self.press_pos = p;
            self.drag = false;
            self.strike = 0.24;
            self.release = 0.;
            self.effect_left = effect_duration(opt.style);
        }
        if right {
            self.right = 0.30;
        }
        if input.left {
            self.held += dt;
            if (p - self.press_pos).length() > 7.0 * opt.scale {
                self.drag = true;
            }
        }
        if !input.left && self.was_left {
            self.release = 0.22;
            if self.drag && opt.style == 1 {
                self.strike = 0.24;
            }
        }
        if !input.left {
            self.drag = false;
        }
        self.was_left = input.left;
        self.strike = (self.strike - dt).max(0.);
        self.release = (self.release - dt).max(0.);
        self.right = (self.right - dt).max(0.);
        self.effect_left = (self.effect_left - dt).max(0.);
        let effect = if self.effect_left > 0. {
            1. - self.effect_left / effect_duration(opt.style).max(0.001)
        } else {
            -1.
        };
        let action = if self.drag {
            Action::Drag
        } else if self.strike > 0. || input.left {
            Action::Press
        } else if self.release > 0. {
            Action::Release
        } else if self.right > 0. {
            Action::RightTap
        } else if self.stationary > 2.0 && opt.idle {
            Action::Idle
        } else {
            Action::Follow
        };
        let strike_impact = if self.strike > 0. {
            (std::f32::consts::PI * (1. - self.strike / 0.24))
                .sin()
                .max(0.)
        } else {
            0.
        };
        let right_impact = if self.right > 0. {
            (std::f32::consts::PI * (1. - self.right / 0.30))
                .sin()
                .max(0.)
                * 0.7
        } else {
            0.
        };
        let impact = strike_impact.max(right_impact);
        let scale = opt.scale.clamp(0.6, 1.5) * (s.h as f32 / 1080.).clamp(0.8, 1.55);
        // Breathing changes the silhouette, never its anchoring or aim.
        let breath = if opt.idle && matches!(opt.style, 0 | 2 | 5) && action == Action::Idle {
            (1. - ((self.stationary - 2.) * std::f32::consts::TAU / 4.).cos()) * 0.5
        } else {
            0.
        };
        let stretch = if action == Action::Drag {
            1.12
        } else if action == Action::Press {
            1. - impact * 0.17
        } else {
            1.
        };
        let root = V::new(s.anchor(self.anchor), s.bottom() + 22. * scale);
        // Organic heads use their own physical radius instead of a global cursor margin.
        let head_clearance = match opt.style {
            0 => (29. - 4. * impact) * scale,
            2 => (4. + 4. * (1. - impact)) * scale,
            12 => (5. + 4. * (1. - impact)) * scale,
            _ => 0.,
        };
        let full_tip = V::new(p.x, p.y + s.contact_gap() + head_clearance);
        let reach = opt.reach.clamp(0., 1.);
        let rod_reach = if matches!(opt.style, 7 | 9 | 10) {
            1.
        } else {
            reach
        };
        let shot_reach = if opt.style == 7 { reach } else { 1. };
        let tip = reach_point(root, full_tip, s, rod_reach);
        let dy = (root.y - tip.y).max(0.);
        let dx = tip.x - root.x;
        let c1 = V::new(root.x + dx * 0.12, root.y - dy * 0.39);
        let c2 = V::new(tip.x - dx * 0.12, tip.y + dy * 0.34);
        Pose {
            screen: s,
            cursor: p,
            root,
            tip,
            c1,
            c2,
            scale,
            action,
            impact,
            stretch,
            breath,
            effect,
            rod_reach,
            shot_reach,
        }
    }
}
/// Debounce transient CURSOR_SHOWING changes without imposing any delay on movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorFrame {
    Draw,
    Hold,
    Hide,
}

#[derive(Default)]
pub struct CursorVisibility {
    active: bool,
    missing: Option<f32>,
    recovered: f32,
}
impl CursorVisibility {
    pub fn update(&mut self, enabled: bool, available: bool, dt: f32) -> CursorFrame {
        if !enabled {
            *self = Self::default();
            return CursorFrame::Hide;
        }
        let dt = dt.max(0.);
        if available {
            self.missing = None;
            if self.active {
                return CursorFrame::Draw;
            }
            self.recovered += dt;
            if self.recovered >= 0.045 {
                self.active = true;
                return CursorFrame::Draw;
            }
            return CursorFrame::Hide;
        }
        self.recovered = 0.;
        if self.active {
            let elapsed = self.missing.map_or(0., |v| v + dt);
            self.missing = Some(elapsed);
            if elapsed < 1.0 {
                return CursorFrame::Hold;
            }
        }
        self.active = false;
        CursorFrame::Hide
    }
}
pub fn bezier(p: &Pose, t: f32) -> V {
    let u = 1. - t;
    p.root * (u * u * u) + p.c1 * (3. * u * u * t) + p.c2 * (3. * u * t * t) + p.tip * (t * t * t)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn inp(x: f32, y: f32, left: bool, n: u64) -> Input {
        Input {
            cursor: V::new(x, y),
            left,
            left_presses: n,
            right_presses: 0,
        }
    }
    #[test]
    fn extension_percentage_is_measured_from_visible_bottom() {
        let s = Screen {
            x: 0,
            y: 0,
            w: 1280,
            h: 672,
        };
        let input = inp(300., 130., false, 0);
        let full = Motion::default().update(s, input, Options::default(), 0.016);
        let half = Motion::default().update(
            s,
            input,
            Options {
                reach: 0.5,
                ..Options::default()
            },
            0.016,
        );
        assert_eq!(full.root, half.root);
        assert!(((s.bottom() - half.tip.y) - (s.bottom() - full.tip.y) * 0.5).abs() < 0.01);
        assert_eq!(full.tip.x, input.cursor.x);
        assert_eq!(half.rod_reach, 0.5);
    }
    #[test]
    fn projectile_range_stops_at_fraction_without_changing_speed() {
        let a = V::new(100., 500.);
        let b = V::new(300., 100.);
        assert_eq!(projectile_position(a, b, 0.25, 0.5), Some(a.lerp(b, 0.25)));
        assert_eq!(projectile_position(a, b, 0.5, 0.5), None);
        assert_eq!(projectile_position(a, b, 0.9, 1.), Some(a.lerp(b, 0.9)));
        assert_eq!(projectile_position(a, b, 1., 1.), None);
        assert_eq!(projectile_position(a, b, 0., 0.), None);
    }
    #[test]
    fn stationary_cursor_never_moves_root_or_aim() {
        let mut m = Motion::default();
        let s = Screen {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let o = Options::default();
        let first = m.update(s, inp(-900., 300., false, 0), o, 1. / 60.);
        for _ in 0..1800 {
            let p = m.update(s, inp(-900., 300., false, 0), o, 1. / 60.);
            assert_eq!(p.root, first.root);
            assert_eq!(p.tip, first.tip);
            assert_eq!(p.c1, first.c1);
            assert_eq!(p.c2, first.c2);
        }
    }
    #[test]
    fn anchor_follows_mouse_same_direction_then_freezes() {
        let mut m = Motion::default();
        let s = Screen {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let o = Options::default();
        let mut prev = m.update(s, inp(-1850., 300., false, 0), o, 1. / 60.).root.x;
        for i in 1..=50 {
            let p = m.update(s, inp(-1850. + i as f32 * 34., 300., false, 0), o, 1. / 60.);
            assert!(p.root.x >= prev && p.root.x <= s.anchor(0.75));
            prev = p.root.x;
        }
        let mut locked = prev;
        for _ in 0..20 {
            let p = m.update(s, inp(-150., 300., false, 0), o, 1. / 60.);
            assert!(p.root.x >= locked);
            locked = p.root.x;
        }
        for _ in 0..300 {
            assert_eq!(
                m.update(s, inp(-150., 300., false, 0), o, 1. / 60.).root.x,
                locked
            );
        }
        let moved = m.update(s, inp(-1000., 300., false, 0), o, 1. / 60.);
        assert!(moved.root.x < locked);
        assert!(moved.root.x >= s.anchor(0.25));
    }
    #[test]
    fn cursor_visibility_debounces_brief_dropouts() {
        let mut v = CursorVisibility::default();
        assert_eq!(v.update(true, true, 0.05), CursorFrame::Draw);
        for _ in 0..10 {
            assert_eq!(v.update(true, false, 0.016), CursorFrame::Hold);
        }
        assert_eq!(v.update(true, true, 0.016), CursorFrame::Draw);
        assert_eq!(v.update(true, false, 0.50), CursorFrame::Hold);
        assert_eq!(v.update(true, true, 0.016), CursorFrame::Draw);
        assert_eq!(v.update(true, false, 0.90), CursorFrame::Hold);
        for _ in 0..9 {
            assert_eq!(v.update(true, false, 0.1), CursorFrame::Hold);
        }
        assert_eq!(v.update(true, false, 0.11), CursorFrame::Hide);
        assert_eq!(v.update(true, true, 0.016), CursorFrame::Hide);
        assert_eq!(v.update(true, true, 0.016), CursorFrame::Hide);
        assert_eq!(v.update(true, true, 0.016), CursorFrame::Draw);
        assert_eq!(v.update(false, true, 0.016), CursorFrame::Hide);
    }
    #[test]
    fn timed_particles_expire_and_do_not_repeat_on_hold() {
        let s = Screen {
            x: 0,
            y: 0,
            w: 1280,
            h: 720,
        };
        for style in [3, 7, 8, 9, 10] {
            let mut m = Motion::default();
            let o = Options {
                style,
                ..Options::default()
            };
            assert!(m.update(s, inp(600., 200., false, 0), o, 0.016).effect < 0.);
            let mut p = m.update(s, inp(600., 200., true, 1), o, 0.016);
            assert!(p.effect >= 0.);
            for _ in 0..80 {
                p = m.update(s, inp(600., 200., true, 1), o, 0.016);
            }
            assert!(p.effect < 0.);
            assert!(m.update(s, inp(600., 200., false, 2), o, 0.016).effect >= 0.);
        }
    }
    #[test]
    fn press_drag_release_and_idle() {
        let mut m = Motion::default();
        let s = Screen {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let o = Options::default();
        assert_eq!(
            m.update(s, inp(400., 100., false, 0), o, 0.016).action,
            Action::Follow
        );
        assert_eq!(
            m.update(s, inp(400., 100., true, 1), o, 0.016).action,
            Action::Press
        );
        assert_eq!(
            m.update(s, inp(440., 120., true, 1), o, 0.016).action,
            Action::Drag
        );
        assert_eq!(
            m.update(s, inp(440., 120., false, 1), o, 0.016).action,
            Action::Press
        );
        let mut p = m.update(s, inp(440., 120., false, 1), o, 0.1);
        for _ in 0..30 {
            p = m.update(s, inp(440., 120., false, 1), o, 0.1);
        }
        assert_eq!(p.action, Action::Idle);
    }
    #[test]
    fn fast_tap_even_when_released() {
        let mut m = Motion::default();
        let s = Screen {
            x: 0,
            y: 0,
            w: 800,
            h: 600,
        };
        assert_eq!(
            m.update(s, inp(400., 100., false, 1), Options::default(), 0.016)
                .action,
            Action::Press
        );
    }
}
