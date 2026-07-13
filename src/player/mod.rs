//! 音频后端抽象与命令/事件协议。
//!
//! 本模块把具体的音频实现隐藏在 [`AudioBackend`] trait 之后。命令通过通道发送到
//! 工作线程，播放事件则通过 MPSC 通道回传给 UI。
//!
//! 提供两种实现：
//! - [`null::NullBackend`](crate::player::null::NullBackend)：无音频输出，用于测试。
//! - [`rodio::RodioBackend`](crate::player::rodio::RodioBackend)：基于 `rodio` 的真实播放。

use crate::library::Track;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub mod null;
pub mod rodio;

/// 从 UI 发往音频工作线程的命令。
#[derive(Debug, Clone)]
pub enum PlayerCommand {
    /// 加载并准备播放指定曲目。
    Load(Track),
    /// 开始或继续播放。
    Play,
    /// 暂停播放。
    Pause,
    /// 从暂停中恢复。
    Resume,
    /// 停止播放并清空当前曲目。
    Stop,
    /// 跳转到当前曲目内的绝对位置。
    Seek(Duration),
    /// 设置播放音量。
    SetVolume(f32),
    /// 请求当前播放位置。
    GetPosition,
    /// 通知工作线程干净退出。
    Shutdown,
}

/// 音频工作线程回传给 UI 的事件。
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

/// 抽象具体音频输出实现的 trait。
pub trait AudioBackend: Send + 'static {
    /// 向音频工作线程发送一条命令。
    fn send(&self, cmd: PlayerCommand);
    /// 从工作线程接收播放事件。
    fn events(&self) -> &Receiver<PlayerEvent>;
    /// 设置播放音量。
    fn set_volume(&self, vol: f32);
}
