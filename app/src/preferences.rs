use serde_json::{json, Value};
use std::{fs, io, path::PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Graphite,
    Mono,
    Amber,
    Day,
    Slate,
    Mint,
    Iris,
}
impl Theme {
    pub const ALL: [Self; 7] = [
        Self::Slate,
        Self::Mint,
        Self::Iris,
        Self::Graphite,
        Self::Mono,
        Self::Amber,
        Self::Day,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Graphite => "Graphite",
            Self::Mono => "Mono",
            Self::Amber => "Amber",
            Self::Day => "Day",
            Self::Slate => "Slate",
            Self::Mint => "Mint",
            Self::Iris => "Iris",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Studio,
    Tape,
    Flow,
    Original,
}
impl Style {
    pub const ALL: [Self; 4] = [Self::Studio, Self::Tape, Self::Flow, Self::Original];
    pub fn name(self) -> &'static str {
        match self {
            Self::Studio => "Studio",
            Self::Tape => "Tape",
            Self::Flow => "Flow",
            Self::Original => "Original",
        }
    }
    pub fn default_theme(self) -> Theme {
        match self {
            Self::Studio => Theme::Slate,
            Self::Tape => Theme::Mint,
            Self::Flow => Theme::Iris,
            Self::Original => Theme::Graphite,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Range,
    Fuel,
    Oil,
    Speed,
    Coolant,
}
impl Stat {
    pub const ALL: [Self; 5] = [
        Self::Range,
        Self::Fuel,
        Self::Oil,
        Self::Speed,
        Self::Coolant,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Range => "Range",
            Self::Fuel => "Fuel",
            Self::Oil => "Oil temp",
            Self::Speed => "Speed",
            Self::Coolant => "Coolant",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub style: Style,
    pub note20: bool,
    themes: [Theme; 4],
    stats: Vec<Stat>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            style: Style::default(),
            note20: std::env::var_os("CARPC_NOTE20").is_some(),
            themes: Style::ALL.map(Style::default_theme),
            stats: vec![Stat::Range, Stat::Fuel, Stat::Oil, Stat::Speed],
        }
    }
}

impl Preferences {
    pub fn media_zoom(&self) -> f32 {
        if self.note20 {
            1.92
        } else {
            1.0
        }
    }

    pub fn theme(&self) -> Theme {
        self.theme_for(self.style)
    }
    pub fn theme_for(&self, style: Style) -> Theme {
        self.themes[style as usize]
    }
    pub fn set_theme(&mut self, t: Theme) {
        self.themes[self.style as usize] = t;
    }
    pub const LIMIT: usize = 4;
    pub fn stats(&self) -> &[Stat] {
        &self.stats
    }
    pub fn toggle(&mut self, stat: Stat) -> bool {
        if let Some(i) = self.stats.iter().position(|&s| s == stat) {
            self.stats.remove(i);
        } else if self.stats.len() < Self::LIMIT {
            self.stats.push(stat)
        } else {
            return false;
        }
        true
    }
    fn path() -> io::Result<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or_else(|| io::Error::other("No configuration directory"))?;
        Ok(base.join("carpc/settings.json"))
    }
    pub fn load() -> Self {
        Self::path()
            .and_then(fs::read_to_string)
            .map(|s| Self::decode(&s))
            .unwrap_or_default()
    }
    fn decode(s: &str) -> Self {
        let Ok(v) = serde_json::from_str::<Value>(s) else {
            return Self::default();
        };
        let mut prefs = Self::default();
        prefs.note20 = v["note20"].as_bool().unwrap_or(prefs.note20);
        let find_theme = |key: &Value| Theme::ALL.into_iter().find(|t| key == t.name());
        if let Some(style) = Style::ALL.into_iter().find(|s| v["style"] == s.name()) {
            prefs.style = style;
            for item in Style::ALL {
                if let Some(theme) = find_theme(&v["themes"][item.name()]) {
                    prefs.themes[item as usize] = theme;
                }
            }
            if let Some(t) = find_theme(&v["theme"]) {
                prefs.set_theme(t);
            }
        } else if let Some(theme) = find_theme(&v["theme"]) {
            // Preserve the existing dashboard's color when introducing styles.
            prefs.themes[Style::Original as usize] = theme;
        }
        if let Some(stats) = v["map_stats"].as_array() {
            prefs.stats.clear();
            for item in stats {
                if let Some(stat) = Stat::ALL.into_iter().find(|s| item == s.name()) {
                    if !prefs.stats.contains(&stat) {
                        prefs.toggle(stat);
                    }
                }
            }
        }
        prefs
    }
    fn encode(&self) -> String {
        let themes: serde_json::Map<_, _> = Style::ALL
            .into_iter()
            .map(|s| (s.name().to_owned(), json!(self.theme_for(s).name())))
            .collect();
        json!({"note20":self.note20,"style":self.style.name(),"theme":self.theme().name(),"themes":themes,"map_stats":self.stats.iter().map(|s|s.name()).collect::<Vec<_>>()}).to_string()
    }
    pub fn save(&self) -> io::Result<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, self.encode())?;
        fs::rename(temp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_zoom_follows_saved_format() {
        assert_eq!(Preferences::decode(r#"{"note20":true}"#).media_zoom(), 1.92);
        assert_eq!(Preferences::decode(r#"{"note20":false}"#).media_zoom(), 1.);
    }

    #[test]
    fn cap_and_order_survive_restart() {
        let mut p = Preferences::default();
        p.note20 = !p.note20;
        assert!(!p.toggle(Stat::Coolant));
        assert!(p.toggle(Stat::Oil));
        assert!(p.toggle(Stat::Coolant));
        assert_eq!(
            p.stats(),
            &[Stat::Range, Stat::Fuel, Stat::Speed, Stat::Coolant]
        );
        for theme in Theme::ALL {
            p.set_theme(theme);
            assert_eq!(p, Preferences::decode(&p.encode()));
        }
    }
    #[test]
    fn old_settings_and_per_style_colors() {
        let mut p = Preferences::decode(r#"{"theme":"Amber","map_stats":["Fuel","Speed"]}"#);
        assert_eq!(p.style, Style::Studio);
        assert_eq!(p.theme_for(Style::Original), Theme::Amber);
        assert_eq!(p.stats(), &[Stat::Fuel, Stat::Speed]);
        for style in Style::ALL {
            p.style = style;
            for theme in Theme::ALL {
                p.set_theme(theme);
                assert_eq!(Preferences::decode(&p.encode()), p);
            }
            p.set_theme(style.default_theme());
        }
        assert_eq!(
            Preferences::decode(&p.encode()).theme_for(Style::Tape),
            Theme::Mint
        );
    }
    #[test]
    fn empty_and_invalid_settings() {
        let p = Preferences::decode(r#"{"map_stats":[]}"#);
        assert_eq!(p.stats().len(), 0);
        assert_eq!(p, Preferences::decode(&p.encode()));
        assert_eq!(Preferences::decode("{"), Preferences::default());
        let p = Preferences::decode(
            r#"{"map_stats":["Range","Range","Other","Fuel","Speed","Coolant","Oil temp"]}"#,
        );
        assert_eq!(
            p.stats(),
            &[Stat::Range, Stat::Fuel, Stat::Speed, Stat::Coolant]
        );
    }
}
