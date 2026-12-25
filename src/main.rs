#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod audio;
mod chat;
mod download;
mod engine;
mod languages;
mod models;
mod ui;

use engine::{Settings, Shared, Status, data_dir};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use gpui_kit::{
    AppContext, Bounds, Context, Entity, TaskExt, Window, WindowBounds, WindowOptions,
    component::{
        IndexPath,
        input::{InputEvent, InputState},
        select::{SearchableVec, SelectEvent, SelectState},
        slider::{SliderEvent, SliderState},
    },
    px, size,
};
use languages::LANGUAGES;
use std::{fs, time::Duration};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            ui::theme(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(480.), px(210.)),
                    cx,
                ))),
                window_min_size: Some(size(px(420.), px(210.))),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                window.set_window_title("VRChat captions");
                cx.new(|cx| Captions::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

type Choices = SearchableVec<String>;
const DEFAULT_MIC: &str = "System default";

struct Captions {
    shared: Shared,
    manager: Option<GlobalHotKeyManager>,
    registered: Option<HotKey>,
    key_error: String,
    collapsed_height: Option<gpui_kit::Pixels>,
    mic: Entity<SelectState<Choices>>,
    language: Entity<SelectState<Choices>>,
    threshold: Entity<SliderState>,
    target: Entity<InputState>,
    shortcut: Entity<InputState>,
}

fn mic_choices(saved: &str) -> (Choices, usize) {
    let mut names = audio::devices();
    names.insert(0, DEFAULT_MIC.to_owned());
    if !saved.is_empty() && !names.iter().any(|name| name == saved) {
        names.push(saved.to_owned());
    }
    let index = names.iter().position(|name| name == saved).unwrap_or(0);
    (names.into(), index)
}

impl Captions {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut cfg: Settings = fs::read(data_dir().join("settings.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        let lang = LANGUAGES
            .iter()
            .position(|l| l.1 == cfg.language)
            .unwrap_or_else(|| {
                cfg.language = "en".into();
                LANGUAGES.iter().position(|l| l.1 == "en").unwrap()
            });
        let (mics, index) = mic_choices(&cfg.mic);
        let mic = cx.new(|cx| {
            SelectState::new(mics, Some(IndexPath::new(index)), window, cx).searchable(true)
        });
        let languages = SearchableVec::new(
            LANGUAGES
                .iter()
                .map(|l| l.0.to_string())
                .collect::<Vec<_>>(),
        );
        let language = cx.new(|cx| {
            SelectState::new(languages, Some(IndexPath::new(lang)), window, cx).searchable(true)
        });
        let threshold = cx.new(|_| {
            SliderState::new()
                .min(-70.)
                .max(-10.)
                .step(1.)
                .default_value(cfg.threshold)
        });
        let target = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(cfg.target.clone())
                .placeholder("127.0.0.1:9000")
        });
        let shortcut = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(cfg.hotkey.clone())
                .placeholder("Ctrl+Shift+M")
        });

        cx.subscribe(&mic, |this, _, event: &SelectEvent<Choices>, _| {
            if let SelectEvent::Confirm(Some(name)) = event {
                this.shared.lock().unwrap().settings.mic = if name == DEFAULT_MIC {
                    String::new()
                } else {
                    name.clone()
                };
            }
        })
        .detach();
        cx.subscribe(&language, |this, _, event: &SelectEvent<Choices>, _| {
            if let SelectEvent::Confirm(Some(name)) = event
                && let Some((_, code, _)) = LANGUAGES.iter().find(|l| l.0 == name)
            {
                this.shared.lock().unwrap().settings.language = code.to_string();
            }
        })
        .detach();
        cx.subscribe(&threshold, |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
            this.shared.lock().unwrap().settings.threshold = value.start();
            cx.notify();
        })
        .detach();
        cx.subscribe(&target, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.shared.lock().unwrap().settings.target = input.read(cx).value().to_string();
            }
        })
        .detach();
        cx.subscribe(&shortcut, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.bind(cx);
            }
        })
        .detach();
        let shared = Shared::default();
        shared.lock().unwrap().settings = cfg;
        let mut app = Self {
            shared,
            mic,
            language,
            threshold,
            target,
            shortcut,
            manager: GlobalHotKeyManager::new().ok(),
            registered: None,
            key_error: String::new(),
            collapsed_height: None,
        };
        app.bind(cx);
        // Keep the shortcut responsive while minimized. Only redraw for changes.
        cx.spawn(async move |view, cx| {
            let mut last = (Status::Off, -90, String::new(), String::new());
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
                if view
                    .update(cx, |this, cx| {
                        for event in GlobalHotKeyEvent::receiver().try_iter() {
                            if event.state == HotKeyState::Pressed {
                                engine::toggle(&this.shared);
                            }
                        }
                        let state = this.shared.lock().unwrap();
                        let frame = (
                            state.status,
                            state.level.round() as i32,
                            state.caption.clone(),
                            state.error.clone(),
                        );
                        if frame != last {
                            last = frame;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        app
    }

    fn bind(&mut self, cx: &mut Context<Self>) {
        let text = self.shortcut.read(cx).value();
        self.key_error = self
            .register(text.trim())
            .err()
            .map(|err| format!("Shortcut unavailable. {err}"))
            .unwrap_or_default();
        cx.notify();
    }

    fn register(&mut self, text: &str) -> anyhow::Result<()> {
        let manager = self
            .manager
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Global shortcuts unavailable"))?;
        let key: HotKey = text.parse()?;
        if self.registered != Some(key) {
            manager.register(key)?;
            if let Some(old) = self.registered.replace(key) {
                manager.unregister(old)?;
            }
        }
        self.shared.lock().unwrap().settings.hotkey = text.into();
        Ok(())
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.shared.lock().unwrap().settings.mic.clone();
        let (items, index) = mic_choices(&saved);
        self.mic.update(cx, |mic, cx| {
            mic.set_items(items, window, cx);
            mic.set_selected_index(Some(IndexPath::new(index)), window, cx);
        });
    }
}

impl Drop for Captions {
    fn drop(&mut self) {
        let s = self.shared.lock().unwrap();
        if fs::create_dir_all(data_dir()).is_ok() {
            let _ = fs::write(
                data_dir().join("settings.json"),
                serde_json::to_vec_pretty(&s.settings).unwrap(),
            );
        }
    }
}
