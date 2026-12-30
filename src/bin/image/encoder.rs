use bevy::prelude::*;
use crate::{TOTAL_PIXELS, EDITOR_SIZE, PixelData};
use sixteenbit_encoding::encodings::{OneByteRle, rle_on_indexed};

pub struct EncoderPlugin;

impl Plugin for EncoderPlugin {
    fn build(&self, app: &mut App) {
        // add things to your app here
        app
        .init_resource::<RLEncodedBytes>()
        .init_resource::<RLEncodedString>()
        .init_resource::<RLEncoderSettings>()
        .init_resource::<RLEncodedStringSubmission>()
        .init_resource::<RLEDecodeStatus>()
        .add_systems(Update,
            (
            update_encoding,
            update_rle_input,
            )
        );
    }
}

#[derive(Resource, Default)]
pub struct RLEncoderSettings {
    /// defines how many rows to trim off the top of the image before encoding.
    /// Useful for drawing in place assets that we know will always have a fixed offset
    /// Ex. Pants
    pub vertical_trim: u8,
}

/// The most recently generated encoding of the canvas,
/// stored as a raw byte vec
#[derive(Resource, Default)]
pub struct RLEncodedBytes(pub OneByteRle);

/// When this is set, we decode the RLE bytes from the string
/// and then we apply them to the current canvas.
#[derive(Resource, Default)]
pub struct RLEncodedStringSubmission(pub Option<String>);

#[derive(Resource, Default)]
pub struct RLEDecodeStatus {
    pub message: String,
    pub is_error: bool,
}

/// The most recently generated encoding of the canvas,
/// displayed as a hex string.
#[derive(Resource, Default)]
pub struct RLEncodedString(pub String);

/// Encodes the canvas view with RLE when pixels change
pub fn update_encoding(
    mut new_pixels: ResMut<PixelData<TOTAL_PIXELS,EDITOR_SIZE>>,
    mut encoded_bytes: ResMut<RLEncodedBytes>,
    mut encoded_string: ResMut<RLEncodedString>,
    rle_encoder_settings: Res<RLEncoderSettings>,
) {
    if new_pixels.is_changed()
    || rle_encoder_settings.is_changed()
    {
        // apply the trim value only when changed to avoid dirtying new_pixels twice
        if new_pixels.pixels.vertical_trim != rle_encoder_settings.vertical_trim {
            new_pixels.pixels.vertical_trim = rle_encoder_settings.vertical_trim;
        }
        // encode new pixels
        let encoder: OneByteRle = (&new_pixels.pixels).into();

        encoded_bytes.0 = encoder;
        encoded_string.0 = hex::encode(&encoded_bytes.0.bytes);
    }
}

/// Writes pixels from RLE strings onto the canvas when RLEncodedStringSubmission is Some
pub fn update_rle_input(
    rle_encoder_settings: Res<RLEncoderSettings>,
    new_rle: Res<RLEncodedStringSubmission>,
    mut canvas_indexed_pixels: ResMut<PixelData<TOTAL_PIXELS,EDITOR_SIZE>>,
    mut status: ResMut<RLEDecodeStatus>,
) {
    if new_rle.is_changed() {
        if let Some(hex_str) = &new_rle.0 {
            let trimmed = hex_str.trim();
            if trimmed.is_empty() {
                status.message = "Paste a hex string first".into();
                status.is_error = true;
                return;
            }
            match OneByteRle::from_hex(trimmed) {
                Ok(decoder) => {
                    let bytes_len = decoder.byte_len();
                    canvas_indexed_pixels.pixels =
                        sixteenbit_encoding::types::IndexedImage::<TOTAL_PIXELS, EDITOR_SIZE>::new();
                    rle_on_indexed(
                        &mut canvas_indexed_pixels.pixels,
                        &decoder,
                        rle_encoder_settings.vertical_trim,
                        false,
                    );
                    status.message = format!("Loaded {bytes_len}B");
                    status.is_error = false;
                },
                Err(e) => {
                    error!("RLE Decode Error: {e}");
                    status.message = format!("Invalid hex: {e}");
                    status.is_error = true;
                }
            }
        }
    }
}