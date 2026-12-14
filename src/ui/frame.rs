//! The window's own frame, in place of the desktop's: its top row moves it, its
//! edges size it, and three buttons in that row put it away, spread it over the
//! screen and close it.
use std::sync::Arc;

use eframe::{
    egui::{
        self, Align, Color32, CursorIcon, Layout, PointerButton, Rect, ResizeDirection, Sense,
        Stroke, StrokeKind, UiBuilder, Vec2, ViewportCommand, emath::GuiRounding,
    },
    egui_glow::{CallbackFn, ShaderVersion},
    glow::{self, HasContext as _},
};

use super::style::{CARD_RADIUS, GUTTER, Icon, round_button, tone};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Corner {
    pub radius: f32,
    pub power: f32,
}

pub(super) type Corners = [Corner; 4];

impl Corner {
    pub const SQUARE: Self = Self { radius: 0.0, power: 2.0 };

    pub fn header_inset(self, depth: f32) -> f32 {
        if self.radius <= f32::from(CARD_RADIUS) || depth >= self.radius {
            return 0.0;
        }
        let y = 1.0 - depth / self.radius;
        self.radius * (1.0 - (1.0 - y.powf(self.power)).powf(1.0 / self.power))
    }
}

pub(super) fn card_corners(
    rect: Rect,
    window: Rect,
    outer: Option<Corners>,
    floating: bool,
) -> Corners {
    let default = Corner { radius: f32::from(CARD_RADIUS), power: 2.0 };
    let Some(outer) = outer.filter(|_| !floating) else {
        return [default; 4];
    };
    let near = |a: f32, b: f32| (a - b).abs() <= GUTTER + 1.0;
    let left = near(rect.left(), window.left());
    let right = near(rect.right(), window.right());
    let top = near(rect.top(), window.top());
    let bottom = near(rect.bottom(), window.bottom());
    let touches = [left && top, right && top, left && bottom, right && bottom];
    std::array::from_fn(|i| {
        let Corner { radius, power } = outer[i];
        if touches[i] && radius > 0.0 {
            Corner { radius: (radius - GUTTER).max(0.0), power }
        } else {
            default
        }
    })
}

pub(super) fn card_shape(
    rect: Rect,
    corners: Corners,
    fill: Color32,
    stroke: Stroke,
) -> egui::Shape {
    if corners.iter().all(|c| c.power == 2.0 && c.radius == f32::from(c.radius as u8)) {
        let [nw, ne, sw, se] = corners.map(|c| c.radius as u8);
        let round = egui::CornerRadius { nw, ne, sw, se };
        return egui::epaint::RectShape::new(rect, round, fill, stroke, StrokeKind::Inside).into();
    }
    let inset = stroke.width * 0.5;
    let rect = rect.shrink(inset);
    if !rect.is_positive() {
        return egui::Shape::Noop;
    }
    let limit = rect.size().min_elem() * 0.5;
    let [nw, ne, sw, se] = corners;
    const STEPS: usize = 32;
    let mut points = Vec::with_capacity(4 * (STEPS + 1));
    for (corner, tip, start, end) in [
        (nw, rect.left_top(), Vec2::LEFT, Vec2::UP),
        (ne, rect.right_top(), Vec2::UP, Vec2::RIGHT),
        (se, rect.right_bottom(), Vec2::RIGHT, Vec2::DOWN),
        (sw, rect.left_bottom(), Vec2::DOWN, Vec2::LEFT),
    ] {
        let radius = (corner.radius - inset).clamp(0.0, limit);
        if radius == 0.0 {
            points.push(tip);
            continue;
        }
        let center = tip - (start + end) * radius;
        for step in 0..=STEPS {
            let t = step as f32 / STEPS as f32;
            let direction = start * (1.0 - t) + end * t;
            let norm =
                ((1.0 - t).powf(corner.power) + t.powf(corner.power)).powf(1.0 / corner.power);
            points.push(center + direction * (radius / norm));
        }
    }
    egui::Shape::convex_polygon(points, fill, stroke)
}

/// How near an edge of the window the pointer sizes it, and how near a corner.
const EDGE: f32 = 5.0;
const CORNER: f32 = 10.0;

/// Whether the window fills its screen, with or without the desktop's own bars.
fn spread(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        let window = i.viewport();
        window.maximized == Some(true) || window.fullscreen == Some(true)
    })
}

/// How round the window's corners are: as round as lets a card's corner lie
/// evenly within, a gutter in. A window that fills its screen has square ones,
/// and so does one whose frame is left to the desktop.
fn corners(ctx: &egui::Context, framed: bool) -> f32 {
    match !framed || spread(ctx) {
        true => 0.0,
        false => f32::from(CARD_RADIUS) + GUTTER,
    }
}

/// The window's ground, which everything in it lies on.
pub fn ground(ui: &egui::Ui, fill: egui::Color32, framed: bool, outer: Option<Corners>) {
    let ctx = ui.ctx();
    ui.painter().rect_filled(
        ctx.content_rect(),
        corners(ctx, framed && outer.is_none()),
        fill.to_opaque(),
    );
}

const VERTEX: &str = "
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    gl_Position = vec4(2.0 * corner - 1.0, 0.0, 1.0);
}";

const FRAGMENT: &str = "
uniform vec4 bounds;
uniform vec4 radii;
uniform vec4 powers;
uniform vec4 ink;
out vec4 pixel;

void main() {
    vec2 offset = gl_FragCoord.xy - bounds.xy;
    int corner = (offset.y > 0.0 ? 0 : 2) + (offset.x > 0.0 ? 1 : 0);
    float radius = min(radii[corner], min(bounds.z, bounds.w));
    float p = powers[corner];
    vec2 q = abs(offset) - bounds.zw + radius;
    float distance;
    if (radius <= 0.0 || p == 2.0 || min(q.x, q.y) <= 0.0) {
        distance = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
    } else if (p == 1.0) {
        distance = (q.x + q.y - radius) * 0.70710678;
    } else {
        float m = max(q.x, q.y);
        vec2 u = q / m;
        float s = pow(pow(u.x, p) + pow(u.y, p), 1.0 / p);
        float norm = m * s;
        vec2 gradient = pow(u / s, vec2(p - 1.0));
        distance = (norm - radius) / length(gradient);
    }
    pixel = ink * clamp(0.5 - distance, 0.0, 1.0);
}";

fn card_program(gl: &glow::Context) -> Result<glow::Program, String> {
    let version = ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
        return Err("terminal transparency requires OpenGL 3.1 or OpenGL ES 3".into());
    }
    let version = version.version_declaration();
    unsafe {
        let program = gl.create_program()?;
        let mut shaders = Vec::with_capacity(2);
        let linked = (|| {
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)]
            {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(
                    shader,
                    &format!("{version}#ifdef GL_ES\nprecision highp float;\n#endif\n{source}"),
                );
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let error = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    return Err(error);
                }
                gl.attach_shader(program, shader);
                shaders.push(shader);
            }
            gl.link_program(program);
            if gl.get_program_link_status(program) {
                Ok(program)
            } else {
                Err(gl.get_program_info_log(program))
            }
        })();
        for shader in shaders {
            gl.detach_shader(program, shader);
            gl.delete_shader(shader);
        }
        if linked.is_err() {
            gl.delete_program(program);
        }
        linked
    }
}

#[derive(Clone, Copy)]
pub(super) struct TranslucentCards {
    opacity: f32,
    program: glow::Program,
    vao: glow::VertexArray,
    bounds: Option<glow::UniformLocation>,
    radii: Option<glow::UniformLocation>,
    powers: Option<glow::UniformLocation>,
    ink: Option<glow::UniformLocation>,
}

fn card_color(color: Color32, opacity: f32) -> Color32 {
    color.gamma_multiply(opacity)
}

fn uses_translucent_cards(opacity: f32) -> bool {
    (0.0..1.0).contains(&opacity)
}

impl TranslucentCards {
    pub fn new(gl: Option<&glow::Context>, opacity: f32) -> Option<Self> {
        let gl = gl.filter(|_| uses_translucent_cards(opacity))?;
        let program = match card_program(gl) {
            Ok(program) => program,
            Err(error) => {
                eprintln!("Could not initialize terminal transparency: {error}");
                return None;
            }
        };
        unsafe {
            let vao = match gl.create_vertex_array() {
                Ok(vao) => vao,
                Err(error) => {
                    gl.delete_program(program);
                    eprintln!("Could not initialize terminal transparency: {error}");
                    return None;
                }
            };
            Some(Self {
                opacity,
                program,
                vao,
                bounds: gl.get_uniform_location(program, "bounds"),
                radii: gl.get_uniform_location(program, "radii"),
                powers: gl.get_uniform_location(program, "powers"),
                ink: gl.get_uniform_location(program, "ink"),
            })
        }
    }

    pub fn destroy(self, gl: &glow::Context) {
        unsafe {
            gl.delete_vertex_array(self.vao);
            gl.delete_program(self.program);
        }
    }

    pub fn fill(self, painter: &egui::Painter, rect: Rect, corners: Corners, color: Color32) {
        self.paint(painter, rect, corners, card_color(color, self.opacity), false);
    }

    pub fn dim(self, painter: &egui::Painter, rect: Rect, corners: Corners, veil: Color32) {
        self.paint(painter, rect, corners, veil, true);
    }

    fn paint(
        self,
        painter: &egui::Painter,
        rect: Rect,
        corners: Corners,
        color: Color32,
        dim: bool,
    ) {
        let scale = painter.pixels_per_point();
        let rect = rect.round_to_pixels(scale);
        if !rect.is_positive() {
            return;
        }
        let callback = CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            let center = rect.center().to_vec2() * scale;
            let half = rect.size() * (scale / 2.0);
            let [r, g, b, a] = color.to_normalized_gamma_f32();
            unsafe {
                gl.use_program(Some(self.program));
                gl.uniform_4_f32(
                    self.bounds.as_ref(),
                    center.x,
                    info.screen_size_px[1] as f32 - center.y,
                    half.x,
                    half.y,
                );
                gl.uniform_4_f32_slice(self.radii.as_ref(), &corners.map(|c| c.radius * scale));
                gl.uniform_4_f32_slice(self.powers.as_ref(), &corners.map(|c| c.power));
                if dim {
                    gl.uniform_4_f32(self.ink.as_ref(), r, g, b, a);
                    gl.blend_func_separate(
                        glow::DST_ALPHA,
                        glow::ONE_MINUS_SRC_ALPHA,
                        glow::ZERO,
                        glow::ONE,
                    );
                } else {
                    gl.uniform_4_f32(self.ink.as_ref(), 1.0, 1.0, 1.0, 1.0);
                    gl.blend_color(r, g, b, a);
                    gl.blend_func(glow::CONSTANT_COLOR, glow::ONE_MINUS_SRC_ALPHA);
                }
                gl.bind_vertex_array(Some(self.vao));
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
        });
        painter.add(egui::PaintCallback {
            rect: rect.expand(1.0 / scale),
            callback: Arc::new(callback),
        });
    }
}

/// A row of controls along the top of the window. Where none of them is under
/// the pointer it is the window's handle: a drag moves the window, and two
/// clicks spread it over the screen or bring it back. The controls are laid
/// out after it, and so have the pointer first.
pub fn titlebar(ui: &mut egui::Ui, height: f32, inset: f32) -> egui::Ui {
    let size = Vec2::new(ui.available_width(), height);
    let (rect, handle) = ui.allocate_exact_size(size, Sense::click_and_drag());
    held(ui.ctx(), &handle);
    let rect = rect.shrink2(egui::vec2(inset, 0.0));
    let layout = Layout::left_to_right(Align::Center);
    let mut bar = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    bar.spacing_mut().item_spacing.x = 2.0;
    bar
}

/// What the pointer does to the window by a handle of it: a drag moves the
/// window, and two clicks spread it over the screen or bring it back.
pub fn held(ctx: &egui::Context, handle: &egui::Response) {
    if handle.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!spread(ctx)));
    } else if handle.drag_started_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// The window's buttons, for a row laid out from the right.
pub fn controls(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if round_button(ui, Icon::Close, "Close").clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let (spread, tip) = match spread(&ctx) {
            true => (true, "Restore"),
            false => (false, "Maximize"),
        };
        if round_button(ui, Icon::Maximize, tip).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!spread));
        }
        if round_button(ui, Icon::Minimize, "Minimize").clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    });
}

/// The window's edges and corners, which drag to size it, and a line around it
/// to part it from what lies behind. A window that fills its screen has neither,
/// and one whose frame is left to the desktop draws no line of its own.
/// They are asked for last of all, to have the pointer before anything they lie over.
pub fn edges(ui: &egui::Ui, framed: bool, outer: Option<Corners>) {
    let ctx = ui.ctx();
    if spread(ctx) {
        return;
    }
    let window = ctx.content_rect();
    if framed && outer.is_none() {
        let line = Stroke::new(1.0, tone::edge_line());
        ui.painter().rect_stroke(window, corners(ctx, true), line, StrokeKind::Inside);
    }
    for (direction, rect) in handles(window, EDGE, CORNER) {
        let id = egui::Id::unique(("window edge", direction as u8));
        let handle = ui.interact(rect, id, Sense::click_and_drag());
        if handle.hovered() || handle.dragged() {
            ctx.set_cursor_icon(cursor(direction));
        }
        // The desktop sizes the window from the press on: it is not for waiting
        // to see whether the pointer moves.
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        if pressed && handle.is_pointer_button_down_on() {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

/// What takes the pointer to give a rect another size, each with the way it
/// goes: a strip `edge` deep inside each side, and a square of `corner`
/// inward from each corner. The corners come after the sides they lie over.
pub fn handles(rect: Rect, edge: f32, corner: f32) -> [(ResizeDirection, Rect); 8] {
    use ResizeDirection::*;
    let (x, y) = (rect.x_range(), rect.y_range());
    let (left, right) = (rect.left(), rect.right());
    let (top, bottom) = (rect.top(), rect.bottom());
    let square =
        |at: egui::Pos2, inward: [f32; 2]| Rect::from_two_pos(at, at + corner * Vec2::from(inward));
    [
        (North, Rect::from_x_y_ranges(x, top..=top + edge)),
        (South, Rect::from_x_y_ranges(x, bottom - edge..=bottom)),
        (West, Rect::from_x_y_ranges(left..=left + edge, y)),
        (East, Rect::from_x_y_ranges(right - edge..=right, y)),
        (NorthWest, square(rect.left_top(), [1.0, 1.0])),
        (NorthEast, square(rect.right_top(), [-1.0, 1.0])),
        (SouthWest, square(rect.left_bottom(), [1.0, -1.0])),
        (SouthEast, square(rect.right_bottom(), [-1.0, -1.0])),
    ]
}

/// The pointer's shape over one of them.
pub fn cursor(direction: ResizeDirection) -> CursorIcon {
    use ResizeDirection::*;
    match direction {
        North | South => CursorIcon::ResizeVertical,
        East | West => CursorIcon::ResizeHorizontal,
        NorthWest | SouthEast => CursorIcon::ResizeNwSe,
        NorthEast | SouthWest => CursorIcon::ResizeNeSw,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui_frame.rs"]
mod tests;
