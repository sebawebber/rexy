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
        ground(ui, Color32::BLACK, framed);
        edges(ui, framed);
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
                ground(ui, color.gamma_multiply(opacity), framed);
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
