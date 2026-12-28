use crate::components::{Layout, *};
use eframe::egui::*;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{mpsc, Arc, Condvar, Mutex},
    time::Instant,
};

type Tile = (u32, i32, i32);

const WORKER_THREADS: usize = 6;
const MAX_CACHED_TEXTURES: usize = 256;
// Default fallback coordinates when browsing the GPS map before a USB GPS fix arrives.
const DEFAULT_CENTER: (f64, f64) = (37.7749, -122.4194);

fn load((z, x, y): Tile) -> Option<ColorImage> {
    let dir = std::path::PathBuf::from(std::env::var_os("HOME")?).join(".cache/carpc");
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join(format!("{z}-{x}-{y}.png"));
    let fresh = file
        .metadata()
        .ok()
        .and_then(|m| m.modified().ok()?.elapsed().ok())
        .is_some_and(|a| a.as_secs() < 604_800);
    if !fresh {
        if let Ok(out) = std::process::Command::new("curl")
            .args([
                "-fsS",
                "--http2",
                "--compressed",
                "--connect-timeout",
                "3",
                "--max-time",
                "6",
                "-A",
                "CarPC-IS300/0.1 (Linux desktop GPS viewer)",
                &format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png"),
            ])
            .output()
        {
            if out.status.success() && out.stdout.starts_with(b"\x89PNG") {
                let _ = std::fs::write(&file, &out.stdout);
            }
        }
    }
    let img = image::open(&file).ok()?.into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}

struct TileQueue {
    pending: VecDeque<Tile>,
    queued: HashSet<Tile>,
    closed: bool,
}

pub struct Tracker {
    queue: Arc<(Mutex<TileQueue>, Condvar)>,
    rx: mpsc::Receiver<(Tile, Option<ColorImage>)>,
    tiles: HashMap<Tile, (Instant, Option<TextureHandle>)>,
    in_flight: HashSet<Tile>,
    zoom: u32,
    center: (f64, f64),
    follow_gps: bool,
    pinch: f32,
    scroll_accum: f32,
}

impl Drop for Tracker {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.queue;
        if let Ok(mut q) = lock.lock() {
            q.closed = true;
            q.pending.clear();
            cvar.notify_all();
        }
    }
}

impl Tracker {
    pub fn new(ctx: Context) -> Self {
        let queue = Arc::new((
            Mutex::new(TileQueue {
                pending: VecDeque::new(),
                queued: HashSet::new(),
                closed: false,
            }),
            Condvar::new(),
        ));
        let (results, rx) = mpsc::channel();

        // 6 concurrent workers with LIFO viewport priority so visible tiles load first.
        for _ in 0..WORKER_THREADS {
            let q = Arc::clone(&queue);
            let tx = results.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || loop {
                let tile = {
                    let (lock, cvar) = &*q;
                    let mut guard = match lock.lock() {
                        Ok(g) => g,
                        Err(_) => break,
                    };
                    while guard.pending.is_empty() && !guard.closed {
                        guard = match cvar.wait(guard) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    }
                    if guard.closed {
                        break;
                    }
                    let t = guard.pending.pop_front();
                    if let Some(tile) = t {
                        guard.queued.remove(&tile);
                    }
                    t
                };
                if let Some(key) = tile {
                    if tx.send((key, load(key))).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        }

        Self {
            queue,
            rx,
            tiles: HashMap::new(),
            in_flight: HashSet::new(),
            zoom: 13,
            center: DEFAULT_CENTER,
            follow_gps: true,
            pinch: 0.0,
            scroll_accum: 0.0,
        }
    }

    fn request_tile(&mut self, key: Tile) {
        if self.in_flight.contains(&key) {
            return;
        }
        let (lock, cvar) = &*self.queue;
        if let Ok(mut q) = lock.lock() {
            if q.queued.insert(key) {
                // Push front so newest viewport tiles jump ahead of stale pan/zoom requests.
                q.pending.push_front(key);
                // Cap backlog so rapid zooming never builds up a huge stale queue.
                while q.pending.len() > 48 {
                    if let Some(old) = q.pending.pop_back() {
                        q.queued.remove(&old);
                        self.in_flight.remove(&old);
                    }
                }
                self.in_flight.insert(key);
                cvar.notify_one();
            }
        }
    }

    fn evict_if_needed(&mut self) {
        if self.tiles.len() <= MAX_CACHED_TEXTURES {
            return;
        }
        let mut entries: Vec<(Tile, Instant)> = self
            .tiles
            .iter()
            .map(|(&k, (t, _))| (k, *t))
            .collect();
        entries.sort_by_key(|(_, t)| *t);
        let drop_count = self.tiles.len().saturating_sub(MAX_CACHED_TEXTURES - 32);
        for (k, _) in entries.into_iter().take(drop_count) {
            self.tiles.remove(&k);
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, l: &Layout, area: Rect, fix: Option<(f64, f64)>, media_zoom: f32) {
        if let Some(pos) = fix {
            if self.follow_gps {
                self.center = pos;
            }
        }

        // Drain all completed tiles from worker pool.
        let now = Instant::now();
        for (key, img) in self.rx.try_iter() {
            self.in_flight.remove(&key);
            if let Some(color_img) = img {
                let tex = ui.ctx().load_texture(
                    format!("osm-{}-{}-{}", key.0, key.1, key.2),
                    color_img,
                    TextureOptions::LINEAR,
                );
                self.tiles.insert(key, (now, Some(tex)));
            } else {
                self.tiles.insert(key, (now, None));
            }
        }
        self.evict_if_needed();

        // Smooth drag-to-pan and scroll-wheel zoom directly on the map canvas.
        let map_resp = ui.interact(area, ui.id().with("gps_map_canvas"), Sense::click_and_drag());
        let side = 256. * l.scale * media_zoom;
        let n = (1u64 << self.zoom) as f64;

        let old_zoom = self.zoom;
        let touch = ui.input(|i| i.multi_touch()).filter(|t| area.contains(t.center_pos));
        if let Some(t) = touch {
            self.pinch += t.zoom_delta.log2();
            if self.pinch.abs() >= 0.7 {
                self.zoom = (self.zoom as i32 + self.pinch.signum() as i32).clamp(3, 19) as u32;
                self.pinch = 0.0;
            }
        } else {
            self.pinch = 0.0;
        }
        if map_resp.double_clicked() {
            self.zoom = (self.zoom + 1).min(19);
        }
        // Respond from the first motion without waiting for the click/drag threshold.
        if map_resp.is_pointer_button_down_on() && touch.is_none() {
            let delta = ui.input(|i| {
                if i.pointer.any_pressed() { Vec2::ZERO } else { i.pointer.delta() }
            });
            if delta.length_sq() > 0.01 {
                self.follow_gps = false;
                let (cx, cy) = latlon_to_tile(self.center.0, self.center.1, n);
                let nx = cx - (delta.x as f64) / (side as f64);
                let ny = (cy - (delta.y as f64) / (side as f64)).clamp(0.0, n);
                self.center = tile_to_latlon(nx, ny, n);
            }
        }

        if map_resp.hovered() && touch.is_none() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                self.scroll_accum += scroll;
                if self.scroll_accum >= 28.0 {
                    self.zoom = (self.zoom + 1).min(19);
                    self.scroll_accum = 0.0;
                } else if self.scroll_accum <= -28.0 {
                    self.zoom = self.zoom.saturating_sub(1).max(3);
                    self.scroll_accum = 0.0;
                }
            }
        }

        let n = (1u64 << self.zoom) as f64;
        if self.zoom != old_zoom {
            let focus = touch.map(|t| t.center_pos).or_else(|| map_resp.hover_pos());
            if let Some(pos) = focus {
                let offset = (pos - area.center()) / side;
                let factor = 2f64.powi(self.zoom as i32 - old_zoom as i32) - 1.;
                let (x, y) = latlon_to_tile(self.center.0, self.center.1, n);
                self.center = tile_to_latlon(
                    x + f64::from(offset.x) * factor,
                    (y + f64::from(offset.y) * factor).clamp(0., n),
                    n,
                );
                self.follow_gps = false;
            }
        }
        let (x, y) = latlon_to_tile(self.center.0, self.center.1, n);
        let p = ui.painter_at(area);
        p.rect_filled(area, 12. * l.scale, SURFACE);

        let cols = (area.width() / side / 2.0).ceil() as i32 + 1;
        let rows = (area.height() / side / 2.0).ceil() as i32 + 1;
        let max_tile = n as i32;

        // Render visible tiles with crisp parent-tile fallback while fresh tiles stream in.
        for i in (x.floor() as i32 - cols)..=(x.floor() as i32 + cols) {
            for j in (y.floor() as i32 - rows)..=(y.floor() as i32 + rows) {
                if j < 0 || j >= max_tile {
                    continue;
                }
                let rect = Rect::from_min_size(
                    area.center() + vec2((i as f64 - x) as f32, (j as f64 - y) as f32) * side,
                    Vec2::splat(side),
                );
                if !rect.intersects(area) {
                    continue;
                }
                let key = (self.zoom, i.rem_euclid(max_tile), j);
                if let Some((touched, Some(tex))) = self.tiles.get_mut(&key) {
                    *touched = now;
                    p.image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        WHITE,
                    );
                } else {
                    // Draw cached parent tile smoothly scaled while loading to eliminate flicker.
                    draw_parent_fallback(&p, &self.tiles, key, rect);
                    if !self.tiles.contains_key(&key) {
                        self.request_tile(key);
                    }
                }
            }
        }

        // Draw live GPS position puck when a fix is present.
        if let Some((glat, glon)) = fix {
            let (gx, gy) = latlon_to_tile(glat, glon, n);
            let gps_pos =
                area.center() + vec2((gx - x) as f32, (gy - y) as f32) * side;
            if area.contains(gps_pos) {
                p.circle_filled(gps_pos, 15. * l.scale, alpha(BLUE, 55));
                p.circle_filled(gps_pos, 9.5 * l.scale, WHITE);
                p.circle_filled(gps_pos, 6.5 * l.scale, BLUE);
            }
        } else {
            l.status_pill(
                ui,
                400.,
                76.,
                258.,
                26.,
                AMBER,
                "WAITING FOR USB GPS  •  DRAG TO BROWSE",
                ICE,
            );
        }

        // Clean attribution badge
        let attr = Rect::from_min_size(area.left_bottom()+vec2(6.,-30.)*l.scale,vec2(264.,24.)*l.scale);
        p.rect_filled(attr, 6. * l.scale, alpha(BG, 210));
        p.text(attr.center(),Align2::CENTER_CENTER,"© OpenStreetMap  •  openstreetmap.org/copyright",FontId::proportional(10.5*l.scale),ICE);

        // Sleek floating zoom & recenter controls
        if l.button(ui, l.rect(28., 72., 44., 44.), "+", false) {
            self.zoom = (self.zoom + 1).min(19);
        }
        if l.button(ui, l.rect(28., 122., 44., 44.), "−", false) {
            self.zoom = self.zoom.saturating_sub(1).max(3);
        }
        if !self.follow_gps && fix.is_some() {
            if l.button(ui, l.rect(28., 174., 86., 38.), "Recenter", true) {
                self.follow_gps = true;
                if let Some(pos) = fix {
                    self.center = pos;
                }
            }
        }
    }
}

fn draw_parent_fallback(
    p: &Painter,
    tiles: &HashMap<Tile, (Instant, Option<TextureHandle>)>,
    (z, tx, ty): Tile,
    rect: Rect,
) {
    for dz in 1..=3u32 {
        if z < dz {
            break;
        }
        let pz = z - dz;
        let px = tx >> dz;
        let py = ty >> dz;
        if let Some((_, Some(tex))) = tiles.get(&(pz, px, py)) {
            let span = (1u32 << dz) as f32;
            let sub_x = (tx - (px << dz)) as f32 / span;
            let sub_y = (ty - (py << dz)) as f32 / span;
            let uv = Rect::from_min_max(
                pos2(sub_x, sub_y),
                pos2(sub_x + 1.0 / span, sub_y + 1.0 / span),
            );
            p.image(tex.id(), rect, uv, WHITE);
            return;
        }
    }
}

fn latlon_to_tile(lat: f64, lon: f64, n: f64) -> (f64, f64) {
    let x = (lon + 180.) / 360. * n;
    let y = (1. - lat.clamp(-85.0511, 85.0511).to_radians().tan().asinh() / std::f64::consts::PI)
        * n
        / 2.;
    (x, y)
}

fn tile_to_latlon(x: f64, y: f64, n: f64) -> (f64, f64) {
    let lon = (x / n * 360.0 - 180.0).rem_euclid(360.0);
    let lon = if lon > 180.0 { lon - 360.0 } else { lon };
    let lat_rad = (std::f64::consts::PI * (1.0 - 2.0 * y / n)).sinh().atan();
    (lat_rad.to_degrees().clamp(-85.0511, 85.0511), lon)
}
