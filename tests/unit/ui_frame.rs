use super::*;
use eframe::egui::{Color32, CornerRadius, Pos2, Shape, ViewportId, ViewportInfo};

const SCREEN: Rect = Rect::from_min_max(Pos2::ZERO, egui::pos2(400.0, 300.0));

fn input(maximized: bool, events: Vec<egui::Event>) -> egui::RawInput {
    let mut input = egui::RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
    input.viewports.insert(
        ViewportId::ROOT,
        ViewportInfo { maximized: Some(maximized), ..Default::default() },
    );
    input
}

fn draw(
    ctx: &egui::Context,
    maximized: bool,
    framed: bool,
    events: Vec<egui::Event>,
) -> (Vec<egui::epaint::RectShape>, CursorIcon, Vec<ViewportCommand>) {
    let output = ctx.run_ui(input(maximized, events), |ui| {
        ground(ui, Color32::BLACK, framed, None);
        edges(ui, framed, None);
    });
    let rects = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) => Some(rect.clone()),
            _ => None,
        })
        .collect();
    let cursor = output.platform_output.cursor_icon;
    let commands = output.viewport_output[&ViewportId::ROOT].commands.clone();
    output.drop_without_applying_deltas();
    (rects, cursor, commands)
}

#[test]
fn a_framed_window_rounds_its_ground_and_outlines_it() {
    let ctx = egui::Context::default();
    let (drawn, _, _) = draw(&ctx, false, true, vec![]);
    let round = CornerRadius::same(CARD_RADIUS + GUTTER as u8);
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[0].corner_radius, round);
    assert_eq!(drawn[0].fill, Color32::BLACK);
    assert_eq!(drawn[1].corner_radius, round);
    assert_eq!(drawn[1].stroke, Stroke::new(1.0, tone::edge_line()));
}

#[test]
fn leaving_the_frame_to_the_desktop_squares_the_ground_and_drops_its_line() {
    let ctx = egui::Context::default();
    let edge = egui::pos2(1.0, SCREEN.center().y);
    let (drawn, _, _) = draw(&ctx, false, false, vec![]);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].corner_radius, CornerRadius::ZERO);
    assert_eq!(drawn[0].fill, Color32::BLACK);
    // Floating edges can still be dragged to size the window.
    let (_, cursor, _) = draw(&ctx, false, false, vec![egui::Event::PointerMoved(edge)]);
    assert_eq!(cursor, CursorIcon::ResizeHorizontal);
    let press = egui::Event::PointerButton {
        pos: edge,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    };
    let (_, _, commands) = draw(&ctx, false, false, vec![press]);
    assert!(commands.contains(&ViewportCommand::BeginResize(ResizeDirection::West)));
}

#[test]
fn a_maximized_window_has_square_corners_and_no_edge_handles() {
    let ctx = egui::Context::default();
    let edge = egui::pos2(1.0, SCREEN.center().y);
    draw(&ctx, true, true, vec![]);
    let (drawn, cursor, _) = draw(&ctx, true, true, vec![egui::Event::PointerMoved(edge)]);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].corner_radius, CornerRadius::ZERO);
    assert_eq!(cursor, CursorIcon::Default);
}

#[test]
fn ground_is_opaque_in_both_frame_modes() {
    let color = Color32::from_rgb(20, 40, 60);
    for framed in [false, true] {
        for opacity in [0.5, 0.85, 1.0] {
            let ctx = egui::Context::default();
            let output = ctx.run_ui(input(false, vec![]), |ui| {
                ground(ui, color.gamma_multiply(opacity), framed, None);
            });
            let Shape::Rect(ground) = &output.shapes[0].shape else { panic!("missing ground") };
            assert_eq!(ground.fill, color);
            output.drop_without_applying_deltas();
        }
    }
}

#[test]
fn terminal_card_uses_premultiplied_color_and_ghostty_alpha() {
    let color = Color32::from_rgb(20, 40, 60);
    assert_eq!(card_color(color, 0.0), Color32::TRANSPARENT);
    assert_eq!(card_color(color, 0.5).to_array(), [10, 20, 30, 128]);
    assert_eq!(card_color(color, 0.85).to_array(), [17, 34, 51, 217]);
    assert_eq!(card_color(color, 1.0), color);
}

#[test]
fn translucent_cards_activate_for_opacity_from_zero_to_below_one() {
    assert!(uses_translucent_cards(0.0));
    assert!(uses_translucent_cards(0.85));
    assert!(!uses_translucent_cards(1.0));
    assert!(!uses_translucent_cards(f32::NAN));
    assert!(!uses_translucent_cards(-0.1));
}

const NORMAL: Corner = Corner { radius: 23.25, power: 3.1 };
const INNER: Corner = Corner { radius: 17.25, power: 3.1 };
const DEFAULT: Corner = Corner { radius: 9.0, power: 2.0 };

#[test]
fn only_tiled_corners_at_both_window_edges_follow_the_desktop() {
    let card = SCREEN.shrink(GUTTER);
    let outer = Some([NORMAL; 4]);
    let tiled = |rect| card_corners(rect, SCREEN, outer, false);
    assert_eq!(tiled(card), [INNER; 4]);
    assert_eq!(tiled(card.with_max_x(200.0)), [INNER, DEFAULT, INNER, DEFAULT]);
    assert_eq!(tiled(card.with_min_x(200.0)), [DEFAULT, INNER, DEFAULT, INNER]);
    assert_eq!(tiled(card.with_min_x(80.0).with_min_y(32.0)), [DEFAULT, DEFAULT, DEFAULT, INNER]);
    assert_eq!(tiled(card.shrink(1.0)), [INNER; 4]);
    assert_eq!(tiled(card.shrink(1.1)), [DEFAULT; 4]);
    assert_eq!(card_corners(card, SCREEN, outer, true), [DEFAULT; 4]);
    assert_eq!(card_corners(card, SCREEN, None, false), [DEFAULT; 4]);
    assert_eq!(card_corners(card, SCREEN, Some([Corner::SQUARE; 4]), false), [DEFAULT; 4]);
}

#[test]
fn quake_bottom_corners_keep_the_full_gutter_at_45_degrees() {
    let round = Corner { radius: 24.0, power: 2.0 };
    let outer = [Corner::SQUARE, Corner::SQUARE, round, round];
    let card = SCREEN.shrink(GUTTER);
    let corners = card_corners(card, SCREEN, Some(outer), false);
    let bottom = Corner { radius: 18.0, power: 2.0 };
    assert_eq!(corners, [DEFAULT, DEFAULT, bottom, bottom]);
    let egui::Shape::Rect(shape) = card_shape(card, corners, Color32::BLACK, Stroke::NONE) else {
        panic!("expected circular corners");
    };
    assert_eq!(shape.corner_radius, CornerRadius { nw: 9, ne: 9, sw: 18, se: 18 });
    let diagonal = |r: f32| r * (2.0_f32.sqrt() - 1.0);
    let gap = GUTTER * 2.0_f32.sqrt() + diagonal(bottom.radius) - diagonal(round.radius);
    assert!((gap - 6.0).abs() < 0.0001);
}

#[test]
fn normal_superellipse_keeps_at_least_one_gutter_in_every_direction() {
    let card = SCREEN.shrink(GUTTER);
    let corners = card_corners(card, SCREEN, Some([NORMAL; 4]), false);
    let Shape::Path(path) = card_shape(card, corners, Color32::BLACK, Stroke::NONE) else {
        panic!("expected a superellipse");
    };
    assert!(path.closed);
    assert_eq!(path.fill, Color32::BLACK);
    let center = SCREEN.left_top() + Vec2::splat(NORMAL.radius);
    let dual = NORMAL.power / (NORMAL.power - 1.0);
    for degree in 0..=90 {
        let (x, y) = (degree as f32).to_radians().sin_cos();
        let outer = NORMAL.radius * (x.powf(dual) + y.abs().powf(dual)).powf(1.0 / dual);
        let inner = path
            .points
            .iter()
            .map(|point| (center - *point).dot(egui::vec2(x, y)))
            .fold(0.0, f32::max);
        assert!(outer - inner >= GUTTER - 0.0001, "{degree}: {}", outer - inner);
    }
    let diagonal = center - Vec2::splat(INNER.radius / 2.0_f32.powf(1.0 / INNER.power));
    assert!(path.points.iter().any(|p| p.distance(diagonal) < 0.0001));
}

#[test]
fn fractional_and_superellipse_strokes_are_closed_and_inside_the_card() {
    let line = Stroke::new(1.0, Color32::WHITE);
    for corner in [INNER, Corner { radius: 12.5, power: 2.0 }] {
        let Shape::Path(path) = card_shape(SCREEN, [corner; 4], Color32::TRANSPARENT, line) else {
            panic!("expected a closed stroke");
        };
        assert!(path.closed);
        assert_eq!(path.stroke.width, 1.0);
        assert_eq!(Rect::from_points(&path.points), SCREEN.shrink(0.5));
    }
    assert_eq!(DEFAULT.header_inset(2.0), 0.0);
    assert!(INNER.header_inset(2.0) > 0.0);
}

#[test]
fn desktop_clips_the_opaque_ground_without_a_second_frame() {
    for framed in [false, true] {
        let ctx = egui::Context::default();
        let outer = Some([NORMAL; 4]);
        let output = ctx.run_ui(input(false, vec![]), |ui| {
            ground(ui, Color32::BLACK, framed, outer);
            edges(ui, framed, outer);
        });
        assert_eq!(output.shapes.len(), 1);
        let Shape::Rect(rect) = &output.shapes[0].shape else { panic!("missing ground") };
        assert_eq!(rect.corner_radius, CornerRadius::ZERO);
        assert_eq!(rect.fill, Color32::BLACK);
        output.drop_without_applying_deltas();
    }
}
