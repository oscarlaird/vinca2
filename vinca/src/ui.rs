use eframe::egui::{self, Button, CentralPanel, Color32, CornerRadius, FontId, Image, Label, Panel, RichText, ScrollArea, Sense, Stroke, TextEdit, vec2};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use crate::{ContentKind, FlashcardApp, PERSISTENCE_PATH, Rating, UiAction, Workspace};
use vinca::typst_render::TypstPreview;

const PANEL:  Color32 = Color32::from_rgb(27, 25, 22);
const FIELD:  Color32 = Color32::from_rgb(37, 34, 30);
const HOVER:  Color32 = Color32::from_rgb(45, 41, 36);
const LINE:   Color32 = Color32::from_rgb(70, 64, 56);
const ACCENT: Color32 = Color32::from_rgb(102, 118, 88);
const TEXT:   Color32 = Color32::from_rgb(224, 219, 208);
const MUTED:  Color32 = Color32::from_rgb(148, 143, 135);
const ERROR:  Color32 = Color32::from_rgb(208, 112, 92);

impl eframe::App for FlashcardApp {
    fn on_exit(&mut self) {
        self.persisted.save(PERSISTENCE_PATH);
    }

    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        configure_theme(ui.ctx());
        let mut action: Option<UiAction> = None;

        // ── Title bar ─────────────────────────────────────────────────────────
        let orphan_count = self.persisted.cards.iter()
            .filter(|c| self.persisted.card_associations.get(&c.id).map_or(true, |s| s.is_empty()))
            .count();
        let review_count: usize = self.persisted.cards.iter().map(|c| c.reviews.len()).sum();
        let due_count = self.due_count();

        Panel::top("titlebar")
            .exact_size(30.0)
            .show_inside(ui, |ui| {
                let drag = ui.interact(ui.max_rect(), ui.id().with("drag"), egui::Sense::drag());
                if drag.dragged() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                ui.horizontal_centered(|ui| {
                    // Stats on the left
                    ui.label(RichText::new(format!("{} cards", self.persisted.cards.len())).color(MUTED).size(13.0));
                    ui.label(RichText::new(format!("{review_count} reviews")).color(MUTED).size(13.0));
                    if orphan_count > 0 {
                        ui.label(RichText::new(format!("{orphan_count} orphans")).color(ERROR).size(13.0));
                    }
                    if due_count > 0 {
                        ui.label(RichText::new(format!("{due_count} due")).color(ERROR).size(13.0));
                    }

                    // Window controls on the right
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(flat_button("  ×  ")).clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                        if ui.add(flat_button(if maximized { "  ❐  " } else { "  □  " })).clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                        }
                        if ui.add(flat_button("  −  ")).clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });

        let similar_cards = if !self.show_home { self.similar_cards() } else { vec![] };
        let recent_card_ids = if !self.show_home { self.recent_card_ids() } else { vec![] };

        // ── Bottom bar (hidden on home screen) ────────────────────────────────────
        if !self.show_home { Panel::bottom("bottom_bar")
            .resizable(true)
            .default_size(280.0)
            .min_size(80.0)
            .show_inside(ui, |ui| {

                // Recent on the right half
                Panel::right("recent_panel")
                    .resizable(true)
                    .default_size(ui.available_width() / 2.0)
                    .show_inside(ui, |ui| {
                        ui.heading("Recent");
                        ui.separator();
                        if recent_card_ids.is_empty() {
                            ui.label(RichText::new("No recent cards.").color(MUTED));
                        } else {
                            ScrollArea::vertical().show(ui, |ui| {
                                for card_id in &recent_card_ids {
                                    let card = self.card_by_id(*card_id);
                                    let link_count = self.persisted.card_associations
                                        .get(card_id).map_or(0, |s| s.len());
                                    let resp = ui.add(
                                        Label::new(RichText::new(FlashcardApp::card_label(card)).size(18.0))
                                            .wrap().sense(Sense::click()),
                                    ).on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if resp.clicked() { action = Some(UiAction::OpenCard(*card_id)); }
                                    ui.label(link_count_label(link_count));
                                    ui.add_space(6.0);
                                }
                            });
                        }
                    });

                // Similar fills the left half
                ui.heading("Similar");
                ui.separator();
                if similar_cards.is_empty() {
                    ui.label(RichText::new("No similar cards.").color(MUTED));
                } else {
                    ScrollArea::vertical().show(ui, |ui| {
                        for (card_id, score) in &similar_cards {
                            let card = self.card_by_id(*card_id);
                            let link_count = self.persisted.card_associations
                                .get(card_id).map_or(0, |s| s.len());
                            let associated = self.workspace.current_card_id.is_some()
                                && self.are_associated(*card_id);
                            let resp = ui.add(
                                Label::new(RichText::new(FlashcardApp::card_label(card)).size(18.0))
                                    .wrap().sense(Sense::click()),
                            ).on_hover_cursor(egui::CursorIcon::PointingHand);
                            if resp.clicked() { action = Some(UiAction::OpenCard(*card_id)); }
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{score:.3}")).color(MUTED).size(12.0));
                                ui.label(link_count_label(link_count));
                                if self.workspace.current_card_id.is_some() {
                                    if ui.add(state_button(associated)).clicked() {
                                        action = Some(UiAction::ToggleAssociation(*card_id));
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }
                    });
                }
            }); } // end bottom_bar + if !show_home

        // ── Central panel ─────────────────────────────────────────────────────
        CentralPanel::default().show_inside(ui, |ui| {
            if self.show_home {
                // ── Home screen ───────────────────────────────────────────────
                let due = self.due_count();
                let total = self.persisted.cards.len();
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.25);
                    ui.label(RichText::new("Vinca").size(48.0).strong());
                    ui.add_space(48.0);
                    let review_label = if due > 0 {
                        format!("Review  ·  {due} due  [r]")
                    } else if total > 0 {
                        "Review  ·  all caught up  [r]".to_string()
                    } else {
                        "Review  [r]".to_string()
                    };
                    if ui.add(Button::new(RichText::new(review_label).size(22.0))
                        .min_size(vec2(320.0, 68.0))).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::R) || i.key_pressed(egui::Key::Enter))
                    {
                        action = Some(UiAction::StartReview);
                    }
                    ui.add_space(20.0);
                    if ui.add(Button::new(RichText::new("Add cards  [a]").size(22.0))
                        .min_size(vec2(320.0, 68.0))).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::A))
                    {
                        action = Some(UiAction::StartAddCards);
                    }
                });
            } else {
            ui.add_space(8.0);

            if self.workspace.is_editing {
                let mut content_changed = false;

                // Question: controls line, then full-width input
                ui.horizontal(|ui| {
                    ui.strong("Q");
                    let mut q_typst = self.workspace.question.is_typst();
                    if ui.toggle_value(&mut q_typst, "Typst").changed() {
                        self.workspace.question.toggle_kind();
                        content_changed = true;
                    }
                    ui.label(RichText::new(
                        format!("{}/{}", self.workspace.question.text().len(), self.workspace.question.capacity())
                    ).color(MUTED).size(12.0));
                });
                let mut q_text = self.workspace.question.text();
                if ui.add(TextEdit::singleline(&mut q_text).desired_width(f32::INFINITY)).changed() {
                    self.workspace.question.set_text(&q_text);
                    content_changed = true;
                }

                ui.add_space(4.0);

                // Answer: controls line, then full-width input
                ui.horizontal(|ui| {
                    ui.strong("A");
                    let mut a_typst = self.workspace.answer.is_typst();
                    if ui.toggle_value(&mut a_typst, "Typst").changed() {
                        self.workspace.answer.toggle_kind();
                        content_changed = true;
                    }
                    ui.label(RichText::new(
                        format!("{}/{}", self.workspace.answer.text().len(), self.workspace.answer.capacity())
                    ).color(MUTED).size(12.0));
                });
                let mut a_text = self.workspace.answer.text();
                if ui.add(TextEdit::singleline(&mut a_text).desired_width(f32::INFINITY)).changed() {
                    self.workspace.answer.set_text(&a_text);
                    content_changed = true;
                }

                if content_changed { self.refresh_workspace_previews(); }
                render_typst_preview(ui, "q_preview", &self.workspace.q_typst_preview, self.workspace.question.is_typst());
                render_typst_preview(ui, "a_preview", &self.workspace.a_typst_preview, self.workspace.answer.is_typst());

                ui.separator();
                ui.horizontal(|ui| {
                    if self.workspace.current_card_id.is_some()
                        && (ui.add(flat_button("Review  [ctrl+r]")).clicked()
                            || ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::R)))
                    {
                        action = Some(UiAction::ToggleEdit);
                    }
                    if self.workspace.current_card_id.is_some() {
                        if ui.add(primary_button("Save  [ctrl+s]")).clicked()
                            || ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S))
                        { action = Some(UiAction::SaveCard); }
                    } else if ui.add(primary_button("Create  [ctrl+s]")).clicked()
                        || ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S))
                    {
                        action = Some(UiAction::CreateCard);
                    }
                    if self.workspace.current_card_id.is_some()
                        && ui.add(
                            Button::new(RichText::new("Delete  [ctrl+del]").color(ERROR))
                                .fill(FIELD).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(0))
                        ).clicked()
                        || ui.input(|i| self.workspace.current_card_id.is_some()
                            && i.modifiers.ctrl && i.key_pressed(egui::Key::Delete))
                    {
                        action = Some(UiAction::DeleteCard);
                    }
                    if ui.add(flat_button("Home  [esc]")).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    { action = Some(UiAction::GoHome); }
                });

            } else {
                // Review mode — text at a readable size
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Question").color(MUTED).size(14.0));
                        render_typst_or_text(ui, "q_review", &self.workspace.q_typst_preview, &self.workspace.question.text());

                        if self.workspace.show_answer {
                            ui.add_space(16.0);
                            ui.separator();
                            ui.label(RichText::new("Answer").color(MUTED).size(14.0));
                            render_typst_or_text(ui, "a_review", &self.workspace.a_typst_preview, &self.workspace.answer.text());
                        }
                    });
                });

                ui.add_space(12.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if !self.workspace.show_answer {
                        if ui.add(flat_button("Show Answer  [space]")).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Space))
                        { action = Some(UiAction::ToggleAnswer); }
                    } else {
                        if ui.add(flat_button("Bad (next)  [1]")).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Num1) || i.key_pressed(egui::Key::ArrowLeft))
                        { action = Some(UiAction::MarkReviewed(Rating::Bad)); }
                        if ui.add(flat_button("Good (next)  [2]")).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Num2) || i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::Space))
                        { action = Some(UiAction::MarkReviewed(Rating::Good)); }
                        if ui.add(flat_button("New Card  [n]")).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::N))
                        { action = Some(UiAction::NewCard); }
                    }
                    if ui.add(flat_button("Edit  [e]")).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::E))
                    { action = Some(UiAction::ToggleEdit); }
                    if ui.add(flat_button("Home  [esc]")).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    { action = Some(UiAction::GoHome); }
                });
            }
            } // end else (not home screen)
        });

        if let Some(action) = action {
            match action {
                UiAction::OpenCard(id) => self.open_card(id),
                UiAction::ToggleAssociation(id) => self.toggle_association(id),
                UiAction::NewCard => self.workspace = Workspace::new_card(),
                UiAction::ToggleEdit => {
                    self.workspace.is_editing = !self.workspace.is_editing;
                    self.workspace.show_answer = false;
                }
                UiAction::ToggleAnswer => { self.workspace.show_answer = !self.workspace.show_answer; }
                UiAction::CreateCard => { self.save_current_card(); self.workspace = Workspace::new_card(); }
                UiAction::SaveCard => { self.save_current_card(); }
                UiAction::DeleteCard => { self.delete_current_card(); }
                UiAction::MarkReviewed(rating) => {
                    let just_reviewed = self.workspace.current_card_id;
                    self.mark_reviewed(rating);
                    // Advance to next due card, skipping the one we just reviewed
                    let now = crate::now_unix_seconds();
                    let next = self.persisted.cards.iter()
                        .filter(|c| Some(c.id) != just_reviewed && crate::card_is_due(c, now))
                        .min_by_key(|c| c.reviews.last().map(|r| r.time_reviewed.secs).unwrap_or(0))
                        .map(|c| c.id);
                    if let Some(id) = next {
                        self.open_card(id);
                    } else {
                        self.show_home = true;
                    }
                }
                UiAction::GoHome => {
                    self.show_home = true;
                }
                UiAction::StartReview => {
                    self.show_home = false;
                    if let Some(id) = self.most_due_card_id() {
                        self.open_card(id);
                    } else if let Some(card) = self.persisted.cards.last() {
                        let id = card.id;
                        self.open_card(id);
                    }
                }
                UiAction::StartAddCards => {
                    self.show_home = false;
                    self.workspace = Workspace::new_card();
                }
            }
        }
    }
}

fn configure_theme(ctx: &egui::Context) {
    let mut style = (*ctx.global_style()).clone();

    // Bigger text globally
    style.text_styles.insert(egui::TextStyle::Body,     FontId::new(18.0, egui::FontFamily::Proportional));
    style.text_styles.insert(egui::TextStyle::Button,   FontId::new(17.0, egui::FontFamily::Proportional));
    style.text_styles.insert(egui::TextStyle::Heading,  FontId::new(22.0, egui::FontFamily::Proportional));
    style.text_styles.insert(egui::TextStyle::Monospace, FontId::new(16.0, egui::FontFamily::Monospace));
    style.text_styles.insert(egui::TextStyle::Small,    FontId::new(14.0, egui::FontFamily::Proportional));

    style.spacing.item_spacing   = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(8.0, 4.0);
    style.spacing.interact_size  = vec2(0.0, 26.0);
    style.spacing.indent         = 16.0;

    style.visuals = egui::Visuals::dark();
    style.visuals.override_text_color                   = Some(TEXT);
    style.visuals.panel_fill                            = PANEL;
    style.visuals.window_fill                           = PANEL;
    style.visuals.faint_bg_color                        = LINE;
    style.visuals.extreme_bg_color                      = FIELD;
    style.visuals.selection.bg_fill                     = ACCENT;
    style.visuals.selection.stroke                      = Stroke::new(1.0, TEXT);
    style.visuals.widgets.noninteractive.bg_fill        = FIELD;
    style.visuals.widgets.noninteractive.bg_stroke      = Stroke::new(1.0, LINE);
    style.visuals.widgets.inactive.bg_fill              = FIELD;
    style.visuals.widgets.inactive.bg_stroke            = Stroke::new(1.0, LINE);
    style.visuals.widgets.hovered.bg_fill               = HOVER;
    style.visuals.widgets.hovered.bg_stroke             = Stroke::new(1.0, ACCENT);
    style.visuals.widgets.active.bg_fill                = ACCENT;
    style.visuals.widgets.active.bg_stroke              = Stroke::new(1.0, ACCENT);
    style.visuals.widgets.open.bg_fill                  = HOVER;
    style.visuals.widgets.open.bg_stroke                = Stroke::new(1.0, LINE);
    for w in [
        &mut style.visuals.widgets.noninteractive.corner_radius,
        &mut style.visuals.widgets.inactive.corner_radius,
        &mut style.visuals.widgets.hovered.corner_radius,
        &mut style.visuals.widgets.active.corner_radius,
        &mut style.visuals.widgets.open.corner_radius,
    ] { *w = CornerRadius::same(0); }
    style.visuals.warn_fg_color         = Color32::from_rgb(196, 150, 92);
    style.visuals.error_fg_color        = ERROR;
    style.visuals.window_corner_radius  = CornerRadius::same(0);
    style.visuals.menu_corner_radius    = CornerRadius::same(0);

    ctx.set_global_style(style);
}

fn render_typst_or_text(ui: &mut egui::Ui, name: &str, preview: &TypstPreview, fallback: &str) {
    match preview {
        TypstPreview::Rendered(r) => {
            ui.add(Image::from_bytes(preview_uri(name, &r.svg_bytes), r.svg_bytes.clone())
                .max_width(480.0).max_height(200.0));
        }
        TypstPreview::Invalid(msg) => { ui.colored_label(ERROR, format!("Typst error: {msg}")); }
        TypstPreview::Empty        => { ui.label(RichText::new(fallback).size(22.0)); }
    }
}

fn render_typst_preview(ui: &mut egui::Ui, name: &str, preview: &TypstPreview, show: bool) {
    if !show { return; }
    match preview {
        TypstPreview::Rendered(r) => {
            ui.separator();
            ui.add(Image::from_bytes(preview_uri(name, &r.svg_bytes), r.svg_bytes.clone())
                .max_width(480.0).max_height(120.0));
        }
        TypstPreview::Invalid(msg) => { ui.separator(); ui.colored_label(ERROR, format!("Typst error: {msg}")); }
        TypstPreview::Empty        => {}
    }
}

fn link_count_label(count: usize) -> RichText {
    let color = if count == 0 { ERROR } else { MUTED };
    RichText::new(format!("{count} links")).color(color).size(12.0)
}

fn button(text: impl Into<String>, fill: Color32) -> Button<'static> {
    Button::new(text.into()).fill(fill).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(0))
}
fn primary_button(text: &str)              -> Button<'static> { button(text, ACCENT) }
fn flat_button(text: impl Into<String>)    -> Button<'static> { button(text, FIELD) }
fn state_button(active: bool)              -> Button<'static> {
    button(if active { "Unlink" } else { "Link" }, if active { ACCENT } else { FIELD })
}
fn preview_uri(name: &str, bytes: &[u8]) -> String {
    let mut h = DefaultHasher::new(); bytes.hash(&mut h); format!("bytes://{name}-{:x}.svg", h.finish())
}
