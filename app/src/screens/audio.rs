use crate::components::Layout;
use carpc_linux::Action;
use eframe::egui::{epaint::PathShape, *};

#[derive(Clone, Copy)]
enum AudioGlyph {
    Down,
    Mute,
    Up,
}

pub fn draw(ui: &mut Ui, l: &Layout) -> Option<Action> {
    for (i, (text, action, glyph)) in [
        ("Lower", Action::Quieter, AudioGlyph::Down),
        ("Mute", Action::Mute, AudioGlyph::Mute),
        ("Raise", Action::Louder, AudioGlyph::Up),
    ]
    .into_iter()
    .enumerate()
    {
        let r = l.rect(200. + i as f32 * 138., 281., 128., 54.);
        let clicked = l.button(ui, r, text, false);
        draw_audio_glyph(
            ui.painter(),
            r.left_center() + vec2(20. * l.scale, 0.),
            7.5 * l.scale,
            glyph,
            l.colors.accent,
        );
        if clicked {
            return Some(action);
        }
    }
    None
}
fn draw_audio_glyph(p: &Painter, c: Pos2, r: f32, glyph: AudioGlyph, color: Color32) {
    let sw = (r * 0.22).max(1.8);
    let stroke = Stroke::new(sw, color);
    match glyph {
        AudioGlyph::Down => {
            p.line_segment(
                [pos2(c.x - r * 0.72, c.y), pos2(c.x + r * 0.72, c.y)],
                stroke,
            );
        }
        AudioGlyph::Up => {
            p.line_segment(
                [pos2(c.x - r * 0.72, c.y), pos2(c.x + r * 0.72, c.y)],
                stroke,
            );
            p.line_segment(
                [pos2(c.x, c.y - r * 0.72), pos2(c.x, c.y + r * 0.72)],
                stroke,
            );
        }
        AudioGlyph::Mute => {
            let cone = vec![
                pos2(c.x - r * 0.80, c.y - r * 0.28),
                pos2(c.x - r * 0.42, c.y - r * 0.28),
                pos2(c.x + r * 0.02, c.y - r * 0.70),
                pos2(c.x + r * 0.02, c.y + r * 0.70),
                pos2(c.x - r * 0.42, c.y + r * 0.28),
                pos2(c.x - r * 0.80, c.y + r * 0.28),
            ];
            p.add(Shape::Path(PathShape::closed_line(cone, stroke)));
            // Crisp 'X' beside cone
            p.line_segment(
                [
                    pos2(c.x + r * 0.28, c.y - r * 0.34),
                    pos2(c.x + r * 0.82, c.y + r * 0.34),
                ],
                stroke,
            );
            p.line_segment(
                [
                    pos2(c.x + r * 0.82, c.y - r * 0.34),
                    pos2(c.x + r * 0.28, c.y + r * 0.34),
                ],
                stroke,
            );
        }
    }
}
