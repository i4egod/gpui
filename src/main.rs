#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(target_family = "wasm")]
use std::borrow::Cow;

use gpui::{
    App, ClickEvent, Context, FontWeight, MouseButton, Window, WindowOptions, div, prelude::*, px,
    rgb,
};

struct Counter {
    count: i64,
}

impl Counter {
    fn new() -> Self {
        Self { count: 0 }
    }

    fn decrease(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.count -= 1;
        cx.notify();
    }

    fn increase(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.count += 1;
        cx.notify();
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

        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px_4()
            .bg(rgb(0x0f1117))
            .text_color(rgb(0xf8fafc))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_6()
                    .w_full()
                    .max_w(px(360.0))
                    .p_8()
                    .rounded_2xl()
                    .bg(rgb(0x181b24))
                    .border_1()
                    .border_color(rgb(0x2a2f3e))
                    .shadow_lg()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x818cf8))
                                    .child("RUST + GPUI + WASM"),
                            )
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xe2e8f0))
                                    .child("Counter"),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .py_6()
                            .rounded_xl()
                            .bg(rgb(0x11131a))
                            .border_1()
                            .border_color(rgb(0x232836))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(64.0))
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
                                    .py_3()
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
                                    .text_base()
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
                                    .py_3()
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
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                    .on_click(cx.listener(Self::increase))
                                    .child("+ Increase"),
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
                let bounds = gpui::Bounds::centered(None, gpui::size(px(480.0), px(380.0)), cx);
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
    run_app(gpui_platform::single_threaded_web());
}
