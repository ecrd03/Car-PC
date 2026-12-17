use crate::components::{Layout, Palette};
use crate::preferences::{Preferences, Style, Theme};
use eframe::egui::{vec2, Align2, Color32, Sense, Stroke, StrokeKind, Ui};

// Draw miniature versions of the actual navigation layouts, in each saved theme.
fn preview(
    ui: &mut Ui,
    l: &Layout,
    style: Style,
    palette: Palette,
    x: f32,
    selected: bool,
) -> bool {
    let r = l.rect(x, 121., 179., 117.);
    let resp = ui.allocate_rect(r, Sense::click());
    let p = ui.painter();
    let edge = if selected {
        l.colors.accent
    } else if resp.hovered() {
        l.colors.outline
    } else {
        l.colors.border
    };
    let s = l.scale;
    p.rect(
        r,
        8. * s,
        palette.surface,
        Stroke::new(if selected { 2. * s } else { s }, edge),
        StrokeKind::Inside,
    );
    let block = |dx: f32, y: f32, w: f32, h: f32, rad: f32, col: Color32| {
        p.rect_filled(l.rect(x + dx, 121. + y, w, h), s * rad, col);
    };
    let rail = style == Style::Flow;
    let start = if rail { 42. } else { 18. };
    let bottom = if rail { 77. } else { 59. };
    block(start, 14., 36., 4., 1., palette.accent);
    block(139., 14., 21., 4., 1., palette.dim);
    block(
        start,
        25.,
        bottom - 25.,
        bottom - 25.,
        if style == Style::Tape { 0. } else { 3. },
        palette.active,
    );
    let tx = start + bottom - 16.;
    for (y, w, col) in [
        (29., 0.92, palette.secondary),
        (38., 0.65, palette.muted),
        (47., 0.42, palette.muted),
    ] {
        block(tx, y, (157. - tx) * w, 3., 1., col);
    }
    if rail {
        block(tx, 63., 44., 9., 4., palette.accent);
    }
    for i in 0..6 {
        let color = if i == 1 {
            palette.accent
        } else {
            palette.outline
        };
        let offset = i as f32 * 24.;
        match style {
            Style::Studio => block(21. + offset, 69., 15., 3., 1., color),
            Style::Tape => {
                block(18. + offset, 64., 21., 12., 0., color);
                block(21. + offset, 67., 7., 2., 0., palette.bg);
            }
            Style::Flow => block(15., 13. + 11. * i as f32, 14., 8., 4., color),
            Style::Original => {
                block(18. + offset, 64., 22., 15., 4., palette.panel);
                block(25. + offset, 68., 8., 7., 3., color);
            }
        }
    }
    l.label_align(
        ui,
        x + 17.,
        219.,
        Align2::LEFT_CENTER,
        16.,
        palette.text,
        style.name(),
    );
    if selected {
        check(ui, l, x + 154., 219., palette);
    }
    resp.clicked()
}
fn check(ui: &Ui, l: &Layout, x: f32, y: f32, palette: Palette) {
    let pt = l.point(x, y);
    let p = ui.painter();
    let s = l.scale;
    p.circle_filled(pt, 8. * s, palette.accent);
    p.add(eframe::egui::Shape::line(
        vec![
            pt + vec2(-4., 0.) * s,
            pt + vec2(-1., 3.) * s,
            pt + vec2(4., -3.) * s,
        ],
        Stroke::new(1.8 * s, palette.bg),
    ));
}

pub fn draw(ui: &mut Ui, l: &Layout, prefs: &mut Preferences) {
    for (i, style) in Style::ALL.into_iter().enumerate() {
        if preview(
            ui,
            l,
            style,
            Palette::new(prefs.theme_for(style)),
            24. + i as f32 * 191.,
            prefs.style == style,
        ) {
            prefs.style = style;
        }
    }
    l.label_align(
        ui,
        24.,
        265.,
        Align2::LEFT_CENTER,
        15.,
        l.colors.secondary,
        "Color theme",
    );
    for (i, t) in Theme::ALL.into_iter().enumerate() {
        let x = 24. + i as f32 * 109.;
        let r = l.rect(x, 284., 98., 64.);
        let resp = ui.allocate_rect(r, Sense::click());
        let palette = Palette::new(t);
        let selected = t == prefs.theme();
        let edge = if selected {
            l.colors.accent
        } else if resp.hovered() {
            l.colors.outline
        } else {
            l.colors.border
        };
        let s = l.scale;
        let p = ui.painter();
        p.rect(
            r,
            7. * s,
            palette.surface,
            Stroke::new(if selected { 2. * s } else { s }, edge),
            StrokeKind::Inside,
        );
        if selected {
            check(ui, l, x + 49., 303., palette);
        } else {
            p.circle_filled(l.point(x + 49., 303.), 7. * s, palette.accent);
        }
        l.label(ui, x + 49., 329., 14.5, palette.text, t.name());
        if resp.clicked() {
            prefs.set_theme(t);
        }
    }
}
