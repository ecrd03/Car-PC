//! One live V4L2 preview at a time. Frames stay in RAM.
use std::{
    io::Read,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
};
pub const SIZE: [usize; 2] = [640, 360];
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Lens {
    #[default]
    Front,
    Rear,
}
impl Lens {
    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Rear => "Rear",
        }
    }
    fn device(self) -> PathBuf {
        let (var, default) = match self {
            Self::Front => ("CARPC_FRONT_CAMERA", "/dev/video0"),
            Self::Rear => ("CARPC_REAR_CAMERA", "/dev/video2"),
        };
        std::env::var_os(var)
            .map(PathBuf::from)
            .unwrap_or_else(|| default.into())
    }
}
pub struct Feed {
    child: Child,
    frames: mpsc::Receiver<Vec<u8>>,
}
impl Feed {
    pub fn open(lens: Lens) -> Result<Self, String> {
        let path = lens.device();
        if !path.exists() {
            return Err(format!("{} camera disconnected", lens.name()));
        }
        let mut cmd = Command::new("gst-launch-1.0");
        cmd.args([
            "-q",
            "v4l2src",
            &format!("device={}", path.display()),
            "!",
            "decodebin",
        ]);
        Self::start(cmd)
    }
    fn start(mut cmd: Command) -> Result<Self, String> {
        let mut child = cmd
            .args([
                "!",
                "videoconvert",
                "!",
                "videoscale",
                "!",
                "video/x-raw,format=RGB,width=640,height=360,pixel-aspect-ratio=1/1",
                "!",
                "fdsink",
                "fd=1",
                "sync=false",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut reader = child.stdout.take().unwrap();
        let (tx, frames) = mpsc::sync_channel(1);
        std::thread::spawn(move || loop {
            let mut rgb = vec![0; SIZE[0] * SIZE[1] * 3];
            if reader.read_exact(&mut rgb).is_err() {
                break;
            }
            if let Err(mpsc::TrySendError::Disconnected(_)) = tx.try_send(rgb) {
                break;
            }
        });
        Ok(Self { child, frames })
    }
    pub fn frame(&self) -> Result<Option<Vec<u8>>, String> {
        match self.frames.try_recv() {
            Ok(rgb) => Ok(Some(rgb)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(_) => Err("Camera stream stopped".into()),
        }
    }
}
impl Drop for Feed {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
#[test]
fn pipeline_reads_rgb() {
    let mut cmd = Command::new("gst-launch-1.0");
    cmd.args(["-q", "videotestsrc", "num-buffers=1"]);
    let feed = Feed::start(cmd).unwrap();
    assert_eq!(
        feed.frames
            .recv_timeout(std::time::Duration::from_secs(4))
            .unwrap()
            .len(),
        640 * 360 * 3
    );
}
