use crate::components::Layout;
use crate::preferences::{Preferences, Stat};
use carpc_linux::Action;
use eframe::egui::{Align2, Sense, Stroke, StrokeKind, Ui};

fn row(ui: &Ui, l: &Layout, cy: f32, title: &str, subtitle: &str) {
    l.card(ui, l.rect(16., cy - 43., 768., 86.), None);
    l.label_align(
        ui,
        36.,
        cy - 10.,
        Align2::LEFT_CENTER,
        17.,
        l.colors.text,
        title,
    );
    l.label_align(
        ui,
        36.,
        cy + 13.,
        Align2::LEFT_CENTER,
        12.,
        l.colors.dim,
        subtitle,
    );
}

#[derive(Clone, Copy)]
pub enum Event {
    Audio(Action),
    Restart,
}

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Tab {
    #[default]
    Style,
    Controls,
    Display,
}

pub fn draw(ui: &mut Ui, l: &Layout, prefs: &mut Preferences, tab: &mut Tab) -> Option<Event> {
    for (i, (title, dest)) in [
        ("Style", Tab::Style),
        ("Controls", Tab::Controls),
        ("Display", Tab::Display),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 24. + i as f32 * 142.;
        let r = l.rect(x, 55., 140., 50.);
        let resp = ui.allocate_rect(r, Sense::click());
        let selected = *tab == dest;
        let col = if selected {
            l.colors.accent
        } else if resp.hovered() {
            l.colors.text
        } else {
            l.colors.dim
        };
        l.label(ui, x + 70., 80., 17., col, title);
        if selected {
            ui.painter().line_segment(
                [l.point(x, 104.), l.point(x + 140., 104.)],
                Stroke::new(3. * l.scale, col),
            );
        }
        if resp.clicked() {
            *tab = dest;
        }
    }
    ui.painter().line_segment(
        [l.point(24., 106.), l.point(776., 106.)],
        Stroke::new(l.scale, l.colors.border),
    );
    if *tab == Tab::Style {
        super::appearance::draw(ui, l, prefs);
        return None;
    }
    if *tab == Tab::Display {
        if std::env::var_os("CARPC_PHONE_SERIAL").is_some() {
            row(ui, l, 176., "Fitted to phone", "Use − and + in Android Maps to zoom the map.");
            return None;
        }
        row(ui, l, 176., "Screen format", "Landscape");
        for (i, (title, wide)) in [("Standard 16:9", false), ("Note20", true)]
            .into_iter()
            .enumerate()
        {
            if l.button(
                ui,
                l.rect(278. + 248. * i as f32, 149., 236., 54.),
                title,
                prefs.note20 == wide,
            ) {
                prefs.note20 = wide;
            }
        }
        let hint = if prefs.note20 {
            "Note20 uses the available screen width, up to 20:9."
        } else {
            "Standard centers the dashboard in a 16:9 frame."
        };
        l.label_align(
            ui,
            36.,
            250.,
            Align2::LEFT_CENTER,
            16.,
            l.colors.secondary,
            hint,
        );
        return None;
    }
    let count = prefs.stats().len();
    let full = count == Preferences::LIMIT;
    let hint = if full {
        "Deselect one to swap".to_owned()
    } else {
        format!("{} of {} shown", count, Preferences::LIMIT)
    };
    row(ui, l, 182., "Map stats", &hint);
    for (i, stat) in Stat::ALL.into_iter().enumerate() {
        let selected = prefs.stats().contains(&stat);
        let r = l.rect(200. + i as f32 * 114., 155., 104., 54.);
        if full && !selected {
            // Reserve the hit region so control IDs stay stable across rapid taps.
            let _ = ui.allocate_rect(r, Sense::click());
            ui.painter().rect_stroke(
                r,
                10. * l.scale,
                Stroke::new(l.scale, l.colors.border),
                StrokeKind::Inside,
            );
            l.label(
                ui,
                252. + i as f32 * 114.,
                182.,
                15.,
                l.colors.dim,
                stat.name(),
            );
        } else if l.button(ui, r, stat.name(), selected) {
            prefs.toggle(stat);
        }
    }
    row(ui, l, 308., "Audio & System", "Volume & refresh");
    if let Some(action) = super::audio::draw(ui, l) {
        return Some(Event::Audio(action));
    }
    ui.painter().line_segment(
        [l.point(616., 286.), l.point(616., 330.)],
        Stroke::new(1. * l.scale, l.colors.border),
    );
    if l.restart_button(ui, l.rect(628., 281., 138., 54.)) {
        return Some(Event::Restart);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::Palette;
    use crate::preferences::{Style, Theme};
    use eframe::egui::{
        self, pos2, vec2, CentralPanel, Context, Event, Modifiers, PointerButton, RawInput, Rect,
    };
    use std::cell::Cell;

    #[test]
    fn touch_controls_select_themes_and_replace_map_stats() {
        let ctx = Context::default();
        let mut prefs = Preferences::default();
        let tab = Cell::new(Tab::Style);
        let frame = |prefs: &mut Preferences, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(800., 450.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let l = Layout::new(
                            ui.max_rect(),
                            Palette::new(prefs.theme()),
                            prefs.style,
                            prefs.note20,
                        );
                        let mut page = tab.get();
                        assert!(draw(ui, &l, prefs, &mut page).is_none());
                        tab.set(page);
                    });
            });
        };
        frame(&mut prefs, vec![]);
        let tap = |prefs: &mut Preferences, x, y| {
            let pos = pos2(x, y);
            for pressed in [true, false] {
                frame(
                    prefs,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::default(),
                        },
                    ],
                );
            }
        };
        for (i, style) in Style::ALL.into_iter().enumerate() {
            tap(&mut prefs, 105. + i as f32 * 191., 165.);
            assert_eq!(prefs.style, style);
            for (j, theme) in Theme::ALL.into_iter().enumerate() {
                tap(&mut prefs, 73. + j as f32 * 109., 310.);
                assert_eq!(prefs.theme(), theme);
            }
        }
        tap(&mut prefs, 365., 82.);
        frame(&mut prefs, vec![]);
        tap(&mut prefs, 640., 176.);
        assert!(prefs.note20);
        tap(&mut prefs, 390., 176.);
        assert!(!prefs.note20);
        tap(&mut prefs, 225., 82.);
        frame(&mut prefs, vec![]);
        tap(&mut prefs, 707., 182.);
        assert!(!prefs.stats().contains(&Stat::Coolant));
        tap(&mut prefs, 480., 182.);
        tap(&mut prefs, 707., 182.);
        assert_eq!(
            prefs.stats(),
            &[Stat::Range, Stat::Fuel, Stat::Speed, Stat::Coolant]
        );
    }

    #[test]
    fn refresh_button_in_settings_triggers_restart() {
        let ctx = Context::default();
        let mut prefs = Preferences::default();
        let mut got_restart = false;
        let run_step = |prefs: &mut Preferences, events, got_restart: &mut bool| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(800., 450.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let l = Layout::new(
                            ui.max_rect(),
                            Palette::new(prefs.theme()),
                            prefs.style,
                            prefs.note20,
                        );
                        if matches!(
                            draw(ui, &l, prefs, &mut Tab::Controls),
                            Some(super::Event::Restart)
                        ) {
                            *got_restart = true;
                        }
                    });
            });
        };
        run_step(&mut prefs, vec![], &mut got_restart);
        let pos = pos2(697., 308.);
        for pressed in [true, false] {
            run_step(
                &mut prefs,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::default(),
                    },
                ],
                &mut got_restart,
            );
        }
        assert!(got_restart);
    }
}
