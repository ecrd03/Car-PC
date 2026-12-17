use carpc_core::{Reading, Telemetry};
use std::time::Instant;

pub struct Simulator {
    started: Instant,
    pub connected: bool,
}
impl Default for Simulator {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            connected: true,
        }
    }
}
impl Telemetry for Simulator {
    fn latest(&self) -> Option<Reading> {
        self.connected
            .then(|| sample(self.started.elapsed().as_secs_f32()))
    }
}
fn sample(seconds: f32) -> Reading {
    let speed = 36.0 * (1.0 - (seconds * 0.21).cos());
    Reading {
        mph: speed.round() as u16,
        rpm: (780.0 + speed * 44.0) as u16,
        coolant_f: (156.0 + seconds.min(36.0)) as u16,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycle() {
        assert_eq!(sample(0.).mph, 0);
        assert_eq!(sample(15.).mph, 72);
        assert_eq!(sample(30.).mph, 0);
        assert_eq!(sample(60.).coolant_f, 192);
    }
    #[test]
    fn signal_loss() {
        let mut sim = Simulator::default();
        sim.connected = false;
        assert_eq!(sim.latest(), None);
        sim.connected = true;
        assert!(sim.latest().is_some());
    }
}
