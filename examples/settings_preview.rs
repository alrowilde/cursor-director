#[path = "../src/art.rs"]
mod art;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/previews.rs"]
mod previews;
#[path = "../src/ui_text.rs"]
mod ui_text;
#[path = "../src/ui_packs.rs"]
mod ui_packs;
use ui_packs::UiPacks;
slint::include_modules!();

use slint::platform::{
    software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    Platform, WindowAdapter,
};
use slint::{ComponentHandle, Model, PhysicalSize, Rgb8Pixel};
use std::rc::Rc;
struct PreviewPlatform(Rc<MinimalSoftwareWindow>);
impl Platform for PreviewPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn main() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(PreviewPlatform(window.clone()))).unwrap();
    let ui = Settings::new().unwrap();
    ui.set_languages(UiPacks::languages());
    ui.set_style_index(6);
    ui.set_scale_factor(1.25);
    ui.set_alpha(0.70);
    ui.set_follow_speed(1.50);
    ui.set_reach(0.80);
    ui.set_idle_animation(false);
    ui.set_effect_enabled(false);
    ui.set_start_hidden(false);
    ui.set_autostart(true);
    // Validate every restored language against the exact text shown by the
    // language button, and confirm that refreshing the translated style
    // model does not change the other selections.
    for (i, (_, name)) in UiPacks::LANGUAGES.iter().enumerate() {
        assert_eq!(UiPacks::apply(&ui, i), i);
        assert_eq!(ui.get_language_index(), i as i32);
        assert_eq!(ui.get_selected_language_name().as_str(), *name);
        assert_eq!(ui.get_labels().language, UiPacks::labels(i).language);
        assert_eq!(ui.get_styles().row_data(6).unwrap().name.as_str(), UiPacks::names(i)[6]);
        assert_eq!(ui.get_style_index(), 6);
        assert!((ui.get_scale_factor() - 1.25).abs() < 0.001);
        assert!((ui.get_alpha() - 0.70).abs() < 0.001);
        assert!((ui.get_follow_speed() - 1.50).abs() < 0.001);
        assert!((ui.get_reach() - 0.80).abs() < 0.001);
        assert!(!ui.get_idle_animation() && !ui.get_effect_enabled() && !ui.get_start_hidden());
        assert!(ui.get_autostart());
    }
    assert_eq!(UiPacks::apply(&ui, usize::MAX), UiPacks::DEFAULT);
    assert_eq!(ui.get_selected_language_name().as_str(), UiPacks::LANGUAGES[UiPacks::DEFAULT].1);
    ui.set_style_index(0);
    ui.set_scale_factor(1.0);
    ui.set_alpha(0.90);
    ui.set_follow_speed(1.0);
    ui.set_reach(1.0);
    ui.set_idle_animation(true);
    ui.set_effect_enabled(true);
    ui.set_start_hidden(true);
    ui.set_autostart(false);
    ui.set_app_icon(previews::app_icon());
    ui.set_current_version(env!("CARGO_PKG_VERSION").into());
    ui.set_latest_version(env!("CARGO_PKG_VERSION").into());
    ui.set_version_state(2);
    ui.set_can_hide(true);
    ui.set_status_code(1);
    ui.show().unwrap();
    let (w, h) = (840u32, 850u32);
    ui.window().set_size(PhysicalSize::new(w, h));
    let mut buffer = vec![Rgb8Pixel::default(); (w * h) as usize];
    window.draw_if_needed(|r| {
        r.render(&mut buffer, w as usize);
    });
    ui.set_style_index(1);
    ui.set_reach(0.65);
    ui.set_style_index(10);
    assert!((ui.get_reach() - 0.65).abs() < 0.001);
    ui.set_style_index(1);
    assert!((ui.get_reach() - 0.65).abs() < 0.001);
    window.request_redraw();
    window.draw_if_needed(|r| {
        r.render(&mut buffer, w as usize);
    });
    let mut pix = tiny_skia::Pixmap::new(w, h).unwrap();
    for (p, c) in pix.data_mut().chunks_exact_mut(4).zip(buffer) {
        p.copy_from_slice(&[c.r, c.g, c.b, 255]);
    }
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "settings-preview.png".into());
    pix.save_png(path).unwrap();
}
