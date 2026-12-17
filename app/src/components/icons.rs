use carpc_linux::web::Site;
use eframe::egui::*;

fn bytes(site: Site) -> &'static [u8] {
    match site {
        Site::Spotify => include_bytes!("../../../assets/icons/spotify.png"),
        Site::Maps => include_bytes!("../../../assets/icons/maps.png"),
        Site::Netflix => include_bytes!("../../../assets/icons/netflix.png"),
        Site::Hbo => include_bytes!("../../../assets/icons/hbo.png"),
        Site::Hulu => include_bytes!("../../../assets/icons/hulu.png"),
        Site::Youtube => include_bytes!("../../../assets/icons/youtube.png"),
        Site::Steam => include_bytes!("../../../assets/icons/steam.png"),
    }
}
pub fn artwork(ui: &Ui, r: Rect, site: Site) {
    let key = Id::new(("app-icon", site.title()));
    let texture = ui
        .ctx()
        .data(|d| d.get_temp::<TextureHandle>(key))
        .unwrap_or_else(|| {
            let png = image::load_from_memory(bytes(site))
                .expect("bundled app icon")
                .into_rgba8();
            let image = ColorImage::from_rgba_unmultiplied(
                [png.width() as usize, png.height() as usize],
                png.as_raw(),
            );
            let texture = ui
                .ctx()
                .load_texture(site.title(), image, TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(key, texture.clone()));
            texture
        });
    Image::new(&texture)
        .corner_radius(r.width() * 0.22)
        .paint_at(ui, r);
}

#[test]
fn icons_decode() {
    for site in [
        Site::Spotify,
        Site::Maps,
        Site::Netflix,
        Site::Hbo,
        Site::Hulu,
        Site::Youtube,
        Site::Steam,
    ] {
        let image = image::load_from_memory(bytes(site)).unwrap();
        assert_eq!(image.width(), image.height());
    }
}
