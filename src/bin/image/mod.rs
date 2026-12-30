use bevy::{prelude::*, render::render_resource::{TextureDimension, Extent3d, TextureFormat}};
use image::{ImageBuffer, Pixel, RgbaImage, Rgba};
use sixteenbit_encoding::types::{ColorIndex, Palette};
use crate::{EDITOR_SIZE, TOTAL_PIXELS, PixelData, PalettesData, EditorSettings, BackdropStyle};

pub mod encoder;

/// multiplier value defining how many sub pixels each of
///  our real pixels will have on the screen rendered version
const EXTRA_DISPLAY_PIXELS_MUL: usize = 6;

/// mask applied to visualize pixels that will be removed from encoding
const CROSS_GRAPHIC: [[bool;6];6] = [
    [true,false,false,false,false,true],
    [false,true,false,false,true,false],
    [false,false,true,true,false,false],
    [false,false,true,true,false,false],
    [false,true,false,false,true,false],
    [true,false,false,false,false,true],
];

// handles drawing of the canvas when we edit it

#[derive(Resource)]
pub struct CanvasImage(RgbaImage, Handle<Image>);

/// System to initialize our canvas graphic
pub fn init_picture_render(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
) {
    let img = ImageBuffer::from_pixel(
        (EDITOR_SIZE * EXTRA_DISPLAY_PIXELS_MUL) as u32,
       (EDITOR_SIZE * EXTRA_DISPLAY_PIXELS_MUL) as u32,
       image::Rgba([0,0,0,0])
   );

   let size = Extent3d {
        width: (EDITOR_SIZE * EXTRA_DISPLAY_PIXELS_MUL) as u32,
        height: (EDITOR_SIZE * EXTRA_DISPLAY_PIXELS_MUL) as u32,
        ..default()
    };

   let bevy_img = Image::new(
        size,
        TextureDimension::D2,
        img.to_vec(),
        TextureFormat::Rgba8UnormSrgb
    );
    // fill image with zero
    // img.resize(size);

    let canvas_handle = images.add(bevy_img);

    commands.spawn(SpriteBundle {
        sprite: Sprite {
            custom_size: Some((
                EDITOR_SIZE as f32,
                EDITOR_SIZE as f32
            ).into()),
            ..default()
        },
        transform: Transform::from_translation(Vec3::ZERO),
        texture: canvas_handle.clone(),
        ..default()
    });

    commands.insert_resource(CanvasImage(
        img,
        canvas_handle
    ));
}

fn lerp_rgb(a: image::Rgb<u8>, b: image::Rgb<u8>, t: f32) -> Rgba<u8> {
    let t = t.clamp(0.0, 1.0);
    let ch = |u: u8, v: u8| -> u8 { ((u as f32) + ((v as f32) - (u as f32)) * t).round() as u8 };
    Rgba([ch(a.0[0], b.0[0]), ch(a.0[1], b.0[1]), ch(a.0[2], b.0[2]), 255])
}

fn sample_backdrop(style: BackdropStyle, pal: &Palette<u8>, x: usize, y: usize) -> Rgba<u8> {
    let max_px = (EDITOR_SIZE - 1) as f32;
    match style {
        BackdropStyle::None => Rgba([0, 0, 0, 0]),
        BackdropStyle::Gradient => lerp_rgb(pal.bg1, pal.bg2, y as f32 / max_px),
        BackdropStyle::Spotlight => {
            let cx = EDITOR_SIZE as f32 / 2.0 - 0.5;
            let dx = (x as f32 - cx) / (EDITOR_SIZE as f32 * 0.65);
            let dy = (y as f32 - cx) / (EDITOR_SIZE as f32 * 0.65);
            let dist = (dx * dx + dy * dy).sqrt().min(1.0);
            lerp_rgb(pal.bg2, pal.bg1, dist)
        }
        BackdropStyle::DungeonBricks => {
            // Match SixteenbitArt.sol ashlar brick pattern (6x8 tile, mortar at y=0/4, x=0/3).
            let ty = y % 8;
            let tx = x % 6;
            let is_mortar = ty == 0 || ty == 4 || (ty < 4 && tx == 0) || (ty >= 4 && tx == 3);
            if is_mortar {
                Rgba([pal.bg2.0[0], pal.bg2.0[1], pal.bg2.0[2], 255])
            } else {
                Rgba([pal.bg1.0[0], pal.bg1.0[1], pal.bg1.0[2], 255])
            }
        }
        BackdropStyle::Horizon => {
            let col = if y < 12 { pal.bg1 } else { pal.bg2 };
            Rgba([col.0[0], col.0[1], col.0[2], 255])
        }
    }
}

/// Re-draws the canvas view when pixels, palette, or backdrop settings change
pub fn update_pixels(
    new_pixels: Res<PixelData<TOTAL_PIXELS,EDITOR_SIZE>>,
    palette: Res<PalettesData>,
    settings: Res<EditorSettings>,
    mut buffer: ResMut<CanvasImage>,
    mut images: ResMut<Assets<Image>>,
) {
    let v_trim = new_pixels.pixels.vertical_trim;

    if new_pixels.is_changed() || settings.is_changed() || palette.is_changed() {
        let pal = &palette.0[settings.selected_palette];
        for (x,y,p) in buffer.0.enumerate_pixels_mut() {

            let scale = EXTRA_DISPLAY_PIXELS_MUL as f32;

            let (offset_x, offset_y) = match &new_pixels.move_op {
                Some(mv_op) => {
                    let delta = (mv_op.move_end - mv_op.move_start) * scale;
                    (
                        (delta.x),
                        (-delta.y),
                    )
                },
                _=> {
                    (0.,0.)
                }
            };
            
            let sample_x = ((x as f32) - offset_x) / scale;
            let sample_y = ((y as f32) - offset_y) / scale;

            let color = if
            sample_x >= EDITOR_SIZE as f32
            || sample_x < 0.
            || sample_y >= EDITOR_SIZE as f32
            || sample_y < 0.
            {
                ColorIndex::Empty
            } else {
                // info!("Getting color from {sample_x} {sample_y}");
                new_pixels[(sample_x as usize, sample_y as usize)]
            };

            // draw X over trimmed pixels
            let trimmed: Rgba<u8> =                     
            if (((y as f32) / scale) as u32) < (v_trim as u32) {
                if CROSS_GRAPHIC[y as usize % 6][x as usize % 6] {
                    [255,0,0,180].into()
                } else {
                    [50,50,100,100].into()
                }
            } else {
                Rgba([0,0,0,0])
            };

            // get RGB Value for pixel color or backdrop style for empty pixels
            let mut pixel = match color {
                ColorIndex::Empty => {
                    let gx = (x as usize / EXTRA_DISPLAY_PIXELS_MUL).min(EDITOR_SIZE - 1);
                    let gy = (y as usize / EXTRA_DISPLAY_PIXELS_MUL).min(EDITOR_SIZE - 1);
                    sample_backdrop(settings.backdrop, pal, gx, gy)
                },
                color => pal[color].to_rgba(),
            };

            // blend our trim indicator with the original pixel color
            pixel.blend(&trimmed);

            // apply the pixel to the output texture
            *p = pixel;
        }
        // push changes to bevy texture
        if let Some(img) = images.get_mut(&buffer.1) {
            img.data = buffer.0.to_vec()
        }
    }
}