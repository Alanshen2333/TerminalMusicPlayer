use crate::player::{AudioBackend, PlayerCommand, PlayerEvent};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

/// A backend that does not play audio. Useful for testing the UI in environments
/// without an audio output device.
pub struct NullBackend {
    cmd_tx: Sender<PlayerCommand>,
    event_rx: Receiver<PlayerEvent>,
}

impl NullBackend {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = channel();
        let (event_tx, event_rx) = channel();

        thread::spawn(move || {
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    PlayerCommand::Shutdown => break,
                    PlayerCommand::Load(track) => {
                        let _ = event_tx.send(PlayerEvent::Started(track));
                    }
                    PlayerCommand::Pause => {
                        let _ = event_tx.send(PlayerEvent::Paused);
                    }
                    PlayerCommand::Play | PlayerCommand::Resume => {
                        let _ = event_tx.send(PlayerEvent::Resumed);
                    }
                    PlayerCommand::Stop => {
                        let _ = event_tx.send(PlayerEvent::Stopped);
                    }
                    PlayerCommand::Seek(pos) => {
                        let _ = event_tx.send(PlayerEvent::Position(pos));
                    }
                    PlayerCommand::SetVolume(vol) => {
                        let _ = event_tx.send(PlayerEvent::Position(Duration::from_secs_f32(vol)));
                    }
                    PlayerCommand::GetPosition => {}
                }
            }
        });

        Self {
            cmd_tx,
            event_rx,
        }
    }
}

impl AudioBackend for NullBackend {
    fn send(&self, cmd: PlayerCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    fn events(&self) -> &Receiver<PlayerEvent> {
        &self.event_rx
    }

    fn set_volume(&self, _vol: f32) {}
}
