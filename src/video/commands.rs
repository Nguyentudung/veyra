use std::path::PathBuf;

pub enum Command {
    Open(PathBuf),
    Pause,
    Seek(f64),
    SeekTo(f64),
    PresentationBounds { width: u32, height: u32 },
    Volume(f64),
    Mute,
    Stop,
}
