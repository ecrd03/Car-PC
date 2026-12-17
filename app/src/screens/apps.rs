use crate::components::{icons, Layout};
use carpc_linux::web::Site;
use eframe::egui::{Rect, Sense, Ui, Vec2};

pub fn draw(ui: &mut Ui, l: &Layout) -> Option<Site> {
    let mut chosen = None;
    for (i, site) in [
        Site::Netflix,
        Site::Hbo,
        Site::Hulu,
        Site::Youtube,
        Site::Steam,
    ]
    .into_iter()
    .enumerate()
    {
        let x = 108. + 146. * i as f32;
        let hit = ui.allocate_rect(l.rect(x - 68., 120., 136., 157.), Sense::click());
        let size = if hit.is_pointer_button_down_on() {
            94.
        } else if hit.hovered() {
            106.
        } else {
            102.
        };
        icons::artwork(
            ui,
            Rect::from_center_size(l.point(x, 180.), Vec2::splat(size * l.scale)),
            site,
        );
        l.label(ui, x, 258., 17., l.colors.text, site.title());
        if hit.clicked() {
            chosen = Some(site);
        }
    }
    l.label(
        ui,
        400.,
        325.,
        13.,
        l.colors.dim,
        "Use video and games while parked",
    );
    chosen
}
