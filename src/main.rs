#![cfg_attr(target_family = "wasm", no_main)]

#[path = "Components/mod.rs"]
mod components;
mod control_valve;
mod mnemoscheme_process;
#[path = "Screens/mod.rs"]
mod screens;
mod valve;
mod weather;
mod websocket;

use std::{cell::Cell, rc::Rc, time::Duration};
#[cfg(target_family = "wasm")]
use std::{borrow::Cow, sync::Arc};

use futures::FutureExt as _;
use gpui::{
    Anchor, App, Bounds, ClickEvent, Context, Entity, FontWeight, MouseButton, MouseDownEvent,
    Pixels, Task, Window, WindowOptions, anchored, canvas, deferred, div, point, prelude::*, px,
    relative, rgb,
};

use control_valve::{ControlValveStatus, control_valve_mimic};
use mnemoscheme_process::ProcessMnemoscheme;
use screens::TestScreen;
use valve::{ValveState, valve_mimic};
use weather::{CITIES, CurrentWeather, WeatherClient};
use websocket::{ECHO_WS_URL, EchoResponse};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Main,
    Mnemoscheme,
    ProcessMnemoscheme,
    Test,
}

enum WeatherState {
    Idle,
    Loading,
    Loaded(CurrentWeather),
    Error(String),
}

enum EchoState {
    Idle,
    Sending(String),
    Received(EchoResponse),
    Error(String),
}

struct Counter {
    screen: Screen,
    process_mnemoscheme: Entity<ProcessMnemoscheme>,
    test_screen: Entity<TestScreen>,
    count: i64,
    city_index: usize,
    weather: WeatherState,
    _weather_task: Option<Task<()>>,
    echo_seq: u64,
    echo: EchoState,
    _echo_task: Option<Task<()>>,
    valve: ValveState,
    valve_popup_open: bool,
    valve_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    control_valve_pct: u8,
    control_valve_keypad_open: bool,
    control_valve_keypad_buffer: String,
    control_valve_keypad_replace: bool,
    control_valve_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Counter {
    fn new(cx: &mut Context<Self>) -> Self {
        let weak_process = cx.weak_entity();
        let process_mnemoscheme = cx.new(|_| {
            ProcessMnemoscheme::new(move |_window, cx| {
                let _ = weak_process.update(cx, |this, cx| {
                    this.navigate_to(Screen::Main, cx);
                });
            })
        });

        let weak_test = cx.weak_entity();
        let test_screen = cx.new(|cx| {
            TestScreen::new(
                move |_window, cx| {
                    let _ = weak_test.update(cx, |this, cx| {
                        this.navigate_to(Screen::Main, cx);
                    });
                },
                cx,
            )
        });

        Self {
            screen: Screen::Main,
            process_mnemoscheme,
            test_screen,
            count: 0,
            city_index: 0,
            weather: WeatherState::Idle,
            _weather_task: None,
            echo_seq: 0,
            echo: EchoState::Idle,
            _echo_task: None,
            valve: ValveState::Closed,
            valve_popup_open: false,
            valve_bounds: Rc::new(Cell::new(None)),
            control_valve_pct: 50,
            control_valve_keypad_open: false,
            control_valve_keypad_buffer: "50".to_string(),
            control_valve_keypad_replace: true,
            control_valve_bounds: Rc::new(Cell::new(None)),
        }
    }

    fn navigate_to(&mut self, screen: Screen, cx: &mut Context<Self>) {
        if self.screen != screen {
            self.screen = screen;
            self.valve_popup_open = false;
            self.control_valve_keypad_open = false;
            cx.notify();
        }
    }

    fn decrease(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.count -= 1;
        cx.notify();
    }

    fn increase(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.count += 1;
        cx.notify();
    }

    fn open_valve(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.valve = ValveState::Open;
        self.valve_popup_open = false;
        cx.notify();
    }

    fn close_valve(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.valve = ValveState::Closed;
        self.valve_popup_open = false;
        cx.notify();
    }

    fn toggle_valve_popup(
        &mut self,
        _event: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.valve_popup_open = !self.valve_popup_open;
        if self.valve_popup_open {
            self.control_valve_keypad_open = false;
        }
        cx.notify();
    }

    fn close_valve_popup(&mut self, cx: &mut Context<Self>) {
        if self.valve_popup_open {
            self.valve_popup_open = false;
            cx.notify();
        }
    }

    fn handle_valve_popup_mouse_down_out(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(bounds) = self.valve_bounds.get()
            && bounds.contains(&event.position)
        {
            return;
        }
        self.close_valve_popup(cx);
    }

    fn toggle_control_valve_keypad(
        &mut self,
        _event: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.control_valve_keypad_open {
            self.control_valve_keypad_open = false;
        } else {
            self.valve_popup_open = false;
            self.control_valve_keypad_open = true;
            self.control_valve_keypad_buffer = self.control_valve_pct.to_string();
            self.control_valve_keypad_replace = true;
        }
        cx.notify();
    }

    fn close_control_valve_keypad(&mut self, cx: &mut Context<Self>) {
        if self.control_valve_keypad_open {
            self.control_valve_keypad_open = false;
            cx.notify();
        }
    }

    fn handle_keypad_mouse_down_out(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(bounds) = self.control_valve_bounds.get()
            && bounds.contains(&event.position)
        {
            return;
        }
        self.close_control_valve_keypad(cx);
    }

    fn keypad_digit(&mut self, digit: char, cx: &mut Context<Self>) {
        if self.control_valve_keypad_replace {
            self.control_valve_keypad_buffer.clear();
            self.control_valve_keypad_replace = false;
        }
        if self.control_valve_keypad_buffer == "0" {
            self.control_valve_keypad_buffer.clear();
        }
        if self.control_valve_keypad_buffer.len() < 3 {
            let mut candidate = self.control_valve_keypad_buffer.clone();
            candidate.push(digit);
            if let Ok(value) = candidate.parse::<u16>() {
                self.control_valve_keypad_buffer = value.min(100).to_string();
            }
        }
        cx.notify();
    }

    fn keypad_backspace(&mut self, cx: &mut Context<Self>) {
        if self.control_valve_keypad_replace {
            self.control_valve_keypad_buffer = "0".to_string();
            self.control_valve_keypad_replace = false;
        } else {
            self.control_valve_keypad_buffer.pop();
            if self.control_valve_keypad_buffer.is_empty() {
                self.control_valve_keypad_buffer.push('0');
            }
        }
        cx.notify();
    }

    fn keypad_clear(&mut self, cx: &mut Context<Self>) {
        self.control_valve_keypad_buffer = "0".to_string();
        self.control_valve_keypad_replace = true;
        cx.notify();
    }

    fn keypad_preset(&mut self, percent: u8, cx: &mut Context<Self>) {
        self.control_valve_keypad_buffer = percent.min(100).to_string();
        self.control_valve_keypad_replace = true;
        cx.notify();
    }

    fn keypad_apply(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let parsed = self
            .control_valve_keypad_buffer
            .parse::<u16>()
            .unwrap_or(0)
            .min(100) as u8;
        self.control_valve_pct = parsed;
        self.control_valve_keypad_open = false;
        cx.notify();
    }

    fn select_city(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.city_index != index {
            self.city_index = index;
            self.weather = WeatherState::Idle;
            self._weather_task = None;
            cx.notify();
        }
    }

    fn fetch_weather(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let city = CITIES[self.city_index];
        let client = WeatherClient::new(cx.http_client());

        self.weather = WeatherState::Loading;
        cx.notify();

        self._weather_task = Some(cx.spawn(async move |this, cx| {
            let result = client.fetch_current(city).await;
            let _ = this.update(cx, |this, cx| {
                this.weather = match result {
                    Ok(data) => WeatherState::Loaded(data),
                    Err(err) => WeatherState::Error(err),
                };
                cx.notify();
            });
        }));
    }

    fn send_ws_echo(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.echo_seq += 1;
        let payload = format!("GPUI Echo #{} (count={})", self.echo_seq, self.count);
        let timer = cx.background_executor().timer(Duration::from_secs(10));

        self.echo = EchoState::Sending(payload.clone());
        cx.notify();

        self._echo_task = Some(cx.spawn(async move |this, cx| {
            let result = {
                let echo_fut = websocket::send_echo(payload).fuse();
                let timeout_fut = timer.fuse();
                futures::pin_mut!(echo_fut, timeout_fut);
                futures::select_biased! {
                    res = echo_fut => res,
                    () = timeout_fut => Err("WebSocket timed out after 10s".to_string()),
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.echo = match result {
                    Ok(response) => EchoState::Received(response),
                    Err(err) => EchoState::Error(err),
                };
                cx.notify();
            });
        }));
    }
}

impl Render for Counter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count_color = if self.count > 0 {
            rgb(0x4ade80)
        } else if self.count < 0 {
            rgb(0xf87171)
        } else {
            rgb(0xf8fafc)
        };

        let is_loading_weather = matches!(self.weather, WeatherState::Loading);
        let is_sending_echo = matches!(self.echo, EchoState::Sending(_));
        let selected_city = CITIES[self.city_index];

        let weather_body = match &self.weather {
            WeatherState::Idle => div()
                .w_full()
                .py_2()
                .px_3()
                .rounded_xl()
                .bg(rgb(0x11131a))
                .border_1()
                .border_color(rgb(0x232836))
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(rgb(0x94a3b8))
                .child(format!("Press Fetch Weather for {}", selected_city.name)),
            WeatherState::Loading => div()
                .w_full()
                .py_2()
                .px_3()
                .rounded_xl()
                .bg(rgb(0x11131a))
                .border_1()
                .border_color(rgb(0x232836))
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(rgb(0x818cf8))
                .child(format!("Fetching {} weather...", selected_city.name)),
            WeatherState::Loaded(data) => div()
                .w_full()
                .py_2()
                .px_3()
                .rounded_xl()
                .bg(rgb(0x11131a))
                .border_1()
                .border_color(rgb(0x232836))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(24.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x38bdf8))
                                .child(format!("{:.1}°C", data.temperature_c)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xe2e8f0))
                                .child(data.condition),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .text_xs()
                        .text_color(rgb(0x94a3b8))
                        .child(format!(
                            "{} · Wind {:.1} km/h · Hum {}%",
                            data.city, data.wind_kmh, data.humidity_pct
                        ))
                        .child(data.observed_at.clone()),
                ),
            WeatherState::Error(message) => div()
                .w_full()
                .py_2()
                .px_3()
                .rounded_xl()
                .bg(rgb(0x2a1419))
                .border_1()
                .border_color(rgb(0x7f1d1d))
                .text_sm()
                .text_color(rgb(0xfca5a5))
                .child(message.clone()),
        };

        let echo_body = match &self.echo {
            EchoState::Idle => div()
                .w_full()
                .py_2()
                .px_3()
                .rounded_xl()
                .bg(rgb(0x11131a))
                .border_1()
                .border_color(rgb(0x232836))
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(rgb(0x94a3b8))
                .child("Press Send Echo to test WebSocket"),
            EchoState::Sending(payload) => div()
                .w_full()
                .py_2()
                .px_3()
                .rounded_xl()
                .bg(rgb(0x11131a))
                .border_1()
                .border_color(rgb(0x232836))
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(rgb(0x34d399))
                .child(format!("Sending \"{payload}\"...")),
            EchoState::Received(response) => {
                let subtitle = match &response.server_banner {
                    Some(banner) => format!("Sent: {} · {}", response.sent, banner),
                    None => format!("Sent: {}", response.sent),
                };

                div()
                    .w_full()
                    .py_2()
                    .px_3()
                    .rounded_xl()
                    .bg(rgb(0x11131a))
                    .border_1()
                    .border_color(rgb(0x232836))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x34d399))
                                    .child(format!("Echo: {}", response.echoed)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x94a3b8))
                                    .child(format!("{} ms", response.round_trip_ms)),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x94a3b8))
                            .child(subtitle),
                    )
            }
            EchoState::Error(message) => div()
                .w_full()
                .py_2()
                .px_3()
                .rounded_xl()
                .bg(rgb(0x2a1419))
                .border_1()
                .border_color(rgb(0x7f1d1d))
                .text_sm()
                .text_color(rgb(0xfca5a5))
                .child(message.clone()),
        };

        let page_content = match self.screen {
            Screen::Test => self.test_screen.clone().into_any_element(),
            Screen::ProcessMnemoscheme => self.process_mnemoscheme.clone().into_any_element(),
            Screen::Mnemoscheme => div()
                .id("mnemoscheme-scroll")
                .size_full()
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .py_4()
                        .px_4()
                        .child(
                            div()
                                .w_full()
                                .max_w(px(360.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .id("back-to-main-link")
                                        .py_2()
                                        .px_3()
                                        .rounded_xl()
                                        .bg(rgb(0x181b24))
                                        .hover(|style| style.bg(rgb(0x232836)))
                                        .active(|style| style.bg(rgb(0x141720)))
                                        .border_1()
                                        .border_color(rgb(0x2a2f3e))
                                        .cursor_pointer()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0x93c5fd))
                                        .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.navigate_to(Screen::Main, cx);
                                        }))
                                        .child("<- Main"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xf8fafc))
                                                .child("Mnemoscheme"),
                                        )
                                        .child(
                                            div()
                                                .py(px(2.0))
                                                .px_2()
                                                .rounded_md()
                                                .bg(rgb(0x1e293b))
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0x38bdf8))
                                                .child("SCADA"),
                                        ),
                                ),
                        )
                        .child(self.render_valve_card(cx))
                        .child(self.render_control_valve_card(cx)),
                )
                .into_any_element(),
            Screen::Main => div()
                .id("root-scroll")
                .size_full()
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .py_4()
                        .px_4()
                        .child(
                            div()
                                .id("open-mnemoscheme-link")
                                .w_full()
                                .max_w(px(360.0))
                                .py_3()
                                .px_4()
                                .rounded_2xl()
                                .bg(rgb(0x181b24))
                                .hover(|style| style.bg(rgb(0x1f2535)))
                                .active(|style| style.bg(rgb(0x141824)))
                                .border_1()
                                .border_color(rgb(0x38bdf8))
                                .cursor_pointer()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate_to(Screen::Mnemoscheme, cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xe2e8f0))
                                                .child("Mnemoscheme"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(0x94a3b8))
                                                .child("Valve FV-101 & Control Valve CV-102"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0x38bdf8))
                                        .child("Open ->"),
                                ),
                        )
                        .child(
                            div()
                                .id("open-process-mnemoscheme-link")
                                .w_full()
                                .max_w(px(360.0))
                                .py_3()
                                .px_4()
                                .rounded_2xl()
                                .bg(rgb(0x181b24))
                                .hover(|style| style.bg(rgb(0x1f2535)))
                                .active(|style| style.bg(rgb(0x141824)))
                                .border_1()
                                .border_color(rgb(0x22c55e))
                                .cursor_pointer()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate_to(Screen::ProcessMnemoscheme, cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xe2e8f0))
                                                .child("Mnemoscheme #2 · Process Loop"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(0x94a3b8))
                                                .child("TK-201 · Pump P-201 · XV-201 · CV-202"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0x4ade80))
                                        .child("Open ->"),
                                ),
                        )
                        .child(
                            div()
                                .id("open-test-mnemoscheme-link")
                                .w_full()
                                .max_w(px(360.0))
                                .py_3()
                                .px_4()
                                .rounded_2xl()
                                .bg(rgb(0x181b24))
                                .hover(|style| style.bg(rgb(0x1f2535)))
                                .active(|style| style.bg(rgb(0x141824)))
                                .border_1()
                                .border_color(rgb(0xfacc15))
                                .cursor_pointer()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate_to(Screen::Test, cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xe2e8f0))
                                                .child("Mnemoscheme #3 · Test"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(0x94a3b8))
                                                .child("Component Emulator: Valve & Control Valve"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xfacc15))
                                        .child("Open ->"),
                                ),
                        )
                        .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_3()
                            .w_full()
                            .max_w(px(360.0))
                            .p_4()
                            .rounded_2xl()
                            .bg(rgb(0x181b24))
                            .border_1()
                            .border_color(rgb(0x2a2f3e))
                            .shadow_lg()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xe2e8f0))
                                            .child("Counter"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0x818cf8))
                                            .child("RUST + GPUI + WASM"),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(rgb(0x11131a))
                                    .border_1()
                                    .border_color(rgb(0x232836))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(40.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(count_color)
                                    .child(self.count.to_string()),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .gap_3()
                                    .child(
                                        div()
                                            .id("decrease-btn")
                                            .flex_1()
                                            .py_2()
                                            .px_4()
                                            .rounded_xl()
                                            .bg(rgb(0x272c3a))
                                            .hover(|style| style.bg(rgb(0x363d50)))
                                            .active(|style| style.bg(rgb(0x1f2430)))
                                            .border_1()
                                            .border_color(rgb(0x3a4154))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xf1f5f9))
                                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                            .on_click(cx.listener(Self::decrease))
                                            .child("- Decrease"),
                                    )
                                    .child(
                                        div()
                                            .id("increase-btn")
                                            .flex_1()
                                            .py_2()
                                            .px_4()
                                            .rounded_xl()
                                            .bg(rgb(0x4f46e5))
                                            .hover(|style| style.bg(rgb(0x6366f1)))
                                            .active(|style| style.bg(rgb(0x4338ca)))
                                            .border_1()
                                            .border_color(rgb(0x6366f1))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xffffff))
                                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                            .on_click(cx.listener(Self::increase))
                                            .child("+ Increase"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_3()
                            .w_full()
                            .max_w(px(360.0))
                            .p_4()
                            .rounded_2xl()
                            .bg(rgb(0x181b24))
                            .border_1()
                            .border_color(rgb(0x2a2f3e))
                            .shadow_lg()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xe2e8f0))
                                            .child("Weather"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0x64748b))
                                            .child("Open-Meteo API"),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .children(CITIES.iter().enumerate().map(|(index, city)| {
                                        let active = index == self.city_index;
                                        div()
                                            .id(("city-btn", index))
                                            .flex_1()
                                            .py_1()
                                            .px_2()
                                            .rounded_lg()
                                            .bg(if active { rgb(0x1e293b) } else { rgb(0x11131a) })
                                            .hover(|style| style.bg(rgb(0x273244)))
                                            .border_1()
                                            .border_color(if active {
                                                rgb(0x38bdf8)
                                            } else {
                                                rgb(0x232836)
                                            })
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if active {
                                                rgb(0x38bdf8)
                                            } else {
                                                rgb(0x94a3b8)
                                            })
                                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.select_city(index, cx);
                                            }))
                                            .child(city.name)
                                    })),
                            )
                            .child(weather_body)
                            .child(
                                div()
                                    .id("fetch-weather-btn")
                                    .w_full()
                                    .py_2()
                                    .px_4()
                                    .rounded_xl()
                                    .bg(if is_loading_weather {
                                        rgb(0x0369a1)
                                    } else {
                                        rgb(0x0284c7)
                                    })
                                    .hover(|style| style.bg(rgb(0x0ea5e9)))
                                    .active(|style| style.bg(rgb(0x0369a1)))
                                    .border_1()
                                    .border_color(rgb(0x38bdf8))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                    .on_click(cx.listener(Self::fetch_weather))
                                    .child(if is_loading_weather {
                                        "Loading..."
                                    } else {
                                        "Fetch Weather"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_3()
                            .w_full()
                            .max_w(px(360.0))
                            .p_4()
                            .rounded_2xl()
                            .bg(rgb(0x181b24))
                            .border_1()
                            .border_color(rgb(0x2a2f3e))
                            .shadow_lg()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xe2e8f0))
                                            .child("WebSocket Echo"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0x64748b))
                                            .child(ECHO_WS_URL),
                                    ),
                            )
                            .child(echo_body)
                            .child(
                                div()
                                    .id("ws-echo-btn")
                                    .w_full()
                                    .py_2()
                                    .px_4()
                                    .rounded_xl()
                                    .bg(if is_sending_echo {
                                        rgb(0x047857)
                                    } else {
                                        rgb(0x059669)
                                    })
                                    .hover(|style| style.bg(rgb(0x10b981)))
                                    .active(|style| style.bg(rgb(0x047857)))
                                    .border_1()
                                    .border_color(rgb(0x34d399))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                    .on_click(cx.listener(Self::send_ws_echo))
                                    .child(if is_sending_echo {
                                        "Waiting for Echo..."
                                    } else {
                                        "Send Echo"
                                    }),
                            ),
                    )
                    .child(self.render_valve_card(cx))
                    .child(self.render_control_valve_card(cx)),
                )
                .into_any_element(),
        };

        div()
            .size_full()
            .relative()
            .bg(rgb(0x0f1117))
            .text_color(rgb(0xf8fafc))
            .child(page_content)
            .when(self.valve_popup_open, |root| {
                root.child(self.render_valve_popup(cx))
            })
            .when(self.control_valve_keypad_open, |root| {
                root.child(self.render_control_valve_popup(cx))
            })
    }
}

impl Counter {
    fn render_valve_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let valve = self.valve;
        let valve_open = valve.is_open();
        let popup_open = self.valve_popup_open;

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .w_full()
            .max_w(px(360.0))
            .p_4()
            .rounded_2xl()
            .bg(rgb(0x181b24))
            .border_1()
            .border_color(rgb(0x2a2f3e))
            .shadow_lg()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_baseline()
                            .gap_2()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xe2e8f0))
                                    .child("Valve FV-101"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x64748b))
                                    .child("SCADA / HMI"),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .py(px(2.0))
                            .rounded_full()
                            .bg(valve.badge_bg_color())
                            .border_1()
                            .border_color(valve.badge_border_color())
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .size(px(7.0))
                                    .rounded_full()
                                    .bg(valve.fill_color()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(valve.badge_text_color())
                                    .child(valve.label()),
                            ),
                    ),
            )
            .child({
                let row_bounds = Rc::clone(&self.valve_bounds);
                div()
                    .relative()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .gap_3()
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                row_bounds.set(Some(bounds));
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .id("valve-trigger")
                            .relative()
                            .flex_1()
                            .h(px(112.0))
                            .rounded_xl()
                            .overflow_hidden()
                            .bg(rgb(0x11131a))
                            .border_1()
                            .border_color(if popup_open {
                                valve.fill_color()
                            } else {
                                rgb(0x232836)
                            })
                            .hover(move |style| {
                                style.border_color(if popup_open {
                                    valve.stroke_color()
                                } else {
                                    rgb(0x475569)
                                })
                            })
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::toggle_valve_popup))
                            .child(valve_mimic(valve))
                            .child(
                                div()
                                    .absolute()
                                    .top_1()
                                    .left_2()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x64748b))
                                    .child("MIMIC"),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .bottom_1()
                                    .right_2()
                                    .text_size(px(10.0))
                                    .text_color(rgb(0x64748b))
                                    .child(if popup_open {
                                        "Editing..."
                                    } else {
                                        "Click to set"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("valve-readout")
                            .w(px(104.0))
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .bg(rgb(0x11131a))
                            .border_1()
                            .border_color(rgb(0x232836))
                            .hover(|style| style.border_color(rgb(0x475569)))
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_between()
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::toggle_valve_popup))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x64748b))
                                    .child("STATUS"),
                            )
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(valve.badge_text_color())
                                    .child(valve.label()),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(6.0))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(rgb(0x1e293b))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(if valve_open { 1.0 } else { 0.0 }))
                                            .rounded_full()
                                            .bg(valve.fill_color()),
                                    ),
                            ),
                    )
            })
    }

    fn render_valve_popup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let valve = self.valve;
        let valve_open = valve.is_open();

        let popup_panel = div()
            .id("valve-control-popup")
            .occlude()
            .w(px(208.0))
            .p_3()
            .rounded_2xl()
            .bg(rgb(0x181b24))
            .border_1()
            .border_color(rgb(0x3b445c))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap_2p5()
            .on_mouse_down(MouseButton::Left, |_, _, _| {})
            .on_mouse_down_out(cx.listener(Self::handle_valve_popup_mouse_down_out))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xe2e8f0))
                            .child("FV-101 Control"),
                    )
                    .child(
                        div()
                            .id("valve-popup-close")
                            .size(px(24.0))
                            .rounded_md()
                            .bg(rgb(0x232836))
                            .hover(|style| style.bg(rgb(0x333c52)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0x94a3b8))
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_valve_popup(cx);
                            }))
                            .child("X"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_xl()
                    .bg(rgb(0x0d1017))
                    .border_1()
                    .border_color(valve.badge_border_color())
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .size(px(8.0))
                                    .rounded_full()
                                    .bg(valve.fill_color()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x64748b))
                                    .child("STATUS"),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(valve.badge_text_color())
                            .child(valve.label()),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        div()
                            .id("valve-open-btn")
                            .flex_1()
                            .py_2p5()
                            .rounded_xl()
                            .bg(if valve_open {
                                rgb(0x16a34a)
                            } else {
                                rgb(0x18241d)
                            })
                            .hover(move |style| {
                                style.bg(if valve_open {
                                    rgb(0x22c55e)
                                } else {
                                    rgb(0x203528)
                                })
                            })
                            .active(move |style| {
                                style.bg(if valve_open {
                                    rgb(0x15803d)
                                } else {
                                    rgb(0x141e18)
                                })
                            })
                            .border_1()
                            .border_color(if valve_open {
                                rgb(0x4ade80)
                            } else {
                                rgb(0x2d4a38)
                            })
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if valve_open {
                                rgb(0xffffff)
                            } else {
                                rgb(0x86efac)
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::open_valve))
                            .child("Open"),
                    )
                    .child(
                        div()
                            .id("valve-close-btn")
                            .flex_1()
                            .py_2p5()
                            .rounded_xl()
                            .bg(if !valve_open {
                                rgb(0xdc2626)
                            } else {
                                rgb(0x2a1419)
                            })
                            .hover(move |style| {
                                style.bg(if !valve_open {
                                    rgb(0xef4444)
                                } else {
                                    rgb(0x3f1d24)
                                })
                            })
                            .active(move |style| {
                                style.bg(if !valve_open {
                                    rgb(0xb91c1c)
                                } else {
                                    rgb(0x221014)
                                })
                            })
                            .border_1()
                            .border_color(if !valve_open {
                                rgb(0xfca5a5)
                            } else {
                                rgb(0x7f1d1d)
                            })
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if !valve_open {
                                rgb(0xffffff)
                            } else {
                                rgb(0xfca5a5)
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::close_valve))
                            .child("Close"),
                    ),
            );

        let mut anchor_el = anchored()
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(12.0));
        if let Some(target_bounds) = self.valve_bounds.get() {
            anchor_el = anchor_el
                .attach(target_bounds, Anchor::TopRight)
                .offset(point(px(12.0), px(-12.0)));
        }

        deferred(anchor_el.child(popup_panel)).with_priority(10)
    }

    fn render_control_valve_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let pct = self.control_valve_pct.min(100);
        let status = ControlValveStatus::from_percent(pct);
        let keypad_open = self.control_valve_keypad_open;

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .w_full()
            .max_w(px(360.0))
            .p_4()
            .rounded_2xl()
            .bg(rgb(0x181b24))
            .border_1()
            .border_color(rgb(0x2a2f3e))
            .shadow_lg()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_baseline()
                            .gap_2()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xe2e8f0))
                                    .child("Control Valve CV-102"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x64748b))
                                    .child("SCADA / HMI"),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .py(px(2.0))
                            .rounded_full()
                            .bg(status.badge_bg_color())
                            .border_1()
                            .border_color(status.badge_border_color())
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .size(px(7.0))
                                    .rounded_full()
                                    .bg(status.fill_color()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(status.badge_text_color())
                                    .child(status.label()),
                            ),
                    ),
            )
            .child({
                let row_bounds = Rc::clone(&self.control_valve_bounds);
                div()
                    .relative()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .gap_3()
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                row_bounds.set(Some(bounds));
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .id("control-valve-trigger")
                            .relative()
                            .flex_1()
                            .h(px(112.0))
                            .rounded_xl()
                            .overflow_hidden()
                            .bg(rgb(0x11131a))
                            .border_1()
                            .border_color(if keypad_open {
                                status.fill_color()
                            } else {
                                rgb(0x232836)
                            })
                            .hover(move |style| {
                                style.border_color(if keypad_open {
                                    status.stroke_color()
                                } else {
                                    rgb(0x475569)
                                })
                            })
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::toggle_control_valve_keypad))
                            .child(control_valve_mimic(pct))
                            .child(
                                div()
                                    .absolute()
                                    .top_1()
                                    .left_2()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x64748b))
                                    .child("MIMIC"),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .bottom_1()
                                    .right_2()
                                    .text_size(px(10.0))
                                    .text_color(rgb(0x64748b))
                                    .child(if keypad_open {
                                        "Editing..."
                                    } else {
                                        "Click to set"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("control-valve-readout")
                            .w(px(104.0))
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .bg(rgb(0x11131a))
                            .border_1()
                            .border_color(rgb(0x232836))
                            .hover(|style| style.border_color(rgb(0x475569)))
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_between()
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::toggle_control_valve_keypad))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x64748b))
                                    .child("STATUS"),
                            )
                            .child(
                                div()
                                    .text_size(px(28.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(status.badge_text_color())
                                    .child(format!("{pct}%")),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(6.0))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(rgb(0x1e293b))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(f32::from(pct) / 100.0))
                                            .rounded_full()
                                            .bg(status.fill_color()),
                                    ),
                            ),
                    )
            })
    }

    fn render_control_valve_popup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let preview_pct = self
            .control_valve_keypad_buffer
            .parse::<u16>()
            .unwrap_or(0)
            .min(100) as u8;
        let preview_status = ControlValveStatus::from_percent(preview_pct);

        let digit_button = |digit: char| {
            div()
                .id(("cv-key-digit", digit as usize))
                .flex_1()
                .h(px(36.0))
                .rounded_lg()
                .bg(rgb(0x232836))
                .hover(|style| style.bg(rgb(0x323a4f)))
                .active(|style| style.bg(rgb(0x1b202c)))
                .border_1()
                .border_color(rgb(0x333c52))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0xf1f5f9))
                .on_mouse_down(MouseButton::Left, |_, _, _| {})
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.keypad_digit(digit, cx);
                }))
                .child(digit.to_string())
        };

        let preset_button = |percent: u8, bg: u32, hover_bg: u32, border: u32, text: u32| {
            div()
                .id(("cv-key-preset", usize::from(percent)))
                .flex_1()
                .py_1()
                .rounded_lg()
                .bg(rgb(bg))
                .hover(move |style| style.bg(rgb(hover_bg)))
                .border_1()
                .border_color(rgb(border))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(text))
                .on_mouse_down(MouseButton::Left, |_, _, _| {})
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.keypad_preset(percent, cx);
                }))
                .child(format!("{percent}%"))
        };

        let popup_panel = div()
            .id("cv-keypad-popup")
            .occlude()
            .w(px(228.0))
            .p_3()
            .rounded_2xl()
            .bg(rgb(0x181b24))
            .border_1()
            .border_color(rgb(0x3b445c))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap_2p5()
            .on_mouse_down(MouseButton::Left, |_, _, _| {})
            .on_mouse_down_out(cx.listener(Self::handle_keypad_mouse_down_out))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xe2e8f0))
                            .child("CV-102 Setpoint"),
                    )
                    .child(
                        div()
                            .id("cv-keypad-close")
                            .size(px(24.0))
                            .rounded_md()
                            .bg(rgb(0x232836))
                            .hover(|style| style.bg(rgb(0x333c52)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0x94a3b8))
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_control_valve_keypad(cx);
                            }))
                            .child("X"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_xl()
                    .bg(rgb(0x0d1017))
                    .border_1()
                    .border_color(preview_status.badge_border_color())
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .size(px(8.0))
                                    .rounded_full()
                                    .bg(preview_status.fill_color()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x64748b))
                                    .child("0-100%"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(24.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(preview_status.badge_text_color())
                            .child(format!("{preview_pct}%")),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap_1p5()
                    .child(preset_button(0, 0x2a1419, 0x3f1d24, 0x7f1d1d, 0xfca5a5))
                    .child(preset_button(50, 0x272110, 0x3b3117, 0x854d0e, 0xfde047))
                    .child(preset_button(100, 0x12261e, 0x1a382b, 0x166534, 0x86efac)),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap_1p5()
                            .child(digit_button('7'))
                            .child(digit_button('8'))
                            .child(digit_button('9')),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap_1p5()
                            .child(digit_button('4'))
                            .child(digit_button('5'))
                            .child(digit_button('6')),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap_1p5()
                            .child(digit_button('1'))
                            .child(digit_button('2'))
                            .child(digit_button('3')),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap_1p5()
                            .child(
                                div()
                                    .id("cv-key-clear")
                                    .flex_1()
                                    .h(px(36.0))
                                    .rounded_lg()
                                    .bg(rgb(0x2a1c21))
                                    .hover(|style| style.bg(rgb(0x3f262e)))
                                    .active(|style| style.bg(rgb(0x211519)))
                                    .border_1()
                                    .border_color(rgb(0x5c2b36))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xfca5a5))
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.keypad_clear(cx);
                                    }))
                                    .child("C"),
                            )
                            .child(digit_button('0'))
                            .child(
                                div()
                                    .id("cv-key-backspace")
                                    .flex_1()
                                    .h(px(36.0))
                                    .rounded_lg()
                                    .bg(rgb(0x272c3a))
                                    .hover(|style| style.bg(rgb(0x363d50)))
                                    .active(|style| style.bg(rgb(0x1f2430)))
                                    .border_1()
                                    .border_color(rgb(0x3a4154))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xcbd5e1))
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.keypad_backspace(cx);
                                    }))
                                    .child("<-"),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        div()
                            .id("cv-keypad-cancel")
                            .flex_1()
                            .py_2()
                            .rounded_xl()
                            .bg(rgb(0x272c3a))
                            .hover(|style| style.bg(rgb(0x363d50)))
                            .active(|style| style.bg(rgb(0x1f2430)))
                            .border_1()
                            .border_color(rgb(0x3a4154))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xe2e8f0))
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_control_valve_keypad(cx);
                            }))
                            .child("Cancel"),
                    )
                    .child(
                        div()
                            .id("cv-keypad-apply")
                            .flex_1()
                            .py_2()
                            .rounded_xl()
                            .bg(rgb(0x4f46e5))
                            .hover(|style| style.bg(rgb(0x6366f1)))
                            .active(|style| style.bg(rgb(0x4338ca)))
                            .border_1()
                            .border_color(rgb(0x6366f1))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::keypad_apply))
                            .child("Apply"),
                    ),
            );

        let mut anchor_el = anchored()
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(12.0));
        if let Some(target_bounds) = self.control_valve_bounds.get() {
            anchor_el = anchor_el
                .attach(target_bounds, Anchor::TopRight)
                .offset(point(px(12.0), px(-16.0)));
        }

        deferred(anchor_el.child(popup_panel)).with_priority(10)
    }
}

#[cfg(target_family = "wasm")]
fn load_fonts(cx: &App) -> bool {
    let fonts = [
        Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf").as_slice()),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts.into()) {
        web_sys::console::error_1(&format!("failed to load application fonts: {error:#}").into());
        return false;
    }
    true
}

#[cfg(not(target_family = "wasm"))]
fn load_fonts(_cx: &App) -> bool {
    true
}

fn run_app(app: gpui::Application) {
    app.run(|cx: &mut App| {
        if !load_fonts(cx) {
            return;
        }

        let options = {
            #[cfg(not(target_family = "wasm"))]
            {
                let bounds = gpui::Bounds::centered(None, gpui::size(px(480.0), px(840.0)), cx);
                WindowOptions {
                    window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                    ..Default::default()
                }
            }
            #[cfg(target_family = "wasm")]
            {
                WindowOptions::default()
            }
        };

        cx.open_window(options, |_, cx| cx.new(Counter::new))
            .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    run_app(gpui_platform::application());
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    let platform = Rc::new(gpui_platform_web::WebPlatform::new(false));
    let http_client = Arc::new(platform.fetch_http_client());
    run_app(gpui::Application::with_platform(platform).with_http_client(http_client));
}
