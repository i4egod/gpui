use std::f32::consts::PI;

use gpui::{
    Bounds, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Rgba, StrokeOptions,
    Window, canvas, point, prelude::*, px, rgb,
};

/// Operational state derived from a control valve's opening percentage (0..=100).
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

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Intermediate => "PARTIAL",
            Self::Closed => "CLOSED",
        }
    }

    /// Primary body fill color: green (100%), yellow (1..=99%), red (0%).
    pub fn fill_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x22c55e),
            Self::Intermediate => rgb(0xfacc15),
            Self::Closed => rgb(0xef4444),
        }
    }

    /// High-contrast contour color around the valve triangles.
    pub fn stroke_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x86efac),
            Self::Intermediate => rgb(0xfef08a),
            Self::Closed => rgb(0xfca5a5),
        }
    }

    /// Inner pipe flow channel color.
    pub fn flow_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x16a34a),
            Self::Intermediate => rgb(0xca8a04),
            Self::Closed => rgb(0x1e293b),
        }
    }

    pub fn badge_text_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x4ade80),
            Self::Intermediate => rgb(0xfacc15),
            Self::Closed => rgb(0xf87171),
        }
    }

    pub fn badge_bg_color(self) -> Rgba {
        match self {
            Self::Open => rgb(0x12261e),
            Self::Intermediate => rgb(0x272110),
            Self::Closed => rgb(0x2a1419),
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

/// Renders a responsive vector SCADA/HMI modulating control valve (bowtie triangles,
/// connected horizontal pipes, and semicircular diaphragm dome actuator) via GPUI `canvas`.
pub fn control_valve_mimic(opening_pct: u8) -> impl IntoElement {
    let pct = opening_pct.min(100);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            paint_control_valve_mimic(bounds, pct, window);
        },
    )
    .size_full()
}

fn paint_control_valve_mimic(bounds: Bounds<Pixels>, opening_pct: u8, window: &mut Window) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);

    if w <= 4.0 || h <= 4.0 {
        return;
    }

    let status = ControlValveStatus::from_percent(opening_pct);

    // Position the valve centerline slightly below vertical midpoint to leave room for the dome actuator.
    let cx = x0 + w * 0.5;
    let cy = y0 + h * 0.62;

    let valve_half_w = (w * 0.17).clamp(18.0, 32.0);
    let valve_half_h = (valve_half_w * 0.70).min(h * 0.24);
    let pipe_margin = 12.0_f32.min(w * 0.08);

    let left_pipe_start_x = x0 + pipe_margin;
    let left_pipe_end_x = cx - valve_half_w;
    let right_pipe_start_x = cx + valve_half_w;
    let right_pipe_end_x = x0 + w - pipe_margin;

    // 1. Subtle technical grid inside the mimic viewport.
    paint_grid(x0, y0, w, h, window);

    // 2. Connected horizontal pipes (outer wall + state-colored inner flow channel + flanges).
    let pipe_wall_color = rgb(0x475569);
    let pipe_flange_color = rgb(0x64748b);
    let pipe_flow_color = status.flow_color();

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
    paint_flange(left_pipe_start_x, cy, pipe_flange_color, window);
    paint_flange(right_pipe_end_x, cy, pipe_flange_color, window);

    // 3. Modulating control valve diaphragm actuator (stem + semicircular dome above the center).
    let dome_radius = (valve_half_w * 0.56).clamp(11.0, 15.0);
    let dome_base_y = (cy - valve_half_h - 8.0).max(y0 + dome_radius + 10.0);

    paint_line(
        point(px(cx), px(cy)),
        point(px(cx), px(dome_base_y)),
        2.5,
        LineCap::Butt,
        rgb(0x94a3b8),
        window,
    );
    paint_diaphragm_dome(cx, dome_base_y, dome_radius, status, window);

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

    let fill_color = status.fill_color();
    let stroke_color = status.stroke_color();

    paint_triangle(&left_triangle, fill_color, stroke_color, window);
    paint_triangle(&right_triangle, fill_color, stroke_color, window);

    // 5. Center pivot pin.
    paint_center_pin(cx, cy, stroke_color, window);
}

fn paint_diaphragm_dome(
    cx: f32,
    base_y: f32,
    radius: f32,
    status: ControlValveStatus,
    window: &mut Window,
) {
    const SEGMENTS: usize = 16;
    let mut vertices = Vec::with_capacity(SEGMENTS + 1);
    for i in 0..=SEGMENTS {
        let angle = PI + (PI * (i as f32) / (SEGMENTS as f32));
        let x = cx + radius * angle.cos();
        let y = base_y + radius * angle.sin();
        vertices.push(point(px(x), px(y)));
    }

    let mut fill_builder = PathBuilder::fill();
    fill_builder.add_polygon(&vertices, true);
    if let Ok(path) = fill_builder.build() {
        window.paint_path(path, rgb(0x1f2636));
    }

    let mut stroke_builder = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: 2.0,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }));
    stroke_builder.add_polygon(&vertices, true);
    if let Ok(path) = stroke_builder.build() {
        window.paint_path(path, status.stroke_color());
    }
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
