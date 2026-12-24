use std::{rc::Rc, time::Duration};

use gpui::{
    App, Context, Entity, FontWeight, MouseButton, Subscription, Task, Window, div, prelude::*, px,
    rgb,
};

use crate::components::{ControlValve, Valve, ValveState};

/// Minimal component test playground ("emulator") screen containing only
/// a bare reusable Valve and ControlValve with nothing else.
pub struct TestScreen {
    on_back: Rc<dyn Fn(&mut Window, &mut App)>,
    valve: Entity<Valve>,
    control_valve: Entity<ControlValve>,
    _cv_subscription: Subscription,
    _cv_travel_task: Option<Task<()>>,
}

impl TestScreen {
    pub fn new(
        on_back: impl Fn(&mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let valve = cx.new(|_| Valve::new("V-101", ValveState::Closed));
        let control_valve = cx.new(|_| ControlValve::new("CV-102", 50));

        // Emulate actuator travel: when a new setpoint is applied to CV-102,
        // smoothly step its actual status toward the setpoint.
        let cv_subscription = cx.subscribe(&control_valve, |this, cv, &target_sp, cx| {
            let cv_weak = cv.downgrade();
            this._cv_travel_task = Some(cx.spawn(async move |_this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(80))
                        .await;
                    let done = cv_weak
                        .update(cx, |cv, cx| {
                            let current = cv.status();
                            if current == target_sp {
                                return true;
                            }
                            let next = if current < target_sp {
                                current.saturating_add(5).min(target_sp)
                            } else {
                                current.saturating_sub(5).max(target_sp)
                            };
                            cv.set_status(next, cx);
                            next == target_sp
                        })
                        .unwrap_or(true);
                    if done {
                        break;
                    }
                }
            }));
        });

        Self {
            on_back: Rc::new(on_back),
            valve,
            control_valve,
            _cv_subscription: cv_subscription,
            _cv_travel_task: None,
        }
    }
}

impl Render for TestScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let on_back = Rc::clone(&self.on_back);

        div()
            .id("test-screen")
            .size_full()
            .relative()
            .bg(rgb(0x0f1117))
            .text_color(rgb(0xf8fafc))
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .px_4()
                    .py_4()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("test-back-main")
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
                            .on_click(move |_, window, cx| {
                                (on_back)(window, cx);
                            })
                            .child("<- Main"),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xe2e8f0))
                            .child("Test"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap(px(72.0))
                            .child(self.valve.clone())
                            .child(self.control_valve.clone()),
                    ),
            )
    }
}
