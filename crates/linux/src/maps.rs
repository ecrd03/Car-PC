//! Fallback WebKitGTK Maps helper (used only if Chrome is unavailable).
//! Optimized with on-demand hardware acceleration, coalesced resizes, and throttled focus handoff.
use std::{
    ffi::{c_char, c_int, c_void},
    io::{BufRead, Write},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};
use x11rb::{connection::Connection, protocol::xproto::*};

type Widget = *mut c_void;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[link(name = "libgtk-3.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn gtk_init_check(argc: *mut c_int, argv: *mut *mut *mut c_char) -> c_int;
    fn gtk_window_new(kind: c_int) -> Widget;
    fn gtk_container_add(parent: Widget, child: Widget);
    fn gtk_widget_realize(w: Widget);
    fn gtk_widget_get_window(w: Widget) -> Widget;
    fn gtk_widget_show_all(w: Widget);
    fn gtk_widget_grab_focus(w: Widget);
    fn gtk_window_resize(w: Widget, width: c_int, height: c_int);
    fn gtk_main_iteration_do(block: c_int) -> c_int;
    fn gtk_widget_hide(w: Widget);
    fn gtk_widget_queue_draw(w: Widget);
}

#[link(name = "libglib-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn g_timeout_add(interval: u32, callback: extern "C" fn(Widget) -> c_int, data: Widget) -> u32;
}

extern "C" fn tick(_: Widget) -> c_int {
    1
}

#[link(name = "libgdk-3.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn gdk_x11_window_get_xid(w: Widget) -> std::ffi::c_ulong;
    fn gdk_display_get_default() -> Widget;
    fn gdk_display_sync(display: Widget);
}

#[link(
    name = "libwebkit2gtk-4.1.so.0",
    kind = "dylib",
    modifiers = "+verbatim"
)]
extern "C" {
    fn webkit_web_view_get_settings(web: Widget) -> Widget;
    fn webkit_settings_set_hardware_acceleration_policy(settings: Widget, policy: c_int);
    fn webkit_web_view_set_zoom_level(web: Widget, zoom: f64);
    fn webkit_web_view_new() -> Widget;
    fn webkit_web_view_load_uri(w: Widget, url: *const c_char);
}

pub struct Maps {
    child: Child,
    area: Option<[i32; 4]>,
}

impl Maps {
    pub fn start(parent: u32) -> Result<Self> {
        let child = Command::new(std::env::current_exe()?)
            .arg("--maps-view")
            .arg(parent.to_string())
            .env("GDK_BACKEND", "x11")
            .env("GDK_SCALE", "1")
            .stdin(Stdio::piped())
            .spawn()?;
        Ok(Self { child, area: None })
    }

    pub fn update(&mut self, area: Option<[i32; 4]>) -> Result<()> {
        if let Some(status) = self.child.try_wait()? {
            return Err(format!("Map view exited {status}").into());
        }
        if self.area != area {
            let [x, y, w, h] = area.unwrap_or_default();
            writeln!(self.child.stdin.as_mut().unwrap(), "{x} {y} {w} {h}")?;
            self.area = area;
        }
        Ok(())
    }
}

impl Drop for Maps {
    fn drop(&mut self) {
        self.child.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn serve(parent: u32, media_zoom: f32) -> Result<()> {
    let (c, _) = x11rb::connect(None)?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin()
            .lock()
            .lines()
            .map_while(std::result::Result::ok)
        {
            let values: Vec<i32> = line
                .split_whitespace()
                .filter_map(|s| s.parse().ok())
                .collect();
            if let [x, y, w, h] = values[..] {
                if tx.send([x, y, w, h]).is_err() {
                    break;
                }
            }
        }
    });

    // SAFETY: GTK runs only on this helper's main thread.
    unsafe {
        if gtk_init_check(std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
            return Err("GTK unavailable".into());
        }
        let window = gtk_window_new(1); // GTK_WINDOW_POPUP
        let web = webkit_web_view_new();
        if window.is_null() || web.is_null() {
            return Err("Cannot initialize Maps".into());
        }
        // Policy 0 = WEBKIT_HARDWARE_ACCELERATION_POLICY_ON_DEMAND (GPU-accelerated WebGL)
        webkit_settings_set_hardware_acceleration_policy(webkit_web_view_get_settings(web), 0);
        gtk_container_add(window, web);
        gtk_widget_realize(window);
        let id = gdk_x11_window_get_xid(gtk_widget_get_window(window)) as u32;
        gdk_display_sync(gdk_display_get_default());
        c.reparent_window(id, parent, 0, 0)?.check()?;

        // Pre-load Google Maps immediately instead of waiting for first show!
        webkit_web_view_load_uri(web, c"https://www.google.com/maps".as_ptr());

        let mut visible = false;
        let mut last_focus = Instant::now();
        g_timeout_add(16, tick, std::ptr::null_mut());
        loop {
            gtk_main_iteration_do(1);
            // Coalesce burst resize events so we only apply the newest geometry.
            let mut latest = None;
            let mut disconnected = false;
            loop {
                match rx.try_recv() {
                    Ok(v) => latest = Some(v),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            if disconnected {
                break;
            }
            if let Some([x, y, width, height]) = latest {
                visible = width > 0 && height > 0;
                if visible {
                    gtk_window_resize(window, width, height);
                    webkit_web_view_set_zoom_level(
                        web,
                        (width as f64 / 3200.).clamp(0.55, 0.80) * f64::from(media_zoom),
                    );
                    gtk_widget_show_all(window);
                    gtk_widget_grab_focus(web);
                    gdk_display_sync(gdk_display_get_default());
                    c.configure_window(
                        id,
                        &ConfigureWindowAux::new()
                            .x(x)
                            .y(y)
                            .width(width as u32)
                            .height(height as u32),
                    )?
                    .check()?;
                    gtk_widget_queue_draw(web);
                } else {
                    if c.get_input_focus()?.reply()?.focus == id {
                        c.set_input_focus(InputFocus::PARENT, parent, x11rb::CURRENT_TIME)?;
                    }
                    gtk_widget_hide(window);
                }
                c.flush()?;
            }
            if visible && last_focus.elapsed() >= Duration::from_millis(120) {
                last_focus = Instant::now();
                if c.get_input_focus()?.reply()?.focus == parent
                    && c.query_pointer(parent)?.reply()?.child == id
                {
                    c.set_input_focus(InputFocus::PARENT, id, x11rb::CURRENT_TIME)?
                        .check()?;
                }
            }
        }
    }
    Ok(())
}
