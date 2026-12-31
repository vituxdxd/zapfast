//! Native on-screen touch keyboard and quick replies for smartwatch mode.
//!
//! AsteroidOS Lipstick does not expose `zwp_text_input_v3`, so non-Qt Wayland
//! apps cannot summon `qtvirtualkeyboard`. This lightweight, zero-latency egui
//! keyboard activates whenever a `TextEdit` is focused in watch mode, offering:
//! - Automatic large numeric dialpad when entering a phone number (`pair-phone`).
//! - Compact 4-row QWERTY + Portuguese accents (`áç`) + Symbols (`123`) layouts.
//! - One-tap localized quick replies when composing a chat message.
//! - Clean dismiss button (`⌄`) so reading chats always gets the full 412x502 screen.

use egui::{Align, Align2, Color32, CornerRadius, Frame, Key, Layout, Margin, Rect, Sense, Stroke, vec2};

use crate::app::App;
use crate::i18n::Locale;
use crate::theme::{self, Palette};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Layer {
    #[default]
    Letters,
    Accents,
    Symbols,
    Numeric,
}

#[derive(Clone, Copy, Debug, Default)]
struct KeyboardState {
    layer: Layer,
    shift: bool,
    last_target: Option<egui::Id>,
    active_target: Option<egui::Id>,
    last_rect: Option<Rect>,
}

fn state_id() -> egui::Id {
    egui::Id::unique("watch-keyboard-state")
}

/// Returns true if the current pointer position falls inside the watch keyboard
/// bounds from this or the previous frame (used so modal backdrops never dismiss
/// a dialog when tapping a virtual key).
pub fn pointer_inside(ctx: &egui::Context) -> bool {
    let Some(rect) = ctx
        .data(|data| data.get_temp::<KeyboardState>(state_id()))
        .and_then(|s| s.last_rect)
    else {
        return false;
    };
    ctx.input(|input| {
        input
            .pointer
            .latest_pos()
            .or_else(|| input.pointer.interact_pos())
            .is_some_and(|pos| rect.contains(pos))
    })
}

fn is_numeric_target(id: egui::Id) -> bool {
    id == egui::Id::unique("pair-phone")
}

fn is_composer_target(id: egui::Id) -> bool {
    id == egui::Id::unique("composer-text")
}

/// Restores text-edit focus requested by a virtual key tap before any `TextEdit`
/// renders this frame, so virtual key taps never drop focus.
pub fn begin_frame(ctx: &egui::Context) {
    if !crate::watch::enabled() {
        return;
    }
    if let Some(target) = crate::watch::take_refocus() {
        ctx.memory_mut(|memory| memory.request_focus(target));
    }
}

/// Whether the on-screen watch keyboard is active on this frame.
pub fn is_open(ctx: &egui::Context) -> bool {
    if !crate::watch::enabled() {
        return false;
    }
    target_id(ctx).is_some()
}

fn target_id(ctx: &egui::Context) -> Option<egui::Id> {
    if ctx.text_edit_focused() {
        return ctx.memory(|memory| memory.focused());
    }
    None
}

/// Draws the watch keyboard as a docked bottom panel when no modal dialog is open.
/// Must be called BEFORE `main_view` so the central panel shrinks cleanly above it.
pub fn show_docked(app: &App, ui: &mut egui::Ui) {
    if !crate::watch::enabled() || app.dialog.is_some() {
        return;
    }
    let Some(target) = target_id(ui.ctx()) else {
        clear_rect(ui.ctx());
        return;
    };
    let palette = app.palette;
    let locale = app.locale;
    let resp = egui::Panel::bottom("watch-keyboard-panel")
        .show_separator_line(true)
        .frame(
            Frame::new()
                .fill(palette.panel)
                .stroke(Stroke::new(1.0, palette.outline))
                .inner_margin(Margin {
                    left: 6,
                    right: 6,
                    top: 4,
                    bottom: 22,
                }),
        )
        .show(ui, |ui| {
            draw_keyboard(ui, palette, locale, target);
        });
    set_rect(ui.ctx(), Some(resp.response.rect));
}

/// Draws the watch keyboard as a foreground overlay when a modal dialog (such as
/// `PairWithPhone` or `NewChat`) is open and has a focused text field.
/// Must be called BEFORE `dialogs::show` so `TextEdit::clicked_elsewhere` does
/// not drop focus before a tapped key is processed.
pub fn show_over_modal(app: &App, ctx: &egui::Context) {
    if !crate::watch::enabled() || app.dialog.is_none() {
        return;
    }
    let Some(target) = target_id(ctx) else {
        clear_rect(ctx);
        return;
    };
    let palette = app.palette;
    let locale = app.locale;
    let width = ctx.content_rect().width();
    let resp = egui::Area::new(egui::Id::unique("watch-keyboard-modal-area"))
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, 0.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.panel)
                .stroke(Stroke::new(1.0, palette.outline))
                .inner_margin(Margin {
                    left: 4,
                    right: 4,
                    top: 4,
                    bottom: 20,
                })
                .show(ui, |ui| {
                    ui.set_width((width - 8.0).max(200.0));
                    draw_keyboard(ui, palette, locale, target);
                });
        });
    set_rect(ctx, Some(resp.response.rect));
}

fn set_rect(ctx: &egui::Context, rect: Option<Rect>) {
    ctx.data_mut(|data| {
        let mut state = data.get_temp::<KeyboardState>(state_id()).unwrap_or_default();
        state.last_rect = rect;
        data.insert_temp(state_id(), state);
    });
}

fn clear_rect(ctx: &egui::Context) {
    set_rect(ctx, None);
}

fn draw_keyboard(ui: &mut egui::Ui, palette: Palette, locale: Locale, target: egui::Id) {
    let mut state = ui
        .ctx()
        .data(|data| data.get_temp::<KeyboardState>(state_id()))
        .unwrap_or_default();

    if state.last_target != Some(target) {
        state.last_target = Some(target);
        state.shift = false;
        state.layer = if is_numeric_target(target) {
            Layer::Numeric
        } else {
            Layer::Letters
        };
    }
    state.active_target = Some(target);

    ui.spacing_mut().item_spacing = vec2(3.0, 4.0);

    // Top utility / quick-replies bar
    draw_top_bar(ui, palette, locale, target, &mut state);

    match state.layer {
        Layer::Numeric => draw_numeric(ui, palette, target, &mut state),
        Layer::Letters => draw_letters(ui, palette, target, &mut state),
        Layer::Accents => draw_accents(ui, palette, target, &mut state),
        Layer::Symbols => draw_symbols(ui, palette, target, &mut state),
    }

    ui.ctx()
        .data_mut(|data| data.insert_temp(state_id(), state));
}

fn quick_replies(locale: Locale) -> &'static [&'static str] {
    match locale {
        Locale::PortugueseBrazil | Locale::PortuguesePortugal => {
            &["Ok!", "Sim", "Não", "Já vou", "👍", "❤️"]
        }
        Locale::Spanish => &["Ok!", "Sí", "No", "Ya voy", "👍", "❤️"],
        _ => &["Ok!", "Yes", "No", "On my way", "👍", "❤️"],
    }
}

fn draw_top_bar(
    ui: &mut egui::Ui,
    palette: Palette,
    locale: Locale,
    target: egui::Id,
    state: &mut KeyboardState,
) {
    let total_w = ui.available_width();
    let hide_w = 42.0;
    let bar_h = 28.0;
    ui.horizontal(|ui| {
        ui.set_height(bar_h);
        let left_w = (total_w - hide_w - 4.0).max(80.0);
        if is_composer_target(target) {
            let replies = quick_replies(locale);
            let gap = 3.0;
            let pill_w = ((left_w - gap * (replies.len() as f32 - 1.0)) / replies.len() as f32)
                .max(32.0);
            for &reply in replies {
                if key_button(
                    ui,
                    reply,
                    vec2(pill_w, bar_h),
                    palette.surface,
                    palette.text,
                    12.5,
                ) {
                    crate::watch::push_text(target, reply);
                    ui.ctx().request_repaint();
                }
            }
        } else {
            let label = match state.layer {
                Layer::Numeric => "123",
                Layer::Letters => "ABC",
                Layer::Accents => "áéí",
                Layer::Symbols => "#+=",
            };
            let (rect, _) = ui.allocate_exact_size(vec2(left_w, bar_h), Sense::hover());
            ui.painter().text(
                rect.left_center() + vec2(6.0, 0.0),
                Align2::LEFT_CENTER,
                label,
                theme::medium(12.5),
                palette.secondary,
            );
        }

        if chevron_hide_button(ui, vec2(hide_w, bar_h), palette.surface_hover, palette.text) {
            ui.ctx()
                .memory_mut(|memory| memory.surrender_focus(target));
            ui.ctx().request_repaint();
        }
    });
}

fn draw_numeric(
    ui: &mut egui::Ui,
    palette: Palette,
    target: egui::Id,
    state: &mut KeyboardState,
) {
    let rows = [
        ["1", "2", "3"],
        ["4", "5", "6"],
        ["7", "8", "9"],
    ];
    let width = ui.available_width();
    let gap = 4.0;
    let key_w = (width - gap * 2.0) / 3.0;
    let key_h = 40.0;

    for row in rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for digit in row {
                if key_button(
                    ui,
                    digit,
                    vec2(key_w, key_h),
                    palette.surface,
                    palette.text,
                    19.0,
                ) {
                    crate::watch::push_text(target, digit);
                    ui.ctx().request_repaint();
                }
            }
        });
    }

    let key_w = (width - 32.0 - gap * 2.0) / 3.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.add_space(16.0);
        let back_label = if is_numeric_target(target) { "⌫" } else { "ABC" };
        if key_button(
            ui,
            back_label,
            vec2(key_w, key_h),
            palette.surface_hover,
            palette.text,
            16.0,
        ) {
            if is_numeric_target(target) {
                crate::watch::push_key(target, Key::Backspace);
            } else {
                state.layer = Layer::Letters;
                crate::watch::request_refocus(target);
            }
            ui.ctx().request_repaint();
        }
        if key_button(
            ui,
            "0",
            vec2(key_w, key_h),
            palette.surface,
            palette.text,
            19.0,
        ) {
            crate::watch::push_text(target, "0");
            ui.ctx().request_repaint();
        }
        if key_button(
            ui,
            "↵",
            vec2(key_w, key_h),
            palette.accent,
            Color32::WHITE,
            18.0,
        ) {
            crate::watch::push_key(target, Key::Enter);
            ui.ctx().request_repaint();
        }
    });
}

fn draw_letters(
    ui: &mut egui::Ui,
    palette: Palette,
    target: egui::Id,
    state: &mut KeyboardState,
) {
    let key_h = 38.0;
    let gap = 3.0;
    let width = ui.available_width();

    let row1: [&str; 10] = if state.shift {
        ["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"]
    } else {
        ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"]
    };
    let row2: [&str; 9] = if state.shift {
        ["A", "S", "D", "F", "G", "H", "J", "K", "L"]
    } else {
        ["a", "s", "d", "f", "g", "h", "j", "k", "l"]
    };
    let row3: [&str; 7] = if state.shift {
        ["Z", "X", "C", "V", "B", "N", "M"]
    } else {
        ["z", "x", "c", "v", "b", "n", "m"]
    };

    // Row 1 (10 keys)
    let w1 = (width - gap * 9.0) / 10.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for ch in row1 {
            if key_button(ui, ch, vec2(w1, key_h), palette.surface, palette.text, 16.0) {
                crate::watch::push_text(target, ch);
                state.shift = false;
                ui.ctx().request_repaint();
            }
        }
    });

    // Row 2 (9 keys, gently inset)
    let inset = w1 * 0.45;
    let w2 = (width - inset * 2.0 - gap * 8.0) / 9.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.add_space((inset - gap).max(0.0));
        for ch in row2 {
            if key_button(ui, ch, vec2(w2, key_h), palette.surface, palette.text, 16.0) {
                crate::watch::push_text(target, ch);
                state.shift = false;
                ui.ctx().request_repaint();
            }
        }
    });

    // Row 3 (Shift + 7 keys + Backspace)
    let side_w = w1 * 1.45;
    let w3 = (width - side_w * 2.0 - gap * 8.0) / 7.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let shift_bg = if state.shift {
            palette.accent
        } else {
            palette.surface_hover
        };
        let shift_fg = if state.shift {
            Color32::WHITE
        } else {
            palette.text
        };
        if key_button(ui, "⇧", vec2(side_w, key_h), shift_bg, shift_fg, 16.0) {
            state.shift = !state.shift;
            crate::watch::request_refocus(target);
            ui.ctx().request_repaint();
        }
        for ch in row3 {
            if key_button(ui, ch, vec2(w3, key_h), palette.surface, palette.text, 16.0) {
                crate::watch::push_text(target, ch);
                state.shift = false;
                ui.ctx().request_repaint();
            }
        }
        if key_button(
            ui,
            "⌫",
            vec2(side_w, key_h),
            palette.surface_hover,
            palette.text,
            16.0,
        ) {
            crate::watch::push_key(target, Key::Backspace);
            ui.ctx().request_repaint();
        }
    });

    draw_bottom_row(ui, palette, target, state, key_h, gap);
}

fn draw_accents(
    ui: &mut egui::Ui,
    palette: Palette,
    target: egui::Id,
    state: &mut KeyboardState,
) {
    let key_h = 38.0;
    let gap = 3.0;
    let width = ui.available_width();

    let rows: [&[&str]; 3] = if state.shift {
        [
            &["Á", "À", "Â", "Ã", "É", "Ê", "Í", "Ó"],
            &["Ô", "Õ", "Ú", "Ç", "Ñ", "Ü", "?", "!"],
            &[",", ".", ":", ";", "-", "'", "\""],
        ]
    } else {
        [
            &["á", "à", "â", "ã", "é", "ê", "í", "ó"],
            &["ô", "õ", "ú", "ç", "ñ", "ü", "?", "!"],
            &[",", ".", ":", ";", "-", "'", "\""],
        ]
    };

    for row in &rows[..2] {
        let kw = (width - gap * (row.len() as f32 - 1.0)) / row.len() as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &ch in *row {
                if key_button(ui, ch, vec2(kw, key_h), palette.surface, palette.text, 16.0) {
                    crate::watch::push_text(target, ch);
                    state.shift = false;
                    state.layer = Layer::Letters;
                    ui.ctx().request_repaint();
                }
            }
        });
    }

    let side_w = 50.0;
    let row3 = rows[2];
    let w3 = (width - side_w * 2.0 - gap * (row3.len() as f32 + 1.0)) / row3.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if key_button(
            ui,
            "⇧",
            vec2(side_w, key_h),
            if state.shift {
                palette.accent
            } else {
                palette.surface_hover
            },
            if state.shift { Color32::WHITE } else { palette.text },
            16.0,
        ) {
            state.shift = !state.shift;
            crate::watch::request_refocus(target);
            ui.ctx().request_repaint();
        }
        for &ch in row3 {
            if key_button(ui, ch, vec2(w3, key_h), palette.surface, palette.text, 16.0) {
                crate::watch::push_text(target, ch);
                ui.ctx().request_repaint();
            }
        }
        if key_button(
            ui,
            "⌫",
            vec2(side_w, key_h),
            palette.surface_hover,
            palette.text,
            16.0,
        ) {
            crate::watch::push_key(target, Key::Backspace);
            ui.ctx().request_repaint();
        }
    });

    draw_bottom_row(ui, palette, target, state, key_h, gap);
}

fn draw_symbols(
    ui: &mut egui::Ui,
    palette: Palette,
    target: egui::Id,
    state: &mut KeyboardState,
) {
    let key_h = 38.0;
    let gap = 3.0;
    let width = ui.available_width();

    let row1 = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
    let row2 = ["@", "#", "$", "%", "&", "-", "+", "(", ")"];
    let row3 = ["*", "\"", "'", ":", ";", "!", "?"];

    let w1 = (width - gap * 9.0) / 10.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for ch in row1 {
            if key_button(ui, ch, vec2(w1, key_h), palette.surface, palette.text, 16.0) {
                crate::watch::push_text(target, ch);
                ui.ctx().request_repaint();
            }
        }
    });

    let w2 = (width - gap * 8.0) / 9.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for ch in row2 {
            if key_button(ui, ch, vec2(w2, key_h), palette.surface, palette.text, 16.0) {
                crate::watch::push_text(target, ch);
                ui.ctx().request_repaint();
            }
        }
    });

    let side_w = w1 * 1.45;
    let w3 = (width - side_w * 2.0 - gap * 8.0) / 7.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if key_button(
            ui,
            "/",
            vec2(side_w, key_h),
            palette.surface_hover,
            palette.text,
            16.0,
        ) {
            crate::watch::push_text(target, "/");
            ui.ctx().request_repaint();
        }
        for ch in row3 {
            if key_button(ui, ch, vec2(w3, key_h), palette.surface, palette.text, 16.0) {
                crate::watch::push_text(target, ch);
                ui.ctx().request_repaint();
            }
        }
        if key_button(
            ui,
            "⌫",
            vec2(side_w, key_h),
            palette.surface_hover,
            palette.text,
            16.0,
        ) {
            crate::watch::push_key(target, Key::Backspace);
            ui.ctx().request_repaint();
        }
    });

    draw_bottom_row(ui, palette, target, state, key_h, gap);
}

fn draw_bottom_row(
    ui: &mut egui::Ui,
    palette: Palette,
    target: egui::Id,
    state: &mut KeyboardState,
    key_h: f32,
    gap: f32,
) {
    let width = ui.available_width();
    let corner_inset = 16.0;
    let inner_w = (width - corner_inset * 2.0).max(200.0);
    let mode_w = 50.0;
    let accent_w = 42.0;
    let dot_w = 34.0;
    let enter_w = 60.0;
    let space_w = (inner_w - mode_w - accent_w - dot_w - enter_w - gap * 4.0).max(52.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.add_space(corner_inset);
        let sym_label = if state.layer == Layer::Symbols {
            "ABC"
        } else {
            "123"
        };
        if key_button(
            ui,
            sym_label,
            vec2(mode_w, key_h),
            palette.surface_hover,
            palette.text,
            13.5,
        ) {
            state.layer = if state.layer == Layer::Symbols {
                Layer::Letters
            } else {
                Layer::Symbols
            };
            crate::watch::request_refocus(target);
            ui.ctx().request_repaint();
        }

        let acc_bg = if state.layer == Layer::Accents {
            palette.accent
        } else {
            palette.surface_hover
        };
        let acc_fg = if state.layer == Layer::Accents {
            Color32::WHITE
        } else {
            palette.text
        };
        if key_button(ui, "áç", vec2(accent_w, key_h), acc_bg, acc_fg, 14.0) {
            state.layer = if state.layer == Layer::Accents {
                Layer::Letters
            } else {
                Layer::Accents
            };
            crate::watch::request_refocus(target);
            ui.ctx().request_repaint();
        }

        if key_button(
            ui,
            " ",
            vec2(space_w, key_h),
            palette.surface,
            palette.secondary,
            13.0,
        ) {
            crate::watch::push_text(target, " ");
            ui.ctx().request_repaint();
        }

        if key_button(
            ui,
            ".",
            vec2(dot_w, key_h),
            palette.surface_hover,
            palette.text,
            18.0,
        ) {
            crate::watch::push_text(target, ".");
            ui.ctx().request_repaint();
        }

        if key_button(
            ui,
            "↵",
            vec2(enter_w, key_h),
            palette.accent,
            Color32::WHITE,
            18.0,
        ) {
            crate::watch::push_key(target, Key::Enter);
            ui.ctx().request_repaint();
        }
    });
}

fn key_button(
    ui: &mut egui::Ui,
    label: &str,
    size: egui::Vec2,
    fill: Color32,
    text_color: Color32,
    font_size: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if response.is_pointer_button_down_on() {
            theme::blend(fill, Color32::WHITE, 0.20)
        } else {
            fill
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), bg);
        let paint_rect = Rect::from_center_size(rect.center(), rect.size());
        ui.painter().text(
            paint_rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::medium(font_size),
            text_color,
        );
    }
    response.clicked()
}

fn chevron_hide_button(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    fill: Color32,
    stroke_color: Color32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if response.is_pointer_button_down_on() {
            theme::blend(fill, Color32::WHITE, 0.20)
        } else {
            fill
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), bg);
        let c = rect.center();
        let stroke = Stroke::new(2.0, stroke_color);
        ui.painter().line_segment(
            [egui::pos2(c.x - 6.0, c.y - 2.5), egui::pos2(c.x, c.y + 3.5)],
            stroke,
        );
        ui.painter().line_segment(
            [egui::pos2(c.x, c.y + 3.5), egui::pos2(c.x + 6.0, c.y - 2.5)],
            stroke,
        );
    }
    response.clicked()
}

/// Keeps the Layout import referenced if needed by callers.
#[allow(dead_code)]
fn _assert_layout() -> Layout {
    Layout::top_down(Align::Center)
}
