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
    attached_synced: bool,
    pending_reparent: Option<(Window, Instant)>,
    phone: Option<std::process::Child>,
    pid: u32,
    profile: String,
    class: String,
    started: Instant,
    last_find: Instant,
    last_focus_check: Instant,
    zoom_task: Option<std::thread::JoinHandle<()>>,
    geometry: Option<[i32; 4]>,
}

impl Panel {
    pub fn open(parent: Window, site: Site, dpi: f32) -> Result<Self> {
        Self::launch(parent, site, dpi, None)
    }

    pub fn phone_maps(parent: Window, serial: &std::ffi::OsStr) -> Result<Self> {
        Self::launch(parent, Site::Maps, 1., Some((serial, "com.google.android.apps.maps")))
    }

    // AVNC consumes two-finger pinches. Send Maps its single-finger
    // double-tap and vertical drag on the isolated touchscreen display.
    pub fn zoom_map(&mut self, closer: bool) {
        let (Some(window), Some(bounds)) = (self.window, self.geometry) else { return };
        let android = self.phone.is_some();
        if self.zoom_task.as_ref().is_some_and(|t| !t.is_finished()) {
            return;
        }
        let parent = self.parent;
        self.zoom_task = Some(std::thread::spawn(move || {
            if let Err(err) = map_gesture(parent, window, bounds, closer, android) {
                eprintln!("Map zoom failed: {err}");
            }
        }));
    }

    pub fn phone_camera(parent: Window, serial: &std::ffi::OsStr) -> Result<Self> {
        Self::launch(parent, Site::Maps, 1., Some((serial, "com.vidure.peztio")))
    }

    fn launch(
        parent: Window,
        site: Site,
        dpi: f32,
        android: Option<(&std::ffi::OsStr, &str)>,
    ) -> Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;

        // Pre-intern X11 atoms once to avoid repeated synchronous round-trips during polling.
        let atom_wm_pid = conn.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
        let atom_client_list = conn.intern_atom(false, b"_NET_CLIENT_LIST")?.reply()?.atom;
        let atom_wm_protocols = conn.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
        let atom_wm_delete_window = conn.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;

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
            attached_synced: false,
            pending_reparent: None,
            phone: None,
            pid: 0,
            profile: profile.clone(),
            class: class_prefix.into(),
            started: now,
            last_find: now - Duration::from_secs(1),
            zoom_task: None,
            last_focus_check: now - Duration::from_secs(1),
            geometry: None,
        };

        if let Some((serial, package)) = android {
            let exe = std::path::PathBuf::from(std::env::var_os("HOME").ok_or("Missing HOME")?)
                .join(".local/share/carpc/scrcpy-linux-x86_64-v5.1/scrcpy");
            let mut command = Command::new(exe);
            // Match the 720p USB session while preserving the Maps UI scale.
            let maps = package == "com.google.android.apps.maps";
            command.arg("-s").arg(serial).args([
                if maps { "--new-display=1152x536/187" } else { "--new-display=1728x800/280" },
                "--no-vd-system-decorations",
                "--display-ime-policy=local",
                "--no-audio",
                if maps { "--max-fps=30" } else { "--max-fps=24" },
                "--hwdec=disabled",
                "--render-driver=software",
                "--window-borderless",
                "--no-window-aspect-ratio-lock",
                "--window-x=-4000",
                "--window-y=-4000",
                "--window-title=Car PC Android",
            ]);
            if !cfg!(test) {
                command.arg(format!("--start-app={package}"));
            }
            let child = command.spawn()?;
            panel.pid = child.id();
            panel.class = "scrcpy".into();
            panel.phone = Some(child);
            return Ok(panel);
        }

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
        if self.phone.is_some()
            && !self
                .conn
                .get_window_attributes(w)
                .ok()
                .and_then(|r| r.reply().ok())
                .is_some_and(|a| a.map_state == MapState::VIEWABLE)
        {
            return false;
        }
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
        let owner = if self.phone.is_some() {
            self.pid
        } else {
            std::fs::read_link(format!("{}/SingletonLock", self.profile))
                .ok()
                .and_then(|s| s.to_str()?.rsplit_once('-')?.1.parse::<u32>().ok())
                .unwrap_or(self.pid)
        };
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
            c.change_window_attributes(w, &ChangeWindowAttributesAux::new().override_redirect(1))?
                .check()?;
            c.reparent_window(w, self.parent, 0, 0)?.check()?;
            c.unmap_window(w)?.check()?;
            c.flush()?;
            self.window = Some(w);
            self.attached_synced = false;
        } else {
            c.flush()?;
            self.pending_reparent = Some((w, Instant::now()));
        }
        Ok(())
    }

    /// Detach the live Chrome window back to root (unmapped) before `exec()` restart so
    /// the restarted dashboard re-attaches in milliseconds without reloading Spotify/Maps.
    pub fn detach(&mut self) {
        if let Some(w) = self.window.take() {
            let c = &self.conn;
            let _ = c.unmap_window(w);
            let _ = c.change_window_attributes(
                w,
                &ChangeWindowAttributesAux::new().override_redirect(0),
            );
            let _ = c.reparent_window(w, self.root, -4000, -4000);
            let _ = c.flush();
        }
        self.attached_synced = false;
        self.pending_reparent = None;
        self.geometry = None;
    }

    pub fn update(&mut self, area: Option<[i32; 4]>) -> Result<bool> {
        let c = &self.conn;

        if let Some(child) = &mut self.phone {
            if let Some(status) = child.try_wait()? {
                return Err(format!("Android display exited: {status}").into());
            }
        }
        // Non-blocking fast attachment state machine (polls at 60 Hz until attached).
        if self.window.is_none() {
            if let Some((w, since)) = self.pending_reparent {
                let is_root = c
                    .query_tree(w)
                    .ok()
                    .and_then(|ck| ck.reply().ok())
                    .is_some_and(|r| r.parent == self.root);
                if is_root || since.elapsed() > Duration::from_millis(400) {
                    c.unmap_window(w)?.check()?;
                    c.change_window_attributes(
                        w,
                        &ChangeWindowAttributesAux::new().override_redirect(1),
                    )?
                    .check()?;
                    c.reparent_window(w, self.parent, 0, 0)?.check()?;
                    c.unmap_window(w)?.check()?;
                    c.flush()?;
                    self.pending_reparent = None;
                    self.window = Some(w);
                    self.attached_synced = false;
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
        // Android can rotate the virtual display and scrcpy resizes its own
        // X11 window. Restore the panel bounds even if the layout stayed put.
        let mut geometry_changed = !self.attached_synced || self.geometry != area;
        if !geometry_changed && self.phone.is_some()
            && self.last_focus_check.elapsed() >= Duration::from_millis(120)
        {
            if let Some([_, _, width, height]) = area {
                let actual = c.get_geometry(w)?.reply()?;
                geometry_changed = i32::from(actual.width) != width
                    || i32::from(actual.height) != height;
            }
        }

        if geometry_changed {
            if let Ok(tree) = c.query_tree(w)?.reply() {
                if tree.parent != self.parent {
                    c.unmap_window(w)?.check()?;
                    c.change_window_attributes(
                        w,
                        &ChangeWindowAttributesAux::new().override_redirect(1),
                    )?
                    .check()?;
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
            self.attached_synced = true;
            c.flush()?;
            self.last_focus_check = Instant::now();
        } else if self.last_focus_check.elapsed() >= Duration::from_millis(120) {
            self.last_focus_check = Instant::now();
            if area.is_some() {
                if c.get_input_focus()?.reply()?.focus == self.parent
                    && c.query_pointer(self.parent)?.reply()?.child == w
                {
                    c.set_input_focus(InputFocus::PARENT, w, x11rb::CURRENT_TIME)?;
                    c.flush()?;
                }
            } else if let Ok(attrs) = c.get_window_attributes(w)?.reply() {
                // Guard against Chrome self-mapping a hidden tab on top of another screen.
                if attrs.map_state != MapState::UNMAPPED {
                    c.unmap_window(w)?.check()?;
                    c.flush()?;
                }
            }
        }

        Ok(true)
    }
}

fn map_gesture(parent: Window, window: Window, bounds: [i32; 4], closer: bool, android: bool) -> Result<()> {
    use x11rb::protocol::xtest::ConnectionExt as _;
    let (c, screen) = x11rb::connect(None)?;
    let root = c.setup().roots[screen].root;
    let pointer = c.query_pointer(root)?.reply()?;
    // Window managers may wrap the dashboard in a frame.
    let mut frame = parent;
    loop {
        let ancestor = c.query_tree(frame)?.reply()?.parent;
        if ancestor == root {
            break;
        }
        frame = ancestor;
    }
    if pointer.child != frame || pointer.mask.contains(KeyButMask::BUTTON1) {
        return Ok(());
    }
    let [_, _, width, height] = bounds;
    let origin = c.translate_coordinates(window, root, 0, 0)?.reply()?;
    let (left, top) = (i32::from(origin.dst_x), i32::from(origin.dst_y));
    // Stay clear of the search sheet and bottom controls.
    let x = (left + width * 2 / 3) as i16;
    let y = (top + height / 2) as i16;
    let delta = if closer { height / 4 } else { -height / 4 };
    let move_to = |x, y, delay| c.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, delay, root, x, y, 0);
    let detail = if android { 1 } else if closer { 4 } else { 5 };
    let button = |kind, delay| c.xtest_fake_input(kind, detail, delay, root, 0, 0, 0);
    move_to(x, y, 0)?;
    if c.query_pointer(root)?.reply()?.child == frame
        && c.query_pointer(parent)?.reply()?.child == window
    {
        if !android {
            button(BUTTON_PRESS_EVENT, 0)?;
            button(BUTTON_RELEASE_EVENT, 0)?;
        } else {
            button(BUTTON_PRESS_EVENT, 25)?;
            button(BUTTON_RELEASE_EVENT, 45)?;
            button(BUTTON_PRESS_EVENT, 55)?;
            for step in 1..=12 {
                move_to(x, y + (step * delta / 12) as i16, 14)?;
            }
            button(BUTTON_RELEASE_EVENT, 15)?;
        }
    }
    move_to(pointer.root_x, pointer.root_y, 0)?.check()?;
    Ok(())
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(mut child) = self.phone.take() {
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        if let Some(w) = self.window.take() {
            // Immediately hide the window, clear override_redirect, and send WM_DELETE_WINDOW
            // so Chrome cleanly closes its renderer & browser process without leaking zombies.
            let _ = self.conn.unmap_window(w);
            let _ = self.conn.change_window_attributes(
                w,
                &ChangeWindowAttributesAux::new().override_redirect(0),
            );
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

#[test]
#[ignore = "needs isolated X11, packaged scrcpy and authorized Android phone"]
fn phone_panel_usb() -> Result<()> {
    let (c, screen) = x11rb::connect(None)?;
    let root = c.setup().roots[screen].root;
    let parent = c.generate_id()?;
    c.create_window(
        0,
        parent,
        root,
        0,
        0,
        2000,
        1000,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new(),
    )?
    .check()?;
    c.map_window(parent)?.check()?;
    let mut panel = Panel::phone_maps(parent, &std::env::var_os("CARPC_PHONE_SERIAL").unwrap())?;
    let area = Some([150, 60, 1800, 840]);
    while !panel.update(area)? {
        std::thread::sleep(Duration::from_millis(20));
    }
    let w = panel.window.unwrap();
    std::thread::sleep(Duration::from_secs(3));
    c.configure_window(w, &ConfigureWindowAux::new().width(450u32))?.check()?;
    for bounds in [area, None, area] {
        panel.update(bounds)?;
        panel.conn.get_input_focus()?.reply()?;
        assert_eq!(c.query_tree(w)?.reply()?.parent, parent);
        assert_eq!(
            c.get_window_attributes(w)?.reply()?.map_state != MapState::UNMAPPED,
            bounds.is_some()
        );
        assert_eq!(c.get_geometry(w)?.reply()?.width, 1800);
    }
    Ok(())
}
