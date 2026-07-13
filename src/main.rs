//! 终端音乐播放器入口。
//!
//! 负责解析命令行参数、设置/还原终端、选择音频后端，并启动主 [`App`] 事件循环。
//! 同时安装了 panic 钩子，确保进程退出前能离开 alternate screen 并关闭 raw mode。

use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::io;
use std::panic;

mod app;
mod commands;
mod config;
mod events;
mod library;
mod player;
mod queue;
mod search;
mod state;
mod ui;

use app::App;
use config::Config;

/// 终端音乐播放器的命令行参数。
#[derive(Parser, Debug)]
#[command(name = "TerminalMusicPlayer")]
#[command(version = "0.1.0")]
#[command(about = "A terminal music player")]
struct Cli {
    /// 自定义配置文件路径
    #[arg(short, long)]
    config: Option<std::path::PathBuf>,

    /// 无音频输出运行（用于 UI 测试）
    #[arg(long)]
    no_audio: bool,

    /// 启动时打开的文件或目录
    paths: Vec<std::path::PathBuf>,
}

fn main() -> Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    let config = Config::load(cli.config.as_deref())?;

    // 选择音频后端。无音频后端适用于没有音频设备的 UI 测试环境。
    let backend: Box<dyn crate::player::AudioBackend> = if cli.no_audio {
        Box::new(crate::player::null::NullBackend::new())
    } else {
        Box::new(crate::player::rodio::RodioBackend::try_new().map_err(|e| anyhow::anyhow!(e))?)
    };

    setup_panic_hook();
    let mut terminal = setup_terminal()?;

    let result = App::new(config, cli.config, cli.paths, backend)?.run(&mut terminal);

    restore_terminal(&mut terminal)?;

    result
}

/// 进入 raw mode、切换到 alternate screen、启用鼠标捕获。
fn setup_terminal() -> Result<Terminal<CrosstermBackend<io::Stdout>>> {
    terminal::enable_raw_mode()?;
    let mut stdout = io::stdout();
    crossterm::execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    Ok(Terminal::new(backend)?)
}

/// 离开 alternate screen、关闭鼠标捕获、恢复光标显示。
fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
    terminal::disable_raw_mode()?;
    crossterm::execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    Ok(())
}

/// 安装 panic 钩子：先恢复终端，再调用原始钩子。
fn setup_panic_hook() {
    let original = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = terminal::disable_raw_mode();
        let _ = crossterm::execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        original(info);
    }));
}
