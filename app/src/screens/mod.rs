mod appearance;
pub mod apps;
mod audio;
pub mod dashboard;
pub mod dashcam;
pub mod settings;
pub mod stats;
pub mod tracking;
#[derive(Default, PartialEq, Clone, Copy)]
pub enum Screen {
    #[default]
    Spotify,
    Maps,
    GPS,
    Drive,
    Settings,
    Stats,
    Dashcam,
    Apps,
    Browser(carpc_linux::web::Site),
}
