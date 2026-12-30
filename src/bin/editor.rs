use std::ops::{Index, IndexMut, DerefMut};

use bevy::{prelude::*, window::PrimaryWindow, render::camera::{ScalingMode, Viewport}};
use bevy_egui::{EguiPlugin, EguiContexts, egui::{self, Color32, FontId, FontFamily, RichText, Rounding, Slider, Stroke, TextEdit, TextStyle}};
use image::{init_picture_render, update_pixels, encoder::{EncoderPlugin, RLEncodedString, RLEncodedBytes, RLEncoderSettings, RLEncodedStringSubmission}};
use sixteenbit_encoding::types::{ColorIndex, PaletteCollection, IndexedImage};
use utils::world_to_grid;
use widgets::{
    SB_CRIMSON, SB_EMERALD, SB_GOLD, SB_IVORY, SB_IVORY_MUTED, SB_LINE_GOLD, SB_LINE_SOFT,
    SB_PANEL, SB_PANEL_DEEP, SB_PANEL_HI, SB_VOID, color_index, draw_coin_logo, slot_label,
    tool_selector,
};

mod image;
mod widgets;
mod utils;

#[derive(Default, Resource)]
struct OccupiedScreenSpace {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

const CAMERA_TARGET: Vec3 = Vec3::ZERO;
const EDITOR_SIZE: usize = 16;
const TOTAL_PIXELS: usize = EDITOR_SIZE * EDITOR_SIZE;
const GRID_WIDTH: f32 = 0.05;

// #[derive(Resource, Deref, DerefMut)]
// struct OriginalCameraTransform(Transform);

/// We will store the world position of the mouse cursor here.
#[derive(Resource, Default)]
struct CursorWorldCoords(Vec2);

#[derive(Resource, Default, PartialEq)]
pub enum CursorType {
    #[default]
    Move,
    Pencil(ColorIndex),
    FillBucket(ColorIndex),
    Eraser,
}

#[derive(Default)]
struct MoveOp {
    pub move_start: Vec2,
    pub move_end: Vec2,
}

#[derive(Resource, Default)]
pub struct PixelData<const N: usize, const W: usize> {
    /// Keeps track of image move in progress
    move_op: Option<MoveOp>,
    pub pixels: IndexedImage<N,W>,
}

impl<const N: usize, const W: usize> PixelData<N,W> {
    /// starts a move operation
    pub fn start_move(&mut self, cursor_start_pos: Vec2) {
        self.move_op = Some(MoveOp {
            move_start: cursor_start_pos,
            move_end: cursor_start_pos
        });
    }

    pub fn update_move(&mut self, cursor_pos: Vec2) {
        match &mut self.move_op {
            Some(op) => {
                op.move_end = cursor_pos;
            },
            _ => {
                warn!("update_move called outside of valid move operation");
            },
        }
    }

    /// Cancels a move operation without applying it
    pub fn cancel_move(&mut self) {
        self.move_op = None;
    }

    /// ends and commits the move operation
    pub fn end_move(&mut self, cursor_pos: Vec2) {
        if let Some(mv_op) = &self.move_op {
            let mut delta = cursor_pos - mv_op.move_start;
            delta.y = -delta.y;
            let rounded = delta.round();
            self.pixels.shift(rounded.x as i32, rounded.y as i32);
        }
        self.move_op = None;
    }

}

#[derive(Resource, Default)]
pub struct PalettesData(PaletteCollection<u8>);

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum BackdropStyle {
    #[default]
    None,
    Gradient,
    Spotlight,
    DungeonBricks,
    Horizon,
}

impl BackdropStyle {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Gradient,
        Self::Spotlight,
        Self::DungeonBricks,
        Self::Horizon,
    ];

    pub const fn label(&self) -> &'static str {
        match self {
            Self::None => "None (Transparent)",
            Self::Gradient => "Gradient",
            Self::Spotlight => "Spotlight",
            Self::DungeonBricks => "Dungeon Bricks",
            Self::Horizon => "Horizon",
        }
    }
}

#[derive(Resource, Default)]
pub struct EditorSettings {
    pub selected_color: ColorIndex,
    pub selected_palette: u8,
    pub backdrop: BackdropStyle,
}

impl<const N: usize, const W: usize> Index<(usize, usize)> for PixelData<N,W> {
    type Output = ColorIndex;

    fn index(&self, index: (usize, usize)) -> &Self::Output {
        self.pixels.index(index)
    }
}

impl<const N: usize, const W: usize> IndexMut<(usize, usize)> for PixelData<N,W> {
    fn index_mut(&mut self, index: (usize, usize)) -> &mut ColorIndex {
        self.pixels.index_mut(index)
    }
}

// marker component for our main camera view
#[derive(Component)]
struct MainCamera;

fn main() {
    App::new()
    .insert_resource(ClearColor(Color::rgb(
        0x12 as f32 / 255.0,
        0x0d as f32 / 255.0,
        0x1a as f32 / 255.0,
    )))
    .add_plugins((
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "SIXTEENBIT Studio".into(),
                    resolution: (1280.0, 800.0).into(),
                    ..default()
                }),
                ..default()
            })
            .set(ImagePlugin::default_nearest()),
        EguiPlugin,
    ))
    .init_resource::<OccupiedScreenSpace>()
    .init_resource::<CursorWorldCoords>()
    .init_resource::<PalettesData>()
    .insert_resource(EditorSettings {
        selected_color: ColorIndex::Dark,
        selected_palette: 0,
        backdrop: BackdropStyle::None,
    })
    .insert_resource(CursorType::Pencil(ColorIndex::Dark))
    .insert_resource(PixelData {
        pixels: IndexedImage::<TOTAL_PIXELS,EDITOR_SIZE>::new(),
        ..default()
    })
    .add_systems(Startup, 
        (
            apply_theme_system,
            init_picture_render,
            setup_system,
            setup_grid,
        )
    )
    .add_systems(Update, (
        update_camera_transform_system,
        ui_controls_system,
        cursor_system,
        update_pen_color,
        input_system.after(cursor_system),
        update_pixels.after(input_system),
    ))
    .add_plugins(EncoderPlugin)
    .run();
}

fn input_system(
    mut pixels: ResMut<PixelData<TOTAL_PIXELS,EDITOR_SIZE>>,
    buttons: Res<Input<MouseButton>>,
    cursor: Res<CursorWorldCoords>,
    cursor_type: Res<CursorType>,
    mut egui: EguiContexts,
) {
    // don't handle input thats being sent to egui
    let ctx = egui.ctx_mut();
    if ctx.is_using_pointer()
    || ctx.is_pointer_over_area()
    || ctx.wants_pointer_input()
    {return;}

    
    if *cursor_type == CursorType::Move {
        if buttons.just_pressed(MouseButton::Left) {
            pixels.start_move(cursor.0);
        } else if buttons.pressed(MouseButton::Left) {
            pixels.update_move(cursor.0);
        }

        if buttons.just_released(MouseButton::Left) {
            pixels.end_move(cursor.0);
        }

        if buttons.just_pressed(MouseButton::Right) {
            pixels.cancel_move();
        }
    }

    if buttons.just_pressed(MouseButton::Left) {
        if let Some((x, y)) = world_to_grid(cursor.0) {
            if let CursorType::FillBucket(p) = cursor_type.as_ref() {
                pixels.pixels.flood_fill(x, y, *p);
            }
        }
    }

    if buttons.pressed(MouseButton::Left) {
        if let Some((x, y)) = world_to_grid(cursor.0) {
            match cursor_type.as_ref() {
                CursorType::Pencil(p) => {
                    pixels[(x, y)] = *p;
                }
                CursorType::Eraser => {
                    pixels[(x, y)] = ColorIndex::Empty;
                }
                _ => {}
            }
        }
    }
}

fn update_pen_color(
    editor_settings: Res<EditorSettings>,
    mut cursor_type: ResMut<CursorType>,
) {
    if editor_settings.is_changed() {
        match cursor_type.as_mut() {
            CursorType::Pencil(c) => {
                *c = editor_settings.selected_color;
            },
            CursorType::FillBucket(c) => {
                *c = editor_settings.selected_color;
            },
            _=>{},
        }
    }
}

fn apply_theme_system(mut contexts: EguiContexts) {
    let ctx = contexts.ctx_mut();
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.window_fill = SB_PANEL;
    visuals.panel_fill = SB_PANEL;
    visuals.faint_bg_color = Color32::from_rgb(0x22, 0x19, 0x30);
    visuals.extreme_bg_color = SB_PANEL_DEEP;
    visuals.code_bg_color = SB_PANEL_DEEP;
    visuals.hyperlink_color = SB_EMERALD;
    visuals.warn_fg_color = SB_GOLD;
    visuals.error_fg_color = SB_CRIMSON;
    visuals.override_text_color = Some(SB_IVORY);
    visuals.window_rounding = Rounding::same(3.0);
    visuals.menu_rounding = Rounding::same(3.0);
    visuals.window_stroke = Stroke::new(1.0, SB_LINE_GOLD);
    visuals.selection.bg_fill = Color32::from_rgb(0x3a, 0x2c, 0x17);
    visuals.selection.stroke = Stroke::new(1.0, SB_GOLD);

    let r = Rounding::same(3.0);
    visuals.widgets.noninteractive.bg_fill = SB_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = SB_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, SB_LINE_SOFT);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, SB_IVORY);
    visuals.widgets.noninteractive.rounding = r;

    visuals.widgets.inactive.bg_fill = SB_PANEL_HI;
    visuals.widgets.inactive.weak_bg_fill = SB_PANEL_HI;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, SB_LINE_SOFT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, SB_IVORY);
    visuals.widgets.inactive.rounding = r;

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x37, 0x2c, 0x4d);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x37, 0x2c, 0x4d);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, SB_GOLD);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, SB_IVORY);
    visuals.widgets.hovered.rounding = r;

    visuals.widgets.active.bg_fill = SB_GOLD;
    visuals.widgets.active.weak_bg_fill = SB_GOLD;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, SB_GOLD);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, SB_VOID);
    visuals.widgets.active.rounding = r;

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.text_styles.insert(TextStyle::Body, FontId::new(12.5, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Button, FontId::new(12.0, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Small, FontId::new(10.5, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Heading, FontId::new(13.0, FontFamily::Monospace));
    ctx.set_style(style);
}

#[allow(clippy::too_many_arguments)]
fn ui_controls_system(
    mut contexts: EguiContexts,
    mut occupied_screen_space: ResMut<OccupiedScreenSpace>,
    mut cursor_type: ResMut<CursorType>,
    mut editor_settings: ResMut<EditorSettings>,
    mut rle_encoder_settings: ResMut<RLEncoderSettings>,
    rle_encoded_string: Res<RLEncodedString>,
    mut rle_encoded_string_submit: ResMut<RLEncodedStringSubmission>,
    rle_encoded_bytes: Res<RLEncodedBytes>,
    mut pixels: ResMut<PixelData<TOTAL_PIXELS, EDITOR_SIZE>>,
    palette: Res<PalettesData>,
    mut input_rle_string: Local<String>,
) {
    let ctx = contexts.ctx_mut();

    occupied_screen_space.left = egui::SidePanel::left("left_panel")
        .resizable(true)
        .default_width(218.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(SB_PANEL)
                .stroke(Stroke::new(1.0, SB_LINE_GOLD))
                .inner_margin(egui::Margin::same(12.0)),
        )
        .show(ctx, |ui| {
            ui.label(RichText::new("PALETTE").size(11.0).strong().color(SB_GOLD));
            ui.add_space(2.0);
            let cur_idx = editor_settings.selected_palette as usize;
            let cur_pal = &palette.0[editor_settings.selected_palette];
            egui::ComboBox::from_id_source("palette_selector")
                .width(ui.available_width())
                .selected_text(format!("P{cur_idx}: {}", cur_pal.name))
                .show_ui(ui, |ui| {
                    for i in 0..PaletteCollection::<u8>::COUNT as u8 {
                        let p = &palette.0[i];
                        ui.selectable_value(
                            &mut editor_settings.selected_palette,
                            i,
                            format!("P{i}: {}", p.name),
                        );
                    }
                });

            ui.add_space(6.0);
            let pal = &palette.0[editor_settings.selected_palette];
            ui.horizontal_wrapped(|ui| {
                for ci in [
                    ColorIndex::Dark,
                    ColorIndex::Bright,
                    ColorIndex::Skin,
                    ColorIndex::ShirtAccent1,
                    ColorIndex::PantsAccent2,
                    ColorIndex::EyesAccent3,
                    ColorIndex::Accent4,
                ] {
                    let c = pal[ci];
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(21.0, 21.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, egui::Color32::from_rgb(c.0[0], c.0[1], c.0[2]));
                    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, SB_LINE_SOFT));
                    resp.on_hover_text(format!(
                        "{}: #{:02x}{:02x}{:02x}",
                        slot_label(ci),
                        c.0[0],
                        c.0[1],
                        c.0[2]
                    ));
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("BG").size(10.5).color(SB_IVORY_MUTED));
                for c in [pal.bg1, pal.bg2] {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, egui::Color32::from_rgb(c.0[0], c.0[1], c.0[2]));
                    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, SB_LINE_SOFT));
                    resp.on_hover_text(format!("#{:02x}{:02x}{:02x}", c.0[0], c.0[1], c.0[2]));
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("BACKDROP").size(11.0).strong().color(SB_GOLD));
            ui.add_space(2.0);
            egui::ComboBox::from_id_source("backdrop_selector")
                .width(ui.available_width())
                .selected_text(editor_settings.backdrop.label())
                .show_ui(ui, |ui| {
                    for style in BackdropStyle::ALL {
                        ui.selectable_value(&mut editor_settings.backdrop, style, style.label());
                    }
                });

            ui.allocate_rect(ui.available_rect_before_wrap(), egui::Sense::hover());
        })
        .response
        .rect
        .width();

    occupied_screen_space.right = egui::SidePanel::right("right_panel")
        .resizable(true)
        .default_width(218.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(SB_PANEL)
                .stroke(Stroke::new(1.0, SB_LINE_GOLD))
                .inner_margin(egui::Margin::same(12.0)),
        )
        .show(ctx, |ui| {
            ui.label(RichText::new("INSPECTOR").size(11.0).strong().color(SB_EMERALD));
            ui.add_space(6.0);

            let mut filled = 0usize;
            for y in 0..EDITOR_SIZE {
                for x in 0..EDITOR_SIZE {
                    if pixels[(x, y)] != ColorIndex::Empty {
                        filled += 1;
                    }
                }
            }
            let tool_name = match *cursor_type {
                CursorType::Move => "Move",
                CursorType::Pencil(_) => "Pencil",
                CursorType::FillBucket(_) => "Fill",
                CursorType::Eraser => "Eraser",
            };
            let sel_ci = editor_settings.selected_color;
            let sel_pal = &palette.0[editor_settings.selected_palette];

            egui::Frame::none()
                .fill(SB_PANEL_DEEP)
                .stroke(Stroke::new(1.0, SB_LINE_SOFT))
                .rounding(Rounding::same(3.0))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("CANVAS").size(10.5).color(SB_IVORY_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("16x16").size(11.5).strong().color(SB_IVORY));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("FILLED").size(10.5).color(SB_IVORY_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(format!("{filled} / {TOTAL_PIXELS}")).size(11.5).color(SB_IVORY));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("TOOL").size(10.5).color(SB_IVORY_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(tool_name).size(11.5).color(SB_GOLD));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("COLOR").size(10.5).color(SB_IVORY_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let label = if sel_ci == ColorIndex::Empty {
                                "Empty".to_string()
                            } else {
                                let rgb = sel_pal[sel_ci];
                                format!("#{:02x}{:02x}{:02x}", rgb.0[0], rgb.0[1], rgb.0[2])
                            };
                            ui.label(RichText::new(label).size(11.5).color(SB_IVORY));
                        });
                    });
                });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("ACTIONS").size(11.0).strong().color(SB_GOLD));
            ui.add_space(4.0);

            if ui
                .add_sized([ui.available_width(), 28.0], egui::Button::new("Flip Horizontal"))
                .clicked()
            {
                for y in 0..EDITOR_SIZE {
                    for x in 0..(EDITOR_SIZE / 2) {
                        let opp = EDITOR_SIZE - 1 - x;
                        let a = pixels[(x, y)];
                        let b = pixels[(opp, y)];
                        pixels[(x, y)] = b;
                        pixels[(opp, y)] = a;
                    }
                }
            }

            let clear_btn = egui::Button::new(RichText::new("Clear Canvas").color(SB_CRIMSON))
                .fill(SB_PANEL_DEEP)
                .stroke(Stroke::new(1.0, SB_CRIMSON))
                .rounding(Rounding::same(3.0));
            if ui.add_sized([ui.available_width(), 28.0], clear_btn).clicked() {
                pixels.pixels = IndexedImage::<TOTAL_PIXELS, EDITOR_SIZE>::new();
            }

            ui.allocate_rect(ui.available_rect_before_wrap(), egui::Sense::hover());
        })
        .response
        .rect
        .width();

    occupied_screen_space.top = egui::TopBottomPanel::top("top_panel")
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(SB_PANEL)
                .stroke(Stroke::new(1.0, SB_LINE_GOLD))
                .inner_margin(egui::Margin::symmetric(14.0, 9.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                draw_coin_logo(ui, 28.0);
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label(RichText::new("SIXTEEN").size(15.0).strong().color(SB_IVORY));
                ui.label(RichText::new("BIT").size(15.0).strong().color(SB_GOLD));
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_space(4.0);
                ui.label(RichText::new("STUDIO").size(10.5).strong().color(SB_EMERALD));

                ui.add_space(10.0);
                ui.separator();

                let set = editor_settings.as_mut();
                tool_selector(ui, &mut cursor_type, &set.selected_color);
                ui.separator();

                for ci in [
                    ColorIndex::Empty,
                    ColorIndex::Dark,
                    ColorIndex::Bright,
                    ColorIndex::Skin,
                    ColorIndex::ShirtAccent1,
                    ColorIndex::PantsAccent2,
                    ColorIndex::EyesAccent3,
                    ColorIndex::Accent4,
                ] {
                    color_index(ui, &mut set.selected_color, ci, &palette.0[set.selected_palette]);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("FILE", |ui| {
                        let _ = ui.button("Open (soon)");
                        let _ = ui.button("Save (soon)");
                    });
                });
            });

            ui.allocate_rect(ui.available_rect_before_wrap(), egui::Sense::hover());
        })
        .response
        .rect
        .height();

    occupied_screen_space.bottom = egui::TopBottomPanel::bottom("bottom_panel")
        .resizable(true)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(SB_PANEL)
                .stroke(Stroke::new(1.0, SB_LINE_GOLD))
                .inner_margin(egui::Margin::symmetric(14.0, 10.0)),
        )
        .show(ctx, |ui| {
            egui::Grid::new("parent grid")
                .min_col_width(220.0)
                .num_columns(2)
                .spacing([24.0, 6.0])
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("MIRROR-RLE V3 ENCODER").size(11.0).strong().color(SB_GOLD));
                        ui.horizontal(|ui| {
                            let vt = ui.label(RichText::new("Trim").size(11.5).color(SB_IVORY_MUTED)).id;
                            if ui
                                .add(Slider::new(
                                    &mut rle_encoder_settings.bypass_change_detection().vertical_trim,
                                    0..=(EDITOR_SIZE as u8 - 1),
                                ))
                                .labelled_by(vt)
                                .changed()
                            {
                                rle_encoder_settings.set_changed();
                            }
                        });
                        if !rle_encoded_bytes.0.bytes.is_empty() {
                            let is_sym = rle_encoded_bytes.0.is_symmetric();
                            let badge = if is_sym { "SYM" } else { "ASYM" };
                            let badge_color = if is_sym { SB_EMERALD } else { SB_GOLD };
                            ui.horizontal(|ui| {
                                egui::Frame::none()
                                    .fill(SB_PANEL_DEEP)
                                    .stroke(Stroke::new(1.0, badge_color))
                                    .rounding(Rounding::same(2.0))
                                    .inner_margin(egui::Margin::symmetric(6.0, 1.0))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(badge).size(10.5).strong().color(badge_color));
                                    });
                                ui.label(
                                    RichText::new(format!(
                                        "off={} w={} {}B hdr=0x{:02x}",
                                        rle_encoded_bytes.0.header_offset,
                                        rle_encoded_bytes.0.real_width(),
                                        rle_encoded_bytes.0.byte_len(),
                                        rle_encoded_bytes.0.bytes[0],
                                    ))
                                    .size(11.5)
                                    .color(SB_IVORY_MUTED),
                                );
                            });
                        }
                    });

                    ui.vertical(|ui| {
                        ui.label(RichText::new("HEX DECODER").size(11.0).strong().color(SB_EMERALD));
                        ui.horizontal(|ui| {
                            ui.add(
                                TextEdit::singleline(input_rle_string.deref_mut())
                                    .hint_text("Paste Mirror-RLE v3 hex...")
                                    .desired_width(280.0),
                            );
                            let apply_btn = egui::Button::new(RichText::new("Apply").strong().color(SB_VOID))
                                .fill(SB_GOLD)
                                .stroke(Stroke::new(1.0, SB_GOLD))
                                .rounding(Rounding::same(3.0));
                            if ui.add(apply_btn).clicked() {
                                rle_encoded_string_submit.0 = Some(input_rle_string.clone());
                            }
                        });
                    });

                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("HEX ({}B)", rle_encoded_bytes.0.bytes.len()))
                        .size(11.0)
                        .strong()
                        .color(SB_IVORY_MUTED),
                );
                if ui.button("Copy Hex").on_hover_text("Copy Mirror-RLE v3 hex").clicked() {
                    ui.output_mut(|out| {
                        out.copied_text = rle_encoded_string.0.clone();
                    });
                }
                if ui
                    .button("Export [asset]")
                    .on_hover_text("Copy formatted [asset] fixture block")
                    .clicked()
                {
                    let is_sym = rle_encoded_bytes.0.is_symmetric();
                    let trim = rle_encoder_settings.vertical_trim;
                    let mut block = format!(
                        "[asset]\nname: custom_asset\nlayer: custom\ntrim: {trim}\nsymmetric: {is_sym}\nnotes: Mirror-RLE v3 ({}B): {}\n",
                        rle_encoded_bytes.0.byte_len(),
                        rle_encoded_string.0
                    );
                    for row in pixels.pixels.to_ascii() {
                        block.push_str(&row);
                        block.push('\n');
                    }
                    ui.output_mut(|out| {
                        out.copied_text = block;
                    });
                }
                ui.add(
                    TextEdit::singleline(&mut rle_encoded_string.0.as_str())
                        .desired_width(f32::INFINITY),
                );
            });

            ui.allocate_rect(ui.available_rect_before_wrap(), egui::Sense::hover());
        })
        .response
        .rect
        .height();
}

fn setup_grid(mut commands: Commands) {
    let inner_color = Color::rgba(0xfa as f32 / 255.0, 0xf3 as f32 / 255.0, 0xe0 as f32 / 255.0, 0.11);
    let border_color = Color::rgba(0xf0 as f32 / 255.0, 0xb4 as f32 / 255.0, 0x40 as f32 / 255.0, 0.45);

    for i in 0..=EDITOR_SIZE {
        let is_edge = i == 0 || i == EDITOR_SIZE;
        let color = if is_edge { border_color } else { inner_color };
        let thickness = if is_edge { GRID_WIDTH * 1.6 } else { GRID_WIDTH };

        commands.spawn(SpriteBundle {
            transform: Transform::from_translation(Vec3::new(0., i as f32 - EDITOR_SIZE as f32 / 2., 1.)),
            sprite: Sprite {
                color,
                custom_size: Some(Vec2::new(EDITOR_SIZE as f32, thickness)),
                ..default()
            },
            ..default()
        });

        commands.spawn(SpriteBundle {
            transform: Transform::from_translation(Vec3::new(i as f32 - EDITOR_SIZE as f32 / 2., 0., 1.)),
            sprite: Sprite {
                color,
                custom_size: Some(Vec2::new(thickness, EDITOR_SIZE as f32)),
                ..default()
            },
            ..default()
        });
    }
}

fn setup_system(mut commands: Commands) {
    let camera_pos = Vec3::new(0., 0., 5.0);
    let camera_transform = Transform::from_translation(camera_pos).looking_at(CAMERA_TARGET, Vec3::Y);

    commands.spawn((
        Camera2dBundle {
            transform: camera_transform,
            projection: OrthographicProjection {
                scaling_mode: ScalingMode::AutoMin {
                    min_width: EDITOR_SIZE as f32,
                    min_height: EDITOR_SIZE as f32,
                },
                ..Default::default()
            },
            ..Default::default()
        },
        MainCamera,
    ));
}

fn cursor_system(
    mut mycoords: ResMut<CursorWorldCoords>,
    // query to get the window (so we can read the current cursor position)
    q_window: Query<&Window, With<PrimaryWindow>>,
    // query to get camera transform
    q_camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let Ok((camera, camera_transform)) = q_camera.get_single() else {
        return;
    };

    let Ok(window) = q_window.get_single() else {
        return;
    };

    let viewport_offset = if let Some(viewport) = &camera.viewport {
        let pos = viewport.physical_position;
        Vec2::new(pos.x as f32, pos.y as f32)
    } else {
        Vec2::ZERO
    };

    // check if the cursor is inside the window and get its position
    // then, ask bevy to convert into world coordinates, and truncate to discard Z
    if let Some(world_position) = window.cursor_position()
        .and_then(|cursor| camera.viewport_to_world(camera_transform, cursor-viewport_offset))
        .map(|ray| ray.origin.truncate())
    {
        mycoords.0 = world_position;
        // eprintln!("World coords: {}/{}", world_position.x, world_position.y);
    }
}

fn update_camera_transform_system(
    occupied_screen_space: Res<OccupiedScreenSpace>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut camera_query: Query<&mut Camera, With<MainCamera>>,
) {
    let Ok(mut camera) = camera_query.get_single_mut() else {
        return;
    };

    let Ok(window) = windows.get_single() else {
        return;
    };

    // return if window is not ready yet
    if window.width() <= 0. || window.height() <= 0. {
        return;
    }

    let left_taken = occupied_screen_space.left;
    let right_taken = occupied_screen_space.right;
    let top_taken = occupied_screen_space.top;
    let bottom_taken = occupied_screen_space.bottom;

    let phys_x = (left_taken.max(0.0) as u32).min(window.physical_width());
    let phys_y = (top_taken.max(0.0) as u32).min(window.physical_height());
    let max_w = window.physical_width().saturating_sub(phys_x);
    let max_h = window.physical_height().saturating_sub(phys_y);

    let avail_w = (window.width() - (left_taken + right_taken)).max(0.0) as u32;
    let avail_h = (window.height() - (top_taken + bottom_taken)).max(0.0) as u32;
    let view_size = UVec2::new(avail_w.min(max_w), avail_h.min(max_h));

    if view_size.x == 0 || view_size.y == 0 {
        return;
    }

    camera.viewport = Some(Viewport {
        physical_position: UVec2::new(phys_x, phys_y),
        physical_size: view_size,
        ..default()
    });
}