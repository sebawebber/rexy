//! The row along the top that holds the tabs when there is no sidebar and
//! there is more than one of them.
use std::cmp::Ordering::Equal;

use eframe::egui::{self, Align, Layout, Sense, UiBuilder, Vec2};

use super::{
    App,
    commands::title,
    floats,
    frame::{controls, titlebar},
    heard::{dot, worn},
    style::{Icon, Item, TOOLBAR, icon_button, item},
};
use crate::model::{Action, Pane, Tab, View};

impl App {
    /// The buttons that make another terminal: in a tab of its own, beside the
    /// focused pane or below it, or floating over the tab, where the button
    /// also goes to those that do and puts them away. They stand together,
    /// apart from the window's own.
    fn makers(&mut self, ui: &mut egui::Ui, view: &View) {
        self.button(ui, view, Icon::Plus, "New tab", "client.tab.new");
        let splits = [(Icon::SplitRight, "pane.split.right"), (Icon::SplitDown, "pane.split.down")];
        for (icon, name) in splits {
            self.button(ui, view, icon, title(name), name);
        }
        self.button(ui, view, Icon::Float, "Floating panes", floats::TOGGLE);
    }

    /// A button that lists the panes of the tab on show that are out of sight:
    /// behind a zoomed one, or in a floating layer that was put away. Picking one
    /// brings it out. With none, there is no button.
    pub(super) fn hidden(&mut self, ui: &mut egui::Ui, view: &View) {
        let hidden = view.current_tab().map_or(&[][..], |tab| &tab.hidden);
        if hidden.is_empty() {
            return;
        }
        let button = icon_button(ui, Icon::Behind, "Hidden panes");
        // It wears the most pressing thing any of them has to say.
        worn(ui, &button, hidden.iter().map(|pane| pane.activity).max());
        let mut picked = None;
        egui::Popup::menu(&button).width(260.0).show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for pane in hidden {
                let word = pane.word();
                let row = Item {
                    icon: Some(pane.program),
                    mark: dot(ui.ctx(), pane.activity),
                    word: word.as_deref(),
                    label: &pane.title,
                    ..Default::default()
                };
                if item(ui, Vec2::new(ui.available_width(), 32.0), row).0.clicked() {
                    picked = Some(pane.id.clone());
                }
            }
        });
        if let Some(pane) = picked {
            self.send(Action::Reveal { pane });
        }
    }

    /// Whether the row along the top is there. With the sidebar it is not. Nor
    /// is it for a session of one tab with a pane on show: the header of the
    /// pane at the window's corner then holds what is asked of the window.
    pub(super) fn rowed(&self, view: &View) -> bool {
        let bare = view.current_tab().is_none_or(|tab| tab.panes.is_empty());
        !self.remembered.kept.sidebar && (bare || view.tabs().len() > 1)
    }

    /// The pane whose header stands in for that row: of those no layer floats
    /// over the tab, the one at the top of the window, and of those the first
    /// from its side.
    pub(super) fn lead<'a>(&self, view: &View, tab: &'a Tab) -> Option<&'a Pane> {
        let tiled = tab.panes.iter().filter(|pane| tab.layer(pane).is_none());
        let first = tiled.min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap_or(Equal));
        first.filter(|_| !self.remembered.kept.sidebar && !self.rowed(view))
    }

    /// With the sidebar hidden, one row holds what it held: the sessions, behind a
    /// button, and the tabs of the one on show.
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui, views: &[View]) {
        let view = &views[self.current];
        let mut bar = titlebar(ui, TOOLBAR, 8.0);
        let sidebar = "client.sidebar.toggle";
        self.button(&mut bar, view, Icon::Sidebar, "Tabs in a sidebar", sidebar);
        self.switcher(&mut bar, views);
        bar.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if self.buttons() {
                controls(ui);
            }
            ui.add_space(8.0);
            self.hidden(ui, view);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add_space(4.0);
                let Some(session) = view.session() else {
                    return;
                };
                // Each is as wide as its name, and the wheel turns them when they
                // are too many for the row, whichever way it is turned. The row is
                // not theirs to drag: where no tab is, it is the window's handle.
                ui.style_mut().always_scroll_the_only_direction = true;
                let wheel = egui::scroll_area::ScrollSource {
                    drag: egui::scroll_area::DragScroll::Never,
                    ..Default::default()
                };
                // Room is kept at the end for the buttons that make another.
                let room = (ui.available_width() - 108.0).max(0.0);
                egui::ScrollArea::horizontal()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .scroll_source(wheel)
                    .max_width(room)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let size = Vec2::new(220.0, 28.0);
                        let shown = view.selected_tab.as_deref();
                        self.tabs(ui, self.current, session, shown, size);
                    });
                self.makers(ui, view);
            });
        });
    }
}

/// A row of controls, such as the toolbar or a server's heading.
pub fn bar(ui: &mut egui::Ui, height: f32, inset: f32) -> egui::Ui {
    let size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let rect = rect.shrink2(egui::vec2(inset, 0.0));
    let layout = Layout::left_to_right(Align::Center);
    let mut bar = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    bar.spacing_mut().item_spacing.x = 2.0;
    bar
}
