use crossterm::event::Event;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub enum AppEvent {
    Tick,
    Input(Event),
}

pub struct EventReader {
    tick_rx: Receiver<AppEvent>,
    _shutdown_tx: Sender<()>,
}

impl EventReader {
    pub fn new(tick_rate: Duration) -> Self {
        let (tick_tx, tick_rx) = channel();
        let (shutdown_tx, shutdown_rx) = channel();
        thread::spawn(move || {
            loop {
                match shutdown_rx.recv_timeout(tick_rate) {
                    Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if tick_tx.send(AppEvent::Tick).is_err() {
                            break;
                        }
                    }
                }
            }
        });

        Self {
            tick_rx,
            _shutdown_tx: shutdown_tx,
        }
    }

    pub fn next(&self) -> std::io::Result<AppEvent> {
        if let Ok(tick) = self.tick_rx.try_recv() {
            return Ok(tick);
        }
        Ok(AppEvent::Input(crossterm::event::read()?))
    }
}
