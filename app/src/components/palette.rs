use super::*;
use crate::preferences::Theme;
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub panel: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub border: Color32,
    pub outline: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub dim: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub theme: Theme,
}
impl Palette {
    pub fn new(theme: Theme) -> Self {
        let gray = Color32::from_gray;
        let rgb = Color32::from_rgb;
        match theme {
            Theme::Slate => Self {
                theme,
                bg: rgb(18, 21, 24),
                surface: rgb(23, 27, 31),
                panel: rgb(33, 38, 42),
                hover: rgb(47, 54, 59),
                active: rgb(53, 65, 72),
                border: rgb(55, 63, 69),
                outline: rgb(106, 123, 135),
                text: rgb(246, 246, 241),
                secondary: rgb(215, 220, 221),
                dim: rgb(170, 180, 186),
                muted: rgb(143, 155, 164),
                accent: rgb(178, 213, 232),
            },
            Theme::Mint => Self {
                theme,
                bg: rgb(10, 19, 17),
                surface: rgb(14, 31, 26),
                panel: rgb(22, 43, 36),
                hover: rgb(27, 59, 49),
                active: rgb(33, 72, 58),
                border: rgb(47, 78, 65),
                outline: rgb(75, 125, 100),
                text: rgb(218, 249, 222),
                secondary: rgb(179, 219, 198),
                dim: rgb(150, 188, 166),
                muted: rgb(124, 166, 148),
                accent: rgb(129, 247, 183),
            },
            Theme::Iris => Self {
                theme,
                bg: rgb(15, 14, 25),
                surface: rgb(24, 23, 40),
                panel: rgb(34, 32, 54),
                hover: rgb(47, 45, 69),
                active: rgb(59, 52, 88),
                border: rgb(57, 54, 83),
                outline: rgb(118, 109, 166),
                text: rgb(248, 246, 255),
                secondary: rgb(223, 218, 246),
                dim: rgb(181, 176, 209),
                muted: rgb(154, 149, 183),
                accent: rgb(193, 172, 255),
            },
            Theme::Graphite => Self {
                theme,
                bg: BG,
                surface: SURFACE,
                panel: PANEL,
                hover: PANEL_HOVER,
                active: PANEL_ACTIVE,
                border: BORDER,
                outline: BORDER_HI,
                text: WHITE,
                secondary: ICE,
                dim: DIM,
                muted: MUTED,
                accent: CYAN,
            },
            Theme::Mono => Self {
                theme,
                bg: gray(0),
                surface: gray(13),
                panel: gray(28),
                hover: gray(45),
                active: gray(54),
                border: gray(58),
                outline: gray(104),
                text: gray(255),
                secondary: gray(230),
                dim: gray(178),
                muted: gray(147),
                accent: gray(245),
            },
            Theme::Amber => Self {
                theme,
                bg: rgb(15, 10, 5),
                surface: rgb(27, 18, 10),
                panel: rgb(38, 27, 16),
                hover: rgb(58, 42, 22),
                active: rgb(78, 48, 15),
                border: rgb(78, 57, 33),
                outline: rgb(138, 93, 39),
                text: rgb(255, 236, 205),
                secondary: rgb(250, 211, 150),
                dim: rgb(211, 170, 115),
                muted: rgb(193, 149, 95),
                accent: rgb(255, 180, 64),
            },
            Theme::Day => Self {
                theme,
                bg: rgb(227, 233, 239),
                surface: gray(255),
                panel: rgb(248, 250, 252),
                hover: rgb(218, 231, 245),
                active: rgb(202, 226, 249),
                border: rgb(185, 197, 211),
                outline: rgb(109, 136, 161),
                text: rgb(15, 27, 43),
                secondary: rgb(34, 57, 77),
                dim: rgb(65, 84, 105),
                muted: rgb(82, 101, 122),
                accent: rgb(0, 80, 156),
            },
        }
    }
    pub fn highlight(self, color: Color32) -> Color32 {
        if self.theme == Theme::Graphite {
            color
        } else {
            self.accent
        }
    }
}
