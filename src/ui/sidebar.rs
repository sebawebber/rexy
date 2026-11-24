//! Every server, its sessions and their tabs, down the side of the window.
use eframe::egui::{
    self, Align, FontId, Layout, Margin, Rect, RichText, Sense, Stroke, Vec2, text::LayoutJob,
};

use super::{
    App,
    close::{Ask, CLOSE_TAB},
    frame::{controls, titlebar},
    heard::dot,
    hosts::ADD,
    remembered::flip,
    rows::Target,
    style::{BODY, Icon, LINE_ROW, SMALL, TOOLBAR, confirm, fold, icon_button, sign, tone},
    toolbar::bar,
};
use crate::model::{Action, Session, Tab, View};

pub const SIDEBAR_WIDTH: f32 = 240.0;
/// The least and the most its edge can be dragged to.
const SIDEBAR_RANGE: [f32; 2] = [180.0, 480.0];
/// The room its top row takes with the window's buttons in it.
const TOP: f32 = 228.0;
/// How tall the row of buttons under its rows is.
const FOOT: f32 = 36.0;

impl App {
    /// Whether the window draws its own buttons: not where Ghostty is told to
    /// leave them off, nor where the user has put them away.
    pub(super) fn buttons(&self) -> bool {
        crate::ghostty::look().buttons && self.remembered.kept.buttons
    }

    /// Every server, each with its sessions beneath it, and under each session its tabs.
    /// It lies on the window's own ground. Over them are the window's buttons and
    /// those that are asked for most, and under them the lesser ones.
    pub(super) fn sidebar(&mut self, root_ui: &mut egui::Ui, views: &[View]) {
        let rows = egui::Frame::new().inner_margin(Margin { top: 0, ..Margin::same(8) });
        // No wider than leaves the terminal half the window, however it was left,
        // and no narrower than its top row.
        let [least, most] = SIDEBAR_RANGE;
        let least = if self.buttons() { least.max(TOP) } else { least };
        let most = (root_ui.available_width() / 2.0).clamp(least, most);
        let width = &mut self.remembered.kept.sidebar_width;
        *width = width.clamp(least, most);
        egui::Panel::left("sessions")
            .exact_size(*width)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new())
            .show(root_ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let view = &views[self.current];
                let mut top = titlebar(ui, TOOLBAR, 8.0);
                if self.buttons() {
                    top.add_space(2.0);
                    controls(&mut top);
                    top.add_space(6.0);
                }
                let (tip, toggle) = ("Tabs along the top", "client.sidebar.toggle");
                self.button(&mut top, view, Icon::Sidebar, tip, toggle);
                top.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.button(ui, view, Icon::Plus, "New tab", "client.tab.new");
                    let palette = "client.palette.toggle";
                    self.button(ui, view, Icon::Command, "Command palette", palette);
                    self.watch(ui, views);
                });
                let stray = self.stray(view);
                let under = FOOT + 32.0 * stray.iter().flatten().count() as f32;
                let list = egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .max_height((ui.available_height() - under).max(0.0));
                list.show(ui, |ui| {
                    rows.show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if self.activity {
                            return self.agents(ui, views);
                        }
                        for (server, view) in views.iter().enumerate() {
                            // Room parts it from the server before. Those with
                            // nothing under their names stand together without it.
                            let bare = |view: &View| view.connected && view.sessions.is_empty();
                            match server.checked_sub(1) {
                                Some(before) if bare(&views[before]) && bare(view) => {}
                                Some(_) => ui.add_space(12.0),
                                None => {}
                            }
                            self.server(ui, server, view);
                        }
                    });
                });
                let [renamed, asked] = stray;
                if let Some(target) = renamed {
                    let mut row = bar(ui, 32.0, 8.0);
                    let size = Vec2::new(row.available_width(), 28.0);
                    self.renaming(&mut row, &target, self.row(&target), size);
                }
                if let Some(target) = asked {
                    let row = bar(ui, 32.0, 8.0).max_rect();
                    let asks =
                        confirm(ui, row.right_center(), self.row(&target).with("over"), CLOSE_TAB);
                    self.wait(ui, asks.rect, &asks, Ask::Again);
                    if asks.clicked() {
                        self.shut(target, view.current_tab().is_some_and(Tab::idle), true);
                    }
                }
                let mut foot = bar(ui, FOOT, 8.0);
                let tip = "Search sessions and tabs";
                self.button(&mut foot, view, Icon::Search, tip, "session.switch");
                foot.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.button(ui, view, Icon::Server, "Add host", ADD);
                    self.hidden(ui, view);
                });
            });
    }

    /// The session on show and its tab have no rows while the sidebar lists
    /// what is at work instead, or their server is folded away, and nor has a
    /// tab folded away under its session. The one of them that is being
    /// renamed then, and the tab if it was asked to close and waits to be
    /// asked again: each has a row over the sidebar's foot for it.
    fn stray(&self, view: &View) -> [Option<Target>; 2] {
        let (server, folded) = (self.current, &self.remembered.kept.folded);
        let Some(session) = view.session() else {
            return [None, None];
        };
        let away = self.activity || folded.contains(self.servers[server].address());
        let row = |tab: Option<&Tab>| {
            let tab = tab.map(|tab| tab.id.clone());
            Target { server, session: session.id.clone(), tab }
        };
        let named = away.then(|| row(None));
        let tucked = away || self.folded(session);
        let tabbed = view.current_tab().filter(|_| tucked).map(|tab| row(Some(tab)));
        let asked = tabbed.clone().filter(|tab| self.closing.waits(self.row(tab)));
        let renamed = [named, tabbed].into_iter().flatten().find(|target| self.renames(target));
        [renamed, asked]
    }

    /// The sidebar's edge, which drags to make it wider or narrower. It is asked
    /// for last of all, or the terminal beside it and the scroll bar within it
    /// would have the pointer there first.
    pub(super) fn edge(&mut self, root_ui: &egui::Ui) {
        let x = root_ui.max_rect().left() + self.remembered.kept.sidebar_width;
        let height = root_ui.max_rect().y_range();
        let grab = Rect::from_x_y_ranges(x - 4.0..=x + 4.0, height);
        // It takes clicks too, or a press there would be the terminal's to drag.
        let sense = Sense::click_and_drag();
        let edge = root_ui.interact(grab, egui::Id::unique("sidebar edge"), sense);
        if edge.hovered() || edge.dragged() {
            root_ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            root_ui.painter().vline(x, height, Stroke::new(1.0, tone::dim()));
        }
        // The next drawing holds it to its least and its most.
        if let Some(pointer) = edge.interact_pointer_pos().filter(|_| edge.dragged()) {
            self.remembered.kept.sidebar_width = pointer.x - root_ui.max_rect().left();
        }
    }

    /// A server in the sidebar: its name, its sessions, and under each its tabs.
    /// All that is under its name folds away, and so do the tabs under a
    /// session's. What is made in either is brought back out with it.
    fn server(&mut self, ui: &mut egui::Ui, server: usize, view: &View) {
        // One with nothing under its name has nothing to fold.
        let folds = !view.connected || !view.sessions.is_empty();
        let (create, name) = self.heading(ui, server, view, folds);
        self.host_menu(&name, server);
        if create {
            self.remembered.kept.folded.remove(self.servers[server].address());
            self.open(server, Action::CreateSession(None));
        }
        if folds && self.remembered.kept.folded.contains(self.servers[server].address()) {
            return;
        }
        if !view.connected {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                // On as many as three lines, broken between words. In full under
                // the pointer, if that was not enough.
                let font = FontId::proportional(SMALL);
                let mut status = LayoutJob::simple(view.status.clone(), font, tone::dim(), 0.0);
                status.wrap.max_rows = 3;
                ui.add(egui::Label::new(status).wrap()).on_hover_text(&view.status);
            });
        }
        let mut sessions = Vec::new();
        for (index, session) in view.sessions.iter().enumerate() {
            let top = ui.cursor().top();
            let shown =
                server == self.current && view.session().is_some_and(|s| s.id == session.id);
            self.session(ui, server, &view.sessions, index, shown);
            if !self.folded(session) {
                // The tab on show, if it is one of this session's.
                let shown = view.selected_tab.as_deref().filter(|_| shown);
                let size = Vec2::new(ui.available_width(), LINE_ROW);
                self.tabs(ui, server, session, shown, size);
                ui.add_space(4.0);
            }
            let space = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top());
            sessions.push((&session.id, space));
        }
        self.reorder(ui, server, &sessions);
    }

    /// A server's name, beside a button that tries it again if it is not connected.
    /// True if its other button, for a new session, was pressed, and with that
    /// all of the row but its buttons, for what else is asked of it. Where it
    /// `folds`, a press there folds away what is under it, or brings that
    /// back: folded, it wears the most pressing thing any of its sessions says.
    pub(super) fn heading(
        &mut self,
        ui: &mut egui::Ui,
        server: usize,
        view: &View,
        folds: bool,
    ) -> (bool, egui::Response) {
        let mut create = false;
        let address = self.servers[server].address().to_owned();
        let folded = folds && self.remembered.kept.folded.contains(&address);
        let mut heading = bar(ui, 30.0, 0.0);
        let row = heading.max_rect();
        let name = heading.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if view.connected {
                create = icon_button(ui, Icon::Plus, "New session").clicked();
            } else if icon_button(ui, Icon::Retry, "Try again").clicked() {
                self.tell(server, Action::Reconnect);
            }
            // All of it that the buttons leave.
            let rest = ui.available_rect_before_wrap();
            let said = view.sessions.iter().map(Session::activity).max().unwrap_or_default();
            if let Some((_, color)) = dot(ui.ctx(), said).filter(|_| folded) {
                let (mark, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                ui.painter().circle_filled(mark.center(), 3.5, color);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add_space(12.0);
                ui.spacing_mut().item_spacing.x = 7.0;
                let label = RichText::new(self.servers[server].label());
                // One with nothing on it steps back.
                let bare = view.connected && view.sessions.is_empty();
                sign(ui, machine(&address), if bare { tone::faint() } else { tone::dim() });
                let ink = if bare { tone::dim() } else { tone::text() };
                let label = label.font(FontId::proportional(BODY)).color(ink);
                ui.add(egui::Label::new(label).truncate());
            });
            // Asked after the name, so that the press is not the name's own. The
            // palette may show the same server over this one.
            let id = egui::Id::unique(("fold", &address, ui.layer_id()));
            let name = ui.interact(rest, id, Sense::click());
            if folds {
                fold(ui, row, folded);
                if name.clicked() {
                    flip(&mut self.remembered.kept.folded, &address);
                }
            }
            name
        });
        (create, name.inner)
    }
}

/// The picture of the machine at an address: this one, one on the same
/// network, which is known by a bare name, a name of no public domain or a
/// private address, or one further off.
pub fn machine(address: &str) -> Icon {
    if address.starts_with('/') || address.starts_with("unix:") {
        return Icon::Laptop;
    }
    let host = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = host.split(['/', '?']).next().unwrap_or_default();
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = match host.strip_prefix('[') {
        Some(six) => six.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    let near = match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(four)) => {
            four.is_private() || four.is_loopback() || four.is_link_local()
        }
        Ok(std::net::IpAddr::V6(six)) => six.is_loopback() || six.is_unique_local(),
        Err(_) => {
            let home = [".local", ".lan", ".home", ".internal", ".home.arpa"];
            !host.contains('.') || home.iter().any(|end| host.ends_with(end))
        }
    };
    if near { Icon::Monitor } else { Icon::Server }
}
