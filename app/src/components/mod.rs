pub mod icons;
mod styles;
use crate::preferences::Style;
mod palette;
use eframe::egui::{epaint::PathShape, *};
pub use palette::Palette;
use std::f32::consts::TAU;

// Deep Lexus F SPORT obsidian-graphite cockpit palette
pub const BG: Color32 = Color32::from_rgb(7, 9, 13);
pub const SURFACE: Color32 = Color32::from_rgb(14, 17, 24);
pub const PANEL: Color32 = Color32::from_rgb(20, 24, 34);
pub const PANEL_HOVER: Color32 = Color32::from_rgb(29, 35, 49);
pub const PANEL_ACTIVE: Color32 = Color32::from_rgb(33, 41, 58);
pub const BORDER: Color32 = Color32::from_rgb(38, 45, 60);
pub const BORDER_HI: Color32 = Color32::from_rgb(66, 78, 102);

pub const ICE: Color32 = Color32::from_rgb(232, 241, 250);
pub const DIM: Color32 = Color32::from_rgb(138, 150, 170);
pub const MUTED: Color32 = Color32::from_rgb(92, 102, 122);
pub const WHITE: Color32 = Color32::from_rgb(246, 248, 252);

pub const CYAN: Color32 = Color32::from_rgb(56, 189, 248);
pub const BLUE: Color32 = Color32::from_rgb(59, 130, 246);
pub const GREEN: Color32 = Color32::from_rgb(34, 197, 94);
pub const SPOTIFY_GREEN: Color32 = Color32::from_rgb(30, 215, 96);
pub const AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const YELLOW: Color32 = Color32::from_rgb(250, 204, 21);
pub const ORANGE: Color32 = Color32::from_rgb(249, 115, 22);
pub const RED: Color32 = Color32::from_rgb(239, 68, 68);
pub const PURPLE: Color32 = Color32::from_rgb(168, 85, 247);

/// Unified 3-stage health warning scale used across all PC and OBD-2 telemetry stats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Normal,
    Yellow,
    Orange,
    Red,
}

impl Severity {
    pub fn from_high(val: f32, yellow: f32, orange: f32, red: f32) -> Self {
        if val >= red {
            Self::Red
        } else if val >= orange {
            Self::Orange
        } else if val >= yellow {
            Self::Yellow
        } else {
            Self::Normal
        }
    }

    pub fn from_low(val: f32, yellow: f32, orange: f32, red: f32) -> Self {
        if val <= red {
            Self::Red
        } else if val <= orange {
            Self::Orange
        } else if val <= yellow {
            Self::Yellow
        } else {
            Self::Normal
        }
    }

    pub fn color(self, normal: Color32) -> Color32 {
        match self {
            Self::Normal => normal,
            Self::Yellow => YELLOW,
            Self::Orange => ORANGE,
            Self::Red => RED,
        }
    }

    pub fn is_warn(self) -> bool {
        self != Self::Normal
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavIcon {
    Spotify,
    Maps,
    Dashcam,
    Vehicle,
    Settings,
    Stats,
    Apps,
}

impl NavIcon {
    pub fn accent(self) -> Color32 {
        match self {
            Self::Spotify => SPOTIFY_GREEN,
            Self::Maps => BLUE,
            Self::Dashcam => RED,
            Self::Vehicle => CYAN,
            Self::Settings => AMBER,
            Self::Stats => GREEN,
            Self::Apps => PURPLE,
        }
    }
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Generates a true Samsung One UI superellipse ("squircle") polygon:
/// |x/a|^n + |y/b|^n = 1. With n ~= 3.6..4.0 the sides curve softly into corners.
pub fn squircle_points(rect: Rect, power: f32, steps: usize) -> Vec<Pos2> {
    let c = rect.center();
    let rx = rect.width() * 0.5;
    let ry = rect.height() * 0.5;
    let exp = 2.0 / power.max(2.0);
    (0..steps)
        .map(|i| {
            let t = TAU * (i as f32) / (steps as f32);
            let ct = t.cos();
            let st = t.sin();
            pos2(
                c.x + rx * ct.signum() * ct.abs().powf(exp),
                c.y + ry * st.signum() * st.abs().powf(exp),
            )
        })
        .collect()
}

pub fn draw_squircle(painter: &Painter, rect: Rect, power: f32, fill: Color32, stroke: Stroke) {
    let pts = squircle_points(rect, power, 72);
    painter.add(Shape::Path(PathShape::convex_polygon(pts, fill, stroke)));
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub style: Style,
    pub colors: Palette,
    pub origin: Pos2,
    pub scale: f32,
    width_factor: f32,
}

impl Layout {
    pub fn new(r: Rect, colors: Palette, style: Style, note20: bool) -> Self {
        let scale = (r.width() / 800.).min(r.height() / 450.);
        // Expand horizontal spacing and hit boxes, keeping type and circular gauges isotropic.
        let width_factor = if note20 && scale > 0. {
            (r.width() / (800. * scale)).clamp(1., 1.25)
        } else {
            1.
        };
        Self {
            width_factor,
            colors,
            style,
            origin: r.center() - vec2(400. * width_factor, 225.) * scale,
            scale,
        }
    }

    pub fn point(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x * self.width_factor, y) * self.scale
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(
            self.point(x, y),
            vec2(w * self.width_factor, h) * self.scale,
        )
    }

    pub fn label(&self, ui: &Ui, x: f32, y: f32, size: f32, color: Color32, text: impl ToString) {
        self.label_align(ui, x, y, Align2::CENTER_CENTER, size, color, text);
    }

    pub fn label_align(
        &self,
        ui: &Ui,
        x: f32,
        y: f32,
        align: Align2,
        size: f32,
        color: Color32,
        text: impl ToString,
    ) {
        ui.painter().text(
            self.point(x, y),
            align,
            text,
            if self.style == Style::Tape {
                FontId::monospace(size * self.scale)
            } else {
                FontId::proportional(size * self.scale)
            },
            color,
        );
    }

    pub fn label_mono(
        &self,
        ui: &Ui,
        x: f32,
        y: f32,
        align: Align2,
        size: f32,
        color: Color32,
        text: impl ToString,
    ) {
        ui.painter().text(
            self.point(x, y),
            align,
            text,
            FontId::monospace(size * self.scale),
            color,
        );
    }

    /// Sculpted dark glass card with crisp bevel border and optional accent highlight.
    pub fn card(&self, ui: &Ui, r: Rect, accent: Option<Color32>) {
        let p = ui.painter();
        if self.style != Style::Original {
            let stroke = if self.style == Style::Tape {
                Stroke::new(self.scale, self.colors.outline)
            } else {
                Stroke::NONE
            };
            p.rect(
                r,
                self.radius(),
                self.colors.surface,
                stroke,
                StrokeKind::Inside,
            );
            return;
        }
        let rad = 14. * self.scale;
        // Soft drop shadow
        p.rect_filled(
            r.translate(vec2(0., 2. * self.scale)),
            rad,
            alpha(Color32::BLACK, 120),
        );
        // Card surface
        p.rect(
            r,
            rad,
            self.colors.panel,
            Stroke::new(1.1 * self.scale, self.colors.border),
            StrokeKind::Inside,
        );
        // Subtle top specular hairline
        let hl_y = r.top() + 1.5 * self.scale;
        p.line_segment(
            [pos2(r.left() + rad, hl_y), pos2(r.right() - rad, hl_y)],
            Stroke::new(1. * self.scale, alpha(self.colors.text, 22)),
        );
        if let Some(c) = accent {
            // Subtle ambient tint along top edge + crisp glowing indicator pill on left
            let bar = Rect::from_min_size(
                pos2(r.left() + 12. * self.scale, r.top() + 10. * self.scale),
                vec2(3.5 * self.scale, 22. * self.scale),
            );
            p.rect_filled(bar, 2. * self.scale, c);
            p.rect_filled(bar.expand(2. * self.scale), 4. * self.scale, alpha(c, 36));
        }
    }

    /// Crisp status pill with glowing status LED dot.
    pub fn status_pill(
        &self,
        ui: &Ui,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        dot: Color32,
        text: &str,
        text_color: Color32,
    ) {
        let p = ui.painter();
        if self.style != Style::Original && y < 52. {
            self.label(
                ui,
                x,
                y,
                13.,
                text_color,
                text.replace("   •   ", "  ").replace("  •  ", "  "),
            );
            return;
        }
        let r = self.rect(x - w * 0.5, y - h * 0.5, w, h);
        let rad = h * 0.5 * self.scale;
        p.rect(
            r,
            rad,
            self.colors.surface,
            Stroke::new(1. * self.scale, self.colors.border),
            StrokeKind::Inside,
        );
        let dot_pos = pos2(r.left() + 14. * self.scale, r.center().y);
        p.circle_filled(dot_pos, 5.5 * self.scale, alpha(dot, 45));
        p.circle_filled(dot_pos, 3.0 * self.scale, dot);
        p.text(
            pos2(r.center().x + 6. * self.scale, r.center().y),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(11.5 * self.scale),
            text_color,
        );
    }

    /// Draws a crisp stylized Lexus oval + 'L' emblem in brushed silver.
    pub fn lexus_badge(&self, ui: &Ui, cx: f32, cy: f32, radius_x: f32) {
        let p = ui.painter();
        let c = self.point(cx, cy);
        let rx = radius_x * self.scale;
        let ry = rx * 0.68;
        let stroke = Stroke::new(1.8 * self.scale, self.colors.secondary);
        let pts: Vec<Pos2> = (0..48)
            .map(|i| {
                let a = TAU * i as f32 / 48.0;
                pos2(c.x + rx * a.cos(), c.y + ry * a.sin())
            })
            .collect();
        p.add(Shape::Path(PathShape::closed_line(pts, stroke)));
        // Stylized angled 'L' inside the oval
        let l_pts = vec![
            pos2(c.x + rx * 0.08, c.y - ry * 0.68),
            pos2(c.x - rx * 0.42, c.y + ry * 0.30),
            pos2(c.x + rx * 0.60, c.y + ry * 0.30),
        ];
        p.add(Shape::Path(PathShape::line(
            l_pts,
            Stroke::new(2.1 * self.scale, self.colors.text),
        )));
    }

    /// Upgraded general-purpose tactile button (used for Retry, Maps toggle, Dashcam lenses, etc.)
    pub fn button(&self, ui: &mut Ui, r: Rect, text: &str, active: bool) -> bool {
        let resp = ui.allocate_rect(r, Sense::click());
        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();
        let p = ui.painter();
        let rad = self.radius();
        if self.style != Style::Original {
            let c = self.colors;
            let fill = if active {
                c.accent
            } else if pressed || hovered {
                c.hover
            } else {
                c.panel
            };
            p.rect(
                r,
                rad,
                fill,
                Stroke::new(self.scale, if active { c.accent } else { c.border }),
                StrokeKind::Inside,
            );
            let fg = if active { c.bg } else { c.text };
            let font = if self.style == Style::Tape {
                FontId::monospace(14. * self.scale)
            } else {
                FontId::proportional(15.5 * self.scale)
            };
            p.text(r.center(), Align2::CENTER_CENTER, text, font, fg);
            return resp.clicked();
        }

        let (fill, border, fg) = if active {
            (
                if pressed {
                    alpha(self.colors.accent, 210)
                } else {
                    self.colors.accent
                },
                Stroke::new(1.2 * self.scale, alpha(self.colors.text, 120)),
                self.colors.bg,
            )
        } else if pressed {
            (
                self.colors.active,
                Stroke::new(1.2 * self.scale, self.colors.outline),
                self.colors.text,
            )
        } else if hovered {
            (
                self.colors.hover,
                Stroke::new(1.2 * self.scale, self.colors.outline),
                self.colors.text,
            )
        } else {
            (
                self.colors.panel,
                Stroke::new(1. * self.scale, self.colors.border),
                self.colors.text,
            )
        };

        if active {
            p.rect_filled(
                r.expand(2. * self.scale),
                rad + 2. * self.scale,
                alpha(self.colors.accent, 35),
            );
        }
        p.rect(r, rad, fill, border, StrokeKind::Inside);
        // Subtle top highlight
        if !active {
            let y = r.top() + 1.5 * self.scale;
            p.line_segment(
                [pos2(r.left() + rad, y), pos2(r.right() - rad, y)],
                Stroke::new(
                    1. * self.scale,
                    alpha(self.colors.text, if hovered { 34 } else { 18 }),
                ),
            );
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(15.5 * self.scale),
            fg,
        );
        resp.clicked()
    }

    pub fn restart_button(&self, ui: &mut Ui, r: Rect) -> bool {
        let resp = ui
            .allocate_rect(r, Sense::click())
            .on_hover_text("Restart Car PC");
        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();
        let p = ui.painter();
        let s = self.scale;
        let fill = if pressed {
            self.colors.active
        } else if hovered {
            self.colors.hover
        } else {
            self.colors.panel
        };
        let border = if hovered {
            self.colors.outline
        } else {
            self.colors.border
        };
        let icon_color = if hovered {
            self.colors.accent
        } else {
            self.colors.secondary
        };
        p.rect(
            r,
            11. * s,
            fill,
            Stroke::new((if hovered { 1.2 } else { 1.0 }) * s, border),
            StrokeKind::Inside,
        );
        let c = r.left_center() + vec2(26. * s, 0.);
        let path = (0..=36)
            .map(|i| c + Vec2::angled((12. + i as f32 * 8.5).to_radians()) * 8.0 * s)
            .collect();
        p.add(Shape::line(path, Stroke::new(2.0 * s, icon_color)));
        p.add(Shape::convex_polygon(
            vec![
                c + vec2(8.5, -1.5) * s,
                c + vec2(8.5, -9.5) * s,
                c + vec2(1.0, -3.5) * s,
            ],
            icon_color,
            Stroke::NONE,
        ));
        p.text(
            r.center() + vec2(12. * s, 0.),
            Align2::CENTER_CENTER,
            "Refresh",
            FontId::proportional(15. * s),
            self.colors.text,
        );
        resp.clicked()
    }

    /// Floating luxury automotive bottom dock container.
    pub fn dock_frame(&self, ui: &Ui) {
        let p = ui.painter();
        let dock = self.rect(14., 366., 772., 74.);
        let rad = 18. * self.scale;
        p.rect_filled(
            dock.translate(vec2(0., 2. * self.scale)),
            rad,
            alpha(Color32::BLACK, 160),
        );
        p.rect(
            dock,
            rad,
            self.colors.surface,
            Stroke::new(1.1 * self.scale, self.colors.border),
            StrokeKind::Inside,
        );
        let y = dock.top() + 1.4 * self.scale;
        p.line_segment(
            [pos2(dock.left() + rad, y), pos2(dock.right() - rad, y)],
            Stroke::new(1. * self.scale, alpha(self.colors.text, 28)),
        );
    }

    /// Tactile icon + label button inside the bottom navigation dock.
    pub fn nav_button(
        &self,
        ui: &mut Ui,
        r: Rect,
        icon: NavIcon,
        title: &str,
        active: bool,
    ) -> bool {
        let resp = ui.allocate_rect(r, Sense::click());
        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();
        let p = ui.painter();
        let s = self.scale;
        let accent = self.colors.highlight(icon.accent());
        let rad = 13. * s;

        let (fill, stroke) = if active {
            (self.colors.active, Stroke::new(1.2 * s, alpha(accent, 145)))
        } else if pressed {
            (self.colors.hover, Stroke::new(1. * s, self.colors.outline))
        } else if hovered {
            (self.colors.hover, Stroke::new(1. * s, self.colors.border))
        } else {
            (Color32::TRANSPARENT, Stroke::NONE)
        };

        if active {
            // Subtle colored underglow
            p.rect_filled(r.expand(1.5 * s), rad + 1.5 * s, alpha(accent, 22));
        }
        if fill != Color32::TRANSPARENT {
            p.rect(r, rad, fill, stroke, StrokeKind::Inside);
        }

        // Signature top active indicator bar
        if active {
            let bar = Rect::from_center_size(
                pos2(r.center().x, r.top() + 3.5 * s),
                vec2(34. * s, 3. * s),
            );
            p.rect_filled(bar, 1.5 * s, accent);
            p.rect_filled(bar.expand(2. * s), 3. * s, alpha(accent, 55));
        }

        let icon_center = pos2(r.center().x, r.center().y - 9. * s);
        let icon_color = if active {
            accent
        } else if hovered {
            self.colors.text
        } else {
            self.colors.secondary
        };
        match icon {
            NavIcon::Spotify | NavIcon::Maps => icons::artwork(
                ui,
                Rect::from_center_size(icon_center, Vec2::splat(24. * s)),
                if icon == NavIcon::Maps {
                    carpc_linux::web::Site::Maps
                } else {
                    carpc_linux::web::Site::Spotify
                },
            ),
            _ => draw_nav_icon(p, icon_center, 11.5 * s, icon, icon_color),
        }

        let text_color = if active {
            self.colors.text
        } else if hovered {
            self.colors.secondary
        } else {
            self.colors.dim
        };
        p.text(
            pos2(r.center().x, r.bottom() - 13. * s),
            Align2::CENTER_CENTER,
            title,
            FontId::proportional(12. * s),
            text_color,
        );

        resp.clicked()
    }
}

/// Crisp custom vector icons for the bottom dock navigation bar.
fn draw_nav_icon(p: &Painter, c: Pos2, r: f32, icon: NavIcon, color: Color32) {
    let sw = (r * 0.16).max(1.4);
    let stroke = Stroke::new(sw, color);
    match icon {
        NavIcon::Spotify => {
            p.circle_stroke(c, r * 0.95, stroke);
            // 3 gently curved soundwave arcs
            for (dy, span, amp) in [(-0.28, 0.56, 0.12), (0.04, 0.46, 0.10), (0.34, 0.34, 0.08)] {
                let pts: Vec<Pos2> = (0..=12)
                    .map(|i| {
                        let t = (i as f32 / 12.0) * 2.0 - 1.0;
                        pos2(c.x + t * r * span, c.y + r * (dy + amp * (t * t - 0.5)))
                    })
                    .collect();
                p.add(Shape::Path(PathShape::line(pts, stroke)));
            }
        }
        NavIcon::Maps => {
            // Sleek navigation arrowhead / chevron
            let pts = vec![
                pos2(c.x, c.y - r * 0.92),
                pos2(c.x + r * 0.78, c.y + r * 0.82),
                pos2(c.x, c.y + r * 0.38),
                pos2(c.x - r * 0.78, c.y + r * 0.82),
            ];
            p.add(Shape::Path(PathShape::closed_line(pts, stroke)));
            p.circle_filled(pos2(c.x, c.y - r * 0.12), r * 0.16, color);
        }
        NavIcon::Dashcam => {
            // Rounded camera body + lens + subtle REC indicator
            let body = Rect::from_center_size(c, vec2(r * 1.9, r * 1.32));
            p.rect_stroke(body, r * 0.28, stroke, StrokeKind::Inside);
            p.circle_stroke(c, r * 0.38, stroke);
            p.circle_filled(
                pos2(body.right() - r * 0.34, body.top() + r * 0.30),
                r * 0.14,
                RED,
            );
        }
        NavIcon::Vehicle => {
            // F SPORT tachometer arc + needle
            let arc: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = (210.0 - 240.0 * (i as f32 / 20.0)).to_radians();
                    pos2(
                        c.x + r * 0.92 * a.cos(),
                        c.y - r * 0.92 * a.sin() + r * 0.12,
                    )
                })
                .collect();
            p.add(Shape::Path(PathShape::line(arc, stroke)));
            let hub = pos2(c.x, c.y + r * 0.18);
            p.line_segment(
                [hub, pos2(c.x + r * 0.56, c.y - r * 0.42)],
                Stroke::new(sw * 1.15, color),
            );
            p.circle_filled(hub, r * 0.18, color);
        }
        NavIcon::Stats => {
            for (i, h) in [0.8, 1.7, 1.2].into_iter().enumerate() {
                let b = c + vec2((i as f32 - 1.) * 0.7, 0.85) * r;
                p.line_segment([b, b - vec2(0., h * r)], Stroke::new(sw * 2., color));
            }
        }
        NavIcon::Settings => {
            for (y, k) in [(-0.65, -0.35), (0., 0.35), (0.65, -0.12)] {
                let knob = c + vec2(k, y) * r;
                p.line_segment([c + vec2(-0.9, y) * r, knob - vec2(0.2 * r, 0.)], stroke);
                p.line_segment([knob + vec2(0.2 * r, 0.), c + vec2(0.9, y) * r], stroke);
                p.circle_stroke(knob, r * 0.2, stroke);
            }
        }
        NavIcon::Apps => {
            // 2x2 mini Samsung One UI squircle grid
            let box_sz = r * 0.76;
            let offset = r * 0.48;
            for dx in [-offset, offset] {
                for dy in [-offset, offset] {
                    let sq = Rect::from_center_size(pos2(c.x + dx, c.y + dy), Vec2::splat(box_sz));
                    draw_squircle(p, sq, 3.6, Color32::TRANSPARENT, stroke);
                }
            }
        }
    }
}
