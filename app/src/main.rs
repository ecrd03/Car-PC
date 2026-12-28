mod components;
mod preferences;
mod screens;
use carpc_linux::{gps, web::Panel};
use carpc_linux::{web::Site, Action};
use components::*;
use eframe::egui::*;
use preferences::Preferences;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use screens::Screen;
use std::os::unix::process::CommandExt;
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

fn app_icon() -> Option<IconData> {
    let img = image::load_from_memory(include_bytes!("../../assets/carpc.png"))
        .ok()?
        .into_rgba8();
    let (width, height) = img.dimensions();
    Some(IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result {
    if std::env::args().nth(1).as_deref() == Some("--maps-view") {
        if let Some(parent) = std::env::args().nth(2).and_then(|v| v.parse().ok()) {
            if let Err(err) = carpc_linux::maps::serve(parent, Preferences::load().media_zoom()) {
                eprintln!("{err}");
                std::process::exit(1)
            }
        }
        return Ok(());
    }
    let touchscreen = std::env::var_os("CARPC_PHONE_SERIAL").is_some();
    let mut viewport = ViewportBuilder::default()
        .with_inner_size([674., 379.])
        .with_min_inner_size([640., 360.])
        .with_fullscreen(touchscreen || std::env::args().any(|a| a == "--fullscreen"))
        .with_app_id("carpc");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let opts = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Car PC • Lexus IS 300",
        opts,
        Box::new(|cc| Ok(Box::new(CarApp::new(cc)))),
    )
}

struct CarApp {
    program: std::path::PathBuf,
    prefs: Preferences,
    settings_tab: screens::settings::Tab,
    parent: u32,
    spotify: Option<Panel>,
    peztio: Option<Panel>,
    camera_failed: bool,
    phone_maps: Option<Panel>,
    use_phone_maps: bool,
    maps_chrome: Option<Panel>,
    maps_fallback: Option<carpc_linux::maps::Maps>,
    browser: Option<(Site, Panel)>,
    camera: screens::dashcam::Dashcam,
    stats: screens::stats::Stats,
    browser_error: bool,
    errors: [bool; 2],
    gps: mpsc::Receiver<Option<gps::Fix>>,
    fix: Option<(gps::Fix, Instant)>,
    tracker: screens::tracking::Tracker,
    screen: Screen,
    actions: mpsc::SyncSender<Action>,
    results: mpsc::Receiver<String>,
    notice: Option<(String, Instant)>,
}

impl CarApp {
    fn new(cc: &eframe::CreationContext) -> Self {
        let parent = match cc.window_handle().unwrap().as_raw() {
            RawWindowHandle::Xlib(w) => w.window as u32,
            RawWindowHandle::Xcb(w) => w.window.get(),
            _ => 0,
        };
        let ctx = cc.egui_ctx.clone();
        if std::env::var_os("CARPC_PHONE_SERIAL").is_some() {
            ctx.options_mut(|options| options.zoom_with_keyboard = false);
        }
        let (send, gps) = mpsc::channel();
        std::thread::spawn(move || gps::watch(|f| send.send(f).is_ok()));
        let (actions, rx) = mpsc::sync_channel(8);
        let (tx, results) = mpsc::channel();
        std::thread::spawn(move || {
            for action in rx {
                let result = carpc_linux::run(action)
                    .map(String::from)
                    .unwrap_or_else(|e| e);
                if tx.send(result).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            actions,
            results,
            program: std::env::current_exe().unwrap_or_else(|_| "/proc/self/exe".into()),
            prefs: Preferences::load(),
            settings_tab: Default::default(),
            stats: Default::default(),
            parent,
            spotify: None,
            peztio: None,
            camera_failed: false,
            phone_maps: None,
            use_phone_maps: std::env::var_os("CARPC_PHONE_SERIAL").is_some(),
            maps_chrome: None,
            maps_fallback: None,
            browser: None,
            camera: Default::default(),
            browser_error: false,
            errors: [false; 2],
            gps,
            fix: None,
            tracker: screens::tracking::Tracker::new(cc.egui_ctx.clone()),
            screen: match std::env::args().nth(1).as_deref() {
                Some("--settings") => Screen::Settings,
                Some("--stats") => Screen::Stats,
                Some("--maps") => Screen::Maps,
                Some("--gps") => Screen::GPS,
                Some("--apps") => Screen::Apps,
                Some("--dashcam") => Screen::Dashcam,
                Some("--drive") | Some("--vehicle") => Screen::Drive,
                _ => Screen::Spotify,
            },
            notice: None,
        }
    }

    fn restart(&mut self, ctx: &Context) {
        // Drop native children before replacing this process. Exec keeps the
        // launcher/systemd process identity and avoids two dashboards racing.
        // Resolve the launcher path again in case an atomic install replaced the binary.
        let mut program = std::process::Command::new(&self.program);
        match self.screen {
            Screen::Settings => {
                program.arg("--settings");
            }
            Screen::Drive => {
                program.arg("--drive");
            }
            Screen::Apps | Screen::Browser(_) => {
                program.arg("--apps");
            }
            Screen::Maps => {
                program.arg("--maps");
            }
            Screen::GPS => {
                program.arg("--gps");
            }
            Screen::Dashcam => {
                program.arg("--dashcam");
            }
            Screen::Stats => {
                program.arg("--stats");
            }
            Screen::Spotify => {}
        }
        if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
            program.arg("--fullscreen");
        }
        self.phone_maps = None;
        self.peztio = None;
        self.camera_failed = false;
        self.camera.close();
        // Detach live Spotify/Maps panels instead of destroying them so Refresh re-attaches in ~15ms.
        if let Some(p) = &mut self.spotify {
            p.detach();
        }
        if let Some(p) = &mut self.maps_chrome {
            p.detach();
        }
        self.maps_chrome = None;
        self.maps_fallback = None;
        self.browser = None;
        self.spotify = None;
        let err = program.exec();
        eprintln!("Restart failed: {err}");
        self.screen = Screen::Settings;
        self.notice = Some(("Restart failed".into(), Instant::now()));
    }

    fn dispatch(&mut self, action: Action) {
        if self.actions.try_send(action).is_err() {
            self.notice = Some(("Audio or launcher busy".into(), Instant::now()))
        }
    }
}

impl eframe::App for CarApp {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let phone = std::env::var_os("CARPC_PHONE_SERIAL");
        if phone.is_none() && ctx.input(|i| i.key_pressed(Key::F11)) {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(
                !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
            ))
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if phone.is_none() {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            }
            self.screen = if matches!(self.screen, Screen::Browser(_)) {
                Screen::Apps
            } else {
                Screen::Spotify
            };
        }

        let colors = Palette::new(self.prefs.theme());
        CentralPanel::default()
            .frame(Frame::NONE.fill(colors.bg))
            .show(ctx, |ui| {
                let shell = components::Layout::new(
                    ui.max_rect(),
                    colors,
                    self.prefs.style,
                    phone.is_some() || self.prefs.note20,
                );
                let l = shell.content();
                let body = l.body();
                let previous_screen = self.screen;
                let on_map = matches!(self.screen, Screen::Maps | Screen::GPS);

                if !on_map {
                    l.header(
                        ui,
                        match self.screen {
                            Screen::Spotify => "Spotify",
                            Screen::Dashcam => "Dashcam",
                            Screen::Settings => "Settings",
                            Screen::Stats => "Performance",
                            Screen::Apps => "Apps",
                            Screen::Browser(site) => site.title(),
                            Screen::Drive => "Vehicle",
                            _ => "Maps",
                        },
                    );
                }
                for f in self.gps.try_iter() {
                    self.fix = f.map(|fix| (fix, Instant::now()));
                }
                let current = self
                    .fix
                    .filter(|(_, t)| t.elapsed().as_secs() < 5)
                    .map(|(f, _)| f);
                let fix = current.map(|f| f.position);
                let stats = carpc_core::VehicleStats {
                    mph: current.and_then(|f| f.mph),
                    ..Default::default()
                };

                if !on_map {
                    let (gps_dot, gps_txt, gps_col) = if fix.is_some() {
                        (GREEN, "GPS   •   FIX", colors.secondary)
                    } else {
                        (AMBER, "GPS   •   NO FIX", colors.dim)
                    };
                    l.status_pill(ui, 718., 26., 132., 26., gps_dot, gps_txt, gps_col);

                    for msg in self.results.try_iter() {
                        self.notice = Some((msg, Instant::now()))
                    }
                    if let Some((msg, at)) = &self.notice {
                        if let Some(left) = Duration::from_secs(3).checked_sub(at.elapsed()) {
                            l.status_pill(
                                ui,
                                400.,
                                26.,
                                230.,
                                26.,
                                colors.accent,
                                msg,
                                colors.text,
                            );
                            ctx.request_repaint_after(left);
                        }
                    }
                }

                ctx.request_repaint_after(Duration::from_secs(1));
                let area = l.media_rect();
                let px = ctx.pixels_per_point();
                // Keep native panel bounds in physical pixels. Only their content zoom changes.
                let media_zoom = self.prefs.media_zoom();
                let bounds = [area.left(), area.top(), area.width(), area.height()]
                    .map(|v| (v * px).round() as i32);

                if self.screen != Screen::Dashcam {
                    self.peztio = None;
                    self.camera_failed = false;
                    self.camera.close();
                }

                // Entertainment browser apps (Netflix, HBO Max, Hulu, YouTube, Steam)
                let music = self.screen == Screen::Spotify;
                if let Screen::Browser(site) = self.screen {
                    if self.browser.as_ref().is_some_and(|(s, _)| *s != site) {
                        self.browser = None;
                    }
                    if self.browser.is_none() && !self.browser_error {
                        self.browser = Panel::open(self.parent, site, px).ok().map(|p| (site, p));
                        self.browser_error = self.browser.is_none();
                    }
                    if l.style == preferences::Style::Original {
                        l.status_pill(ui, 400., 26., 180., 26., PURPLE, site.title(), colors.text);
                    }
                    if let Some((_, page)) = &mut self.browser {
                        match page.update(Some(bounds)) {
                            Ok(false) => {
                                l.label(ui, 400., 185., 18., colors.dim, "Opening…");
                                ctx.request_repaint_after(Duration::from_millis(60));
                            }
                            Err(e) => {
                                eprintln!("{e}");
                                self.browser = None;
                                self.browser_error = true;
                            }
                            _ => {}
                        }
                    }
                    if self.browser_error
                        && l.button(ui, l.rect(280., 168., 240., 56.), "Retry", true)
                    {
                        self.browser_error = false;
                    }
                } else {
                    self.browser_error = false;
                    if let Some((_, page)) = &mut self.browser {
                        if matches!(page.update(None), Ok(false)) {
                            ctx.request_repaint_after(Duration::from_millis(60));
                        } else {
                            self.browser = None;
                        }
                    }
                }

                // Spotify embedded GPU-accelerated Chrome panel
                if music && self.spotify.is_none() && !self.errors[0] {
                    self.spotify = Panel::open(self.parent, Site::Spotify, px * media_zoom).ok();
                    self.errors[0] = self.spotify.is_none();
                }
                if let Some(player) = &mut self.spotify {
                    match player.update(music.then_some(bounds)) {
                        Ok(false) => {
                            ctx.request_repaint_after(Duration::from_millis(16));
                            if music {
                                l.label(ui, 400., 190., 20., colors.text, "Opening Spotify…");
                            }
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            self.errors[0] = true;
                            self.spotify = None;
                        }
                        _ => {}
                    }
                }

                // Google Maps: GPU-accelerated Chrome opened ONLY when the user selects Maps
                // (never pops up in the background on startup), then stays warm & hidden on tab switches.
                let on_maps = self.screen == Screen::Maps;
                if on_maps && self.use_phone_maps && self.parent != 0 && self.phone_maps.is_none() {
                    if let Some(serial) = &phone {
                        match Panel::phone_maps(self.parent, serial) {
                            Ok(panel) => self.phone_maps = Some(panel),
                            Err(e) => {
                                eprintln!("Android Maps unavailable: {e}");
                                self.use_phone_maps = false;
                            }
                        }
                    }
                }
                if let Some(panel) = &mut self.phone_maps {
                    let visible = on_maps && self.use_phone_maps;
                    match panel.update(visible.then_some(bounds)) {
                        Ok(false) if visible => {
                            ctx.request_repaint_after(Duration::from_millis(16));
                            l.label(ui, 400., 190., 19., colors.text, "Opening Android Maps…");
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            self.phone_maps = None;
                            self.use_phone_maps = false;
                        }
                        _ => {}
                    }
                }
                let google = on_maps && !self.use_phone_maps;
                if google
                    && self.parent != 0
                    && self.maps_chrome.is_none()
                    && self.maps_fallback.is_none()
                    && !self.errors[1]
                {
                    if let Ok(panel) = Panel::open(self.parent, Site::Maps, px * media_zoom) {
                        self.maps_chrome = Some(panel);
                    } else {
                        self.maps_fallback = carpc_linux::maps::Maps::start(self.parent).ok();
                        self.errors[1] = self.maps_fallback.is_none();
                    }
                }
                if let Some(map_panel) = &mut self.maps_chrome {
                    match map_panel.update(google.then_some(bounds)) {
                        Ok(false) => {
                            ctx.request_repaint_after(Duration::from_millis(16));
                            if google {
                                l.label(ui, 400., 190., 19., colors.text, "Opening Google Maps…");
                            }
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            self.maps_chrome = None;
                            if google {
                                self.maps_fallback =
                                    carpc_linux::maps::Maps::start(self.parent).ok();
                                self.errors[1] = self.maps_fallback.is_none();
                            }
                        }
                        _ => {}
                    }
                } else if let Some(map) = &mut self.maps_fallback {
                    if google {
                        l.label(ui, 400., 190., 19., colors.dim, "Opening Google Maps…");
                    }
                    if let Err(e) = map.update(google.then_some(bounds)) {
                        eprintln!("{e}");
                        self.errors[1] = true;
                        self.maps_fallback = None;
                    }
                }

                let index = usize::from(google);
                if (music || google)
                    && self.errors[index]
                    && l.button(ui, l.rect(270., 165., 260., 56.), "Retry connection", true)
                {
                    self.errors[index] = false;
                }

                match self.screen {
                    Screen::Maps | Screen::GPS => {
                        if self.screen == Screen::GPS {
                            self.tracker.draw(ui, &l, area, fix, media_zoom);
                        }

                        let tracking = self.screen == Screen::GPS;
                        let switch = phone.is_some() && !tracking;
                        let zoom = !tracking && (self.use_phone_maps || self.maps_chrome.is_some());
                        screens::dashboard::strip(ui, &l, stats, self.prefs.stats(), zoom);
                        if zoom {
                            let active = if self.use_phone_maps {
                                &mut self.phone_maps
                            } else {
                                &mut self.maps_chrome
                            };
                            if let Some(panel) = active {
                                for (x, text, closer) in [(514., "−", false), (572., "+", true)] {
                                    if l.button(ui, l.rect(x, 6., 52., 44.), text, false) {
                                        panel.zoom_map(closer);
                                    }
                                }
                            }
                        }
                        let width = if switch { 70. } else { 152. };
                        if switch && l.button(
                            ui,
                            l.rect(632., 8., 80., 40.),
                            if self.use_phone_maps { "Web" } else { "Android" },
                            false,
                        ) {
                            self.use_phone_maps = !self.use_phone_maps;
                        }
                        if l.button(
                            ui,
                            l.rect(784. - width, 8., width, 40.),
                            if tracking { "Google Maps" } else { "GPS Map" },
                            false,
                        ) {
                            self.screen = if tracking { Screen::Maps } else { Screen::GPS };
                        }
                    }
                    Screen::Dashcam => {
                        if let Some(serial) = &phone {
                            if !self.camera_failed && self.parent != 0 {
                                let result = (|| {
                                    if self.peztio.is_none() {
                                        self.peztio = Some(Panel::phone_camera(self.parent, serial)?);
                                    }
                                    self.peztio.as_mut().unwrap().update(Some(bounds))
                                })();
                                match result {
                                    Ok(true) => {}
                                    Ok(false) => {
                                        ctx.request_repaint_after(Duration::from_millis(30));
                                        l.label(ui, 400., 190., 19., colors.text, "Opening Peztio…");
                                    }
                                    Err(e) => {
                                        eprintln!("Peztio unavailable: {e}");
                                        self.peztio = None;
                                        self.camera_failed = true;
                                    }
                                }
                            }
                            if self.camera_failed && l.button(ui, l.rect(270., 165., 260., 56.), "Retry Peztio", true) {
                                self.camera_failed = false;
                            }
                        } else {
                            self.camera.draw(ui, &body);
                        }
                    }
                    Screen::Stats => self.stats.draw(ui, &body),
                    Screen::Browser(_) => {}
                    Screen::Apps => {
                        if let Some(site) = screens::apps::draw(ui, &body) {
                            self.screen = Screen::Browser(site);
                        }
                    }
                    Screen::Spotify => {}
                    Screen::Drive => {
                        screens::dashboard::draw(ui, &body, stats);
                        l.status_pill(
                            ui,
                            400.,
                            26.,
                            158.,
                            26.,
                            AMBER,
                            "OBD-2   •   OFFLINE",
                            colors.dim,
                        );
                    }
                    Screen::Settings => {
                        let old = self.prefs.clone();
                        match screens::settings::draw(
                            ui,
                            &body,
                            &mut self.prefs,
                            &mut self.settings_tab,
                        ) {
                            Some(screens::settings::Event::Audio(action)) => self.dispatch(action),
                            Some(screens::settings::Event::Restart) => self.restart(ctx),
                            None => {}
                        }
                        if old.note20 != self.prefs.note20 {
                            // Chrome reads its device scale at launch. Reopen on the next visit.
                            self.spotify = None;
                            self.maps_chrome = None;
                            self.maps_fallback = None;
                            self.errors = [false; 2];
                        }
                        if old != self.prefs {
                            if let Err(e) = self.prefs.save() {
                                eprintln!("Saving settings: {e}");
                                self.notice =
                                    Some(("Settings could not be saved".into(), Instant::now()));
                            }
                            ctx.request_repaint();
                        }
                    }
                }

                shell.navigation_background(ui);
                for (i, (title, icon, dest)) in [
                    ("Spotify", NavIcon::Spotify, Screen::Spotify),
                    ("Maps", NavIcon::Maps, Screen::Maps),
                    ("Dashcam", NavIcon::Dashcam, Screen::Dashcam),
                    ("OBD-2", NavIcon::Vehicle, Screen::Drive),
                    ("Apps", NavIcon::Apps, Screen::Apps),
                    ("Stats", NavIcon::Stats, Screen::Stats),
                    ("Settings", NavIcon::Settings, Screen::Settings),
                ]
                .into_iter()
                .enumerate()
                {
                    let active = self.screen == dest
                        || (dest == Screen::Apps && matches!(self.screen, Screen::Browser(_)))
                        || (dest == Screen::Maps && self.screen == Screen::GPS);
                    if shell.navigation(ui, i, icon, title, active) {
                        self.screen = dest;
                    }
                }

                if self.screen != previous_screen {
                    ctx.request_repaint();
                }
            });
    }
}
