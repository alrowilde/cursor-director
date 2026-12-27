use crate::motion::{Options, STYLE_COUNT};
use std::{fs, io::{self, Read}, path::PathBuf};

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub options: Options,
    pub start_hidden: bool,
    pub language: usize,
}
impl Default for Config {
    fn default() -> Self { Self { options: Options::default(), start_hidden: true, language: crate::ui_packs::UiPacks::DEFAULT } }
}

fn directory() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .unwrap_or_else(std::env::temp_dir)
        .join("cursor-director")
}
fn percent(value: u32, min: u32, max: u32) -> f32 {
    (((value.clamp(min, max) + 2) / 5 * 5).clamp(min, max)) as f32 / 100.
}
impl Config {
    fn parse(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            if key.trim() == "language" { c.language = crate::ui_packs::UiPacks::index(value.trim()); continue; }
            let Ok(n) = value.trim().parse::<u32>() else { continue };
            match key.trim() {
                "enabled" => c.options.enabled = n != 0,
                "style" => c.options.style = n.min((STYLE_COUNT - 1) as u32) as i32,
                "scale" => c.options.scale = percent(n, 60, 150),
                "opacity" => c.options.opacity = percent(n, 25, 100),
                "follow" => c.options.follow_speed = percent(n, 50, 200),
                "reach" => c.options.reach = percent(n, 0, 100),
                "idle" => c.options.idle = n != 0,
                "start_hidden" => c.start_hidden = n != 0,
                _ => {}
            }
        }
        c
    }
    pub fn load() -> Self {
        let mut text = String::new();
        match fs::File::open(directory().join("settings.ini"))
            .and_then(|file| file.take(8193).read_to_string(&mut text)) {
            Ok(n) if n <= 8192 => Self::parse(&text),
            _ => Self::default(),
        }
    }
    pub fn encode(&self) -> String {
        let o = self.options;
        let pct = |v: f32| (v * 100.).round() as u32;
        format!("enabled={}\nstyle={}\nscale={}\nopacity={}\nfollow={}\nreach={}\nidle={}\nstart_hidden={}\nlanguage={}\n",
            o.enabled as u8, o.style, pct(o.scale), pct(o.opacity), pct(o.follow_speed),
            pct(o.reach), o.idle as u8, self.start_hidden as u8, crate::ui_packs::UiPacks::code(self.language))
    }
    pub fn save(&self) -> io::Result<()> {
        let dir = directory();
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("settings.ini"), self.encode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_saved_language_restores_with_other_preferences() {
        for (i, (code, _)) in crate::ui_packs::UiPacks::LANGUAGES.iter().enumerate() {
            let c = Config::parse(&format!("language={code}\nstyle=6\nscale=125\nopacity=70\nfollow=150\nreach=80\nidle=0\nenabled=0\nstart_hidden=0"));
            assert_eq!(c.language, i);
            assert_eq!(c.options.style, 6);
            assert_eq!(c.options.scale, 1.25);
            assert_eq!(c.options.opacity, 0.70);
            assert_eq!(c.options.follow_speed, 1.50);
            assert_eq!(c.options.reach, 0.80);
            assert!(!c.options.enabled && !c.options.idle && !c.start_hidden);
            assert_eq!(Config::parse(&c.encode()).encode(), c.encode());
        }
        assert_eq!(Config::parse("language=unknown").language, crate::ui_packs::UiPacks::DEFAULT);
    }
    #[test]
    fn preserves_settings_round_trip_and_bounds() {
        let c = Config::parse("enabled=0\nstyle=99\nscale=112\nopacity=0\nfollow=999\nreach=57\nidle=0\nstart_hidden=0\nlanguage=uk");
        assert_eq!(c.options.style, STYLE_COUNT - 1);
        assert_eq!(c.options.scale, 1.10);
        assert_eq!(c.options.opacity, 0.25);
        assert_eq!(c.options.follow_speed, 2.);
        assert_eq!(c.options.reach, 0.55);
        assert_eq!(crate::ui_packs::UiPacks::code(c.language), "uk");
        assert!(!c.options.enabled && !c.options.idle && !c.start_hidden);
        assert_eq!(Config::parse(&c.encode()).encode(), c.encode());
    }
}
