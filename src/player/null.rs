//! 用于 UI 测试的无音频输出后端。
//!
//! [`NullBackend`] 实现 [`AudioBackend`] 但不真正出声。通过 `--no-audio` 标志启用。
//! 它会对每个命令回送对应事件，使应用其余部分表现正常。

use crate::player::{AudioBackend, PlayerCommand, PlayerEvent};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

/// 不播放音频的后端，适用于没有音频输出设备的环境。
pub struct NullBackend {
    cmd_tx: Sender<PlayerCommand>,
    event_rx: Receiver<PlayerEvent>,
}

impl NullBackend {
    /// 创建新的 null 后端并启动其确认工作线程。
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
                    PlayerCommand::SetVolume(_) => {}
                    PlayerCommand::GetPosition => {}
                }
            }
        });

        Self { cmd_tx, event_rx }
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
