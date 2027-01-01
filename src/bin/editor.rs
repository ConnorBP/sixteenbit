use std::ops::{Index, IndexMut, DerefMut};

use bevy::{
    prelude::*,
    render::camera::{ScalingMode, Viewport},
    window::PrimaryWindow,
};
#[cfg(not(target_arch = "wasm32"))]
use bevy::{
    app::AppExit,
    render::view::window::screenshot::ScreenshotManager,
};
use bevy_egui::{
    EguiContexts, EguiPlugin,
    egui::{self, Color32, FontFamily, FontId, RichText, Rounding, Slider, Stroke, TextEdit, TextStyle},
};
use image::{
    encoder::{
        EncoderPlugin, RLEDecodeStatus, RLEncodedBytes, RLEncodedString, RLEncodedStringSubmission,
        RLEncoderSettings,
    },
    init_picture_render, update_pixels,
};
use sixteenbit_encoding::types::{ColorIndex, IndexedImage, PaletteCollection};
use utils::world_to_grid;
use widgets::{
    SB_CRIMSON, SB_EMERALD, SB_GOLD, SB_IVORY, SB_IVORY_MUTED, SB_LINE_GOLD, SB_LINE_SOFT,
    SB_PANEL, SB_PANEL_DEEP, SB_PANEL_HI, SB_VOID, color_index, draw_coin_logo, slot_label,
    tool_selector,
};

mod image;
mod utils;
mod widgets;

const CAMERA_TARGET: Vec3 = Vec3::ZERO;
const EDITOR_SIZE: usize = 16;
const TOTAL_PIXELS: usize = EDITOR_SIZE * EDITOR_SIZE;
const GRID_WIDTH: f32 = 0.04;
const UNDO_LIMIT: usize = 32;

const PRESET_WIZARD: [&str; 16] = [
    "......PP#.......",
    ".....PPEPP...E..",
    "....AAAAAAA.EWE.",
    "...PPPPPPPPP.E..",
    "....###S###..A..",
    "....#E#S#E#..A..",
    "....SSSSSSS..A..",
    ".....SS#SS...A..",
    ".....PPPPP...A..",
    "...SPCCACCPS.A..",
    "....PPAAAPP..A..",
    "....PPCECPP..A..",
    "....PPPPPPP..A..",
    "...PPP...PPP.#..",
    "....##...##.....",
    "................",
];

const PRESET_IMP: [&str; 16] = [
    "................",
    "...A.......A....",
    "...##.....##....",
    "....##CCC##.....",
    "....WECCCWE.....",
    "....WWCCCWW.....",
    "....CCCPCCC.....",
    ".....PPWPP......",
    "....AACCCAA.....",
    "...SCCCCCCCS....",
    "....CCAWACC.....",
    "....PPPPPPP.....",
    "....PP...PP.....",
    "....PP...PP.....",
    "...###...###....",
    "................",
];

const PRESET_KNIGHT: [&str; 16] = [
    "......CCC.......",
    ".....#####......",
    "....#WWWW#...W..",
    "....#SSSS#...W..",
    "....##S##S...W..",
    "....#SSSS#...W..",
    "....#####....W..",
    "...##WWW##..#A#.",
    "..A.AWWWWA...#..",
    "..A.WWWWWW...#..",
    "..A..AAAA.......",
    "....##..##......",
    "....##..##......",
    "...###..###.....",
    "................",
    "................",
];

const PRESET_CROWN: [&str; 16] = [
    "....A..A..A.....",
    "....AAAAAAA.....",
    "....AEACAEA.....",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
];

// Canonical base silhouettes matching head_round_chibi & body_knight_armor in fixtures/fantasy_art.txt
const GHOST_HEAD: [&str; 16] = [
    "................",
    "................",
    "................",
    ".....XXXXX......",
    "....XXXXXXX.....",
    "....XXXXXXX.....",
    "....XXXXXXX.....",
    ".....XXXXX......",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
];

const GHOST_BODY: [&str; 16] = [
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "....XXXXXXX.....",
    "..XXXXXXXXXXX...",
    "....XXXXXXX.....",
    "....XXXXXXX.....",
    "....XX...XX.....",
    "....XX...XX.....",
    "....XX...XX.....",
    "................",
];

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum LayerKind {
    #[default]
    Head,
    Hat,
    Eyes,
    Body,
    Item,
    Composite,
}

impl LayerKind {
    pub const ALL: [Self; 6] = [
        Self::Head,
        Self::Hat,
        Self::Eyes,
        Self::Body,
        Self::Item,
        Self::Composite,
    ];

    pub const fn label(&self) -> &'static str {
        match self {
            Self::Head => "Head",
            Self::Hat => "Hat",
            Self::Eyes => "Eyes",
            Self::Body => "Body",
            Self::Item => "Item",
            Self::Composite => "Full",
        }
    }

    pub const fn slug(&self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Hat => "hat",
            Self::Eyes => "eyes",
            Self::Body => "body",
            Self::Item => "item",
            Self::Composite => "composite",
        }
    }

    pub const fn default_trim(&self) -> u8 {
        match self {
            Self::Head => 3,
            Self::Hat => 0,
            Self::Eyes => 3,
            Self::Body => 8,
            Self::Item => 1,
            Self::Composite => 0,
        }
    }

    // Inclusive canonical (x0, y0, x1, y1) bounds from fantasy_art.txt & gen_art_sol.py
    pub const fn zone(&self) -> (usize, usize, usize, usize) {
        match self {
            Self::Head => (4, 3, 10, 7),
            Self::Hat => (2, 0, 12, 3),
            Self::Eyes => (4, 3, 10, 5),
            Self::Body => (2, 8, 12, 14),
            Self::Item => (0, 1, 14, 14),
            Self::Composite => (0, 0, 14, 14),
        }
    }

    pub const fn ghost_head(&self) -> bool {
        matches!(self, Self::Hat | Self::Eyes | Self::Body | Self::Item)
    }

    pub const fn ghost_body(&self) -> bool {
        matches!(self, Self::Head | Self::Hat | Self::Eyes | Self::Item)
    }
}

fn auto_trim_row(pixels: &IndexedImage<TOTAL_PIXELS, EDITOR_SIZE>) -> u8 {
    for y in 0..EDITOR_SIZE {
        for x in 0..EDITOR_SIZE {
            if pixels[(x, y)] != ColorIndex::Empty {
                return y as u8;
            }
        }
    }
    0
}

fn count_outside_zone(pixels: &IndexedImage<TOTAL_PIXELS, EDITOR_SIZE>, zone: (usize, usize, usize, usize)) -> usize {
    let (x0, y0, x1, y1) = zone;
    let mut out = 0usize;
    for y in 0..EDITOR_SIZE {
        for x in 0..EDITOR_SIZE {
            if pixels[(x, y)] != ColorIndex::Empty && (x < x0 || x > x1 || y < y0 || y > y1) {
                out += 1;
            }
        }
    }
    out
}

fn sanitized_asset_name(layer: LayerKind, raw: &str) -> String {
    let slug: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_string();
    let base = if slug.is_empty() { "custom".to_string() } else { slug };
    let prefix = format!("{}_", layer.slug());
    if base.starts_with(&prefix) || layer == LayerKind::Composite {
        base
    } else {
        format!("{prefix}{base}")
    }
}

fn load_preset(rows: &[&str; 16]) -> IndexedImage<TOTAL_PIXELS, EDITOR_SIZE> {
    IndexedImage::<TOTAL_PIXELS, EDITOR_SIZE>::from_ascii(rows, 0).unwrap_or_default()
}

#[derive(Default, Resource)]
struct OccupiedScreenSpace {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

#[derive(Resource, Default)]
struct CursorWorldCoords(Vec2);

#[derive(Resource, Default, PartialEq, Clone, Copy)]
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
    move_op: Option<MoveOp>,
    pub pixels: IndexedImage<N, W>,
}

impl<const N: usize, const W: usize> PixelData<N, W> {
    pub fn start_move(&mut self, cursor_start_pos: Vec2) {
        self.move_op = Some(MoveOp {
            move_start: cursor_start_pos,
            move_end: cursor_start_pos,
        });
    }

    pub fn update_move(&mut self, cursor_pos: Vec2) {
        if let Some(op) = &mut self.move_op {
            op.move_end = cursor_pos;
        }
    }

    pub fn cancel_move(&mut self) {
        self.move_op = None;
    }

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
struct UndoStack {
    undo: Vec<IndexedImage<TOTAL_PIXELS, EDITOR_SIZE>>,
    redo: Vec<IndexedImage<TOTAL_PIXELS, EDITOR_SIZE>>,
    stroke_active: bool,
}

impl UndoStack {
    fn push(&mut self, snapshot: IndexedImage<TOTAL_PIXELS, EDITOR_SIZE>) {
        if self.undo.len() >= UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(snapshot);
        self.redo.clear();
    }

    fn undo(&mut self, current: &mut IndexedImage<TOTAL_PIXELS, EDITOR_SIZE>) -> bool {
        if let Some(prev) = self.undo.pop() {
            let old = std::mem::replace(current, prev);
            self.redo.push(old);
            true
        } else {
            false
        }
    }

    fn redo(&mut self, current: &mut IndexedImage<TOTAL_PIXELS, EDITOR_SIZE>) -> bool {
        if let Some(next) = self.redo.pop() {
            let old = std::mem::replace(current, next);
            self.undo.push(old);
            true
        } else {
            false
        }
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

#[derive(Resource)]
pub struct EditorSettings {
    pub selected_color: ColorIndex,
    pub selected_palette: u8,
    pub backdrop: BackdropStyle,
    pub mirror_x: bool,
    pub show_grid: bool,
    pub layer: LayerKind,
    pub asset_name: String,
    pub show_zone: bool,
    pub show_ghost: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            selected_color: ColorIndex::Accent4,
            selected_palette: 0,
            backdrop: BackdropStyle::None,
            mirror_x: false,
            show_grid: true,
            layer: LayerKind::Head,
            asset_name: "custom".into(),
            show_zone: true,
            show_ghost: true,
        }
    }
}

impl<const N: usize, const W: usize> Index<(usize, usize)> for PixelData<N, W> {
    type Output = ColorIndex;

    fn index(&self, index: (usize, usize)) -> &Self::Output {
        self.pixels.index(index)
    }
}

impl<const N: usize, const W: usize> IndexMut<(usize, usize)> for PixelData<N, W> {
    fn index_mut(&mut self, index: (usize, usize)) -> &mut ColorIndex {
        self.pixels.index_mut(index)
    }
}

#[derive(Component)]
struct MainCamera;

#[derive(Component)]
struct GridLine;

#[derive(Component)]
struct ZoneOverlay;

#[derive(Resource, Default, PartialEq, Eq)]
struct LastOverlayState {
    layer: LayerKind,
    trim: u8,
    show_zone: bool,
    show_ghost: bool,
    initialized: bool,
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    let (screenshot_path, screenshot_mode) = (
        std::env::var("SIXTEENBIT_SCREENSHOT").ok(),
        std::env::var("SIXTEENBIT_SCREENSHOT_LAYER").unwrap_or_default(),
    );
    #[cfg(target_arch = "wasm32")]
    let (screenshot_path, screenshot_mode) = (None::<String>, String::new());

    let (initial_layer, initial_name, initial_pixels, initial_backdrop) = if screenshot_path.is_some() {
        if screenshot_mode == "composite" {
            (LayerKind::Composite, "wizard".into(), load_preset(&PRESET_WIZARD), BackdropStyle::DungeonBricks)
        } else {
            (LayerKind::Hat, "crown".into(), load_preset(&PRESET_CROWN), BackdropStyle::Spotlight)
        }
    } else {
        #[cfg(target_arch = "wasm32")]
        { (LayerKind::Composite, "wizard".into(), load_preset(&PRESET_WIZARD), BackdropStyle::DungeonBricks) }
        #[cfg(not(target_arch = "wasm32"))]
        { (LayerKind::Head, "custom".into(), IndexedImage::<TOTAL_PIXELS, EDITOR_SIZE>::new(), BackdropStyle::None) }
    };
    let initial_trim = initial_layer.default_trim();

    let mut app = App::new();
    #[cfg(not(target_arch = "wasm32"))]
    app.insert_resource(AutoScreenshot {
        path: screenshot_path,
        frames_waited: 0,
        requested: false,
    });
    app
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
                        #[cfg(target_arch = "wasm32")]
                        canvas: Some("#sixteenbit-studio-canvas".into()),
                        #[cfg(target_arch = "wasm32")]
                        fit_canvas_to_parent: true,
                        #[cfg(target_arch = "wasm32")]
                        prevent_default_event_handling: true,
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
        .init_resource::<UndoStack>()
        .init_resource::<LastOverlayState>()
        .insert_resource(EditorSettings {
            backdrop: initial_backdrop,
            layer: initial_layer,
            asset_name: initial_name,
            ..default()
        })
        .insert_resource(CursorType::Pencil(ColorIndex::Accent4))
        .insert_resource(PixelData {
            pixels: initial_pixels,
            ..default()
        })
        .add_systems(Startup, (apply_theme_system, init_picture_render, setup_system, setup_grid))
        .add_systems(
            Update,
            (
                update_camera_transform_system,
                ui_controls_system,
                keyboard_shortcuts_system,
                sync_grid_visibility,
                sync_zone_overlay,
                cursor_system,
                update_pen_color,
                input_system.after(cursor_system),
                update_pixels.after(input_system),
            ),
        )
        .add_plugins(EncoderPlugin)
        .insert_resource(RLEncoderSettings {
            vertical_trim: initial_trim,
        });
    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(Update, auto_screenshot_system.after(update_pixels));
    #[cfg(target_arch = "wasm32")]
    app.add_systems(Update, web_bridge_system.before(update_pixels));
    app.run();
}

#[cfg(target_arch = "wasm32")]
struct PendingWebHero {
    bytes: Vec<u8>,
    palette_id: u8,
    backdrop_id: u8,
    trim: u8,
}

#[cfg(target_arch = "wasm32")]
static mut WEB_BUF: [u8; 512] = [0; 512];
#[cfg(target_arch = "wasm32")]
static PENDING_WEB_HERO: std::sync::Mutex<Option<PendingWebHero>> = std::sync::Mutex::new(None);

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn sb_web_buf_ptr() -> *mut u8 {
    core::ptr::addr_of_mut!(WEB_BUF) as *mut u8
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn sb_load_hero(len: usize, palette_id: u8, backdrop_id: u8, trim: u8) {
    if len == 0 || len > 512 {
        return;
    }
    let bytes = unsafe {
        core::slice::from_raw_parts(core::ptr::addr_of!(WEB_BUF) as *const u8, len).to_vec()
    };
    if let Ok(mut slot) = PENDING_WEB_HERO.lock() {
        *slot = Some(PendingWebHero {
            bytes,
            palette_id,
            backdrop_id,
            trim,
        });
    }
}

#[cfg(target_arch = "wasm32")]
fn web_bridge_system(
    mut settings: ResMut<EditorSettings>,
    mut rle_settings: ResMut<RLEncoderSettings>,
    mut submission: ResMut<RLEncodedStringSubmission>,
) {
    let pending = PENDING_WEB_HERO.lock().ok().and_then(|mut s| s.take());
    let Some(hero) = pending else {
        return;
    };
    settings.selected_palette = hero.palette_id.min((PaletteCollection::<u8>::COUNT - 1) as u8);
    settings.backdrop = match hero.backdrop_id {
        1 => BackdropStyle::Gradient,
        2 => BackdropStyle::Spotlight,
        3 => BackdropStyle::DungeonBricks,
        4 => BackdropStyle::Horizon,
        _ => BackdropStyle::None,
    };
    settings.layer = LayerKind::Composite;
    rle_settings.vertical_trim = hero.trim.min(EDITOR_SIZE as u8);
    submission.0 = Some(hex::encode(hero.bytes));
}

fn keyboard_shortcuts_system(
    keys: Res<Input<KeyCode>>,
    mut cursor_type: ResMut<CursorType>,
    mut settings: ResMut<EditorSettings>,
    mut pixels: ResMut<PixelData<TOTAL_PIXELS, EDITOR_SIZE>>,
    mut history: ResMut<UndoStack>,
    mut egui: EguiContexts,
) {
    if egui.ctx_mut().wants_keyboard_input() {
        return;
    }

    let cmd = keys.pressed(KeyCode::SuperLeft)
        || keys.pressed(KeyCode::SuperRight)
        || keys.pressed(KeyCode::ControlLeft)
        || keys.pressed(KeyCode::ControlRight);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

    if cmd && keys.just_pressed(KeyCode::Z) {
        if shift {
            history.redo(&mut pixels.pixels);
        } else {
            history.undo(&mut pixels.pixels);
        }
        return;
    }
    if cmd && keys.just_pressed(KeyCode::Y) {
        history.redo(&mut pixels.pixels);
        return;
    }

    if keys.just_pressed(KeyCode::B) {
        *cursor_type = CursorType::Pencil(settings.selected_color);
    } else if keys.just_pressed(KeyCode::G) {
        *cursor_type = CursorType::FillBucket(settings.selected_color);
    } else if keys.just_pressed(KeyCode::E) {
        *cursor_type = CursorType::Eraser;
    } else if keys.just_pressed(KeyCode::V) {
        *cursor_type = CursorType::Move;
    } else if keys.just_pressed(KeyCode::M) {
        settings.mirror_x = !settings.mirror_x;
    } else if keys.just_pressed(KeyCode::H) {
        settings.show_grid = !settings.show_grid;
    } else if keys.just_pressed(KeyCode::U) {
        settings.show_zone = !settings.show_zone;
    } else if keys.just_pressed(KeyCode::O) {
        settings.show_ghost = !settings.show_ghost;
    }

    let color_keys = [
        (KeyCode::Key0, ColorIndex::Empty),
        (KeyCode::Key1, ColorIndex::Dark),
        (KeyCode::Key2, ColorIndex::Bright),
        (KeyCode::Key3, ColorIndex::Skin),
        (KeyCode::Key4, ColorIndex::ShirtAccent1),
        (KeyCode::Key5, ColorIndex::PantsAccent2),
        (KeyCode::Key6, ColorIndex::EyesAccent3),
        (KeyCode::Key7, ColorIndex::Accent4),
    ];
    for (kc, ci) in color_keys {
        if keys.just_pressed(kc) {
            settings.selected_color = ci;
        }
    }
}

fn input_system(
    mut pixels: ResMut<PixelData<TOTAL_PIXELS, EDITOR_SIZE>>,
    mut history: ResMut<UndoStack>,
    buttons: Res<Input<MouseButton>>,
    cursor: Res<CursorWorldCoords>,
    cursor_type: Res<CursorType>,
    settings: Res<EditorSettings>,
    mut egui: EguiContexts,
) {
    if buttons.just_released(MouseButton::Left) {
        history.stroke_active = false;
    }

    let ctx = egui.ctx_mut();
    if ctx.is_using_pointer() || ctx.is_pointer_over_area() || ctx.wants_pointer_input() {
        return;
    }

    if *cursor_type == CursorType::Move {
        if buttons.just_pressed(MouseButton::Left) {
            history.push(pixels.pixels.clone());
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
        return;
    }

    if buttons.just_pressed(MouseButton::Left) {
        if let Some((x, y)) = world_to_grid(cursor.0) {
            if let CursorType::FillBucket(p) = cursor_type.as_ref() {
                history.push(pixels.pixels.clone());
                pixels.pixels.flood_fill(x, y, *p);
                if settings.mirror_x {
                    pixels.pixels.flood_fill(EDITOR_SIZE - 1 - x, y, *p);
                }
            }
        }
    }

    if buttons.pressed(MouseButton::Left) {
        if let Some((x, y)) = world_to_grid(cursor.0) {
            let paint = match cursor_type.as_ref() {
                CursorType::Pencil(p) => Some(*p),
                CursorType::Eraser => Some(ColorIndex::Empty),
                _ => None,
            };
            if let Some(color) = paint {
                if !history.stroke_active {
                    history.push(pixels.pixels.clone());
                    history.stroke_active = true;
                }
                pixels[(x, y)] = color;
                if settings.mirror_x {
                    pixels[(EDITOR_SIZE - 1 - x, y)] = color;
                }
            }
        }
    }
}

fn update_pen_color(editor_settings: Res<EditorSettings>, mut cursor_type: ResMut<CursorType>) {
    if editor_settings.is_changed() {
        match cursor_type.as_mut() {
            CursorType::Pencil(c) => *c = editor_settings.selected_color,
            CursorType::FillBucket(c) => *c = editor_settings.selected_color,
            _ => {}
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
    style.spacing.item_spacing = egui::vec2(7.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.slider_width = 260.0;
    style.text_styles.insert(TextStyle::Body, FontId::new(12.0, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Button, FontId::new(11.5, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(11.5, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Small, FontId::new(10.5, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Heading, FontId::new(12.5, FontFamily::Monospace));
    ctx.set_style(style);
}

fn draw_mini_preview(
    ui: &mut egui::Ui,
    pixels: &PixelData<TOTAL_PIXELS, EDITOR_SIZE>,
    pal: &sixteenbit_encoding::types::Palette<u8>,
    backdrop: BackdropStyle,
) {
    let size = 96.0;
    let px = size / EDITOR_SIZE as f32;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter();

    let bg1 = Color32::from_rgb(pal.bg1.0[0], pal.bg1.0[1], pal.bg1.0[2]);
    let bg2 = Color32::from_rgb(pal.bg2.0[0], pal.bg2.0[1], pal.bg2.0[2]);
    painter.rect_filled(rect, 3.0, if backdrop == BackdropStyle::None { SB_PANEL_DEEP } else { bg1 });

    if backdrop == BackdropStyle::DungeonBricks {
        for y in 0..EDITOR_SIZE {
            let row = y / 4;
            let shift = (row % 2) * 3;
            for x in 0..EDITOR_SIZE {
                let is_mortar = (y % 4 == 0) || ((x + shift) % 6 == 0);
                if is_mortar {
                    let b_rect = egui::Rect::from_min_size(
                        egui::pos2(rect.min.x + x as f32 * px, rect.min.y + y as f32 * px),
                        egui::vec2(px + 0.35, px + 0.35),
                    );
                    painter.rect_filled(b_rect, 0.0, bg2);
                }
            }
        }
    } else if backdrop == BackdropStyle::Horizon {
        let lower = egui::Rect::from_min_max(egui::pos2(rect.min.x, rect.center().y), rect.max);
        painter.rect_filled(lower, 0.0, bg2);
    }

    for y in 0..EDITOR_SIZE {
        for x in 0..EDITOR_SIZE {
            let ci = pixels[(x, y)];
            if ci == ColorIndex::Empty {
                continue;
            }
            let c = pal[ci];
            let min = egui::pos2(rect.min.x + x as f32 * px, rect.min.y + y as f32 * px);
            let max = egui::pos2(min.x + px + 0.35, min.y + px + 0.35);
            painter.rect_filled(egui::Rect::from_min_max(min, max), 0.0, Color32::from_rgb(c.0[0], c.0[1], c.0[2]));
        }
    }
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, SB_LINE_GOLD));
}

/// Below this width the colors and the undo buttons move to a second toolbar row.
const ONE_ROW_TOOLBAR_WIDTH: f32 = 920.0;
/// Below this width the two halves of the bottom panel stack.
const TWO_COLUMN_BOTTOM_WIDTH: f32 = 900.0;

fn color_row(ui: &mut egui::Ui, set: &mut EditorSettings, palette: &PalettesData) {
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
}

fn history_and_presets(
    ui: &mut egui::Ui,
    set: &mut EditorSettings,
    rle_encoder_settings: &mut RLEncoderSettings,
    pixels: &mut PixelData<TOTAL_PIXELS, EDITOR_SIZE>,
    history: &mut UndoStack,
) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.menu_button("PRESETS", |ui| {
            if ui.button("Crown (Hat)").clicked() {
                history.push(pixels.pixels.clone());
                pixels.pixels = load_preset(&PRESET_CROWN);
                set.layer = LayerKind::Hat;
                set.asset_name = "crown".into();
                rle_encoder_settings.vertical_trim = LayerKind::Hat.default_trim();
                set.backdrop = BackdropStyle::Spotlight;
                ui.close_menu();
            }
            if ui.button("Wizard (Full)").clicked() {
                history.push(pixels.pixels.clone());
                pixels.pixels = load_preset(&PRESET_WIZARD);
                set.layer = LayerKind::Composite;
                set.asset_name = "wizard".into();
                rle_encoder_settings.vertical_trim = 0;
                set.backdrop = BackdropStyle::DungeonBricks;
                ui.close_menu();
            }
            if ui.button("Classic Imp (Full)").clicked() {
                history.push(pixels.pixels.clone());
                pixels.pixels = load_preset(&PRESET_IMP);
                set.layer = LayerKind::Composite;
                set.asset_name = "classic_imp".into();
                rle_encoder_settings.vertical_trim = 0;
                set.backdrop = BackdropStyle::Gradient;
                ui.close_menu();
            }
            if ui.button("Knight (Full)").clicked() {
                history.push(pixels.pixels.clone());
                pixels.pixels = load_preset(&PRESET_KNIGHT);
                set.layer = LayerKind::Composite;
                set.asset_name = "knight".into();
                rle_encoder_settings.vertical_trim = 0;
                set.backdrop = BackdropStyle::Spotlight;
                ui.close_menu();
            }
        });
        let redo_btn = egui::Button::new("REDO").min_size(egui::vec2(52.0, 24.0));
        if ui
            .add_enabled(!history.redo.is_empty(), redo_btn)
            .on_hover_text("Redo (Cmd/Ctrl+Shift+Z)")
            .clicked()
        {
            history.redo(&mut pixels.pixels);
        }
        let undo_btn = egui::Button::new("UNDO").min_size(egui::vec2(52.0, 24.0));
        if ui
            .add_enabled(!history.undo.is_empty(), undo_btn)
            .on_hover_text("Undo (Cmd/Ctrl+Z)")
            .clicked()
        {
            history.undo(&mut pixels.pixels);
        }
    });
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
    rle_decode_status: Res<RLEDecodeStatus>,
    rle_encoded_bytes: Res<RLEncodedBytes>,
    mut pixels: ResMut<PixelData<TOTAL_PIXELS, EDITOR_SIZE>>,
    mut history: ResMut<UndoStack>,
    palette: Res<PalettesData>,
    mut input_rle_string: Local<String>,
) {
    let ctx = contexts.ctx_mut();
    let two_rows = ctx.screen_rect().width() < ONE_ROW_TOOLBAR_WIDTH;

    occupied_screen_space.top = egui::TopBottomPanel::top("top_panel")
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(SB_PANEL)
                .stroke(Stroke::new(1.0, SB_LINE_GOLD))
                .inner_margin(egui::Margin::symmetric(14.0, 8.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                draw_coin_logo(ui, 26.0);
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label(RichText::new("SIXTEEN").size(15.0).strong().color(SB_IVORY));
                ui.label(RichText::new("BIT").size(15.0).strong().color(SB_GOLD));
                ui.spacing_mut().item_spacing.x = 7.0;
                ui.add_space(4.0);
                ui.label(RichText::new("STUDIO").size(10.0).strong().color(SB_EMERALD));

                ui.add_space(8.0);
                ui.separator();

                let set = editor_settings.as_mut();
                tool_selector(ui, &mut cursor_type, &set.selected_color);
                if !two_rows {
                    ui.separator();
                    color_row(ui, set, &palette);
                    history_and_presets(ui, set, &mut rle_encoder_settings, &mut pixels, &mut history);
                }
            });
            if two_rows {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    let set = editor_settings.as_mut();
                    color_row(ui, set, &palette);
                    history_and_presets(ui, set, &mut rle_encoder_settings, &mut pixels, &mut history);
                });
            }
        })
        .response
        .rect
        .height();

    occupied_screen_space.bottom = egui::TopBottomPanel::bottom("bottom_panel")
        .resizable(false)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(SB_PANEL)
                .stroke(Stroke::new(1.0, SB_LINE_GOLD))
                .inner_margin(egui::Margin::symmetric(14.0, 9.0)),
        )
        .show(ctx, |ui| {
            let encoder = |ui: &mut egui::Ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("MIRROR-RLE V3").size(11.0).strong().color(SB_GOLD));
                    if !rle_encoded_bytes.0.bytes.is_empty() {
                        let is_sym = rle_encoded_bytes.0.is_symmetric();
                        let badge = if is_sym { "SYM" } else { "ASYM" };
                        let badge_color = if is_sym { SB_EMERALD } else { SB_GOLD };
                        egui::Frame::none()
                            .fill(SB_PANEL_DEEP)
                            .stroke(Stroke::new(1.0, badge_color))
                            .rounding(Rounding::same(2.0))
                            .inner_margin(egui::Margin::symmetric(6.0, 1.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new(badge).size(10.0).strong().color(badge_color));
                            });
                        let byte_len = rle_encoded_bytes.0.byte_len();
                        let saved = ((256.0 - byte_len as f32) / 256.0 * 100.0).round() as i32;
                        ui.label(
                            RichText::new(format!(
                                "x={} w={} {}B ({saved}% saved)",
                                rle_encoded_bytes.0.header_offset,
                                rle_encoded_bytes.0.real_width(),
                                byte_len,
                            ))
                            .size(11.0)
                            .color(SB_IVORY_MUTED),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    let vt = ui.label(RichText::new("Trim").size(11.0).color(SB_IVORY_MUTED)).id;
                    if ui
                        .add(
                            Slider::new(
                                &mut rle_encoder_settings.bypass_change_detection().vertical_trim,
                                0..=(EDITOR_SIZE as u8 - 1),
                            )
                            .show_value(true),
                        )
                        .labelled_by(vt)
                        .changed()
                    {
                        rle_encoder_settings.set_changed();
                    }
                    if ui.button("Auto").on_hover_text("Trim to topmost opaque row").clicked() {
                        rle_encoder_settings.vertical_trim = auto_trim_row(&pixels.pixels);
                    }
                });
            };

            let decoder = |ui: &mut egui::Ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("HEX DECODER").size(11.0).strong().color(SB_EMERALD));
                    if !rle_decode_status.message.is_empty() {
                        let c = if rle_decode_status.is_error { SB_CRIMSON } else { SB_EMERALD };
                        ui.label(RichText::new(&rle_decode_status.message).size(10.5).color(c));
                    }
                });
                ui.horizontal(|ui| {
                    let input_w = (ui.available_width() - 64.0).max(120.0);
                    ui.add(
                        TextEdit::singleline(input_rle_string.deref_mut())
                            .hint_text("Paste Mirror-RLE v3 hex...")
                            .desired_width(input_w),
                    );
                    let apply_btn = egui::Button::new(RichText::new("Apply").strong().color(SB_VOID))
                        .fill(SB_GOLD)
                        .stroke(Stroke::new(1.0, SB_GOLD))
                        .rounding(Rounding::same(3.0));
                    if ui.add_sized([56.0, 22.0], apply_btn).clicked() {
                        history.push(pixels.pixels.clone());
                        rle_encoded_string_submit.0 = Some(input_rle_string.clone());
                    }
                });
            };

            if ui.available_width() < TWO_COLUMN_BOTTOM_WIDTH {
                ui.vertical(encoder);
                ui.add_space(4.0);
                ui.vertical(decoder);
            } else {
                ui.columns(2, |cols| {
                    cols[0].vertical(encoder);
                    cols[1].vertical(decoder);
                });
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("HEX ({}B)", rle_encoded_bytes.0.bytes.len()))
                        .size(11.0)
                        .strong()
                        .color(SB_IVORY_MUTED),
                );
                if ui.button("Copy Hex").on_hover_text("Copy Mirror-RLE v3 hex").clicked() {
                    ui.output_mut(|out| out.copied_text = rle_encoded_string.0.clone());
                }
                if ui
                    .button("Export [asset]")
                    .on_hover_text("Copy [asset] block")
                    .clicked()
                {
                    let is_sym = rle_encoded_bytes.0.is_symmetric();
                    let trim = rle_encoder_settings.vertical_trim;
                    let export_name = sanitized_asset_name(editor_settings.layer, &editor_settings.asset_name);
                    let layer_slug = editor_settings.layer.slug();
                    let mut block = format!(
                        "[asset]\nname: {export_name}\nlayer: {layer_slug}\ntrim: {trim}\nsymmetric: {is_sym}\nnotes: Mirror-RLE v3 ({}B): {}\n",
                        rle_encoded_bytes.0.byte_len(),
                        rle_encoded_string.0
                    );
                    for row in pixels.pixels.to_ascii() {
                        block.push_str(&row);
                        block.push('\n');
                    }
                    ui.output_mut(|out| out.copied_text = block);
                }
                ui.add(TextEdit::singleline(&mut rle_encoded_string.0.as_str()).desired_width(f32::INFINITY));
            });
        })
        .response
        .rect
        .height();

    occupied_screen_space.left = egui::SidePanel::left("left_panel")
        .resizable(true)
        .default_width(226.0)
        .min_width(204.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(SB_PANEL)
                .stroke(Stroke::new(1.0, SB_LINE_GOLD))
                .inner_margin(egui::Margin::symmetric(12.0, 9.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new("LAYER").size(11.0).strong().color(SB_EMERALD));
            ui.add_space(4.0);
            let cell_w = (ui.available_width() - 10.0) / 3.0;
            for chunk in LayerKind::ALL.chunks(3) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for &lk in chunk {
                        let active = editor_settings.layer == lk;
                        let btn = egui::Button::new(
                            RichText::new(lk.label())
                                .size(11.0)
                                .strong()
                                .color(if active { SB_VOID } else { SB_IVORY }),
                        )
                        .fill(if active { SB_EMERALD } else { SB_PANEL_HI })
                        .stroke(Stroke::new(1.0, if active { SB_EMERALD } else { SB_LINE_SOFT }));
                        if ui.add_sized([cell_w, 24.0], btn).clicked() {
                            editor_settings.layer = lk;
                            rle_encoder_settings.vertical_trim = if lk == LayerKind::Item {
                                auto_trim_row(&pixels.pixels).max(1)
                            } else {
                                lk.default_trim()
                            };
                        }
                    }
                });
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Name").size(10.5).color(SB_IVORY_MUTED));
                ui.add(
                    TextEdit::singleline(&mut editor_settings.asset_name)
                        .hint_text("name")
                        .desired_width(ui.available_width()),
                );
            });
            let preview_id = sanitized_asset_name(editor_settings.layer, &editor_settings.asset_name);
            ui.label(RichText::new(format!("-> {preview_id}")).size(10.0).color(SB_IVORY_MUTED));

            ui.add_space(3.0);
            ui.separator();
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("PALETTE").size(11.0).strong().color(SB_GOLD));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("Export").size(10.0)).small())
                        .on_hover_text("Copy [palette] block")
                        .clicked()
                    {
                        let p = &palette.0[editor_settings.selected_palette];
                        let hex = |c: ::image::Rgb<u8>| {
                            format!("#{:02x}{:02x}{:02x}", c.0[0], c.0[1], c.0[2])
                        };
                        let block = format!(
                            "[palette]\nid: {}\nname: {}\n#: {}\nW: {}\nS: {}\nC: {}\nP: {}\nE: {}\nA: {}\nBG1: {}\nBG2: {}\n",
                            editor_settings.selected_palette,
                            p.name,
                            hex(p[ColorIndex::Dark]),
                            hex(p[ColorIndex::Bright]),
                            hex(p[ColorIndex::Skin]),
                            hex(p[ColorIndex::ShirtAccent1]),
                            hex(p[ColorIndex::PantsAccent2]),
                            hex(p[ColorIndex::EyesAccent3]),
                            hex(p[ColorIndex::Accent4]),
                            hex(p.bg1),
                            hex(p.bg2),
                        );
                        ui.output_mut(|out| out.copied_text = block);
                    }
                });
            });
            ui.add_space(2.0);
            let cur_idx = editor_settings.selected_palette as usize;
            let cur_pal = &palette.0[editor_settings.selected_palette];
            egui::ComboBox::from_id_source("palette_selector")
                .width(ui.available_width())
                .selected_text(format!("P{cur_idx}: {}", cur_pal.name))
                .show_ui(ui, |ui| {
                    for i in 0..PaletteCollection::<u8>::COUNT as u8 {
                        let p = &palette.0[i];
                        ui.selectable_value(&mut editor_settings.selected_palette, i, format!("P{i}: {}", p.name));
                    }
                });

            ui.add_space(6.0);
            let pal = &palette.0[editor_settings.selected_palette];
            // Fit all 7 palette colors on one single crisp row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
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
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                    ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(c.0[0], c.0[1], c.0[2]));
                    let stroke = if editor_settings.selected_color == ci {
                        Stroke::new(2.0, SB_IVORY)
                    } else {
                        Stroke::new(1.0, SB_LINE_SOFT)
                    };
                    ui.painter().rect_stroke(rect, 2.0, stroke);
                    if resp
                        .on_hover_text(format!("{}: #{:02x}{:02x}{:02x}", slot_label(ci), c.0[0], c.0[1], c.0[2]))
                        .clicked()
                    {
                        editor_settings.selected_color = ci;
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("BG").size(10.5).color(SB_IVORY_MUTED));
                for c in [pal.bg1, pal.bg2] {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(26.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(c.0[0], c.0[1], c.0[2]));
                    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, SB_LINE_SOFT));
                    resp.on_hover_text(format!("#{:02x}{:02x}{:02x}", c.0[0], c.0[1], c.0[2]));
                }
            });

            ui.add_space(3.0);
            ui.separator();
            ui.add_space(3.0);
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

            ui.add_space(3.0);
            ui.separator();
            ui.add_space(3.0);
            ui.label(RichText::new("DRAW OPTIONS").size(11.0).strong().color(SB_GOLD));
            ui.add_space(4.0);
            let mirror_label = if editor_settings.mirror_x { "Mirror X: ON" } else { "Mirror X: OFF" };
            let mirror_btn = egui::Button::new(
                RichText::new(mirror_label)
                    .strong()
                    .color(if editor_settings.mirror_x { SB_VOID } else { SB_IVORY }),
            )
            .fill(if editor_settings.mirror_x { SB_EMERALD } else { SB_PANEL_HI })
            .stroke(Stroke::new(1.0, if editor_settings.mirror_x { SB_EMERALD } else { SB_LINE_SOFT }));
            if ui.add_sized([ui.available_width(), 26.0], mirror_btn).on_hover_text("Shortcut: M").clicked() {
                editor_settings.mirror_x = !editor_settings.mirror_x;
            }
            ui.checkbox(&mut editor_settings.show_grid, "Show Pixel Grid (H)");
            ui.checkbox(&mut editor_settings.show_zone, "Show Layer Zone (U)");
            ui.checkbox(&mut editor_settings.show_ghost, "Show Ghost (O)");

            ui.add_space(3.0);
            ui.separator();
            ui.add_space(3.0);
            ui.label(RichText::new("SAMPLES").size(11.0).strong().color(SB_GOLD));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let third_w = (ui.available_width() - 10.0) / 3.0;
                for (lbl, preset, layer, slug, bg) in [
                    ("Crown", &PRESET_CROWN, LayerKind::Hat, "crown", BackdropStyle::Spotlight),
                    ("Wizard", &PRESET_WIZARD, LayerKind::Composite, "wizard", BackdropStyle::DungeonBricks),
                    ("Imp", &PRESET_IMP, LayerKind::Composite, "classic_imp", BackdropStyle::Gradient),
                ] {
                    if ui.add_sized([third_w, 24.0], egui::Button::new(RichText::new(lbl).size(11.0))).clicked() {
                        history.push(pixels.pixels.clone());
                        pixels.pixels = load_preset(preset);
                        editor_settings.layer = layer;
                        editor_settings.asset_name = slug.into();
                        rle_encoder_settings.vertical_trim = layer.default_trim();
                        editor_settings.backdrop = bg;
                    }
                }
            });

            ui.add_space(3.0);
            ui.separator();
            ui.add_space(3.0);
            ui.label(RichText::new("SHORTCUTS").size(10.5).strong().color(SB_IVORY_MUTED));
            ui.label(RichText::new("B Pencil  G Fill  E Eraser").size(10.0).color(SB_IVORY_MUTED));
            ui.label(RichText::new("V Move 0-7 Col M Mir").size(10.0).color(SB_IVORY_MUTED));
            ui.label(RichText::new("H Grid U Zone  O Ghost").size(10.0).color(SB_IVORY_MUTED));
            ui.label(RichText::new("Undo Cmd+Z  Redo +Shift").size(10.0).color(SB_IVORY_MUTED));
            });
        })
        .response
        .rect
        .width();

    occupied_screen_space.right = egui::SidePanel::right("right_panel")
        .resizable(true)
        .default_width(226.0)
        .min_width(204.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(SB_PANEL)
                .stroke(Stroke::new(1.0, SB_LINE_GOLD))
                .inner_margin(egui::Margin::same(12.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("PREVIEW").size(11.0).strong().color(SB_EMERALD));
            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                draw_mini_preview(ui, &pixels, &palette.0[editor_settings.selected_palette], editor_settings.backdrop);
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("INSPECTOR").size(11.0).strong().color(SB_EMERALD));
            ui.add_space(4.0);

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
            let byte_len = rle_encoded_bytes.0.bytes.len();
            let pct_saved = if byte_len > 0 {
                ((256.0 - byte_len as f32) / 256.0 * 100.0).round() as i32
            } else {
                100
            };

            egui::Frame::none()
                .fill(SB_PANEL_DEEP)
                .stroke(Stroke::new(1.0, SB_LINE_SOFT))
                .rounding(Rounding::same(3.0))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    let stat = |ui: &mut egui::Ui, k: &str, v: String, col: Color32| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(k).size(10.5).color(SB_IVORY_MUTED));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(v).size(11.0).strong().color(col));
                            });
                        });
                    };
                    stat(ui, "FILLED", format!("{filled} / {TOTAL_PIXELS}"), SB_IVORY);
                    stat(ui, "TOOL", tool_name.to_string(), SB_GOLD);
                    let color_txt = if sel_ci == ColorIndex::Empty {
                        "Empty".to_string()
                    } else {
                        let rgb = sel_pal[sel_ci];
                        format!("#{:02x}{:02x}{:02x}", rgb.0[0], rgb.0[1], rgb.0[2])
                    };
                    stat(ui, "COLOR", color_txt, SB_IVORY);
                    stat(ui, "RLE SIZE", format!("{byte_len}B ({pct_saved}% saved)"), SB_EMERALD);
                    let zone = editor_settings.layer.zone();
                    let out_px = count_outside_zone(&pixels.pixels, zone);
                    stat(ui, "ZONE", format!("{}..{} x {}..{}", zone.0, zone.2, zone.1, zone.3), SB_IVORY);
                    stat(
                        ui,
                        "FIT",
                        if out_px == 0 { "In zone".into() } else { format!("{out_px} px out") },
                        if out_px == 0 { SB_EMERALD } else { SB_GOLD },
                    );
                });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("NUDGE").size(11.0).strong().color(SB_GOLD));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let q_w = (ui.available_width() - 15.0) / 4.0;
                for (lbl, dx, dy) in [("<", -1, 0), ("^", 0, -1), ("v", 0, 1), (">", 1, 0)] {
                    if ui.add_sized([q_w, 24.0], egui::Button::new(lbl)).clicked() {
                        history.push(pixels.pixels.clone());
                        pixels.pixels.shift(dx, dy);
                    }
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("TRANSFORM").size(11.0).strong().color(SB_GOLD));
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let half_w = (ui.available_width() - 6.0) / 2.0;
                if ui.add_sized([half_w, 26.0], egui::Button::new("Flip H")).clicked() {
                    history.push(pixels.pixels.clone());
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
                if ui.add_sized([half_w, 26.0], egui::Button::new("Flip V")).clicked() {
                    history.push(pixels.pixels.clone());
                    for x in 0..EDITOR_SIZE {
                        for y in 0..(EDITOR_SIZE / 2) {
                            let opp = EDITOR_SIZE - 1 - y;
                            let a = pixels[(x, y)];
                            let b = pixels[(x, opp)];
                            pixels[(x, y)] = b;
                            pixels[(x, opp)] = a;
                        }
                    }
                }
            });

            let clear_btn = egui::Button::new(RichText::new("Clear Canvas").color(SB_CRIMSON))
                .fill(SB_PANEL_DEEP)
                .stroke(Stroke::new(1.0, SB_CRIMSON))
                .rounding(Rounding::same(3.0));
            if ui.add_sized([ui.available_width(), 28.0], clear_btn).clicked() {
                history.push(pixels.pixels.clone());
                pixels.pixels = IndexedImage::<TOTAL_PIXELS, EDITOR_SIZE>::new();
            }
            });
        })
        .response
        .rect
        .width();
}

fn setup_grid(mut commands: Commands) {
    let inner_color = Color::rgba(0xfa as f32 / 255.0, 0xf3 as f32 / 255.0, 0xe0 as f32 / 255.0, 0.11);
    let border_color = Color::rgba(0xf0 as f32 / 255.0, 0xb4 as f32 / 255.0, 0x40 as f32 / 255.0, 0.55);

    for i in 0..=EDITOR_SIZE {
        let is_edge = i == 0 || i == EDITOR_SIZE;
        let color = if is_edge { border_color } else { inner_color };
        let thickness = if is_edge { GRID_WIDTH * 2.2 } else { GRID_WIDTH };

        commands.spawn((
            SpriteBundle {
                transform: Transform::from_translation(Vec3::new(0., i as f32 - EDITOR_SIZE as f32 / 2., 1.)),
                sprite: Sprite {
                    color,
                    custom_size: Some(Vec2::new(EDITOR_SIZE as f32, thickness)),
                    ..default()
                },
                ..default()
            },
            GridLine,
        ));

        commands.spawn((
            SpriteBundle {
                transform: Transform::from_translation(Vec3::new(i as f32 - EDITOR_SIZE as f32 / 2., 0., 1.)),
                sprite: Sprite {
                    color,
                    custom_size: Some(Vec2::new(thickness, EDITOR_SIZE as f32)),
                    ..default()
                },
                ..default()
            },
            GridLine,
        ));
    }
}

fn sync_grid_visibility(
    settings: Res<EditorSettings>,
    mut q: Query<&mut Visibility, With<GridLine>>,
) {
    if settings.is_changed() {
        let vis = if settings.show_grid { Visibility::Inherited } else { Visibility::Hidden };
        for mut v in &mut q {
            *v = vis;
        }
    }
}

fn sync_zone_overlay(
    mut commands: Commands,
    settings: Res<EditorSettings>,
    rle_settings: Res<RLEncoderSettings>,
    mut last: ResMut<LastOverlayState>,
    existing: Query<Entity, With<ZoneOverlay>>,
) {
    let cur = LastOverlayState {
        layer: settings.layer,
        trim: rle_settings.vertical_trim,
        show_zone: settings.show_zone,
        show_ghost: settings.show_ghost,
        initialized: true,
    };
    if *last == cur {
        return;
    }
    *last = cur;

    for e in &existing {
        commands.entity(e).despawn();
    }

    // Translucent anchor ghost silhouette so hats, eyes, bodies, and items align cleanly
    if settings.show_ghost {
        let ghost_color = Color::rgba(0xfa as f32 / 255.0, 0xf3 as f32 / 255.0, 0xe0 as f32 / 255.0, 0.14);
        let draw_ghost = |commands: &mut Commands, rows: &[&str; 16]| {
            for (y, row) in rows.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    if ch != '.' {
                        commands.spawn((
                            SpriteBundle {
                                transform: Transform::from_translation(Vec3::new(
                                    x as f32 - 7.5,
                                    7.5 - y as f32,
                                    1.1,
                                )),
                                sprite: Sprite {
                                    color: ghost_color,
                                    custom_size: Some(Vec2::splat(0.96)),
                                    ..default()
                                },
                                ..default()
                            },
                            ZoneOverlay,
                        ));
                    }
                }
            }
        };
        if settings.layer.ghost_head() {
            draw_ghost(&mut commands, &GHOST_HEAD);
        }
        if settings.layer.ghost_body() {
            draw_ghost(&mut commands, &GHOST_BODY);
        }
    }

    // Dim top rows above vertical_trim so trimmed space is unmistakable
    if rle_settings.vertical_trim > 0 {
        let h = rle_settings.vertical_trim as f32;
        commands.spawn((
            SpriteBundle {
                transform: Transform::from_translation(Vec3::new(0.0, 8.0 - h / 2.0, 1.2)),
                sprite: Sprite {
                    color: Color::rgba(0.06, 0.03, 0.09, 0.42),
                    custom_size: Some(Vec2::new(EDITOR_SIZE as f32, h)),
                    ..default()
                },
                ..default()
            },
            ZoneOverlay,
        ));
    }

    // Crisp emerald bounding box for the active component's canonical zone
    if settings.show_zone {
        let (x0, y0, x1, y1) = settings.layer.zone();
        let left = x0 as f32 - 8.0;
        let right = (x1 + 1) as f32 - 8.0;
        let top = 8.0 - y0 as f32;
        let bottom = 8.0 - (y1 + 1) as f32;
        let w = right - left;
        let h = top - bottom;
        let cx = (left + right) / 2.0;
        let cy = (top + bottom) / 2.0;
        let t = 0.09;
        let zc = Color::rgba(0x39 as f32 / 255.0, 0xd9 as f32 / 255.0, 0xa9 as f32 / 255.0, 0.92);

        for (px, py, sw, sh) in [
            (cx, top, w + t, t),
            (cx, bottom, w + t, t),
            (left, cy, t, h + t),
            (right, cy, t, h + t),
        ] {
            commands.spawn((
                SpriteBundle {
                    transform: Transform::from_translation(Vec3::new(px, py, 1.5)),
                    sprite: Sprite {
                        color: zc,
                        custom_size: Some(Vec2::new(sw, sh)),
                        ..default()
                    },
                    ..default()
                },
                ZoneOverlay,
            ));
        }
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
                    min_width: EDITOR_SIZE as f32 + 2.4,
                    min_height: EDITOR_SIZE as f32 + 2.4,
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
    q_window: Query<&Window, With<PrimaryWindow>>,
    q_camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let Ok((camera, camera_transform)) = q_camera.get_single() else {
        return;
    };
    let Ok(window) = q_window.get_single() else {
        return;
    };

    let sf = window.scale_factor() as f32;
    let viewport_offset = if let Some(viewport) = &camera.viewport {
        Vec2::new(viewport.physical_position.x as f32 / sf, viewport.physical_position.y as f32 / sf)
    } else {
        Vec2::ZERO
    };

    if let Some(world_position) = window
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world(camera_transform, cursor - viewport_offset))
        .map(|ray| ray.origin.truncate())
    {
        mycoords.0 = world_position;
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource)]
struct AutoScreenshot {
    path: Option<String>,
    frames_waited: u32,
    requested: bool,
}

#[cfg(not(target_arch = "wasm32"))]
fn auto_screenshot_system(
    mut state: ResMut<AutoScreenshot>,
    main_window: Query<Entity, With<PrimaryWindow>>,
    mut screenshot_manager: ResMut<ScreenshotManager>,
    mut exit: EventWriter<AppExit>,
) {
    let Some(path) = state.path.clone() else {
        return;
    };
    state.frames_waited += 1;
    if !state.requested && state.frames_waited >= 20 {
        if let Ok(win) = main_window.get_single() {
            if let Err(e) = screenshot_manager.save_screenshot_to_disk(win, &path) {
                error!("Screenshot failed: {e}");
                exit.send(AppExit);
            }
            state.requested = true;
        }
    } else if state.requested {
        let ready = std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false);
        if (ready && state.frames_waited >= 35) || state.frames_waited >= 180 {
            exit.send(AppExit);
        }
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
    if window.width() <= 0. || window.height() <= 0. {
        return;
    }

    // Convert egui logical panel sizes into Bevy physical viewport pixels (fixes Retina HiDPI)
    let sf = window.scale_factor() as f32;
    let phys_x = ((occupied_screen_space.left.max(0.0) * sf).round() as u32).min(window.physical_width());
    let phys_y = ((occupied_screen_space.top.max(0.0) * sf).round() as u32).min(window.physical_height());
    let max_w = window.physical_width().saturating_sub(phys_x);
    let max_h = window.physical_height().saturating_sub(phys_y);

    let avail_w = ((window.width() - (occupied_screen_space.left + occupied_screen_space.right)).max(0.0) * sf)
        .round() as u32;
    let avail_h = ((window.height() - (occupied_screen_space.top + occupied_screen_space.bottom)).max(0.0) * sf)
        .round() as u32;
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
