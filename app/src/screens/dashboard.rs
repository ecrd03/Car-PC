use crate::components::{Layout, *};
use crate::preferences::{Stat, Style};
use carpc_core::VehicleStats;
use eframe::egui::{epaint::PathShape, *};

fn value(n: Option<impl ToString>, unit: &str) -> String {
    format!(
        "{}{}",
        n.map_or_else(|| "—".into(), |v| v.to_string()),
        unit
    )
}

fn raw_num(n: Option<impl ToString>) -> String {
    n.map_or_else(|| "—".into(), |v| v.to_string())
}

/// Top telemetry bar shown above Google Maps / GPS view.
pub fn strip(ui: &Ui, l: &Layout, s: VehicleStats, stats: &[Stat]) {
    if stats.is_empty() {
        return;
    }
    let step = (574. / stats.len() as f32).min(195.);
    for (i, stat) in stats.iter().enumerate() {
        let (val, accent) = match stat {
            Stat::Range => (value(s.range_mi, " mi"), l.colors.accent),
            Stat::Fuel => (value(s.fuel_percent, "%"), GREEN),
            Stat::Oil => (value(s.oil_f, " °F"), AMBER),
            Stat::Speed => (value(s.mph, " mph"), l.colors.text),
            Stat::Coolant => (value(s.coolant_f, " °F"), BLUE),
        };
        let accent = l.colors.highlight(accent);
        let label = stat.name().to_uppercase();
        let x = 16. + i as f32 * step;
        let r = l.rect(x, 8., step - 8., 40.);
        let p = ui.painter();
        if l.style != Style::Original {
            if i > 0 {
                p.line_segment(
                    [l.point(x - 4., 12.), l.point(x - 4., 44.)],
                    Stroke::new(l.scale, l.colors.border),
                );
            }
            let compact = l.style == Style::Tape;
            l.label_align(
                ui,
                x + 10.,
                17.,
                Align2::LEFT_CENTER,
                12.,
                l.colors.dim,
                if compact {
                    label
                } else {
                    stat.name().to_string()
                },
            );
            l.label_mono(
                ui,
                x + 10.,
                36.,
                Align2::LEFT_CENTER,
                16.,
                l.colors.accent,
                val,
            );
            continue;
        }
        let rad = 10. * l.scale;
        p.rect(
            r,
            rad,
            l.colors.surface,
            Stroke::new(1. * l.scale, l.colors.border),
            StrokeKind::Inside,
        );
        // Subtle left accent tick
        let tick = Rect::from_min_size(
            pos2(r.left() + 6. * l.scale, r.top() + 9. * l.scale),
            vec2(2.5 * l.scale, 22. * l.scale),
        );
        p.rect_filled(tick, 1.5 * l.scale, accent);

        l.label_align(
            ui,
            x + 17.,
            19.,
            Align2::LEFT_CENTER,
            9.5,
            l.colors.dim,
            label,
        );
        l.label_mono(
            ui,
            x + 17.,
            36.,
            Align2::LEFT_CENTER,
            15.,
            l.colors.text,
            val,
        );
    }
}

/// Full Lexus IS 300 F SPORT OBD-2 Telemetry & Speedometer Cluster.
pub fn draw(ui: &Ui, l: &Layout, s: VehicleStats) {
    if l.style != Style::Original {
        draw_readings(ui, l, s);
        return;
    }
    draw_speedometer_hero(ui, l, s.mph);

    // 2x2 sculpted OBD-2 telemetry stat cards
    let range_frac = s.range_mi.map(|v| (v as f32 / 400.0).clamp(0.0, 1.0));
    let (range_accent, range_state) = match s.range_mi {
        None => (l.colors.accent, "AWAITING OBD-2"),
        Some(v) if v < 45 => (RED, "LOW RANGE"),
        Some(v) if v < 100 => (AMBER, "MODERATE"),
        Some(_) => (l.colors.accent, "NORMAL"),
    };
    draw_stat_card(
        ui,
        l,
        304.,
        68.,
        "RANGE LEFT",
        &raw_num(s.range_mi),
        "mi",
        range_frac,
        range_accent,
        range_state,
        StatIcon::Range,
    );

    let fuel_frac = s.fuel_percent.map(|v| (v as f32 / 100.0).clamp(0.0, 1.0));
    let (fuel_accent, fuel_state) = match s.fuel_percent {
        None => (GREEN, "AWAITING OBD-2"),
        Some(v) if v <= 15 => (RED, "REFUEL SOON"),
        Some(v) if v <= 30 => (AMBER, "LOW FUEL"),
        Some(_) => (GREEN, "OPTIMAL"),
    };
    draw_stat_card(
        ui,
        l,
        548.,
        68.,
        "FUEL LEVEL",
        &raw_num(s.fuel_percent),
        "%",
        fuel_frac,
        fuel_accent,
        fuel_state,
        StatIcon::Fuel,
    );

    let oil_frac = s
        .oil_f
        .map(|v| ((v as f32 - 100.0) / 170.0).clamp(0.0, 1.0));
    let (oil_accent, oil_state) = match s.oil_f {
        None => (AMBER, "AWAITING OBD-2"),
        Some(v) if v >= 245 => (RED, "HIGH TEMP"),
        Some(v) if v < 150 => (BLUE, "WARMING UP"),
        Some(_) => (GREEN, "OPTIMAL"),
    };
    draw_stat_card(
        ui,
        l,
        304.,
        214.,
        "OIL TEMP",
        &raw_num(s.oil_f),
        "°F",
        oil_frac,
        oil_accent,
        oil_state,
        StatIcon::Oil,
    );

    let cool_frac = s
        .coolant_f
        .map(|v| ((v as f32 - 100.0) / 145.0).clamp(0.0, 1.0));
    let (cool_accent, cool_state) = match s.coolant_f {
        None => (BLUE, "AWAITING OBD-2"),
        Some(v) if v >= 225 => (RED, "OVERHEAT"),
        Some(v) if v < 160 => (BLUE, "WARMING UP"),
        Some(_) => (GREEN, "NORMAL"),
    };
    draw_stat_card(
        ui,
        l,
        548.,
        214.,
        "COOLANT TEMP",
        &raw_num(s.coolant_f),
        "°F",
        cool_frac,
        cool_accent,
        cool_state,
        StatIcon::Coolant,
    );
}

fn draw_readings(ui: &Ui, l: &Layout, stats: VehicleStats) {
    let c = l.colors;
    let p = ui.painter();
    let readings = [
        ("Range left", value(stats.range_mi, " mi")),
        ("Fuel level", value(stats.fuel_percent, "%")),
        ("Oil temperature", value(stats.oil_f, " °F")),
        ("Coolant temperature", value(stats.coolant_f, " °F")),
    ];
    let speed = raw_num(stats.mph);
    if l.style == Style::Tape {
        l.card(ui, l.rect(20., 77., 760., 245.), None);
        l.label_mono(
            ui,
            154.,
            116.,
            Align2::CENTER_CENTER,
            15.,
            c.dim,
            "GPS SPEED",
        );
        l.label_mono(ui, 154., 190., Align2::CENTER_CENTER, 75., c.accent, speed);
        l.label_mono(ui, 154., 265., Align2::CENTER_CENTER, 18., c.dim, "M P H");
        p.line_segment(
            [l.point(285., 97.), l.point(285., 300.)],
            Stroke::new(l.scale, c.border),
        );
        for (i, (name, val)) in readings.iter().enumerate() {
            let y = 124. + i as f32 * 51.;
            l.label_mono(
                ui,
                312.,
                y,
                Align2::LEFT_CENTER,
                15.,
                c.secondary,
                name.to_uppercase(),
            );
            l.label_mono(ui, 744., y, Align2::RIGHT_CENTER, 24., c.accent, val);
        }
    } else if l.style == Style::Flow {
        l.card(ui, l.rect(20., 80., 264., 254.), None);
        l.label(ui, 152., 130., 16., c.dim, "GPS speed");
        l.label(ui, 152., 201., 76., c.accent, speed);
        l.label(ui, 152., 272., 19., c.secondary, "mph");
        for (i, (name, val)) in readings.iter().enumerate() {
            let x = 302. + (i % 2) as f32 * 246.;
            let y = 80. + (i / 2) as f32 * 135.;
            l.card(ui, l.rect(x, y, 230., 119.), None);
            l.label_align(ui, x + 20., y + 32., Align2::LEFT_CENTER, 15., c.dim, name);
            l.label_align(ui, x + 20., y + 77., Align2::LEFT_CENTER, 31., c.text, val);
        }
    } else {
        l.label(ui, 163., 135., 17., c.dim, "GPS speed");
        l.label(ui, 163., 203., 76., c.text, speed);
        l.label(ui, 163., 270., 18., c.dim, "mph");
        p.line_segment(
            [l.point(305., 90.), l.point(305., 320.)],
            Stroke::new(l.scale, c.border),
        );
        for (i, (name, val)) in readings.iter().enumerate() {
            let y = 115. + i as f32 * 60.;
            if i > 0 {
                p.line_segment(
                    [l.point(348., y - 30.), l.point(750., y - 30.)],
                    Stroke::new(l.scale, c.border),
                );
            }
            l.label_align(ui, 348., y, Align2::LEFT_CENTER, 17., c.secondary, name);
            l.label_align(ui, 750., y, Align2::RIGHT_CENTER, 23., c.text, val);
        }
    }
}

fn draw_speedometer_hero(ui: &Ui, l: &Layout, mph: Option<u16>) {
    let card_r = l.rect(20., 68., 268., 278.);
    l.card(ui, card_r, None);

    let p = ui.painter();
    let sc = l.scale;
    let center = l.point(154., 204.);
    let radius = 92. * sc;

    // Top subtle badge inside the speedometer card
    l.label(
        ui,
        154.,
        88.,
        10.5,
        l.colors.accent,
        "F SPORT  •  TELEMETRY",
    );

    // Outer metallic gauge ring (270 degrees: from 225° down-left clockwise to -45° down-right)
    let start_deg: f32 = 225.0;
    let sweep_deg: f32 = 270.0;
    let steps = 54;
    let track_pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = (start_deg - sweep_deg * (i as f32 / steps as f32)).to_radians();
            pos2(center.x + radius * a.cos(), center.y - radius * a.sin())
        })
        .collect();
    p.add(Shape::Path(PathShape::line(
        track_pts,
        Stroke::new(8.5 * sc, l.colors.border),
    )));

    // Subtle redline zone along last 18% of gauge arc (130-160 mph)
    let red_start = (steps as f32 * 0.82) as usize;
    let red_pts: Vec<Pos2> = (red_start..=steps)
        .map(|i| {
            let a = (start_deg - sweep_deg * (i as f32 / steps as f32)).to_radians();
            pos2(center.x + radius * a.cos(), center.y - radius * a.sin())
        })
        .collect();
    p.add(Shape::Path(PathShape::line(
        red_pts,
        Stroke::new(8.5 * sc, alpha(RED, 70)),
    )));

    // Precision tick marks around the dial (0..160 mph, every 10 mph)
    for t in 0..=16 {
        let frac = t as f32 / 16.0;
        let a = (start_deg - sweep_deg * frac).to_radians();
        let major = t % 2 == 0;
        let r_out = radius - 8. * sc;
        let r_in = radius - (if major { 17. } else { 13. }) * sc;
        let col = if t >= 13 {
            alpha(RED, if major { 210 } else { 130 })
        } else if major {
            alpha(l.colors.secondary, 160)
        } else {
            alpha(l.colors.dim, 95)
        };
        p.line_segment(
            [
                pos2(center.x + r_in * a.cos(), center.y - r_in * a.sin()),
                pos2(center.x + r_out * a.cos(), center.y - r_out * a.sin()),
            ],
            Stroke::new((if major { 1.8 } else { 1.1 }) * sc, col),
        );
    }

    // Active luminous speed arc when speed is present
    let speed_frac = mph
        .map(|v| (v as f32 / 160.0).clamp(0.0, 1.0))
        .unwrap_or(0.0);
    if speed_frac > 0.005 {
        let active_steps = ((steps as f32 * speed_frac).ceil() as usize).max(2);
        let active_col = if speed_frac > 0.80 {
            RED
        } else {
            l.colors.accent
        };
        let active_pts: Vec<Pos2> = (0..=active_steps)
            .map(|i| {
                let f = (i as f32 / active_steps as f32) * speed_frac;
                let a = (start_deg - sweep_deg * f).to_radians();
                pos2(center.x + radius * a.cos(), center.y - radius * a.sin())
            })
            .collect();
        // Outer glow + crisp core arc
        p.add(Shape::Path(PathShape::line(
            active_pts.clone(),
            Stroke::new(13. * sc, alpha(active_col, 48)),
        )));
        p.add(Shape::Path(PathShape::line(
            active_pts.clone(),
            Stroke::new(7.5 * sc, active_col),
        )));
        if let Some(&tip) = active_pts.last() {
            p.circle_filled(tip, 5. * sc, l.colors.text);
        }
    }

    // Inner subtle bezel ring
    p.circle_stroke(
        center,
        66. * sc,
        Stroke::new(1. * sc, alpha(l.colors.outline, 110)),
    );

    // Huge crisp tabular speed readout
    let speed_str = raw_num(mph);
    l.label_mono(
        ui,
        154.,
        196.,
        Align2::CENTER_CENTER,
        52.,
        l.colors.text,
        speed_str,
    );
    l.label(ui, 154., 234., 13., l.colors.dim, "M P H");

    // Live / Standby bottom indicator pill inside speedometer card
    let (dot, txt, txt_col) = if mph.is_some() {
        (GREEN, "GPS SPEED  •  LIVE", l.colors.secondary)
    } else {
        (l.colors.muted, "SPEED  •  STANDBY", l.colors.dim)
    };
    l.status_pill(ui, 154., 318., 162., 24., dot, txt, txt_col);
}

#[derive(Clone, Copy)]
enum StatIcon {
    Range,
    Fuel,
    Oil,
    Coolant,
}

#[allow(clippy::too_many_arguments)]
fn draw_stat_card(
    ui: &Ui,
    l: &Layout,
    x: f32,
    y: f32,
    title: &str,
    num: &str,
    unit: &str,
    progress: Option<f32>,
    accent: Color32,
    status: &str,
    icon: StatIcon,
) {
    let accent = if accent == RED {
        RED
    } else {
        l.colors.highlight(accent)
    };
    let w = 232.;
    let h = 132.;
    let r = l.rect(x, y, w, h);
    l.card(ui, r, Some(accent));

    let p = ui.painter();
    let sc = l.scale;

    // Uppercase tracked metric title next to the left accent bar
    l.label_align(
        ui,
        x + 24.,
        y + 21.,
        Align2::LEFT_CENTER,
        11.5,
        l.colors.dim,
        title,
    );

    // Mini Samsung One UI squircle icon badge on top-right of each stat card
    let badge_rect = l.rect(x + w - 44., y + 12., 30., 30.);
    draw_squircle(
        p,
        badge_rect,
        3.6,
        alpha(accent, 30),
        Stroke::new(1. * sc, alpha(accent, 110)),
    );
    draw_stat_icon(p, badge_rect.center(), 8. * sc, icon, accent);

    // Bold high-contrast tabular numeral + cleanly separated unit
    let has_val = num != "—";
    let num_col = if has_val { l.colors.text } else { l.colors.dim };
    let num_galley = p.layout_no_wrap(num.to_string(), FontId::monospace(38. * sc), num_col);
    let num_pos = l.point(x + 22., y + 44.);
    let num_w = num_galley.size().x;
    p.galley(num_pos, num_galley, num_col);

    // Unit aligned smoothly to baseline beside the big number
    p.text(
        pos2(num_pos.x + num_w + 6. * sc, num_pos.y + 24. * sc),
        Align2::LEFT_CENTER,
        unit,
        FontId::proportional(15. * sc),
        if has_val {
            l.colors.dim
        } else {
            l.colors.muted
        },
    );

    // Visual gauge progress bar near the bottom of the card
    let bar_rect = l.rect(x + 22., y + 96., w - 44., 6.);
    let bar_rad = 3. * sc;
    p.rect_filled(bar_rect, bar_rad, l.colors.border);
    if let Some(frac) = progress {
        let fill_w = (bar_rect.width() * frac.max(0.04)).min(bar_rect.width());
        let fill_rect = Rect::from_min_size(bar_rect.min, vec2(fill_w, bar_rect.height()));
        p.rect_filled(fill_rect, bar_rad, accent);
        p.rect_filled(
            fill_rect.expand(1.5 * sc),
            bar_rad + 1.5 * sc,
            alpha(accent, 45),
        );
    }

    // Crisp status footer (LED + label)
    let dot_pos = l.point(x + 26., y + 115.);
    let dot_col = if has_val { accent } else { l.colors.muted };
    p.circle_filled(dot_pos, 3.0 * sc, dot_col);
    l.label_align(
        ui,
        x + 35.,
        y + 115.,
        Align2::LEFT_CENTER,
        10.0,
        if has_val {
            l.colors.secondary
        } else {
            l.colors.muted
        },
        status,
    );
}

fn draw_stat_icon(p: &Painter, c: Pos2, r: f32, icon: StatIcon, color: Color32) {
    let sw = (r * 0.20).max(1.3);
    let stroke = Stroke::new(sw, color);
    match icon {
        StatIcon::Range => {
            // Winding road / route arrow
            p.circle_stroke(pos2(c.x - r * 0.45, c.y + r * 0.45), r * 0.25, stroke);
            p.circle_filled(pos2(c.x + r * 0.45, c.y - r * 0.45), r * 0.24, color);
            let path = vec![
                pos2(c.x - r * 0.20, c.y + r * 0.45),
                pos2(c.x + r * 0.25, c.y + r * 0.45),
                pos2(c.x - r * 0.25, c.y - r * 0.45),
                pos2(c.x + r * 0.22, c.y - r * 0.45),
            ];
            p.add(Shape::Path(PathShape::line(path, stroke)));
        }
        StatIcon::Fuel => {
            // Clean fuel pump silhouette
            let body = Rect::from_center_size(pos2(c.x - r * 0.12, c.y), vec2(r * 1.05, r * 1.45));
            p.rect_stroke(body, r * 0.18, stroke, StrokeKind::Inside);
            p.line_segment(
                [
                    pos2(body.left() + r * 0.2, body.top() + r * 0.45),
                    pos2(body.right() - r * 0.2, body.top() + r * 0.45),
                ],
                stroke,
            );
            // Hose on right
            let hose = vec![
                pos2(body.right(), c.y - r * 0.2),
                pos2(body.right() + r * 0.36, c.y - r * 0.2),
                pos2(body.right() + r * 0.36, c.y + r * 0.48),
            ];
            p.add(Shape::Path(PathShape::line(hose, stroke)));
        }
        StatIcon::Oil => {
            // Sleek oil droplet
            let drop = vec![
                pos2(c.x, c.y - r * 0.85),
                pos2(c.x + r * 0.62, c.y + r * 0.15),
                pos2(c.x + r * 0.45, c.y + r * 0.65),
                pos2(c.x, c.y + r * 0.82),
                pos2(c.x - r * 0.45, c.y + r * 0.65),
                pos2(c.x - r * 0.62, c.y + r * 0.15),
            ];
            p.add(Shape::Path(PathShape::closed_line(drop, stroke)));
        }
        StatIcon::Coolant => {
            // Thermometer bulb + stem
            p.line_segment(
                [pos2(c.x, c.y - r * 0.82), pos2(c.x, c.y + r * 0.35)],
                Stroke::new(sw * 1.2, color),
            );
            p.circle_filled(pos2(c.x, c.y + r * 0.52), r * 0.36, color);
            for dy in [-0.45, -0.10] {
                p.line_segment(
                    [
                        pos2(c.x + r * 0.28, c.y + r * dy),
                        pos2(c.x + r * 0.62, c.y + r * dy),
                    ],
                    stroke,
                );
            }
        }
    }
}

#[test]
fn missing_is_not_zero() {
    assert_eq!(value(None::<u8>, "%"), "—%");
    assert_eq!(value(Some(0), "%"), "0%");
}
