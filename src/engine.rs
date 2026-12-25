use crate::{
    audio,
    chat::{Chat, Transcript},
    languages::LANGUAGES,
    models,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    net::SocketAddrV4,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tinyasr::{Models, Options, Session};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub mic: String,
    pub language: String,
    pub target: String,
    pub hotkey: String,
    pub manual: bool,
    pub threshold: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mic: String::new(),
            language: "en".into(),
            target: "127.0.0.1:9000".into(),
            hotkey: "F8".into(),
            manual: false,
            threshold: -42.,
        }
    }
}

pub fn data_dir() -> PathBuf {
    // Keep user files outside the signed macOS app bundle.
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::home_dir() {
        return home.join("Library/Application Support/VRCSTT");
    }
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("vrcstt-data")
}

#[derive(Default, PartialEq, Copy, Clone)]
pub enum Status {
    #[default]
    Off,
    Loading,
    Live,
}

#[derive(Default)]
pub struct State {
    pub settings: Settings,
    pub status: Status,
    pub level: f32,
    pub caption: String,
    pub error: String,
    generation: u64,
    cache: Option<(&'static str, Arc<Models>)>,
}

pub type Shared = Arc<Mutex<State>>;

pub fn toggle(shared: &Shared) {
    let mut s = shared.lock().unwrap();
    // Invalidate in-flight inference before returning from mute. A previous
    // worker can never publish into a new session, even after a rapid restart.
    s.generation += 1;
    s.error.clear();
    s.level = -90.;
    if s.status != Status::Off {
        s.status = Status::Off;
        audio::cue(false);
        return;
    }
    s.caption.clear();
    s.status = Status::Loading;
    let generation = s.generation;
    let settings = s.settings.clone();
    let shared = shared.clone();
    thread::spawn(move || {
        if let Err(err) = run(&shared, generation, settings) {
            let mut s = shared.lock().unwrap();
            if s.generation == generation {
                s.status = Status::Off;
                s.error = format!("{err:#}");
                audio::cue(false);
            }
        }
    });
}

fn session<'a>(models: &'a Models, lang: &str) -> Session<'a> {
    let start = Instant::now();
    Session::new(
        models,
        &[lang],
        Options {
            clock: Some(Box::new(move || start.elapsed().as_secs_f64())),
            low_cpu: true,
            ..Default::default()
        },
    )
}

fn run(shared: &Shared, id: u64, settings: Settings) -> Result<()> {
    let target: SocketAddrV4 = settings
        .target
        .trim()
        .parse()
        .context("Use an IPv4 address and port, e.g. 127.0.0.1:9000")?;
    ensure!(target.port() != 0, "Choose a nonzero OSC port");
    let mut chat = Chat::new(target)?;
    let &(_, lang, file) = LANGUAGES
        .iter()
        .find(|(_, code, _)| *code == settings.language)
        .context("Select a language")?;
    let cached = shared.lock().unwrap().cache.clone();
    let models = match cached {
        Some((name, m)) if name == file => m,
        _ => Arc::new(models::load(&data_dir().join("models"), file)?),
    };
    ensure!(
        models.langs().contains(&lang),
        "The model does not support {lang}"
    );
    {
        let mut s = shared.lock().unwrap();
        if s.generation != id {
            return Ok(());
        }
        s.cache = Some((file, models.clone()));
    }
    let mut asr = session(&models, lang);
    let mut transcript = Transcript::default();
    let mut idle_frames = 0;
    let mut gate = audio::Gate::default();
    let (_stream, rx) = audio::open(&settings.mic)?;
    {
        let mut s = shared.lock().unwrap();
        if s.generation != id {
            return Ok(());
        }
        s.status = Status::Live;
        audio::cue(true);
    }

    loop {
        let mut samples = rx
            .recv_timeout(Duration::from_secs(3))
            .context("Microphone stopped responding")??;
        let threshold = {
            let s = shared.lock().unwrap();
            if s.generation != id {
                return Ok(());
            }
            s.settings.manual.then_some(s.settings.threshold)
        };
        let level = gate.process(&mut samples, threshold);
        let update = transcript.update(asr.push(&samples));
        // TinyASR keeps audio since the last commit. Bound that buffer on
        // quiet microphones so the next word doesn't re-decode minutes of silence.
        idle_frames += 1;
        if update.as_ref().is_some_and(|text| !text.is_empty()) {
            idle_frames = 0;
        } else if idle_frames >= 25 * 20 {
            asr = session(&models, lang);
            transcript = Transcript::default();
            idle_frames = 0;
        }
        let mut s = shared.lock().unwrap();
        if s.generation != id {
            return Ok(());
        }
        s.level = level.max(s.level - 3.);
        if let Some(text) = update {
            s.caption = text;
        }
        chat.tick(&s.caption).context("OSC send failed")?;
    }
}
