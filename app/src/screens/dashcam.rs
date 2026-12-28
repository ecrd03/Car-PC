use crate::components::{Layout, *};
use carpc_linux::camera::{Feed, Lens, SIZE};
use eframe::egui::{self, *};
use std::process::{ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Dashcam {
    wifi: Option<ChildStdin>,
    lens: Lens,
    feed: Option<Feed>,
    texture: Option<egui::TextureHandle>,
    error: Option<String>,
    last: Option<Instant>,
}

impl Dashcam {
    pub fn close(&mut self) {
        self.wifi = None;
        self.reset_feed();
    }

    fn reset_feed(&mut self) {
        self.feed = None;
        self.texture = None;
        self.error = None;
        self.last = None;
    }

    fn update(&mut self, ui: &Ui) -> Result<(), String> {
        if self.feed.is_none() {
            self.feed = Some(Feed::open(self.lens)?);
            self.last = Some(Instant::now());
        }
        if let Some(rgb) = self.feed.as_ref().unwrap().frame()? {
            let frame = egui::ColorImage::from_rgb(SIZE, &rgb);
            if let Some(t) = &mut self.texture {
                t.set(frame, Default::default())
            } else {
                self.texture = Some(ui.ctx().load_texture("dashcam", frame, Default::default()))
            }
            self.last = Some(Instant::now());
        }
        if self
            .last
            .is_some_and(|t| t.elapsed() > Duration::from_secs(2))
        {
            return Err("No current camera signal".into());
        }
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        Ok(())
    }

    pub fn draw(&mut self, ui: &mut Ui, l: &Layout) {
        if self.wifi.is_none() {
            if let Ok(mut helper) = Command::new("bash")
                .args(["-c", include_str!("../../../scripts/dashcam-wifi.sh")])
                .stdin(Stdio::piped())
                .spawn()
            {
                self.wifi = helper.stdin.take();
                std::thread::spawn(move || helper.wait());
            }
        }
        // Right camera selector panel card
        l.card(ui, l.rect(590., 62., 190., 288.), Some(RED));
        l.label(ui, 685., 92., 11.5, l.colors.accent, "CAMERA  FEED");
        l.label(ui, 685., 112., 17., l.colors.text, self.lens.name());

        for (i, lens) in [Lens::Front, Lens::Rear].into_iter().enumerate() {
            if l.button(
                ui,
                l.rect(608., 142. + i as f32 * 64., 154., 52.),
                lens.name(),
                lens == self.lens,
            ) {
                self.reset_feed();
                self.lens = lens;
            }
        }

        if self.error.is_none() {
            if let Err(e) = self.update(ui) {
                self.reset_feed();
                self.error = Some(e);
            }
        }

        // Main camera viewport bezel
        let frame_rect = l.rect(20., 62., 556., 288.);
        l.card(ui, frame_rect, None);
        let rect = frame_rect.shrink(6. * l.scale);
        let p = ui.painter();

        if let Some(t) = &self.texture {
            p.image(
                t.id(),
                egui::Rect::from_center_size(
                    rect.center(),
                    t.size_vec2() * (rect.size() / t.size_vec2()).min_elem(),
                ),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
            l.status_pill(ui, 88., 84., 104., 22., RED, "LIVE  FEED", l.colors.text);
        } else {
            p.rect_filled(rect, 10. * l.scale, l.colors.surface);
            l.label(
                ui,
                298.,
                184.,
                20.,
                l.colors.text,
                self.error.as_deref().unwrap_or("Connecting…"),
            );
            if self.error.is_some() && l.button(ui, l.rect(223., 218., 150., 46.), "Retry", true) {
                self.reset_feed();
            }
        }

        let (dot, note) = if self.texture.is_some() {
            (GREEN, "PREVIEW  •  LIVE")
        } else {
            (l.colors.muted, "PREVIEW  ONLY")
        };
        l.status_pill(ui, 685., 314., 146., 24., dot, note, l.colors.dim);
    }
}
