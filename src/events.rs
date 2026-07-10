use crossterm::event::Event;
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub enum AppEvent {
    Tick,
    Input(Event),
}

pub struct EventReader {
    tick_rx: Receiver<AppEvent>,
}

impl EventReader {
    pub fn new(tick_rate: Duration) -> Self {
        let (tick_tx, tick_rx) = channel();
        thread::spawn(move || loop {
            thread::sleep(tick_rate);
            if tick_tx.send(AppEvent::Tick).is_err() {
                break;
            }
        });

        Self { tick_rx }
    }

    pub fn next(&self) -> std::io::Result<AppEvent> {
        if let Ok(tick) = self.tick_rx.try_recv() {
            return Ok(tick);
        }
        Ok(AppEvent::Input(crossterm::event::read()?))
    }
}
