#![cfg_attr(target_family = "wasm", no_main)]

mod valve;
mod weather;
mod websocket;

use std::time::Duration;
#[cfg(target_family = "wasm")]
use std::{borrow::Cow, rc::Rc, sync::Arc};

use futures::FutureExt as _;
use gpui::{
    App, ClickEvent, Context, FontWeight, MouseButton, Task, Window, WindowOptions, div,
    prelude::*, px, rgb,
};

use valve::{ValveState, valve_mimic};
use weather::{CITIES, CurrentWeather, WeatherClient};
use websocket::{ECHO_WS_URL, EchoResponse};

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
    count: i64,
    city_index: usize,
    weather: WeatherState,
    _weather_task: Option<Task<()>>,
    echo_seq: u64,
    echo: EchoState,
    _echo_task: Option<Task<()>>,
    valve: ValveState,
}

impl Counter {
    fn new() -> Self {
        Self {
            count: 0,
            city_index: 0,
            weather: WeatherState::Idle,
            _weather_task: None,
            echo_seq: 0,
            echo: EchoState::Idle,
            _echo_task: None,
            valve: ValveState::Closed,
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
        if self.valve != ValveState::Open {
            self.valve = ValveState::Open;
            cx.notify();
        }
    }

    fn close_valve(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.valve != ValveState::Closed {
            self.valve = ValveState::Closed;
            cx.notify();
        }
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

        div()
            .id("root-scroll")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(0x0f1117))
            .text_color(rgb(0xf8fafc))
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
                    .child(self.render_valve_card(cx)),
            )
    }
}

impl Counter {
    fn render_valve_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let valve_open = self.valve.is_open();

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
                            .bg(self.valve.badge_bg_color())
                            .border_1()
                            .border_color(self.valve.badge_border_color())
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .size(px(7.0))
                                    .rounded_full()
                                    .bg(self.valve.fill_color()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(self.valve.badge_text_color())
                                    .child(self.valve.label()),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .gap_3()
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .h(px(108.0))
                            .rounded_xl()
                            .overflow_hidden()
                            .bg(rgb(0x11131a))
                            .border_1()
                            .border_color(rgb(0x232836))
                            .child(valve_mimic(self.valve))
                            .child(
                                div()
                                    .absolute()
                                    .top_1()
                                    .left_2()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x64748b))
                                    .child("MIMIC"),
                            ),
                    )
                    .child(
                        div()
                            .w(px(104.0))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .id("valve-open-btn")
                                    .flex_1()
                                    .px_3()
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
                                    .px_3()
                                    .rounded_xl()
                                    .bg(if !valve_open {
                                        rgb(0xeab308)
                                    } else {
                                        rgb(0x262112)
                                    })
                                    .hover(move |style| {
                                        style.bg(if !valve_open {
                                            rgb(0xfacc15)
                                        } else {
                                            rgb(0x372f18)
                                        })
                                    })
                                    .active(move |style| {
                                        style.bg(if !valve_open {
                                            rgb(0xca8a04)
                                        } else {
                                            rgb(0x1f1b0f)
                                        })
                                    })
                                    .border_1()
                                    .border_color(if !valve_open {
                                        rgb(0xfef08a)
                                    } else {
                                        rgb(0x52451c)
                                    })
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if !valve_open {
                                        rgb(0x11131a)
                                    } else {
                                        rgb(0xfde047)
                                    })
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                    .on_click(cx.listener(Self::close_valve))
                                    .child("Close"),
                            ),
                    ),
            )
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

        cx.open_window(options, |_, cx| cx.new(|_| Counter::new()))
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
