mod app;
pub(crate) mod cache;
pub(crate) mod playback;
pub(crate) mod playlist;
pub(crate) mod scripting;
pub(crate) mod statistics;
pub(crate) mod ui;
pub(crate) mod utils;
pub(crate) mod video;

fn main() {
    app::run();
}
