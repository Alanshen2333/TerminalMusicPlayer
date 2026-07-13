//! 输入与定时事件源。
//!
//! [`EventReader`] 把两个事件流合并为一个：
//! - 周期性 tick，用于轮询音频后端。
//! - 来自 crossterm 的原始输入事件（键盘、鼠标、窗口大小变化）。

use crossterm::event::Event;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

/// 事件读取器产生的应用级事件。
#[derive(Debug)]
pub enum AppEvent {
    /// 周期性定时 tick。
    Tick,
    /// 终端原始输入事件。
    Input(Event),
}

/// 在独立线程上读取终端输入并发出周期性 tick。
pub struct EventReader {
    /// 接收 tick 或包装后的输入事件。
    tick_rx: Receiver<AppEvent>,
    /// 持有它以便在 EventReader 被丢弃时通知 tick 线程退出。
    _shutdown_tx: Sender<()>,
}

impl EventReader {
    /// 启动一个后台线程，按 `tick_rate` 间隔发送 [`AppEvent::Tick`]。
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

    /// 阻塞直到下一个事件到达。
    #[allow(dead_code)]
    pub fn next(&self) -> std::io::Result<AppEvent> {
        if let Ok(tick) = self.tick_rx.try_recv() {
            return Ok(tick);
        }
        Ok(AppEvent::Input(crossterm::event::read()?))
    }

    /// 最多等待 `timeout` 时间等待事件，超时返回 `None`。
    pub fn next_with_timeout(&self, timeout: Duration) -> std::io::Result<Option<AppEvent>> {
        if let Ok(tick) = self.tick_rx.try_recv() {
            return Ok(Some(tick));
        }
        if crossterm::event::poll(timeout)? {
            Ok(Some(AppEvent::Input(crossterm::event::read()?)))
        } else {
            Ok(None)
        }
    }
}
