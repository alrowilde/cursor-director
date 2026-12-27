use crate::{
    art::Renderer,
    motion::{Input, Motion, Options, Screen, STYLE_COUNT, V},
    StylePreview,
};
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

const NAMES: [&str; STYLE_COUNT as usize] = [
    "Cat paw",
    "Billiards cat",
    "Octopus",
    "Fairy wand",
    "Lollipop",
    "Cotton candy",
    "Steel saw",
    "Toy rifle",
    "Firework",
    "Rocket",
    "Toy cannon",
    "Wooden ruler",
    "Bamboo",
];

pub fn thumbnail(style: i32) -> Pixmap {
    // Preview-only retraction leaves the entire head clear of the render boundary.
    let screen = Screen {
        x: 0,
        y: 0,
        w: 160,
        h: 156,
    };
    let options = Options {
        style,
        scale: 1.5,
        idle: false,
        reach: 0.83,
        ..Options::default()
    };
    let input = Input {
        cursor: V::new(55., 2.),
        left: false,
        left_presses: 0,
        right_presses: 0,
    };
    let mut motion = Motion::default();
    let p = motion.update(screen, input, options, 0.016);
    let mut renderer = Renderer::new();
    let mut result = Pixmap::new(160, 130).expect("small thumbnail");
    if let Some((b, pix)) = renderer.draw(&p, style) {
        let stride = pix.width() as usize * 4;
        let mut rows = pix.data().chunks_exact(stride);
        let visible = |row: &[u8]| row.chunks_exact(4).any(|px| px[3] > 0);
        if let Some(first) = rows.position(visible) {
            let last = pix.data().chunks_exact(stride).rposition(visible).unwrap_or(first);
            let height = (last - first + 1) as i32;
            let padding = 12;
            let available = result.height() as i32 - height;
            let top = if matches!(style, 9 | 10) {
                (available / 2).max(padding)
            } else {
                available.max(padding)
            };
            result.draw_pixmap(
                b.x,
                top - first as i32,
                pix.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    result
}

pub fn app_icon() -> Image {
    let pix = Pixmap::decode_png(include_bytes!("../assets/cursor-director.png"))
        .expect("valid bundled application icon");
    Image::from_rgba8_premultiplied(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        pix.data(), pix.width(), pix.height(),
    ))
}

pub fn model_for(language: usize) -> ModelRc<StylePreview> {
    let data = crate::ui_packs::UiPacks::names(language)
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let pix = thumbnail(i as i32);
            let image =
                Image::from_rgba8_premultiplied(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                    pix.data(),
                    pix.width(),
                    pix.height(),
                ));
            StylePreview {
                name: (*name).into(),
                thumbnail: image,
            }
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(data))
}

pub fn model() -> ModelRc<StylePreview> { model_for(crate::ui_packs::UiPacks::DEFAULT) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_radio_card_has_a_visible_thumbnail() {
        assert_eq!(NAMES.len(), STYLE_COUNT as usize);
        for style in 0..STYLE_COUNT {
            let p = thumbnail(style);
            assert!(
                p.data()[..p.width() as usize * 4 * 12]
                    .chunks_exact(4)
                    .all(|px| px[3] == 0),
                "top padding missing for style {style}"
            );
            assert!(
                p.data().chunks_exact(4).filter(|px| px[3] > 0).count() > 30,
                "empty thumbnail for style {style}"
            );
        }
    }
}
