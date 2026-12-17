//! Host a dedicated GPU-accelerated Chrome app window inside our X11 window.
//! Features fast-boot Chrome flags, pre-interned X11 atoms, instant detach/reattach across
//! restarts, and graceful WM_DELETE_WINDOW teardown so Chrome never leaks zombie renderers.
use std::{
    process::Command,
    time::{Duration, Instant},
};
use x11rb::{connection::Connection, protocol::xproto::*, rust_connection::RustConnection};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Site {
    Spotify,
    Maps,
    Netflix,
    Hbo,
    Hulu,
    Youtube,
    Steam,
}

impl Site {
    pub fn title(self) -> &'static str {
        self.details().0
    }

    /// Returns `(display_title, profile_slug, wm_class_prefix, full_url)`.
    fn details(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Spotify => (
                "Spotify",
                "spotify",
                "open.spotify.com",
                "https://open.spotify.com/",
            ),
            Self::Maps => (
                "Google Maps",
                "maps",
                "www.google.com",
                "https://www.google.com/maps",
            ),
            Self::Netflix => (
                "Netflix",
                "netflix",
                "www.netflix.com",
                "https://www.netflix.com/",
            ),
            Self::Hbo => (
                "HBO Max",
                "hbo",
                "www.hbomax.com",
                "https://www.hbomax.com/",
            ),
            Self::Hulu => ("Hulu", "hulu", "www.hulu.com", "https://www.hulu.com/"),
            Self::Youtube => (
                "YouTube",
                "youtube",
                "www.youtube.com",
                "https://www.youtube.com/",
            ),
            Self::Steam => (
                "Steam",
                "steam",
                "store.steampowered.com",
                "https://store.steampowered.com/",
            ),
        }
    }
}

fn player_scale(dpi: f32) -> f32 {
    (dpi * 0.75).clamp(0.75, 3.0)
}

fn maps_scale(dpi: f32) -> f32 {
    (dpi * 0.60).clamp(0.55, 2.0)
}

pub struct Panel {
    conn: RustConnection,
    root: Window,
    parent: Window,
    atom_wm_pid: Atom,
    atom_client_list: Atom,
    atom_wm_protocols: Atom,
    atom_wm_delete_window: Atom,
    window: Option<Window>,
    pending_reparent: Option<(Window, Instant)>,
    pid: u32,
    profile: String,
    class: String,
    started: Instant,
    last_find: Instant,
    last_focus_check: Instant,
    geometry: Option<[i32; 4]>,
}

impl Panel {
    pub fn open(parent: Window, site: Site, dpi: f32) -> Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;

        // Pre-intern X11 atoms once to avoid repeated synchronous round-trips during polling.
        let atom_wm_pid = conn.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
        let atom_client_list = conn.intern_atom(false, b"_NET_CLIENT_LIST")?.reply()?.atom;
        let atom_wm_protocols = conn.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
        let atom_wm_delete_window = conn
            .intern_atom(false, b"WM_DELETE_WINDOW")?
            .reply()?
            .atom;

        let (_, name, class_prefix, url) = site.details();
        let profile = format!("{}/.local/share/carpc/{name}", std::env::var("HOME")?);
        let now = Instant::now();
        let mut panel = Self {
            conn,
            root,
            parent,
            atom_wm_pid,
            atom_client_list,
            atom_wm_protocols,
            atom_wm_delete_window,
            window: None,
            pending_reparent: None,
            pid: 0,
            profile: profile.clone(),
            class: class_prefix.into(),
            started: now,
            last_find: now - Duration::from_secs(1),
            last_focus_check: now - Duration::from_secs(1),
            geometry: None,
        };

        // Instant re-attach if an existing window for this profile is already alive (e.g. after Refresh).
        if let Some(existing) = panel.find()? {
            panel.begin_attach(existing)?;
            return Ok(panel);
        }

        let mut chrome = Command::new("google-chrome");
        match site {
            Site::Spotify => {
                chrome.arg(format!(
                    "--force-device-scale-factor={:.2}",
                    player_scale(dpi)
                ));
            }
            Site::Maps => {
                chrome.arg(format!(
                    "--force-device-scale-factor={:.2}",
                    maps_scale(dpi)
                ));
            }
            _ => {}
        }

        panel.pid = chrome
            .args([
                "--ozone-platform=x11",
                "--use-gl=angle",
                "--use-angle=gl",
                "--enable-gpu-rasterization",
                "--enable-smooth-scrolling",
                "--password-store=basic",
                "--disable-extensions",
                "--disable-sync",
                "--disable-component-update",
                "--disable-default-apps",
                "--disable-domain-reliability",
                "--no-pings",
                "--disable-features=Translate,MediaRouter,OptimizationHints,AutofillServerCommunication",
                "--disk-cache-size=268435456",
                "--media-cache-size=134217728",
                "--no-first-run",
                "--disable-background-mode",
                "--disable-backgrounding-occluded-windows",
                "--no-default-browser-check",
                "--window-size=960,540",
                "--window-position=-4000,-4000",
                &format!("--user-data-dir={profile}"),
                &format!("--app={url}"),
            ])
            .spawn()?
            .id();
        Ok(panel)
    }

    fn matches_window(&self, w: Window, owner: u32) -> bool {
        let c = &self.conn;
        let pid_match = c
            .get_property(false, w, self.atom_wm_pid, AtomEnum::CARDINAL, 0, 1)
            .ok()
            .and_then(|ck| ck.reply().ok())
            .and_then(|r| r.value32().and_then(|mut i| i.next()))
            == Some(owner);
        if !pid_match {
            return false;
        }
        c.get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 128)
            .ok()
            .and_then(|ck| ck.reply().ok())
            .is_some_and(|r| r.value.starts_with(self.class.as_bytes()))
    }

    fn find(&self) -> Result<Option<Window>> {
        let c = &self.conn;
        let owner = std::fs::read_link(format!("{}/SingletonLock", self.profile))
            .ok()
            .and_then(|s| s.to_str()?.rsplit_once('-')?.1.parse::<u32>().ok())
            .unwrap_or(self.pid);
        if owner == 0 {
            return Ok(None);
        }

        // Fast path: check WM-managed client list first.
        if let Ok(list) = c
            .get_property(
                false,
                self.root,
                self.atom_client_list,
                AtomEnum::WINDOW,
                0,
                4096,
            )?
            .reply()
        {
            for w in list.value32().into_iter().flatten() {
                if self.matches_window(w, owner) {
                    return Ok(Some(w));
                }
            }
        }

        // Fallback: check direct root children (covers detached or override-redirect windows).
        for w in c.query_tree(self.root)?.reply()?.children {
            if self.matches_window(w, owner) {
                return Ok(Some(w));
            }
        }
        Ok(None)
    }

    fn begin_attach(&mut self, w: Window) -> Result<()> {
        let c = &self.conn;
        let already_on_root = c
            .query_tree(w)
            .ok()
            .and_then(|ck| ck.reply().ok())
            .is_some_and(|r| r.parent == self.root);
        c.unmap_window(w)?.check()?;
        if already_on_root {
            // Fast path: already unframed on root — reparent immediately with zero delay.
            c.change_window_attributes(
                w,
                &ChangeWindowAttributesAux::new().override_redirect(1),
            )?
            .check()?;
            c.reparent_window(w, self.parent, 0, 0)?.check()?;
            c.flush()?;
            self.window = Some(w);
        } else {
            c.flush()?;
            self.pending_reparent = Some((w, Instant::now()));
        }
        Ok(())
    }

    pub fn is_ready(&self) -> bool {
        self.window.is_some()
    }

    /// Detach the live Chrome window back to root (unmapped) before `exec()` restart so
    /// the restarted dashboard re-attaches in milliseconds without reloading Spotify/Maps.
    pub fn detach(&mut self) {
        if let Some(w) = self.window.take() {
            let c = &self.conn;
            let _ = c.unmap_window(w);
            let _ = c.reparent_window(w, self.root, -4000, -4000);
            let _ = c.flush();
        }
        self.pending_reparent = None;
        self.geometry = None;
    }

    pub fn update(&mut self, area: Option<[i32; 4]>) -> Result<bool> {
        let c = &self.conn;

        // Non-blocking fast attachment state machine (polls at 60 Hz until attached).
        if self.window.is_none() {
            if let Some((w, since)) = self.pending_reparent {
                let is_root = c
                    .query_tree(w)
                    .ok()
                    .and_then(|ck| ck.reply().ok())
                    .is_some_and(|r| r.parent == self.root);
                if is_root || since.elapsed() > Duration::from_millis(160) {
                    c.change_window_attributes(
                        w,
                        &ChangeWindowAttributesAux::new().override_redirect(1),
                    )?
                    .check()?;
                    c.reparent_window(w, self.parent, 0, 0)?.check()?;
                    c.flush()?;
                    self.pending_reparent = None;
                    self.window = Some(w);
                } else {
                    return Ok(false);
                }
            } else {
                if self.last_find.elapsed() < Duration::from_millis(16) {
                    return Ok(false);
                }
                self.last_find = Instant::now();
                if let Some(w) = self.find()? {
                    self.begin_attach(w)?;
                    if self.window.is_none() {
                        return Ok(false);
                    }
                } else if self.started.elapsed().as_secs() > 20 {
                    return Err("Web panel startup timed out".into());
                } else {
                    return Ok(false);
                }
            }
        }

        let w = self.window.unwrap();
        let c = &self.conn;
        let geometry_changed = self.geometry != area;

        if geometry_changed {
            if let Ok(tree) = c.query_tree(w)?.reply() {
                if tree.parent != self.parent {
                    c.reparent_window(w, self.parent, 0, 0)?.check()?;
                }
            }
            if let Some([x, y, width, height]) = area {
                c.configure_window(
                    w,
                    &ConfigureWindowAux::new()
                        .x(x)
                        .y(y)
                        .width(width as u32)
                        .height(height as u32)
                        .stack_mode(StackMode::ABOVE),
                )?
                .check()?;
                c.map_window(w)?.check()?;
            } else {
                if c.get_input_focus()?.reply()?.focus == w {
                    c.set_input_focus(InputFocus::PARENT, self.parent, x11rb::CURRENT_TIME)?;
                }
                c.unmap_window(w)?.check()?;
            }
            self.geometry = area;
            c.flush()?;
            self.last_focus_check = Instant::now();
        } else if area.is_some() && self.last_focus_check.elapsed() >= Duration::from_millis(120) {
            self.last_focus_check = Instant::now();
            if c.get_input_focus()?.reply()?.focus == self.parent
                && c.query_pointer(self.parent)?.reply()?.child == w
            {
                c.set_input_focus(InputFocus::PARENT, w, x11rb::CURRENT_TIME)?;
                c.flush()?;
            }
        }

        Ok(true)
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(w) = self.window.take() {
            // Gracefully ask Chrome to close its window via WM_DELETE_WINDOW so it cleanly
            // shuts down its renderer & browser process instead of leaking zombie tabs.
            let event = ClientMessageEvent::new(
                32,
                w,
                self.atom_wm_protocols,
                [self.atom_wm_delete_window, x11rb::CURRENT_TIME, 0, 0, 0],
            );
            let _ = self.conn.send_event(false, w, EventMask::NO_EVENT, event);
            let _ = self.conn.flush();
        }
    }
}

#[test]
fn spotify_scale() {
    assert_eq!(player_scale(2.), 1.5);
    assert_eq!(player_scale(1.), 0.75);
}

#[test]
fn maps_site_details() {
    let (title, slug, class, url) = Site::Maps.details();
    assert_eq!(title, "Google Maps");
    assert_eq!(slug, "maps");
    assert_eq!(class, "www.google.com");
    assert_eq!(url, "https://www.google.com/maps");
}
