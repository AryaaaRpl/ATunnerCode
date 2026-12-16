//! In-memory embedded notification audio (`assets/windows/notify.mp3`) via `rodio`.
//! Zero `%TEMP%` extraction; plays on a reusable background thread.

use std::io::Cursor;
use std::sync::mpsc::{self, SyncSender};
use std::thread;

use tracing::warn;

const NOTIFY_MP3: &[u8] = include_bytes!("../../../assets/windows/notify.mp3");

#[derive(Clone)]
pub struct AudioPlayer {
    tx: SyncSender<()>,
}

impl AudioPlayer {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::sync_channel::<()>(4);
        let _ = thread::Builder::new()
            .name("atunner-audio".to_string())
            .spawn(move || {
                while rx.recv().is_ok() {
                    if let Err(err) = play_once() {
                        warn!("audio playback skipped: {err}");
                    }
                }
            });
        Self { tx }
    }

    pub fn play_notify(&self) {
        let _ = self.tx.try_send(());
    }
}

fn play_once() -> Result<(), String> {
    let stream = rodio::DeviceSinkBuilder::open_default_sink()
        .map_err(|e| format!("open_default_sink failed: {e}"))?;
    let sink = rodio::Player::connect_new(stream.mixer());
    let source = rodio::Decoder::new(Cursor::new(NOTIFY_MP3))
        .map_err(|e| format!("mp3 decode failed: {e}"))?;
    sink.append(source);
    sink.sleep_until_end();
    Ok(())
}
