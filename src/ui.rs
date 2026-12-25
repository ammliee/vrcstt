use crate::{
    Captions, Status,
    engine::{self, State},
};
use gpui_kit::{
    App, Context, Div, Window,
    component::{
        Disableable, IconName, Sizable, Theme, ThemeMode,
        button::{Button, ButtonVariants},
        h_flex,
        input::Input,
        select::Select,
        slider::Slider,
        v_flex,
    },
    div,
    prelude::*,
    px, rgb,
};

const BG: u32 = 0x11151b;
const PANEL: u32 = 0x1b222c;
const EDGE: u32 = 0x323c49;
const TEXT: u32 = 0xeef3f8;
const SOFT: u32 = 0x9fadc0;
const MINT: u32 = 0x72e4c2;
const CORAL: u32 = 0xff978b;

pub fn theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.radius = px(8.);
        let c = &mut theme.colors;
        c.background = rgb(BG).into();
        c.foreground = rgb(TEXT).into();
        c.muted_foreground = rgb(SOFT).into();
        c.input = rgb(EDGE).into();
        c.border = rgb(EDGE).into();
        c.popover = rgb(PANEL).into();
        c.primary = rgb(MINT).into();
        c.primary_foreground = rgb(0x0b3029).into();
        c.primary_hover = rgb(0x8beccf).into();
        c.primary_active = rgb(0x5bcaaa).into();
        c.button_primary = c.primary;
        c.button_primary_hover = c.primary_hover;
        c.button_primary_active = c.primary_active;
        c.button_primary_foreground = c.primary_foreground;
        c.slider_bar = c.primary;
        c.slider_thumb = c.primary;
        c.ring = rgb(MINT).into();
    });
}

fn field(label: &'static str, control: impl IntoElement) -> Div {
    h_flex()
        .gap_3()
        .h(px(36.))
        .child(
            div()
                .w(px(90.))
                .flex_shrink_0()
                .text_color(rgb(SOFT))
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(control))
}

fn meter(level: f32, threshold: Option<f32>) -> Div {
    let ticks = (0..48).map(|i| {
        let end = -80. + (i + 1) as f32 * 80. / 48.;
        let color = if threshold.is_some_and(|t| (t - end).abs() < 0.84) {
            TEXT
        } else if end > level {
            EDGE
        } else if end > -6. {
            CORAL
        } else {
            MINT
        };
        div().flex_1().h(px(9.)).rounded(px(2.)).bg(rgb(color))
    });
    h_flex()
        .gap_3()
        .text_size(px(12.))
        .text_color(rgb(SOFT))
        .child(h_flex().flex_1().gap(px(3.)).children(ticks))
        .child(
            div()
                .w(px(46.))
                .text_right()
                .child(format!("{level:.0} dB")),
        )
}

impl Captions {
    fn preview(&self, state: &State) -> Div {
        let panel = v_flex()
            .h(px(128.))
            .flex_shrink_0()
            .justify_between()
            .bg(rgb(PANEL))
            .rounded(px(10.))
            .px_3()
            .py(px(10.));
        let live = state.status == Status::Live;
        let empty = state.caption.is_empty();
        let warning = if state.error.is_empty() {
            &self.key_error
        } else {
            &state.error
        };
        let text = if empty {
            match state.status {
                Status::Off => "Mic off",
                Status::Loading => "Loading model…",
                Status::Live => "Listening…",
            }
            .to_owned()
        } else {
            state.caption.clone()
        };
        panel
            .child(
                div()
                    .id("caption")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .text_size(px(16.))
                    .line_height(px(20.))
                    .text_color(rgb(if empty { SOFT } else { TEXT }))
                    .when(empty && warning.is_empty(), |d| {
                        d.flex().items_center().justify_center()
                    })
                    .when(!warning.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(CORAL))
                                .child(warning.clone()),
                        )
                    })
                    .when(!empty || warning.is_empty(), |d| d.child(text)),
            )
            .when(live, |d| {
                d.child(meter(
                    state.level,
                    state.settings.manual.then_some(state.settings.threshold),
                ))
            })
    }

    fn activation(&self, manual: bool, threshold: f32, cx: &mut Context<Self>) -> Div {
        let modes = [("Auto", false), ("Manual", true)].map(|(name, value)| {
            Button::new(name)
                .label(name)
                .when(manual == value, |b| b.primary())
                .when(manual != value, |b| b.ghost())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.shared.lock().unwrap().settings.manual = value;
                    cx.notify();
                }))
        });
        h_flex()
            .gap_3()
            .child(h_flex().bg(rgb(PANEL)).rounded(px(8.)).children(modes))
            .when(manual, |row| {
                row.child(div().flex_1().min_w_0().child(Slider::new(&self.threshold)))
                    .child(div().text_size(px(13.)).child(format!("{threshold:.0} dB")))
            })
    }

    fn settings(&self, state: &State, cx: &mut Context<Self>) -> Div {
        let off = state.status == Status::Off;
        let cfg = &state.settings;
        let activation = self.activation(cfg.manual, cfg.threshold, cx);
        let mic = h_flex()
            .gap_2()
            .child(
                div().flex_1().min_w_0().child(
                    Select::new(&self.mic)
                        .disabled(!off)
                        .search_placeholder("Find microphone")
                        .menu_max_h(px(195.)),
                ),
            )
            .child(
                Button::new("refresh")
                    .icon(IconName::RefreshCw)
                    .tooltip("Refresh microphones")
                    .disabled(!off)
                    .on_click(cx.listener(|this, _, window, cx| this.refresh(window, cx))),
            );
        let language = Select::new(&self.language)
            .disabled(!off)
            .search_placeholder("Find language")
            .menu_max_h(px(210.));
        let shortcut = h_flex()
            .gap_2()
            .child(div().min_w_0().flex_1().child(Input::new(&self.shortcut)))
            .child(
                Button::new("apply")
                    .label("Apply")
                    .on_click(cx.listener(|this, _, _, cx| this.bind(cx))),
            );
        v_flex()
            .gap_2()
            .child(field("Microphone", mic))
            .child(field("Language", language))
            .child(field("Activation", activation))
            .child(field("OSC target", Input::new(&self.target).disabled(!off)))
            .child(field("Shortcut", shortcut))
    }

    fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut size = window.viewport_size();
        let height = match self.collapsed_height.take() {
            Some(previous) => previous,
            None => {
                self.collapsed_height = Some(size.height);
                size.height.max(px(436.))
            }
        };
        if size.height != height && !window.is_maximized() && !window.is_fullscreen() {
            size.height = height;
            window.resize(size);
        }
        cx.notify();
    }
}

impl Render for Captions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.shared.lock().unwrap();
        let off = state.status == Status::Off;
        let expanded = self.collapsed_height.is_some();
        let (action, icon) = match state.status {
            Status::Off => ("Start captions", IconName::Mic),
            Status::Loading => ("Cancel", IconName::Close),
            Status::Live => ("Stop captions", IconName::Square),
        };
        let toggle = Button::new("toggle")
            .w_full()
            .large()
            .h(px(42.))
            .when(off, |b| b.primary())
            .when(!off, |b| b.danger())
            .icon(icon)
            .label(action)
            .when(self.registered.is_some(), |b| {
                b.child(
                    div()
                        .ml_1()
                        .border_1()
                        .border_color(gpui_kit::rgba(if off { 0x00000040 } else { 0xff978b70 }))
                        .rounded(px(5.))
                        .text_size(px(12.))
                        .px(px(6.))
                        .child(state.settings.hotkey.clone()),
                )
            })
            .on_click(cx.listener(|this, _, _, cx| {
                engine::toggle(&this.shared);
                cx.notify();
            }));
        let settings = Button::new("settings")
            .icon(if expanded {
                IconName::ChevronUp
            } else {
                IconName::Settings
            })
            .tooltip(if expanded {
                "Hide settings"
            } else {
                "Settings"
            })
            .large()
            .w(px(42.))
            .h(px(42.))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_settings(window, cx)));
        div()
            .id("surface")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .p(px(14.))
            .child(
                v_flex()
                    .gap(px(12.))
                    .w_full()
                    .max_w(px(700.))
                    .mx_auto()
                    .child(self.preview(&state))
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .child(div().min_w_0().flex_1().child(toggle))
                            .child(settings),
                    )
                    .when(expanded, |d| d.child(self.settings(&state, cx))),
            )
    }
}
