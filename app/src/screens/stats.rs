use crate::components::{alpha, Layout, Severity, GREEN};
use eframe::egui::*;
use std::{
    collections::VecDeque,
    fs,
    time::{Duration, Instant},
};

fn cpu_ticks(input: &str) -> Option<(u64, u64)> {
    // Guest time is already counted in user and nice.
    let mut fields = input.lines().next()?.split_whitespace().skip(1);
    let mut ticks = [0u64; 8];
    for tick in &mut ticks {
        *tick = fields.next()?.parse().ok()?;
    }
    Some((ticks.iter().sum(), ticks[3] + ticks[4]))
}

fn usage((total, idle): (u64, u64), (old, wait): (u64, u64)) -> Option<f32> {
    let elapsed = total.checked_sub(old)?;
    let busy = elapsed.checked_sub(idle.checked_sub(wait)?)?;
    (elapsed > 0).then(|| busy as f32 / elapsed as f32)
}

fn memory(input: &str) -> Option<(u64, u64)> {
    let read = |key: &str| {
        input
            .lines()
            .find_map(|line| line.strip_prefix(key))?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
    };
    let total = read("MemTotal:")?;
    let used = total.checked_sub(read("MemAvailable:")?)?;
    (total > 0).then_some((used, total))
}

fn temperature() -> Option<f32> {
    fs::read_dir("/sys/class/thermal")
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !matches!(
                fs::read_to_string(path.join("type")).ok()?.trim(),
                "x86_pkg_temp" | "cpu-thermal" | "cpu_thermal"
            ) {
                return None;
            }
            Some(
                fs::read_to_string(path.join("temp"))
                    .ok()?
                    .trim()
                    .parse::<i32>()
                    .ok()? as f32
                    / 1000.,
            )
        })
        .reduce(f32::max)
}

fn cpu_load_severity(frac: f32) -> Severity {
    Severity::from_high(frac, 0.60, 0.75, 0.90)
}

fn ram_load_severity(frac: f32) -> Severity {
    Severity::from_high(frac, 0.65, 0.80, 0.90)
}

fn cpu_temp_severity(temp_c: f32) -> Severity {
    Severity::from_high(temp_c, 65.0, 78.0, 88.0)
}

fn uptime_severity(secs: u64) -> Severity {
    Severity::from_high(secs as f32 / 3600.0, 24.0, 72.0, 168.0)
}

fn severity_badge(sev: Severity, thermal: bool) -> Option<&'static str> {
    match (sev, thermal) {
        (Severity::Normal, _) => None,
        (Severity::Yellow, true) => Some("WARM"),
        (Severity::Orange, true) => Some("HOT"),
        (Severity::Red, true) => Some("CRITICAL"),
        (Severity::Yellow, false) => Some("ELEVATED"),
        (Severity::Orange, false) => Some("HIGH"),
        (Severity::Red, false) => Some("CRITICAL"),
    }
}

#[derive(Default)]
pub struct Stats {
    last: Option<Instant>,
    ticks: Option<(u64, u64)>,
    history: VecDeque<[Option<f32>; 2]>,
    details: [String; 3],
    temp_c: Option<f32>,
    ram_frac: Option<f32>,
    uptime_secs: Option<u64>,
}

impl Stats {
    fn sample(&mut self, now: Instant) {
        if let Some(last) = self.last {
            let gap = now.duration_since(last);
            if gap < Duration::from_secs(1) {
                return;
            }
            if gap >= Duration::from_secs(2) {
                self.history.clear();
                self.ticks = None;
            }
        }
        self.last = Some(now);
        let ticks = fs::read_to_string("/proc/stat")
            .ok()
            .and_then(|s| cpu_ticks(&s));
        let cpu = ticks.zip(self.ticks).and_then(|(new, old)| usage(new, old));
        self.ticks = ticks;
        let ram = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|s| memory(&s));
        let ram_frac = ram.map(|(used, total)| used as f32 / total as f32);
        if self.history.len() == 60 {
            self.history.pop_front();
        }
        self.history.push_back([cpu, ram_frac]);
        let uptime = fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|s| s.split('.').next()?.parse::<u64>().ok());
        self.temp_c = temperature();
        self.ram_frac = ram_frac;
        self.uptime_secs = uptime;
        self.details = [
            self.temp_c.map(|t| format!("{t:.0} °C")),
            ram.map(|(used, total)| {
                format!(
                    "{:.1} / {:.1} GiB",
                    used as f32 / 1048576.,
                    total as f32 / 1048576.
                )
            }),
            uptime.map(|s| format!("{}h {:02}m", s / 3600, s / 60 % 60)),
        ]
        .map(|v| v.unwrap_or_else(|| "—".into()));
    }

    pub fn draw(&mut self, ui: &Ui, l: &Layout) {
        self.sample(Instant::now());
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let p = ui.painter();
        let c = l.colors;
        let latest = self.history.back().copied().unwrap_or([None, None]);

        for (i, (name, base_color)) in [("CPU", c.accent), ("Memory", c.highlight(GREEN))]
            .into_iter()
            .enumerate()
        {
            let x = 16. + 390. * i as f32;
            let card_r = l.rect(x, 60., 378., 188.);
            let current_sev = latest[i]
                .map(|v| {
                    if i == 0 {
                        cpu_load_severity(v)
                    } else {
                        ram_load_severity(v)
                    }
                })
                .unwrap_or(Severity::Normal);
            let headline_col = current_sev.color(base_color);

            p.rect(
                card_r,
                12. * l.scale,
                c.panel,
                Stroke::new(
                    (if current_sev.is_warn() { 1.5 } else { 1.0 }) * l.scale,
                    if current_sev.is_warn() {
                        alpha(headline_col, 170)
                    } else {
                        c.border
                    },
                ),
                StrokeKind::Inside,
            );

            l.label_align(ui, x + 18., 91., Align2::LEFT_CENTER, 20., c.text, name);
            if let Some(badge) = severity_badge(current_sev, false) {
                l.label_align(
                    ui,
                    x + 118.,
                    92.,
                    Align2::LEFT_CENTER,
                    11.,
                    headline_col,
                    badge,
                );
            }
            let value = latest[i].map_or_else(|| "—".into(), |v| format!("{:.0}%", v * 100.));
            l.label_align(
                ui,
                x + 360.,
                91.,
                Align2::RIGHT_CENTER,
                30.,
                headline_col,
                value,
            );
            for y in [122., 166., 210.] {
                p.line_segment(
                    [l.point(x + 18., y), l.point(x + 360., y)],
                    Stroke::new(l.scale, c.border),
                );
            }
            for (j, row) in self.history.iter().rev().enumerate() {
                if let Some(v) = row[i] {
                    let h = 88. * v;
                    let bar_sev = if i == 0 {
                        cpu_load_severity(v)
                    } else {
                        ram_load_severity(v)
                    };
                    let bar_col = bar_sev.color(base_color);
                    p.rect_filled(
                        l.rect(x + 355. - j as f32 * 5.7, 210. - h, 4.5, h),
                        l.scale,
                        bar_col,
                    );
                }
            }
            l.label_align(
                ui,
                x + 18.,
                228.,
                Align2::LEFT_CENTER,
                13.,
                c.dim,
                "60s ago",
            );
            l.label_align(ui, x + 360., 228., Align2::RIGHT_CENTER, 13., c.dim, "Now");
        }

        let detail_sevs = [
            (
                self.temp_c.map(cpu_temp_severity).unwrap_or(Severity::Normal),
                true,
            ),
            (
                self.ram_frac
                    .map(ram_load_severity)
                    .unwrap_or(Severity::Normal),
                false,
            ),
            (
                self.uptime_secs
                    .map(uptime_severity)
                    .unwrap_or(Severity::Normal),
                false,
            ),
        ];

        for (i, name) in ["CPU temperature", "Memory used", "Uptime"]
            .iter()
            .enumerate()
        {
            let x = 16. + 260. * i as f32;
            let (sev, thermal) = detail_sevs[i];
            let val_col = sev.color(c.text);
            let card_r = l.rect(x, 260., 248., 94.);
            p.rect(
                card_r,
                12. * l.scale,
                c.panel,
                Stroke::new(
                    (if sev.is_warn() { 1.6 } else { 1.0 }) * l.scale,
                    if sev.is_warn() {
                        alpha(val_col, 190)
                    } else {
                        c.border
                    },
                ),
                StrokeKind::Inside,
            );
            if sev.is_warn() {
                // Crisp colored status bar on the left edge when warning is active
                let bar = Rect::from_min_size(
                    pos2(card_r.left() + 8. * l.scale, card_r.top() + 14. * l.scale),
                    vec2(3.5 * l.scale, card_r.height() - 28. * l.scale),
                );
                p.rect_filled(bar, 2. * l.scale, val_col);
            }
            l.label_align(
                ui,
                x + 20.,
                286.,
                Align2::LEFT_CENTER,
                15.5,
                c.secondary,
                name,
            );
            if let Some(badge) = severity_badge(sev, thermal) {
                l.label_align(
                    ui,
                    x + 232.,
                    286.,
                    Align2::RIGHT_CENTER,
                    11.,
                    val_col,
                    badge,
                );
            }
            l.label_align(
                ui,
                x + 20.,
                324.,
                Align2::LEFT_CENTER,
                23.,
                val_col,
                &self.details[i],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{ORANGE, RED, YELLOW};

    #[test]
    fn cpu_excludes_guest_and_counts_io_wait_as_idle() {
        let ticks = cpu_ticks("cpu  20 0 10 60 10 0 0 0 5 0").unwrap();
        assert_eq!(usage(ticks, (50, 35)), Some(0.3));
        assert_eq!(usage(ticks, ticks), None);
        assert_eq!(usage((0, 0), ticks), None);
    }

    #[test]
    fn memory_counts_reclaimable_space_as_available() {
        assert_eq!(
            memory("MemTotal: 100 kB\nMemFree: 10 kB\nMemAvailable: 40 kB"),
            Some((60, 100))
        );
        assert_eq!(memory(""), None);
    }

    #[test]
    fn stats_shift_yellow_orange_red() {
        assert_eq!(cpu_temp_severity(55.), Severity::Normal);
        assert_eq!(cpu_temp_severity(68.), Severity::Yellow);
        assert_eq!(cpu_temp_severity(82.), Severity::Orange);
        assert_eq!(cpu_temp_severity(92.), Severity::Red);
        assert_eq!(cpu_temp_severity(68.).color(GREEN), YELLOW);
        assert_eq!(cpu_temp_severity(82.).color(GREEN), ORANGE);
        assert_eq!(cpu_temp_severity(92.).color(GREEN), RED);

        assert_eq!(cpu_load_severity(0.45), Severity::Normal);
        assert_eq!(cpu_load_severity(0.65), Severity::Yellow);
        assert_eq!(cpu_load_severity(0.80), Severity::Orange);
        assert_eq!(cpu_load_severity(0.95), Severity::Red);

        assert_eq!(ram_load_severity(0.50), Severity::Normal);
        assert_eq!(ram_load_severity(0.70), Severity::Yellow);
        assert_eq!(ram_load_severity(0.85), Severity::Orange);
        assert_eq!(ram_load_severity(0.92), Severity::Red);
    }
}
