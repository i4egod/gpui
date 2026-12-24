use std::{f32::consts::PI, rc::Rc};

use gpui::{
    App, Bounds, Context, FontWeight, LineCap, LineJoin, MouseButton, PathBuilder, PathStyle,
    Pixels, Point, Rgba, StrokeOptions, Window, canvas, div, point, prelude::*, px, relative, rgb,
};

use crate::{control_valve::ControlValveStatus, valve::ValveState};

/// Standalone SCADA / HMI Process Loop Mnemoscheme screen
/// (Tank TK-201 -> Pump P-201 -> Isolation Valve XV-201 -> Control Valve CV-202 -> Outlet).
pub struct ProcessMnemoscheme {
    on_back: Rc<dyn Fn(&mut Window, &mut App)>,
    tank_level_pct: u8,
    pump_running: bool,
    valve: ValveState,
    control_valve_pct: u8,
}

impl ProcessMnemoscheme {
    pub fn new(on_back: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            on_back: Rc::new(on_back),
            tank_level_pct: 68,
            pump_running: true,
            valve: ValveState::Open,
            control_valve_pct: 60,
        }
    }

    fn toggle_pump(&mut self, cx: &mut Context<Self>) {
        self.pump_running = !self.pump_running;
        cx.notify();
    }

    fn toggle_valve(&mut self, cx: &mut Context<Self>) {
        self.valve = match self.valve {
            ValveState::Open => ValveState::Closed,
            ValveState::Closed => ValveState::Open,
        };
        cx.notify();
    }

    fn step_tank_level(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.tank_level_pct = (self.tank_level_pct as i16 + delta).clamp(0, 100) as u8;
        cx.notify();
    }

    fn step_control_valve(&mut self, delta: i16, cx: &mut Context<Self>) {
        self.control_valve_pct = (self.control_valve_pct as i16 + delta).clamp(0, 100) as u8;
        cx.notify();
    }

    fn set_control_valve(&mut self, pct: u8, cx: &mut Context<Self>) {
        self.control_valve_pct = pct.min(100);
        cx.notify();
    }

    fn emergency_stop(&mut self, cx: &mut Context<Self>) {
        self.pump_running = false;
        self.valve = ValveState::Closed;
        self.control_valve_pct = 0;
        cx.notify();
    }

    fn flow_rate_m3h(&self) -> f32 {
        if !self.pump_running || self.tank_level_pct == 0 || !self.valve.is_open() {
            return 0.0;
        }
        120.0 * (f32::from(self.control_valve_pct) / 100.0)
    }

    fn discharge_pressure_bar(&self) -> f32 {
        if !self.pump_running || self.tank_level_pct == 0 {
            return 0.2;
        }
        if !self.valve.is_open() || self.control_valve_pct == 0 {
            return 4.8;
        }
        4.6 - 1.8 * (f32::from(self.control_valve_pct) / 100.0)
    }
}

impl Render for ProcessMnemoscheme {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tank_level = self.tank_level_pct;
        let pump_running = self.pump_running;
        let valve = self.valve;
        let cv_pct = self.control_valve_pct;
        let cv_status = ControlValveStatus::from_percent(cv_pct);

        let flow_m3h = self.flow_rate_m3h();
        let pressure_bar = self.discharge_pressure_bar();
        let high_pressure = pressure_bar >= 4.5;
        let tank_alarm = tank_level <= 15 || tank_level >= 90;

        let on_back = Rc::clone(&self.on_back);

        div()
            .id("process-mnemoscheme-scroll")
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
                        // Top bar: Back button + Title + E-STOP
                        div()
                            .w_full()
                            .max_w(px(640.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .id("process-back-main")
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
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xf8fafc))
                                            .child("Process Loop"),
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
                                            .child("P&ID #2"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("process-estop-btn")
                                    .py_2()
                                    .px_3()
                                    .rounded_xl()
                                    .bg(rgb(0x7f1d1d))
                                    .hover(|style| style.bg(rgb(0x991b1b)))
                                    .active(|style| style.bg(rgb(0x450a0a)))
                                    .border_1()
                                    .border_color(rgb(0xef4444))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xfef2f2))
                                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.emergency_stop(cx);
                                    }))
                                    .child("E-STOP"),
                            ),
                    )
                    .child(
                        // Main SCADA schematic card
                        div()
                            .w_full()
                            .max_w(px(640.0))
                            .p_4()
                            .rounded_2xl()
                            .bg(rgb(0x181b24))
                            .border_1()
                            .border_color(rgb(0x2a2f3e))
                            .shadow_lg()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                // Live telemetry strip
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(telemetry_tile(
                                        "LT-201 LEVEL",
                                        format!("{tank_level}%"),
                                        if tank_alarm {
                                            rgb(0xf87171)
                                        } else {
                                            rgb(0x38bdf8)
                                        },
                                    ))
                                    .child(telemetry_tile(
                                        "PT-201 PRESS",
                                        format!("{pressure_bar:.1} bar"),
                                        if high_pressure {
                                            rgb(0xfacc15)
                                        } else {
                                            rgb(0xe2e8f0)
                                        },
                                    ))
                                    .child(telemetry_tile(
                                        "FT-201 FLOW",
                                        format!("{flow_m3h:.1} m3/h"),
                                        if flow_m3h > 0.0 {
                                            rgb(0x4ade80)
                                        } else {
                                            rgb(0x94a3b8)
                                        },
                                    )),
                            )
                            .child(
                                // Unified P&ID Canvas Viewport
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(220.0))
                                    .rounded_xl()
                                    .overflow_hidden()
                                    .bg(rgb(0x0b0e14))
                                    .border_1()
                                    .border_color(rgb(0x232836))
                                    .child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, window, _| {
                                                paint_process_loop(
                                                    bounds,
                                                    tank_level,
                                                    pump_running,
                                                    valve,
                                                    cv_pct,
                                                    window,
                                                );
                                            },
                                        )
                                        .size_full(),
                                    )
                                    .child(
                                        // Equipment tag strip at bottom of P&ID viewport aligned to symbols
                                        div()
                                            .absolute()
                                            .bottom_2()
                                            .left_0()
                                            .right_0()
                                            .flex()
                                            .flex_row()
                                            .child(tag_label("TK-201", format!("{tank_level}%")))
                                            .child(tag_label(
                                                "P-201",
                                                if pump_running { "RUN" } else { "STOP" }
                                                    .to_string(),
                                            ))
                                            .child(tag_label(
                                                "XV-201",
                                                valve.label().to_string(),
                                            ))
                                            .child(tag_label("CV-202", format!("{cv_pct}%"))),
                                    ),
                            )
                            .child(
                                // Row 1 of SCADA Faceplate Controls: Tank TK-201 & Pump P-201
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .gap_3()
                                    .child(
                                        // Tank TK-201 faceplate
                                        div()
                                            .flex_1()
                                            .p_3()
                                            .rounded_xl()
                                            .bg(rgb(0x11131a))
                                            .border_1()
                                            .border_color(rgb(0x232836))
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(faceplate_header(
                                                "TK-201",
                                                "Storage Tank",
                                                format!("{tank_level}%"),
                                                if tank_alarm {
                                                    rgb(0xf87171)
                                                } else {
                                                    rgb(0x38bdf8)
                                                },
                                                if tank_alarm {
                                                    rgb(0x2a1419)
                                                } else {
                                                    rgb(0x122230)
                                                },
                                                if tank_alarm {
                                                    rgb(0x991b1b)
                                                } else {
                                                    rgb(0x1e40af)
                                                },
                                            ))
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
                                                            .w(relative(f32::from(tank_level) / 100.0))
                                                            .rounded_full()
                                                            .bg(if tank_alarm {
                                                                rgb(0xef4444)
                                                            } else {
                                                                rgb(0x38bdf8)
                                                            }),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .flex_row()
                                                    .gap_2()
                                                    .child(action_button(
                                                        "tk-minus",
                                                        "-10%",
                                                        0x272c3a,
                                                        0x363d50,
                                                        0x3a4154,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.step_tank_level(-10, cx);
                                                        }),
                                                    ))
                                                    .child(action_button(
                                                        "tk-plus",
                                                        "+10%",
                                                        0x0284c7,
                                                        0x0ea5e9,
                                                        0x38bdf8,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.step_tank_level(10, cx);
                                                        }),
                                                    )),
                                            ),
                                    )
                                    .child(
                                        // Pump P-201 faceplate
                                        div()
                                            .flex_1()
                                            .p_3()
                                            .rounded_xl()
                                            .bg(rgb(0x11131a))
                                            .border_1()
                                            .border_color(rgb(0x232836))
                                            .flex()
                                            .flex_col()
                                            .justify_between()
                                            .gap_2()
                                            .child(faceplate_header(
                                                "P-201",
                                                "Feed Pump",
                                                if pump_running { "RUN" } else { "STOP" }
                                                    .to_string(),
                                                if pump_running {
                                                    rgb(0x4ade80)
                                                } else {
                                                    rgb(0xf87171)
                                                },
                                                if pump_running {
                                                    rgb(0x12261e)
                                                } else {
                                                    rgb(0x2a1419)
                                                },
                                                if pump_running {
                                                    rgb(0x166534)
                                                } else {
                                                    rgb(0x991b1b)
                                                },
                                            ))
                                            .child(action_button(
                                                "pump-toggle",
                                                if pump_running {
                                                    "Stop Pump"
                                                } else {
                                                    "Start Pump"
                                                },
                                                if pump_running { 0x272c3a } else { 0x15803d },
                                                if pump_running { 0x363d50 } else { 0x16a34a },
                                                if pump_running { 0x3a4154 } else { 0x22c55e },
                                                cx.listener(|this, _, _, cx| {
                                                    this.toggle_pump(cx);
                                                }),
                                            )),
                                    ),
                            )
                            .child(
                                // Row 2 of SCADA Faceplate Controls: Valve XV-201 & Control Valve CV-202
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .gap_3()
                                    .child(
                                        // Isolation Valve XV-201 faceplate
                                        div()
                                            .flex_1()
                                            .p_3()
                                            .rounded_xl()
                                            .bg(rgb(0x11131a))
                                            .border_1()
                                            .border_color(rgb(0x232836))
                                            .flex()
                                            .flex_col()
                                            .justify_between()
                                            .gap_2()
                                            .child(faceplate_header(
                                                "XV-201",
                                                "Isolation Valve",
                                                valve.label().to_string(),
                                                valve.badge_text_color(),
                                                valve.badge_bg_color(),
                                                valve.badge_border_color(),
                                            ))
                                            .child(action_button(
                                                "xv201-toggle",
                                                if valve.is_open() {
                                                    "Close Valve"
                                                } else {
                                                    "Open Valve"
                                                },
                                                if valve.is_open() { 0x272c3a } else { 0x15803d },
                                                if valve.is_open() { 0x363d50 } else { 0x16a34a },
                                                if valve.is_open() { 0x3a4154 } else { 0x22c55e },
                                                cx.listener(|this, _, _, cx| {
                                                    this.toggle_valve(cx);
                                                }),
                                            )),
                                    )
                                    .child(
                                        // Control Valve CV-202 faceplate
                                        div()
                                            .flex_1()
                                            .p_3()
                                            .rounded_xl()
                                            .bg(rgb(0x11131a))
                                            .border_1()
                                            .border_color(rgb(0x232836))
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(faceplate_header(
                                                "CV-202",
                                                "Control Valve",
                                                format!("{cv_pct}%"),
                                                cv_status.badge_text_color(),
                                                cv_status.badge_bg_color(),
                                                cv_status.badge_border_color(),
                                            ))
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .flex_row()
                                                    .gap_1p5()
                                                    .child(preset_chip(
                                                        "cv202-p0",
                                                        "0%",
                                                        cx.listener(|this, _, _, cx| {
                                                            this.set_control_valve(0, cx);
                                                        }),
                                                    ))
                                                    .child(preset_chip(
                                                        "cv202-p50",
                                                        "50%",
                                                        cx.listener(|this, _, _, cx| {
                                                            this.set_control_valve(50, cx);
                                                        }),
                                                    ))
                                                    .child(preset_chip(
                                                        "cv202-p100",
                                                        "100%",
                                                        cx.listener(|this, _, _, cx| {
                                                            this.set_control_valve(100, cx);
                                                        }),
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .flex_row()
                                                    .gap_2()
                                                    .child(action_button(
                                                        "cv202-minus",
                                                        "-10%",
                                                        0x272c3a,
                                                        0x363d50,
                                                        0x3a4154,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.step_control_valve(-10, cx);
                                                        }),
                                                    ))
                                                    .child(action_button(
                                                        "cv202-plus",
                                                        "+10%",
                                                        0x4f46e5,
                                                        0x6366f1,
                                                        0x6366f1,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.step_control_valve(10, cx);
                                                        }),
                                                    )),
                                            ),
                                    ),
                            ),
                    ),
            )
    }
}

fn telemetry_tile(label: &'static str, value: String, value_color: Rgba) -> impl IntoElement {
    div()
        .flex_1()
        .py_2()
        .px_3()
        .rounded_xl()
        .bg(rgb(0x11131a))
        .border_1()
        .border_color(rgb(0x232836))
        .flex()
        .flex_col()
        .gap_0p5()
        .child(
            div()
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0x64748b))
                .child(label),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(value_color)
                .child(value),
        )
}

fn tag_label(tag: &'static str, status: String) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0xcbd5e1))
                .child(tag),
        )
        .child(
            div()
                .text_size(px(10.0))
                .text_color(rgb(0x64748b))
                .child(status),
        )
}

fn faceplate_header(
    tag: &'static str,
    subtitle: &'static str,
    badge: String,
    badge_text: Rgba,
    badge_bg: Rgba,
    badge_border: Rgba,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xe2e8f0))
                        .child(tag),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x64748b))
                        .child(subtitle),
                ),
        )
        .child(
            div()
                .px_2()
                .py(px(2.0))
                .rounded_full()
                .bg(badge_bg)
                .border_1()
                .border_color(badge_border)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(badge_text)
                .child(badge),
        )
}

fn action_button(
    id: &'static str,
    label: &'static str,
    bg: u32,
    hover_bg: u32,
    border: u32,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .py_1p5()
        .px_2()
        .rounded_lg()
        .bg(rgb(bg))
        .hover(move |style| style.bg(rgb(hover_bg)))
        .active(|style| style.bg(rgb(0x1b202c)))
        .border_1()
        .border_color(rgb(border))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(0xf8fafc))
        .on_mouse_down(MouseButton::Left, |_, _, _| {})
        .on_click(on_click)
        .child(label)
}

fn preset_chip(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .py(px(3.0))
        .rounded_md()
        .bg(rgb(0x181b24))
        .hover(|style| style.bg(rgb(0x272c3a)))
        .border_1()
        .border_color(rgb(0x2a2f3e))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(0x94a3b8))
        .on_mouse_down(MouseButton::Left, |_, _, _| {})
        .on_click(on_click)
        .child(label)
}

fn paint_process_loop(
    bounds: Bounds<Pixels>,
    tank_level_pct: u8,
    pump_running: bool,
    valve: ValveState,
    cv_pct: u8,
    window: &mut Window,
) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);

    if w < 60.0 || h < 60.0 {
        return;
    }

    // 1. Technical SCADA grid
    paint_grid(x0, y0, w, h, window);

    // Column centers match the 4 equal-width tag labels underneath (12.5%, 37.5%, 62.5%, 87.5%)
    let tank_cx = x0 + w * 0.125;
    let pump_cx = x0 + w * 0.375;
    let xv_cx = x0 + w * 0.625;
    let cv_cx = x0 + w * 0.875;

    let pipe_y = y0 + h * 0.56;
    let tank_w = (w * 0.12).clamp(38.0, 62.0);
    let tank_h = (h * 0.54).clamp(78.0, 114.0);
    let tank_top = (y0 + h * 0.14).max(y0 + 16.0);
    let tank_right = tank_cx + tank_w * 0.5;

    let pump_r = (w * 0.045).clamp(16.0, 24.0);
    let valve_hw = (w * 0.046).clamp(15.0, 24.0);
    let valve_hh = valve_hw * 0.68;

    let pipe_wall = rgb(0x475569);
    let flange_color = rgb(0x64748b);
    let dead_flow = rgb(0x1e293b);
    let suction_flow = if tank_level_pct > 0 {
        rgb(0x0284c7)
    } else {
        dead_flow
    };
    let has_pump_head = pump_running && tank_level_pct > 0;
    let pump_discharge_flow = if has_pump_head {
        rgb(0x16a34a)
    } else {
        dead_flow
    };
    let mid_flow = if has_pump_head && valve.is_open() {
        rgb(0x16a34a)
    } else {
        dead_flow
    };
    let cv_status = ControlValveStatus::from_percent(cv_pct);
    let outlet_flow = if has_pump_head && valve.is_open() && cv_pct > 0 {
        cv_status.flow_color()
    } else {
        dead_flow
    };

    // 2. Process pipes connecting Tank -> Pump -> XV-201 -> CV-202 -> Outlet
    paint_pipe_segment(tank_right, pump_cx - pump_r, pipe_y, pipe_wall, suction_flow, window);
    paint_pipe_segment(
        pump_cx + pump_r,
        xv_cx - valve_hw,
        pipe_y,
        pipe_wall,
        pump_discharge_flow,
        window,
    );
    paint_pipe_segment(
        xv_cx + valve_hw,
        cv_cx - valve_hw,
        pipe_y,
        pipe_wall,
        mid_flow,
        window,
    );
    let out_end_x = (x0 + w - 10.0).max(cv_cx + valve_hw + 8.0);
    paint_pipe_segment(cv_cx + valve_hw, out_end_x, pipe_y, pipe_wall, outlet_flow, window);
    paint_flange(out_end_x, pipe_y, flange_color, window);

    // 3. Tank TK-201
    paint_tank(tank_cx, tank_top, tank_w, tank_h, tank_level_pct, window);

    // 4. Centrifugal Pump P-201
    paint_pump(pump_cx, pipe_y, pump_r, pump_running, window);

    // 5. Isolation Valve XV-201
    paint_isolation_valve(xv_cx, pipe_y, valve_hw, valve_hh, valve, window);

    // 6. Control Valve CV-202
    paint_control_valve(cv_cx, pipe_y, valve_hw, valve_hh, cv_status, window);
}

fn paint_tank(cx: f32, top_y: f32, w: f32, h: f32, level_pct: u8, window: &mut Window) {
    let left = cx - w * 0.5;
    let right = cx + w * 0.5;
    let bottom = top_y + h;
    let alarm = level_pct <= 15 || level_pct >= 90;

    // Tank interior background
    let mut bg = PathBuilder::fill();
    bg.add_polygon(
        &[
            point(px(left), px(top_y)),
            point(px(right), px(top_y)),
            point(px(right), px(bottom)),
            point(px(left), px(bottom)),
        ],
        true,
    );
    if let Ok(path) = bg.build() {
        window.paint_path(path, rgb(0x111722));
    }

    // Liquid level fill
    if level_pct > 0 {
        let fill_h = (h - 4.0) * (f32::from(level_pct) / 100.0);
        let liquid_top = bottom - 2.0 - fill_h;
        let liquid_color = if alarm { rgb(0x7f1d1d) } else { rgb(0x0369a1) };
        let surface_color = if alarm { rgb(0xf87171) } else { rgb(0x38bdf8) };

        let mut liquid = PathBuilder::fill();
        liquid.add_polygon(
            &[
                point(px(left + 2.0), px(liquid_top)),
                point(px(right - 2.0), px(liquid_top)),
                point(px(right - 2.0), px(bottom - 2.0)),
                point(px(left + 2.0), px(bottom - 2.0)),
            ],
            true,
        );
        if let Ok(path) = liquid.build() {
            window.paint_path(path, liquid_color);
        }

        paint_line(
            point(px(left + 2.0), px(liquid_top)),
            point(px(right - 2.0), px(liquid_top)),
            2.0,
            LineCap::Butt,
            surface_color,
            window,
        );
    }

    // Level scale tick marks (25%, 50%, 75%)
    for pct in [25.0_f32, 50.0, 75.0] {
        let ty = bottom - h * (pct / 100.0);
        paint_line(
            point(px(left + 2.0), px(ty)),
            point(px(left + 8.0), px(ty)),
            1.2,
            LineCap::Butt,
            rgb(0x475569),
            window,
        );
    }

    // Tank outer shell border
    let shell_color = if alarm { rgb(0xf87171) } else { rgb(0x64748b) };
    let mut shell = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: 2.2,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    shell.add_polygon(
        &[
            point(px(left), px(top_y)),
            point(px(right), px(top_y)),
            point(px(right), px(bottom)),
            point(px(left), px(bottom)),
        ],
        true,
    );
    if let Ok(path) = shell.build() {
        window.paint_path(path, shell_color);
    }
}

fn paint_pump(cx: f32, cy: f32, r: f32, running: bool, window: &mut Window) {
    let fill = if running { rgb(0x14532d) } else { rgb(0x450a0a) };
    let stroke = if running { rgb(0x4ade80) } else { rgb(0xf87171) };
    let impeller = if running { rgb(0x22c55e) } else { rgb(0xef4444) };

    const SEGMENTS: usize = 24;
    let mut circle_pts = Vec::with_capacity(SEGMENTS);
    for i in 0..SEGMENTS {
        let angle = (2.0 * PI * i as f32) / (SEGMENTS as f32);
        circle_pts.push(point(px(cx + r * angle.cos()), px(cy + r * angle.sin())));
    }

    let mut body_fill = PathBuilder::fill();
    body_fill.add_polygon(&circle_pts, true);
    if let Ok(path) = body_fill.build() {
        window.paint_path(path, fill);
    }

    let mut body_stroke = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: 2.2,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    body_stroke.add_polygon(&circle_pts, true);
    if let Ok(path) = body_stroke.build() {
        window.paint_path(path, stroke);
    }

    // ISA directional flow triangle inside centrifugal pump
    let tri = [
        point(px(cx + r * 0.58), px(cy)),
        point(px(cx - r * 0.42), px(cy - r * 0.52)),
        point(px(cx - r * 0.42), px(cy + r * 0.52)),
    ];
    let mut tri_fill = PathBuilder::fill();
    tri_fill.add_polygon(&tri, true);
    if let Ok(path) = tri_fill.build() {
        window.paint_path(path, impeller);
    }

    // Base pedestal feet
    paint_line(
        point(px(cx - r * 0.6), px(cy + r + 4.0)),
        point(px(cx + r * 0.6), px(cy + r + 4.0)),
        2.5,
        LineCap::Round,
        rgb(0x64748b),
        window,
    );
}

fn paint_isolation_valve(
    cx: f32,
    cy: f32,
    half_w: f32,
    half_h: f32,
    state: ValveState,
    window: &mut Window,
) {
    let stem_top = cy - half_h - 14.0;
    paint_line(
        point(px(cx), px(cy)),
        point(px(cx), px(stem_top)),
        2.5,
        LineCap::Butt,
        rgb(0x94a3b8),
        window,
    );
    paint_line(
        point(px(cx - half_w * 0.65), px(stem_top)),
        point(px(cx + half_w * 0.65), px(stem_top)),
        3.2,
        LineCap::Round,
        rgb(0xcbd5e1),
        window,
    );

    paint_bowtie(cx, cy, half_w, half_h, state.fill_color(), state.stroke_color(), window);
}

fn paint_control_valve(
    cx: f32,
    cy: f32,
    half_w: f32,
    half_h: f32,
    status: ControlValveStatus,
    window: &mut Window,
) {
    let dome_r = (half_w * 0.58).clamp(10.0, 14.0);
    let dome_base_y = cy - half_h - 10.0;

    paint_line(
        point(px(cx), px(cy)),
        point(px(cx), px(dome_base_y)),
        2.5,
        LineCap::Butt,
        rgb(0x94a3b8),
        window,
    );

    // Semicircular pneumatic diaphragm dome
    const SEGMENTS: usize = 16;
    let mut dome_pts = Vec::with_capacity(SEGMENTS + 1);
    for i in 0..=SEGMENTS {
        let angle = PI + (PI * i as f32) / (SEGMENTS as f32);
        dome_pts.push(point(
            px(cx + dome_r * angle.cos()),
            px(dome_base_y + dome_r * angle.sin()),
        ));
    }

    let mut dome_fill = PathBuilder::fill();
    dome_fill.add_polygon(&dome_pts, true);
    if let Ok(path) = dome_fill.build() {
        window.paint_path(path, rgb(0x1f2636));
    }

    let mut dome_stroke = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: 2.0,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    dome_stroke.add_polygon(&dome_pts, true);
    if let Ok(path) = dome_stroke.build() {
        window.paint_path(path, status.stroke_color());
    }

    paint_bowtie(
        cx,
        cy,
        half_w,
        half_h,
        status.fill_color(),
        status.stroke_color(),
        window,
    );
}

fn paint_bowtie(
    cx: f32,
    cy: f32,
    half_w: f32,
    half_h: f32,
    fill_color: Rgba,
    stroke_color: Rgba,
    window: &mut Window,
) {
    let left_tri = [
        point(px(cx - half_w), px(cy - half_h)),
        point(px(cx), px(cy)),
        point(px(cx - half_w), px(cy + half_h)),
    ];
    let right_tri = [
        point(px(cx + half_w), px(cy - half_h)),
        point(px(cx), px(cy)),
        point(px(cx + half_w), px(cy + half_h)),
    ];

    for tri in [&left_tri, &right_tri] {
        let mut fill = PathBuilder::fill();
        fill.add_polygon(tri, true);
        if let Ok(path) = fill.build() {
            window.paint_path(path, fill_color);
        }

        let mut stroke = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: 2.0,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        }));
        stroke.add_polygon(tri, true);
        if let Ok(path) = stroke.build() {
            window.paint_path(path, stroke_color);
        }
    }
}

fn paint_grid(x0: f32, y0: f32, w: f32, h: f32, window: &mut Window) {
    let mut builder = PathBuilder::stroke(px(1.0));
    let step = 20.0;
    let mut x = x0 + step;
    while x < x0 + w {
        builder.move_to(point(px(x), px(y0)));
        builder.line_to(point(px(x), px(y0 + h)));
        x += step;
    }
    let mut y = y0 + step;
    while y < y0 + h {
        builder.move_to(point(px(x0), px(y)));
        builder.line_to(point(px(x0 + w), px(y)));
        y += step;
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, rgb(0x161b26));
    }
}

fn paint_pipe_segment(
    start_x: f32,
    end_x: f32,
    y: f32,
    wall_color: Rgba,
    flow_color: Rgba,
    window: &mut Window,
) {
    if end_x <= start_x {
        return;
    }
    paint_line(
        point(px(start_x), px(y)),
        point(px(end_x), px(y)),
        9.0,
        LineCap::Butt,
        wall_color,
        window,
    );
    paint_line(
        point(px(start_x), px(y)),
        point(px(end_x), px(y)),
        4.5,
        LineCap::Butt,
        flow_color,
        window,
    );
}

fn paint_flange(x: f32, y: f32, color: Rgba, window: &mut Window) {
    paint_line(
        point(px(x), px(y - 9.0)),
        point(px(x), px(y + 9.0)),
        3.0,
        LineCap::Round,
        color,
        window,
    );
}

fn paint_line(
    from: Point<Pixels>,
    to: Point<Pixels>,
    width: f32,
    cap: LineCap,
    color: Rgba,
    window: &mut Window,
) {
    let mut builder = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: cap,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    builder.move_to(from);
    builder.line_to(to);
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}
