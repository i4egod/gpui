use std::{cell::Cell, f32::consts::PI, rc::Rc};

use gpui::{
    Anchor, Bounds, ClickEvent, Context, EventEmitter, FontWeight, LineCap, LineJoin, MouseButton,
    MouseDownEvent, PathBuilder, PathStyle, Pixels, Point, Rgba, SharedString, StrokeOptions,
    Window, anchored, canvas, deferred, div, point, prelude::*, px, rgb,
};

/// Operational status derived from a control valve's opening percentage (0..=100).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlValveStatus {
    Closed,
    Intermediate,
    Open,
}

impl ControlValveStatus {
    pub fn from_percent(percent: u8) -> Self {
        match percent {
            0 => Self::Closed,
            100 => Self::Open,
            _ => Self::Intermediate,
        }
    }

    pub fn fill_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x22c55e),
            Self::Intermediate => rgb(0xfacc15),
            Self::Closed => rgb(0xef4444),
        }
    }

    pub fn stroke_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x86efac),
            Self::Intermediate => rgb(0xfef08a),
            Self::Closed => rgb(0xfca5a5),
        }
    }

    pub fn badge_text_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x4ade80),
            Self::Intermediate => rgb(0xfacc15),
            Self::Closed => rgb(0xf87171),
        }
    }

    pub fn badge_border_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x166534),
            Self::Intermediate => rgb(0x854d0e),
            Self::Closed => rgb(0x991b1b),
        }
    }
}

/// Reusable SCADA modulating control valve ("клапан") GPUI component.
///
/// Renders only the bare vector control valve symbol (bowtie triangles, stem, and pneumatic
/// diaphragm dome actuator) with no pipes or extra status panels, plus an anchored 0-100%
/// numeric keypad popup on click.
pub struct ControlValve {
    tag: SharedString,
    opening_pct: u8,
    width: Pixels,
    height: Pixels,
    keypad_open: bool,
    keypad_buffer: String,
    keypad_replace: bool,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl EventEmitter<u8> for ControlValve {}

impl ControlValve {
    pub fn new(tag: impl Into<SharedString>, initial_pct: u8) -> Self {
        let pct = initial_pct.min(100);
        Self {
            tag: tag.into(),
            opening_pct: pct,
            width: px(84.0),
            height: px(76.0),
            keypad_open: false,
            keypad_buffer: pct.to_string(),
            keypad_replace: true,
            bounds: Rc::new(Cell::new(None)),
        }
    }

    #[allow(dead_code)]
    pub fn with_size(mut self, width: Pixels, height: Pixels) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    #[allow(dead_code)]
    pub fn opening_pct(&self) -> u8 {
        self.opening_pct
    }

    #[allow(dead_code)]
    pub fn set_opening_pct(&mut self, pct: u8, cx: &mut Context<Self>) {
        let clamped = pct.min(100);
        if self.opening_pct != clamped {
            self.opening_pct = clamped;
            cx.emit(self.opening_pct);
        }
        self.keypad_open = false;
        cx.notify();
    }

    fn toggle_keypad(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.keypad_open {
            self.keypad_open = false;
        } else {
            self.keypad_open = true;
            self.keypad_buffer = self.opening_pct.to_string();
            self.keypad_replace = true;
        }
        cx.notify();
    }

    fn close_keypad(&mut self, cx: &mut Context<Self>) {
        if self.keypad_open {
            self.keypad_open = false;
            cx.notify();
        }
    }

    fn handle_mouse_down_out(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(bounds) = self.bounds.get()
            && bounds.contains(&event.position)
        {
            return;
        }
        self.close_keypad(cx);
    }

    fn keypad_digit(&mut self, digit: char, cx: &mut Context<Self>) {
        if self.keypad_replace {
            self.keypad_buffer.clear();
            self.keypad_replace = false;
        }
        if self.keypad_buffer == "0" {
            self.keypad_buffer.clear();
        }
        if self.keypad_buffer.len() < 3 {
            let mut candidate = self.keypad_buffer.clone();
            candidate.push(digit);
            if let Ok(value) = candidate.parse::<u16>() {
                self.keypad_buffer = value.min(100).to_string();
            }
        }
        cx.notify();
    }

    fn keypad_backspace(&mut self, cx: &mut Context<Self>) {
        if self.keypad_replace {
            self.keypad_buffer = "0".to_string();
            self.keypad_replace = false;
        } else {
            self.keypad_buffer.pop();
            if self.keypad_buffer.is_empty() {
                self.keypad_buffer.push('0');
            }
        }
        cx.notify();
    }

    fn keypad_clear(&mut self, cx: &mut Context<Self>) {
        self.keypad_buffer = "0".to_string();
        self.keypad_replace = true;
        cx.notify();
    }

    fn keypad_preset(&mut self, percent: u8, cx: &mut Context<Self>) {
        self.keypad_buffer = percent.min(100).to_string();
        self.keypad_replace = true;
        cx.notify();
    }

    fn keypad_apply(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let parsed = self
            .keypad_buffer
            .parse::<u16>()
            .unwrap_or(0)
            .min(100) as u8;
        self.set_opening_pct(parsed, cx);
    }

    fn render_keypad_popup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let eid = cx.entity_id().as_u64() as usize;
        let preview_pct = self
            .keypad_buffer
            .parse::<u16>()
            .unwrap_or(0)
            .min(100) as u8;
        let preview_status = ControlValveStatus::from_percent(preview_pct);

        let digit_button = |digit: char| {
            let key = eid.wrapping_mul(128).wrapping_add(digit as usize);
            div()
                .id(("comp-cv-digit", key))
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
            let key = eid.wrapping_mul(128).wrapping_add(usize::from(percent));
            div()
                .id(("comp-cv-preset", key))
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
            .id(("comp-cv-popup", eid))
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
            .on_mouse_down_out(cx.listener(Self::handle_mouse_down_out))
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
                            .child(format!("{} Setpoint", self.tag)),
                    )
                    .child(
                        div()
                            .id(("comp-cv-close", eid))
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
                                this.close_keypad(cx);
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
                                    .id(("comp-cv-clear", eid))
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
                                    .id(("comp-cv-backspace", eid))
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
                            .id(("comp-cv-cancel", eid))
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
                                this.close_keypad(cx);
                            }))
                            .child("Cancel"),
                    )
                    .child(
                        div()
                            .id(("comp-cv-apply", eid))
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
        if let Some(target_bounds) = self.bounds.get() {
            anchor_el = anchor_el
                .attach(target_bounds, Anchor::TopRight)
                .offset(point(px(12.0), px(-16.0)));
        }

        deferred(anchor_el.child(popup_panel)).with_priority(10)
    }
}

impl Render for ControlValve {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let eid = cx.entity_id().as_u64() as usize;
        let pct = self.opening_pct;
        let bounds_cell = Rc::clone(&self.bounds);

        div()
            .id(("comp-cv", eid))
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, _| {})
            .on_click(cx.listener(Self::toggle_keypad))
            .child(
                div().w(self.width).h(self.height).child(
                    canvas(
                        move |bounds, _, _| {
                            bounds_cell.set(Some(bounds));
                        },
                        move |bounds, _, window, _| {
                            paint_control_valve_symbol(bounds, pct, window);
                        },
                    )
                    .size_full(),
                ),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xcbd5e1))
                    .child(self.tag.clone()),
            )
            .when(self.keypad_open, |el| el.child(self.render_keypad_popup(cx)))
    }
}

/// Paints only the bare P&ID control valve symbol (bowtie triangles, stem, pneumatic diaphragm
/// dome actuator, and center pin) centered inside `bounds`, with no pipes, grid, or extra panels.
pub fn paint_control_valve_symbol(bounds: Bounds<Pixels>, opening_pct: u8, window: &mut Window) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);

    if w <= 4.0 || h <= 4.0 {
        return;
    }

    let status = ControlValveStatus::from_percent(opening_pct.min(100));

    let cx = x0 + w * 0.5;
    let cy = y0 + h * 0.66;
    let half_w = (w * 0.44).min(h * 0.48);
    let half_h = (half_w * 0.66).min(h * 0.28);

    let dome_r = (half_w * 0.54).clamp(10.0, 17.0);
    let dome_base_y = (cy - half_h - 8.0).max(y0 + dome_r + 4.0);

    // Actuator stem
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

    // Two opposing bowtie triangles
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

    let fill_color = status.fill_color();
    let stroke_color = status.stroke_color();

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

    // Center pivot pin
    let pin = 3.2;
    let mut pin_fill = PathBuilder::fill();
    pin_fill.add_polygon(
        &[
            point(px(cx), px(cy - pin)),
            point(px(cx + pin), px(cy)),
            point(px(cx), px(cy + pin)),
            point(px(cx - pin), px(cy)),
        ],
        true,
    );
    if let Ok(path) = pin_fill.build() {
        window.paint_path(path, stroke_color);
    }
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
