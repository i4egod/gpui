use std::{cell::Cell, rc::Rc};

use gpui::{
    Anchor, Bounds, ClickEvent, Context, EventEmitter, FontWeight, LineCap, LineJoin, MouseButton,
    MouseDownEvent, PathBuilder, PathStyle, Pixels, Point, Rgba, SharedString, StrokeOptions,
    Window, anchored, canvas, deferred, div, point, prelude::*, px, rgb,
};

/// Operational state of an on/off isolation valve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValveState {
    Open,
    Closed,
}

impl ValveState {
    pub fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Closed => "CLOSED",
        }
    }

    pub fn fill_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x22c55e),
            Self::Closed => rgb(0xef4444),
        }
    }

    pub fn stroke_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x86efac),
            Self::Closed => rgb(0xfca5a5),
        }
    }

    pub fn badge_text_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x4ade80),
            Self::Closed => rgb(0xf87171),
        }
    }

    #[allow(dead_code)]
    pub fn badge_bg_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x12261e),
            Self::Closed => rgb(0x2a1419),
        }
    }

    pub fn badge_border_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x166534),
            Self::Closed => rgb(0x991b1b),
        }
    }
}

/// Command sent to a valve's actuator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValveCommand {
    Open,
    Close,
}

impl ValveCommand {
    pub fn fill_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x22c55e),
            Self::Close => rgb(0xef4444),
        }
    }

    pub fn stroke_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x86efac),
            Self::Close => rgb(0xfca5a5),
        }
    }
}

/// Reusable SCADA isolation valve ("кран") GPUI component.
///
/// Renders only the bare vector valve symbol (bowtie triangles, stem, and command-colored
/// rectangular actuator) with its positional designation underneath, plus an anchored
/// Open/Close command popup on click.
pub struct Valve {
    tag: SharedString,
    state: ValveState,
    command: Option<ValveCommand>,
    width: Pixels,
    height: Pixels,
    popup_open: bool,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl EventEmitter<ValveState> for Valve {}

impl Valve {
    pub fn new(tag: impl Into<SharedString>, initial_state: ValveState) -> Self {
        Self {
            tag: tag.into(),
            state: initial_state,
            command: None,
            width: px(84.0),
            height: px(76.0),
            popup_open: false,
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
    pub fn tag(&self) -> &SharedString {
        &self.tag
    }

    #[allow(dead_code)]
    pub fn state(&self) -> ValveState {
        self.state
    }

    #[allow(dead_code)]
    pub fn command(&self) -> Option<ValveCommand> {
        self.command
    }

    #[allow(dead_code)]
    pub fn set_command(&mut self, command: Option<ValveCommand>, cx: &mut Context<Self>) {
        self.command = command;
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn set_state(&mut self, state: ValveState, cx: &mut Context<Self>) {
        if self.state != state {
            self.state = state;
            cx.emit(self.state);
        }
        self.popup_open = false;
        cx.notify();
    }

    fn open_valve(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.command = Some(ValveCommand::Open);
        self.set_state(ValveState::Open, cx);
    }

    fn close_valve(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.command = Some(ValveCommand::Close);
        self.set_state(ValveState::Closed, cx);
    }

    fn toggle_popup(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.popup_open = !self.popup_open;
        cx.notify();
    }

    fn close_popup(&mut self, cx: &mut Context<Self>) {
        if self.popup_open {
            self.popup_open = false;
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
        self.close_popup(cx);
    }

    fn render_popup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let eid = cx.entity_id().as_u64() as usize;
        let state = self.state;
        let is_open = state.is_open();

        let popup_panel = div()
            .id(("comp-valve-popup", eid))
            .occlude()
            .w(px(204.0))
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
                            .child(self.tag.clone()),
                    )
                    .child(
                        div()
                            .id(("comp-valve-popup-close", eid))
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
                                this.close_popup(cx);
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
                    .border_color(state.badge_border_color())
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
                                    .bg(state.fill_color()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x64748b))
                                    .child("STATE"),
                            ),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(state.badge_text_color())
                            .child(state.label()),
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
                            .id(("comp-valve-open", eid))
                            .flex_1()
                            .py_2()
                            .rounded_xl()
                            .bg(if is_open { rgb(0x15803d) } else { rgb(0x16a34a) })
                            .hover(|style| style.bg(rgb(0x22c55e)))
                            .active(|style| style.bg(rgb(0x166534)))
                            .border_1()
                            .border_color(rgb(0x4ade80))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::open_valve))
                            .child("Open"),
                    )
                    .child(
                        div()
                            .id(("comp-valve-close", eid))
                            .flex_1()
                            .py_2()
                            .rounded_xl()
                            .bg(if !is_open { rgb(0xb91c1c) } else { rgb(0xdc2626) })
                            .hover(|style| style.bg(rgb(0xef4444)))
                            .active(|style| style.bg(rgb(0x991b1b)))
                            .border_1()
                            .border_color(rgb(0xf87171))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .on_mouse_down(MouseButton::Left, |_, _, _| {})
                            .on_click(cx.listener(Self::close_valve))
                            .child("Close"),
                    ),
            );

        let mut anchor_el = anchored()
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(12.0));
        if let Some(target_bounds) = self.bounds.get() {
            anchor_el = anchor_el
                .attach(target_bounds, Anchor::TopRight)
                .offset(point(px(12.0), px(-8.0)));
        }

        deferred(anchor_el.child(popup_panel)).with_priority(10)
    }
}

impl Render for Valve {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let eid = cx.entity_id().as_u64() as usize;
        let state = self.state;
        let command = self.command;
        let bounds_cell = Rc::clone(&self.bounds);

        div()
            .id(("comp-valve", eid))
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, _| {})
            .on_click(cx.listener(Self::toggle_popup))
            .child(
                div().w(self.width).h(self.height).child(
                    canvas(
                        move |bounds, _, _| {
                            bounds_cell.set(Some(bounds));
                        },
                        move |bounds, _, window, _| {
                            paint_valve_symbol(bounds, state, command, window);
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
            .when(self.popup_open, |el| el.child(self.render_popup(cx)))
    }
}

/// Paints only the bare P&ID isolation valve symbol (bowtie triangles, stem, command-colored
/// rectangular actuator, and center pin) centered inside `bounds`.
pub fn paint_valve_symbol(
    bounds: Bounds<Pixels>,
    state: ValveState,
    command: Option<ValveCommand>,
    window: &mut Window,
) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);

    if w <= 4.0 || h <= 4.0 {
        return;
    }

    let cx = x0 + w * 0.5;
    let cy = y0 + h * 0.66;
    let half_w = (w * 0.44).min(h * 0.48);
    let half_h = (half_w * 0.66).min(h * 0.28);

    // Rectangular actuator box above the stem
    let rect_h = (h * 0.22).clamp(12.0, 18.0);
    let rect_half_w = (half_w * 0.55).clamp(14.0, 22.0);
    let rect_bottom = (cy - half_h - 8.0).max(y0 + rect_h + 3.0);
    let rect_top = rect_bottom - rect_h;

    // Stem connecting valve center to bottom of rectangular actuator
    paint_line(
        point(px(cx), px(cy)),
        point(px(cx), px(rect_bottom)),
        2.5,
        LineCap::Butt,
        rgb(0x94a3b8),
        window,
    );

    let (cmd_fill, cmd_stroke) = match command {
        Some(cmd) => (cmd.fill_color(), cmd.stroke_color()),
        None => (rgb(0x1f2636), rgb(0x94a3b8)),
    };

    let rect_pts = [
        point(px(cx - rect_half_w), px(rect_top)),
        point(px(cx + rect_half_w), px(rect_top)),
        point(px(cx + rect_half_w), px(rect_bottom)),
        point(px(cx - rect_half_w), px(rect_bottom)),
    ];

    let mut rect_fill = PathBuilder::fill();
    rect_fill.add_polygon(&rect_pts, true);
    if let Ok(path) = rect_fill.build() {
        window.paint_path(path, cmd_fill);
    }

    let mut rect_stroke = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: 2.0,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    rect_stroke.add_polygon(&rect_pts, true);
    if let Ok(path) = rect_stroke.build() {
        window.paint_path(path, cmd_stroke);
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

    let fill_color = state.fill_color();
    let stroke_color = state.stroke_color();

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
