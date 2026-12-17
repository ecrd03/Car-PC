//! Run these desktop actions on a worker thread.
pub mod gps;
pub mod web;
use std::process::Command;
#[derive(Clone, Copy)]
pub enum Action {
    Quieter,
    Louder,
    Mute,
}
pub fn run(action: Action) -> Result<&'static str, String> {
    use Action::*;
    let (program, args, success): (&str, &[&str], &str) = match action {
        Mute => (
            "pactl",
            &["set-sink-mute", "@DEFAULT_SINK@", "toggle"],
            "Toggled mute",
        ),
        Quieter => (
            "pactl",
            &["set-sink-volume", "@DEFAULT_SINK@", "-5%"],
            "Volume down",
        ),
        Louder => (
            "pactl",
            &["set-sink-volume", "@DEFAULT_SINK@", "+5%"],
            "Volume up",
        ),
    };
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("{program}: {e}"))?;
    if status.success() {
        Ok(success)
    } else {
        Err(format!("{program} failed"))
    }
}
pub mod camera;
pub mod maps;
