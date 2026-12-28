use super::*;
use crate::preferences::Style;
use carpc_linux::web::Site;

impl Layout {
    // Keep the web views and native controls in the same 800-unit coordinate system.
    pub fn content(&self) -> Self {
        if self.style == Style::Flow {
            Self {
                origin: self.point(84., 0.),
                scale: self.scale * 0.895,
                ..*self
            }
        } else {
            *self
        }
    }
    pub fn body(&self) -> Self {
        let dy = match self.style {
            Style::Flow => 68.,
            Style::Studio => 10.,
            _ => 0.,
        };
        Self {
            origin: self.point(0., dy),
            ..*self
        }
    }
    pub fn media_rect(&self) -> Rect {
        match self.style {
            Style::Studio => self.rect(0., 52., 800., 330.),
            Style::Tape => self.rect(14., 56., 772., 310.),
            Style::Flow => self.rect(10., 57., 780., 434.),
            Style::Original => self.rect(16., 56., 768., 300.),
        }
    }
    pub fn radius(&self) -> f32 {
        self.scale
            * match self.style {
                Style::Studio => 5.,
                Style::Tape => 2.,
                Style::Flow => 22.,
                Style::Original => 11.,
            }
    }
    pub fn header(&self, ui: &Ui, title: &str) {
        let p = ui.painter();
        let c = self.colors;
        let left = Align2::LEFT_CENTER;
        match self.style {
            Style::Studio => {
                self.label_align(ui, 22., 26., left, 21., c.text, title);
                self.label_align(ui, 174., 26., left, 13., c.dim, "Lexus IS 300");
                p.line_segment(
                    [self.point(0., 51.), self.point(800., 51.)],
                    Stroke::new(self.scale, c.border),
                );
            }
            Style::Tape => {
                self.label_mono(ui, 20., 26., left, 19., c.accent, title.to_uppercase());
                self.label_mono(ui, 170., 26., left, 13., c.dim, "IS 300");
                for i in 0..=87 {
                    let x = 16. + i as f32 * 8.12;
                    let height = if i % 5 == 0 { 7. } else { 3. };
                    p.line_segment(
                        [self.point(x, 49.), self.point(x, 49. - height)],
                        Stroke::new(self.scale, c.outline),
                    );
                }
            }
            Style::Flow => {
                self.label_align(ui, 18., 26., left, 23., c.text, title);
                self.label_align(ui, 178., 26., left, 14., c.dim, "IS 300");
            }
            Style::Original => {
                p.rect_filled(self.rect(0., 0., 800., 52.), 0., c.surface);
                p.line_segment(
                    [self.point(16., 52.), self.point(784., 52.)],
                    Stroke::new(self.scale, c.border),
                );
                self.lexus_badge(ui, 36., 26., 14.);
                self.label_align(ui, 58., 26., left, 15.5, c.text, "LEXUS");
                p.line_segment(
                    [self.point(118., 17.), self.point(118., 35.)],
                    Stroke::new(self.scale, c.outline),
                );
                self.label_align(ui, 128., 26., left, 13.5, c.accent, "IS 300");
            }
        }
    }
    pub fn nav_rect(&self, index: usize) -> Rect {
        let i = index as f32;
        match self.style {
            Style::Studio => self.rect(i * 800. / 7., 382., 800. / 7., 68.),
            Style::Tape => self.rect(14. + i * 111., 377., 106., 61.),
            Style::Flow => self.rect(6., 6. + i * 63., 72., 60.),
            Style::Original => self.rect(22. + 108.5 * i, 373., 103.5, 60.),
        }
    }
    pub fn navigation_background(&self, ui: &Ui) {
        let p = ui.painter();
        let c = self.colors;
        match self.style {
            Style::Studio => {
                p.rect_filled(self.rect(0., 382., 800., 68.), 0., c.surface);
                p.line_segment(
                    [self.point(0., 382.), self.point(800., 382.)],
                    Stroke::new(self.scale, c.border),
                );
            }
            Style::Flow => {
                p.rect_filled(self.rect(0., 0., 84., 450.), 0., c.surface);
            }
            Style::Original => self.dock_frame(ui),
            Style::Tape => {}
        }
    }
    pub fn navigation(
        &self,
        ui: &mut Ui,
        i: usize,
        icon: NavIcon,
        title: &str,
        active: bool,
    ) -> bool {
        let r = self.nav_rect(i);
        if self.style == Style::Original {
            return self.nav_button(ui, r, icon, title, active);
        }
        let resp = ui.allocate_rect(r, Sense::click());
        let p = ui.painter();
        let c = self.colors;
        let s = self.scale;
        let fg = if active {
            c.accent
        } else if resp.hovered() {
            c.text
        } else {
            c.dim
        };
        if self.style == Style::Tape {
            p.rect(
                r,
                3. * s,
                if active {
                    c.active
                } else if resp.hovered() {
                    c.hover
                } else {
                    c.panel
                },
                Stroke::new(s, if active { fg } else { c.border }),
                StrokeKind::Inside,
            );
            let top = r.left_top() + vec2(11., 12.) * s;
            p.text(
                top,
                Align2::LEFT_CENTER,
                format!("{:02}", i + 1),
                FontId::monospace(11. * s),
                fg,
            );
            p.rect_filled(
                Rect::from_center_size(r.right_top() + vec2(-20., 12.) * s, vec2(19., 3.) * s),
                0.,
                if active { c.accent } else { c.outline },
            );
            p.text(
                r.center() + vec2(0., 8.) * s,
                Align2::CENTER_CENTER,
                title.to_uppercase(),
                FontId::monospace(15. * s),
                fg,
            );
        } else {
            let rail = self.style == Style::Flow;
            if rail && (active || resp.hovered()) {
                p.rect_filled(
                    r.shrink(2. * s),
                    18. * s,
                    if active { c.active } else { c.hover },
                );
            } else if active {
                p.rect_filled(
                    Rect::from_center_size(r.center_top() + vec2(0., 1.5) * s, vec2(72., 3.) * s),
                    s,
                    c.accent,
                );
            }
            let center = r.center() - vec2(0., 9.) * s;
            match icon {
                NavIcon::Spotify | NavIcon::Maps => icons::artwork(
                    ui,
                    Rect::from_center_size(center, Vec2::splat(25. * s)),
                    if icon == NavIcon::Maps {
                        Site::Maps
                    } else {
                        Site::Spotify
                    },
                ),
                _ => draw_nav_icon(p, center, 12. * s, icon, fg),
            }
            p.text(
                r.center() + vec2(0., 16.) * s,
                Align2::CENTER_CENTER,
                title,
                FontId::proportional(if rail { 13. * s } else { 14. * s }),
                fg,
            );
        }
        resp.clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_media_stays_clear_of_navigation() {
        for style in Style::ALL {
            for size in [
                vec2(674., 379.),
                vec2(800., 450.),
                vec2(1024., 600.),
                vec2(1280., 720.),
                vec2(2308., 1080.),
                vec2(2400., 1080.),
            ] {
                let viewport = Rect::from_min_size(Pos2::ZERO, size);
                let shell = Layout::new(viewport, Palette::new(style.default_theme()), style, true);
                if size.x >= 2308. {
                    let full = shell.rect(0., 0., 800., 450.);
                    assert!(full.expand(0.01).contains_rect(viewport));
                    let standard = Layout::new(viewport, shell.colors, style, false);
                    assert_eq!(standard.rect(0., 0., 800., 450.).width().round(), 1920.);
                }
                let media = shell.content().media_rect();
                assert!(viewport.expand(0.01).contains_rect(media));
                for i in 0..7 {
                    let nav = shell.nav_rect(i);
                    assert!(viewport.expand(0.01).contains_rect(nav));
                    assert!(!media.shrink(0.01).intersects(nav), "{style:?} at {size:?}");
                }
            }
        }
    }
}
