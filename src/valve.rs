use gpui::{
    Bounds, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Rgba, StrokeOptions,
    Window, canvas, point, prelude::*, px, rgb,
};

/// Operational state of a schematic process valve.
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

    /// Primary body fill color: green when open, yellow when closed.
    pub fn fill_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x22c55e),
            Self::Closed => rgb(0xfacc15),
        }
    }

    /// High-contrast contour color around the valve triangles.
    pub fn stroke_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x86efac),
            Self::Closed => rgb(0xfef08a),
        }
    }

    /// Inner pipe flow channel color.
    pub fn flow_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x16a34a),
            Self::Closed => rgb(0x1e293b),
        }
    }

    pub fn badge_text_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x4ade80),
            Self::Closed => rgb(0xfacc15),
        }
    }

    pub fn badge_bg_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x12261e),
            Self::Closed => rgb(0x272110),
        }
    }

    pub fn badge_border_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x166534),
            Self::Closed => rgb(0x854d0e),
        }
    }
}

/// Renders a responsive vector SCADA/HMI P&ID valve symbol (two opposing
/// triangles connected to horizontal inlet and outlet pipes) via GPUI `canvas`.
pub fn valve_mimic(state: ValveState) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            paint_valve_mimic(bounds, state, window);
        },
    )
    .size_full()
}

fn paint_valve_mimic(bounds: Bounds<Pixels>, state: ValveState, window: &mut Window) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);

    if w <= 4.0 || h <= 4.0 {
        return;
    }

    // Center slightly below vertical midpoint to leave room for the top tag and stem.
    let cx = x0 + w * 0.5;
    let cy = y0 + h * 0.58;

    let valve_half_w = (w * 0.17).clamp(18.0, 32.0);
    let valve_half_h = (valve_half_w * 0.72).min(h * 0.27);
    let pipe_margin = 12.0_f32.min(w * 0.08);

    let left_pipe_start_x = x0 + pipe_margin;
    let left_pipe_end_x = cx - valve_half_w;
    let right_pipe_start_x = cx + valve_half_w;
    let right_pipe_end_x = x0 + w - pipe_margin;

    // 1. Subtle technical reference grid lines inside the mimic viewport.
    paint_grid(x0, y0, w, h, window);

    // 2. Connected horizontal pipes (outer steel wall + inner flow channel + end flanges).
    let pipe_wall_color = rgb(0x475569);
    let pipe_flange_color = rgb(0x64748b);
    let pipe_flow_color = state.flow_color();

    paint_pipe_segment(
        left_pipe_start_x,
        left_pipe_end_x,
        cy,
        pipe_wall_color,
        pipe_flow_color,
        window,
    );
    paint_pipe_segment(
        right_pipe_start_x,
        right_pipe_end_x,
        cy,
        pipe_wall_color,
        pipe_flow_color,
        window,
    );

    // Outer end flanges on the connected pipes.
    paint_flange(left_pipe_start_x, cy, pipe_flange_color, window);
    paint_flange(right_pipe_end_x, cy, pipe_flange_color, window);

    // 3. Schematic actuator stem and T-handle above the valve center.
    let stem_top_y = (cy - valve_half_h - 11.0).max(y0 + 16.0);
    let handle_half_w = (valve_half_w * 0.48).clamp(9.0, 14.0);
    paint_line(
        point(px(cx), px(cy)),
        point(px(cx), px(stem_top_y)),
        2.5,
        LineCap::Butt,
        rgb(0x94a3b8),
        window,
    );
    paint_line(
        point(px(cx - handle_half_w), px(stem_top_y)),
        point(px(cx + handle_half_w), px(stem_top_y)),
        3.0,
        LineCap::Round,
        rgb(0xcbd5e1),
        window,
    );

    // 4. Valve body: two opposing triangles meeting at the center apex.
    let left_triangle = [
        point(px(cx - valve_half_w), px(cy - valve_half_h)),
        point(px(cx), px(cy)),
        point(px(cx - valve_half_w), px(cy + valve_half_h)),
    ];
    let right_triangle = [
        point(px(cx + valve_half_w), px(cy - valve_half_h)),
        point(px(cx), px(cy)),
        point(px(cx + valve_half_w), px(cy + valve_half_h)),
    ];

    let fill_color = state.fill_color();
    let stroke_color = state.stroke_color();

    paint_triangle(&left_triangle, fill_color, stroke_color, window);
    paint_triangle(&right_triangle, fill_color, stroke_color, window);

    // 5. Center pivot pin at the apex where both triangles meet.
    paint_center_pin(cx, cy, stroke_color, window);
}

fn paint_grid(x0: f32, y0: f32, w: f32, h: f32, window: &mut Window) {
    let grid_color = rgb(0x1a1f2c);
    let step = 20.0;
    let mut builder = PathBuilder::stroke(px(1.0));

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
        window.paint_path(path, grid_color);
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
        10.0,
        LineCap::Butt,
        wall_color,
        window,
    );
    paint_line(
        point(px(start_x), px(y)),
        point(px(end_x), px(y)),
        4.0,
        LineCap::Butt,
        flow_color,
        window,
    );
}

fn paint_flange(x: f32, cy: f32, color: Rgba, window: &mut Window) {
    paint_line(
        point(px(x), px(cy - 8.5)),
        point(px(x), px(cy + 8.5)),
        3.0,
        LineCap::Round,
        color,
        window,
    );
}

fn paint_triangle(
    vertices: &[gpui::Point<Pixels>; 3],
    fill_color: Rgba,
    stroke_color: Rgba,
    window: &mut Window,
) {
    let mut fill_builder = PathBuilder::fill();
    fill_builder.add_polygon(vertices, true);
    if let Ok(path) = fill_builder.build() {
        window.paint_path(path, fill_color);
    }

    let mut stroke_builder = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: 2.0,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    stroke_builder.add_polygon(vertices, true);
    if let Ok(path) = stroke_builder.build() {
        window.paint_path(path, stroke_color);
    }
}

fn paint_center_pin(cx: f32, cy: f32, color: Rgba, window: &mut Window) {
    let r = 2.6;
    let diamond = [
        point(px(cx), px(cy - r)),
        point(px(cx + r), px(cy)),
        point(px(cx), px(cy + r)),
        point(px(cx - r), px(cy)),
    ];
    let mut builder = PathBuilder::fill();
    builder.add_polygon(&diamond, true);
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

fn paint_line(
    from: gpui::Point<Pixels>,
    to: gpui::Point<Pixels>,
    width: f32,
    line_cap: LineCap,
    color: Rgba,
    window: &mut Window,
) {
    let mut builder = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap,
        line_join: LineJoin::Miter,
        ..Default::default()
    }));
    builder.move_to(from);
    builder.line_to(to);
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}
