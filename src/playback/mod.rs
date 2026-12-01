//! Playback engine façade and worker orchestration.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::video::{Command, FrameMailbox};
pub use crate::video::{FrameUpdate, Snapshot, VideoFrame};
use std::{
    path::Path,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
};

pub struct Engine {
    tx: mpsc::Sender<Command>,
    snapshot: Arc<Mutex<Snapshot>>,
    frame: Arc<FrameMailbox>,
    worker: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(Snapshot {
            volume: 100.0,
            ..Default::default()
        }));
        let frame = Arc::new(FrameMailbox::default());
        let worker_snapshot = Arc::clone(&snapshot);
        let worker_frame = Arc::clone(&frame);
        let worker = thread::Builder::new()
            .name("veyra-media-engine".into())
            .spawn(move || crate::video::run(rx, worker_snapshot, worker_frame))
            .expect("media worker thread");
        Self {
            tx,
            snapshot,
            frame,
            worker: Some(worker),
        }
    }

    pub fn open(&self, path: &Path) -> Result<(), String> {
        if !path.is_file() {
            return Err(format!("File not found: {}", path.display()));
        }
        self.tx
            .send(Command::Open(path.to_path_buf()))
            .map_err(|e| e.to_string())
    }
    pub fn toggle_pause(&self) {
        let _ = self.tx.send(Command::Pause);
    }
    pub fn seek(&self, seconds: f64) {
        let _ = self.tx.send(Command::Seek(seconds));
    }
    pub fn seek_to(&self, seconds: f64) {
        let _ = self.tx.send(Command::SeekTo(seconds));
    }
    /// Tells the software presentation path how many device pixels are
    /// currently visible. This is intentionally separate from the source
    /// dimensions in `Snapshot`: it bounds only transient CPU/GPU image work.
    pub fn set_presentation_bounds(&self, width: u32, height: u32) {
        let _ = self.tx.send(Command::PresentationBounds { width, height });
    }
    pub fn set_volume(&self, volume: f64) {
        let _ = self.tx.send(Command::Volume(volume));
    }
    pub fn toggle_mute(&self) {
        let _ = self.tx.send(Command::Mute);
    }
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().unwrap().clone()
    }
    /// Takes the newest source-paced frame together with whether the worker
    /// changed playback state. The UI can skip cloning its full snapshot for
    /// ordinary video frames while still applying pause/seek/error changes at
    /// once.
    pub fn take_frame_update(&self) -> FrameUpdate {
        self.frame.take_update()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
