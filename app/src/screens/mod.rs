mod appearance;
pub mod apps;
mod audio;
pub mod dashboard;
pub mod dashcam;
pub mod settings;
pub mod tracking;
#[derive(Default, PartialEq, Clone, Copy)]
pub enum Screen {
    #[default]
    Spotify,
    Maps,
    GPS,
    Drive,
    Settings,
    Dashcam,
    Apps,
    Browser(carpc_linux::web::Site),
}
