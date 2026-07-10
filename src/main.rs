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

#[derive(Parser, Debug)]
#[command(name = "TerminalMusicPlayer")]
#[command(version = "0.1.0")]
#[command(about = "A terminal music player")]
struct Cli {
    /// Path to a custom configuration file
    #[arg(short, long)]
    config: Option<std::path::PathBuf>,

    /// Run without audio output (UI testing mode)
    #[arg(long)]
    no_audio: bool,

    /// Files or directories to open on startup
    paths: Vec<std::path::PathBuf>,
}

fn main() -> Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    let config = Config::load(cli.config.as_deref())?;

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

fn setup_terminal() -> Result<Terminal<CrosstermBackend<io::Stdout>>> {
    terminal::enable_raw_mode()?;
    let mut stdout = io::stdout();
    crossterm::execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    Ok(Terminal::new(backend)?)
}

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

fn setup_panic_hook() {
    let original = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = terminal::disable_raw_mode();
        let _ = crossterm::execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        original(info);
    }));
}
