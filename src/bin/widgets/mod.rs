use bevy_egui::egui::{self, Color32, RichText, Rounding, Stroke, Ui, Vec2};
use sixteenbit_encoding::types::{ColorIndex, Palette};

use crate::CursorType;

pub const SB_VOID: Color32 = Color32::from_rgb(0x12, 0x0d, 0x1a);
pub const SB_PANEL: Color32 = Color32::from_rgb(0x1b, 0x14, 0x24);
pub const SB_PANEL_HI: Color32 = Color32::from_rgb(0x2c, 0x23, 0x3d);
pub const SB_PANEL_DEEP: Color32 = Color32::from_rgb(0x16, 0x10, 0x1f);
pub const SB_IVORY: Color32 = Color32::from_rgb(0xfa, 0xf3, 0xe0);
pub const SB_IVORY_MUTED: Color32 = Color32::from_rgb(0x9a, 0x91, 0x89);
pub const SB_GOLD: Color32 = Color32::from_rgb(0xf0, 0xb4, 0x40);
pub const SB_EMERALD: Color32 = Color32::from_rgb(0x39, 0xd9, 0xa9);
pub const SB_CRIMSON: Color32 = Color32::from_rgb(0xd9, 0x4b, 0x43);
pub const SB_LINE_GOLD: Color32 = Color32::from_rgb(0x52, 0x3d, 0x26);
pub const SB_LINE_SOFT: Color32 = Color32::from_rgb(0x4b, 0x40, 0x5c);

const COIN_ROWS: [&str; 14] = [
    "....######....",
    "..##SSHHHH##..",
    ".#SHHHHHGGGD#.",
    ".#SHGGGGGGGD#.",
    "#HGGGGGGGGGGD#",
    "#HGGGGGGGGGGD#",
    "#HGGGGGGGGGGD#",
    "#HGGGGGGGGGGD#",
    "#DGGGGGGGGDDD#",
    "#DGGGGGGGGDDD#",
    ".#BDDDDDDDDB#.",
    ".#BBBBBBBBBB#.",
    "..##BBBBBB##..",
    "....######....",
];

fn is_coin_glyph(x: usize, y: usize) -> bool {
    matches!(
        (x, y),
        (3, 4) | (2, 5) | (3, 5) | (3, 6) | (3, 7) | (3, 8)
            | (5, 4) | (6, 4) | (7, 4) | (5, 5) | (5, 6) | (6, 6) | (7, 6) | (5, 7) | (7, 7) | (5, 8) | (6, 8) | (7, 8)
            | (9, 4) | (10, 4) | (9, 5) | (11, 5) | (9, 6) | (10, 6) | (9, 7) | (11, 7) | (9, 8) | (10, 8)
    )
}

fn coin_pixel_color(ch: char) -> Option<Color32> {
    match ch {
        '#' => Some(Color32::from_rgb(0x09, 0x06, 0x0e)),
        'S' => Some(SB_IVORY),
        'H' => Some(Color32::from_rgb(0xff, 0xe0, 0x8a)),
        'G' => Some(SB_GOLD),
        'D' => Some(Color32::from_rgb(0xc9, 0x8b, 0x1e)),
        'B' => Some(Color32::from_rgb(0x8a, 0x56, 0x0b)),
        'X' => Some(Color32::from_rgb(0x59, 0x33, 0x05)),
        _ => None,
    }
}

pub fn draw_coin_logo(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let px = size / 14.0;
    let painter = ui.painter();
    for (y, row) in COIN_ROWS.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let key = if is_coin_glyph(x, y) { 'X' } else { ch };
            if let Some(color) = coin_pixel_color(key) {
                let min = egui::pos2(rect.min.x + x as f32 * px, rect.min.y + y as f32 * px);
                let max = egui::pos2(min.x + px + 0.4, min.y + px + 0.4);
                painter.rect_filled(egui::Rect::from_min_max(min, max), 0.0, color);
            }
        }
    }
}

pub fn slot_label(ci: ColorIndex) -> &'static str {
    match ci {
        ColorIndex::Empty => "Empty",
        ColorIndex::Dark => "Outline",
        ColorIndex::Bright => "Highlight",
        ColorIndex::Skin => "Skin",
        ColorIndex::ShirtAccent1 => "Primary",
        ColorIndex::PantsAccent2 => "Secondary",
        ColorIndex::EyesAccent3 => "Eyes",
        ColorIndex::Accent4 => "Accent",
    }
}

pub fn color_index(
    ui: &mut Ui,
    selected_color: &mut ColorIndex,
    alt: ColorIndex,
    palette: &Palette<u8>,
) {
    let is_selected = *selected_color == alt;
    let size = Vec2::splat(26.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();

    if alt == ColorIndex::Empty {
        painter.rect_filled(rect, 3.0, SB_PANEL_DEEP);
        painter.line_segment(
            [rect.left_bottom() + Vec2::new(4.0, -4.0), rect.right_top() + Vec2::new(-4.0, 4.0)],
            Stroke::new(2.0, SB_CRIMSON),
        );
    } else {
        let col = palette[alt];
        painter.rect_filled(rect, 3.0, Color32::from_rgb(col.0[0], col.0[1], col.0[2]));
    }

    // Two-tone selection ring so even bright gold or dark ink swatches stand out clearly
    if is_selected {
        painter.rect_stroke(rect.shrink(1.0), 2.5, Stroke::new(1.5, SB_VOID));
        painter.rect_stroke(rect.expand(1.5), 4.0, Stroke::new(2.0, SB_IVORY));
    } else if resp.hovered() {
        painter.rect_stroke(rect, 3.0, Stroke::new(1.5, SB_EMERALD));
    } else {
        painter.rect_stroke(rect, 3.0, Stroke::new(1.0, SB_LINE_SOFT));
    }

    let tip = if alt == ColorIndex::Empty {
        "0: Empty (transparent)".to_string()
    } else {
        let c = palette[alt];
        format!("{}: {} (#{:02x}{:02x}{:02x})", alt as u8, slot_label(alt), c.0[0], c.0[1], c.0[2])
    };
    if resp.on_hover_text(tip).clicked() {
        *selected_color = alt;
    }
}

pub fn selector_button(
    ui: &mut Ui,
    selected_tool: &mut CursorType,
    alt: CursorType,
    text: &str,
    tip: &str,
) {
    let active = alt == *selected_tool;
    let btn = egui::Button::new(
        RichText::new(text)
            .size(11.5)
            .strong()
            .color(if active { SB_VOID } else { SB_IVORY }),
    )
    .fill(if active { SB_GOLD } else { SB_PANEL_HI })
    .stroke(Stroke::new(1.0, if active { SB_GOLD } else { SB_LINE_SOFT }))
    .rounding(Rounding::same(3.0))
    .min_size(Vec2::new(60.0, 26.0));

    if ui.add(btn).on_hover_text(tip).clicked() {
        *selected_tool = alt;
    }
}

pub fn tool_selector(
    ui: &mut Ui,
    selected_tool: &mut CursorType,
    selected_color: &ColorIndex,
) {
    selector_button(ui, selected_tool, CursorType::Pencil(*selected_color), "PENCIL", "Pencil (B)");
    selector_button(ui, selected_tool, CursorType::FillBucket(*selected_color), "FILL", "Fill bucket (G)");
    selector_button(ui, selected_tool, CursorType::Eraser, "ERASER", "Eraser (E)");
    selector_button(ui, selected_tool, CursorType::Move, "MOVE", "Drag to shift canvas (V)");
}
