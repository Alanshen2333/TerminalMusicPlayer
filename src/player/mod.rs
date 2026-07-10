use crate::library::Track;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub mod null;
pub mod rodio;

#[derive(Debug, Clone)]
pub enum PlayerCommand {
    Load(Track),
    Play,
    Pause,
    Resume,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    GetPosition,
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum PlayerEvent {
    Started(Track),
    Paused,
    Resumed,
    Stopped,
    Finished,
    Position(Duration),
    Error(String),
}

pub trait AudioBackend: Send + 'static {
    fn send(&self, cmd: PlayerCommand);
    fn events(&self) -> &Receiver<PlayerEvent>;
    fn set_volume(&self, vol: f32);
}
