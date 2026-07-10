use crate::library::{Source, Track};
use crate::player::{AudioBackend, PlayerCommand, PlayerEvent};
use rodio::{Decoder, OutputStream, Sink};
use std::fs::File;
use std::io::BufReader;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub struct RodioBackend {
    cmd_tx: Sender<PlayerCommand>,
    event_rx: Receiver<PlayerEvent>,
    volume: Arc<Mutex<f32>>,
}

impl RodioBackend {
    pub fn try_new() -> Result<Self, String> {
        let (cmd_tx, cmd_rx) = channel();
        let (event_tx, event_rx) = channel();
        let volume = Arc::new(Mutex::new(1.0f32));
        let volume_clone = Arc::clone(&volume);

        // Verify an audio output stream can be created before spawning the worker.
        if let Err(e) = OutputStream::try_default() {
            return Err(format!("failed to open audio output: {e}"));
        }

        thread::spawn(move || {
            run_player_worker(cmd_rx, event_tx, volume_clone);
        });

        Ok(Self {
            cmd_tx,
            event_rx,
            volume,
        })
    }
}

impl AudioBackend for RodioBackend {
    fn send(&self, cmd: PlayerCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    fn events(&self) -> &Receiver<PlayerEvent> {
        &self.event_rx
    }

    fn set_volume(&self, vol: f32) {
        let vol = vol.clamp(0.0, 1.0);
        *self.volume.lock().unwrap() = vol;
        let _ = self.cmd_tx.send(PlayerCommand::SetVolume(vol));
    }
}

struct PlayerState {
    sink: Sink,
    current: Option<Track>,
    finished: Arc<AtomicBool>,
}

fn run_player_worker(
    cmd_rx: Receiver<PlayerCommand>,
    event_tx: Sender<PlayerEvent>,
    volume: Arc<Mutex<f32>>,
) {
    let (_stream, stream_handle) = match OutputStream::try_default() {
        Ok(v) => v,
        Err(e) => {
            let _ = event_tx.send(PlayerEvent::Error(format!(
                "failed to open audio output: {e}"
            )));
            return;
        }
    };

    let sink = match Sink::try_new(&stream_handle) {
        Ok(s) => s,
        Err(e) => {
            let _ = event_tx.send(PlayerEvent::Error(format!(
                "failed to create audio sink: {e}"
            )));
            return;
        }
    };

    let state = Arc::new(Mutex::new(PlayerState {
        sink,
        current: None,
        finished: Arc::new(AtomicBool::new(false)),
    }));

    spawn_finished_watcher(Arc::clone(&state), event_tx.clone());

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            PlayerCommand::Load(track) => {
                load_track(&state, &track, &event_tx, &stream_handle, &volume);
            }
            PlayerCommand::Play => {
                let guard = state.lock().unwrap();
                guard.sink.play();
                let _ = event_tx.send(PlayerEvent::Resumed);
            }
            PlayerCommand::Pause => {
                let guard = state.lock().unwrap();
                guard.sink.pause();
                let _ = event_tx.send(PlayerEvent::Paused);
            }
            PlayerCommand::Resume => {
                let guard = state.lock().unwrap();
                guard.sink.play();
                let _ = event_tx.send(PlayerEvent::Resumed);
            }
            PlayerCommand::Stop => {
                let mut guard = state.lock().unwrap();
                guard.sink.stop();
                guard.current = None;
                guard.finished.store(false, Ordering::Relaxed);
                let _ = event_tx.send(PlayerEvent::Stopped);
            }
            PlayerCommand::Seek(pos) => {
                let guard = state.lock().unwrap();
                guard.sink.try_seek(pos).ok();
            }
            PlayerCommand::SetVolume(vol) => {
                let guard = state.lock().unwrap();
                guard.sink.set_volume(vol);
            }
            PlayerCommand::GetPosition => {
                let guard = state.lock().unwrap();
                let pos = guard.sink.get_pos();
                let _ = event_tx.send(PlayerEvent::Position(pos));
            }
            PlayerCommand::Shutdown => break,
        }
    }

    let _ = _stream;
}

fn load_track(
    state: &Arc<Mutex<PlayerState>>,
    track: &Track,
    event_tx: &Sender<PlayerEvent>,
    stream_handle: &rodio::OutputStreamHandle,
    volume: &Arc<Mutex<f32>>,
) {
    let path = match &track.source {
        Source::LocalFile(p) => p,
        Source::M3uEntry { .. } => {
            let _ = event_tx.send(PlayerEvent::Error(
                "M3U entries must be resolved before loading".to_string(),
            ));
            return;
        }
    };

    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) => {
            let _ = event_tx.send(PlayerEvent::Error(format!(
                "failed to open {}: {e}",
                path.display()
            )));
            return;
        }
    };

    let source = match Decoder::new(BufReader::new(file)) {
        Ok(s) => s,
        Err(e) => {
            let _ = event_tx.send(PlayerEvent::Error(format!(
                "failed to decode {}: {e}",
                path.display()
            )));
            return;
        }
    };

    let mut guard = state.lock().unwrap();
    guard.sink.stop();
    guard.sink = match Sink::try_new(stream_handle) {
        Ok(s) => s,
        Err(e) => {
            let _ = event_tx.send(PlayerEvent::Error(format!("failed to create sink: {e}")));
            return;
        }
    };
    guard.sink.set_volume(*volume.lock().unwrap());
    guard.sink.append(source);
    guard.current = Some(track.clone());
    guard.finished.store(false, Ordering::Relaxed);
    let _ = event_tx.send(PlayerEvent::Started(track.clone()));
}

fn spawn_finished_watcher(state: Arc<Mutex<PlayerState>>, event_tx: Sender<PlayerEvent>) {
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_millis(250));
            let guard = match state.lock() {
                Ok(g) => g,
                Err(_) => return,
            };

            if guard.current.is_some()
                && guard.sink.empty()
                && !guard.finished.swap(true, Ordering::Relaxed)
            {
                let _ = event_tx.send(PlayerEvent::Finished);
            }
        }
    });
}
