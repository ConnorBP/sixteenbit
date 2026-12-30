use sixteenbit_encoding::encodings::{
    indexed_to_rle, rle_on_indexed, rle_to_indexed, OneByteRle, ProceduralMask, RunByte,
    SqOneBitError, SqOneBitMask,
};
use sixteenbit_encoding::types::{ColorIndex, IndexedImage};

const W: usize = 16;
const N: usize = W * W;

fn img(rows: [&str; W], vertical_trim: u8) -> IndexedImage<N, W> {
    IndexedImage::<N, W>::from_ascii(&rows, vertical_trim).expect("valid 16x16 ASCII art")
}

// ============================================================================
// Starter Pixel Art Collection (16x16, v2 OneByteRle)
// Legend: . Empty  # Dark  W Bright  S Skin  C Shirt  P Pants  E Eyes  A Accent
// ============================================================================

/// Original character from sixteenbit/README.md (shifted into its exact 16x16 coordinates).
const ART_CHAR_CLASSIC: [&str; W] = [
    "................", // 0
    "................", // 1
    "...#.....#......", // 2
    "...##SSS##......", // 3
    "...SWWSWWS......", // 4
    "...SWESEWS......", // 5
    "...SSSSSSS......", // 6
    "...SS###SS......", // 7
    "....CSSSC.......", // 8
    "..SCCCCCCCS.....", // 9
    "....CCCCC.......", // 10
    "....PPPPP.......", // 11
    "....P...P.......", // 12
    "....P...P.......", // 13
    "...##...##......", // 14
    "................", // 15
];

/// Base head layer (for DNA composition).
const ART_HEAD_ROUND: [&str; W] = [
    "................", // 0
    ".....#####......", // 1
    "....#SSSSS#.....", // 2
    "....SWWSWWS.....", // 3
    "....SWESEWS.....", // 4
    "....SSSSSSS.....", // 5
    "....SS###SS.....", // 6
    ".....#####......", // 7
    "................", // 8
    "................", // 9
    "................", // 10
    "................", // 11
    "................", // 12
    "................", // 13
    "................", // 14
    "................", // 15
];

/// Base body layer (authored in-place, encoded with vertical_trim = 8).
const ART_BODY_TSHIRT: [&str; W] = [
    "................", // 0
    "................", // 1
    "................", // 2
    "................", // 3
    "................", // 4
    "................", // 5
    "................", // 6
    "................", // 7
    "....CCCCCCC.....", // 8
    "..SSCCCCCCCSS...", // 9
    "....CCCCCCC.....", // 10
    "....PPPPPPP.....", // 11
    "....PP...PP.....", // 12
    "....PP...PP.....", // 13
    "...###...###....", // 14
    "................", // 15
];

/// Crown accessory layer sitting above head.
const ART_HAT_CROWN: [&str; W] = [
    "....A..A..A.....", // 0
    "....AAAAAAA.....", // 1
    "....ACAACAA.....", // 2
    "................", // 3
    "................", // 4
    "................", // 5
    "................", // 6
    "................", // 7
    "................", // 8
    "................", // 9
    "................", // 10
    "................", // 11
    "................", // 12
    "................", // 13
    "................", // 14
    "................", // 15
];

/// Right-hand sword accessory demonstrating v2 4-bit left_offset > 7 (left_offset = 12).
const ART_ITEM_SWORD_RIGHT: [&str; W] = [
    "................", // 0
    "................", // 1
    ".............W..", // 2
    ".............W..", // 3
    ".............W..", // 4
    ".............W..", // 5
    ".............W..", // 6
    ".............W..", // 7
    "............AAA.", // 8
    ".............#..", // 9
    ".............#..", // 10
    ".............A..", // 11
    "................", // 12
    "................", // 13
    "................", // 14
    "................", // 15
];

/// Cool glasses/visor layer (vertical_trim = 3).
const ART_VISOR_SUNGLASSES: [&str; W] = [
    "................", // 0
    "................", // 1
    "................", // 2
    "....###.###.....", // 3
    "....#E#.#E#.....", // 4
    "....#######.....", // 5
    "................", // 6
    "................", // 7
    "................", // 8
    "................", // 9
    "................", // 10
    "................", // 11
    "................", // 12
    "................", // 13
    "................", // 14
    "................", // 15
];

// ============================================================================
// Mirror-RLE v3 Bijective Header & RunByte Unit Tests
// ============================================================================

#[test]
fn header_bit_packing_exhaustive() {
    let mut seen = [false; 256];
    let mut asym_count = 0usize;
    let mut sym_count = 0usize;

    for offset in 0u8..16 {
        for enc_w in 0u8..16 {
            if offset + enc_w <= 15 {
                let raw = OneByteRle::encode_header_v3(false, offset, enc_w);
                assert!(!seen[raw as usize], "collision at byte 0x{raw:02x}");
                seen[raw as usize] = true;
                assert_eq!(OneByteRle::decode_header_v3(raw), (false, offset, enc_w));

                let mut rle = OneByteRle::new();
                rle.push_header(offset, enc_w);
                assert_eq!(rle.bytes, vec![raw]);
                assert!(!rle.is_symmetric());
                assert_eq!(rle.get_header(), Some((offset, enc_w)));
                assert_eq!(rle.real_width(), enc_w as usize + 1);
                asym_count += 1;
            }
            if enc_w >= 1 && offset + enc_w <= 15 {
                let raw = OneByteRle::encode_header_v3(true, offset, enc_w);
                assert!(!seen[raw as usize], "collision at byte 0x{raw:02x}");
                seen[raw as usize] = true;
                assert_eq!(OneByteRle::decode_header_v3(raw), (true, offset, enc_w));

                let mut rle = OneByteRle::new();
                rle.push_header_v3(true, offset, enc_w);
                assert_eq!(rle.bytes, vec![raw]);
                assert!(rle.is_symmetric());
                assert_eq!(rle.get_header(), Some((offset, enc_w)));
                assert_eq!(rle.real_width(), enc_w as usize + 1);
                sym_count += 1;
            }
        }
    }

    assert_eq!(asym_count, 136);
    assert_eq!(sym_count, 120);
    assert!(seen.iter().all(|&v| v), "all 256 header byte values must be covered");
}

#[test]
fn run_byte_bit_packing_exhaustive() {
    for color_id in 0u8..8 {
        let color = ColorIndex::from_u8(color_id).unwrap();
        for run_len in 1u8..=32 {
            let rb = RunByte::new(color, run_len);
            let raw = rb.get();
            let decoded = RunByte::from_byte(raw).expect("valid run byte");
            assert_eq!(decoded.color, color);
            assert_eq!(decoded.run_length, run_len);
        }
    }
}

#[test]
fn empty_canvas_encodes_to_single_header_byte() {
    let empty = IndexedImage::<N, W>::new();
    let encoded = indexed_to_rle(&empty);
    assert_eq!(encoded.bytes, vec![0x00]);
    assert_eq!(encoded.get_header(), Some((0, 0)));

    let decoded: IndexedImage<N, W> = rle_to_indexed(&encoded, 0);
    assert_eq!(decoded, empty);
}

#[test]
fn single_pixels_at_all_corners() {
    for (tx, ty) in [(0, 0), (15, 0), (0, 15), (15, 15)] {
        let mut src = IndexedImage::<N, W>::new();
        src[(tx, ty)] = ColorIndex::Accent4;

        let encoded = indexed_to_rle(&src);
        assert_eq!(encoded.get_header(), Some((tx as u8, 0)));

        let decoded: IndexedImage<N, W> = rle_to_indexed(&encoded, 0);
        assert_eq!(decoded, src, "failed round-trip for corner ({tx}, {ty})");
    }
}

#[test]
fn far_right_offset_uses_full_4bit_range() {
    let sword = img(ART_ITEM_SWORD_RIGHT, 2);
    let encoded = indexed_to_rle(&sword);
    assert_eq!(encoded.get_header(), Some((12, 2))); // left_offset=12, width=3
    assert!(encoded.is_symmetric());
    assert_eq!(encoded.real_width(), 3);

    let decoded: IndexedImage<N, W> = rle_to_indexed(&encoded, 2);
    assert_eq!(decoded, sword);
}

#[test]
fn solid_full_canvas_splits_runs_at_32() {
    let mut src = IndexedImage::<N, W>::new();
    for (_, _, p) in src.enumerate_pixels_mut() {
        *p = ColorIndex::Bright;
    }

    let encoded = indexed_to_rle(&src);
    // Symmetric full 16x16 stores left half only: 16 * 8 = 128 px / 32 = 4 runs + 1 header = 5 bytes.
    assert_eq!(encoded.bytes.len(), 5);
    assert!(encoded.is_symmetric());
    assert_eq!(encoded.get_header(), Some((0, 15)));

    let runs = encoded.runs();
    assert_eq!(runs.len(), 4);
    assert!(runs.iter().all(|r| r.color == ColorIndex::Bright && r.run_length == 32));

    let decoded: IndexedImage<N, W> = rle_to_indexed(&encoded, 0);
    assert_eq!(decoded, src);
}

#[test]
fn checkerboard_worst_case_round_trips() {
    let mut src = IndexedImage::<N, W>::new();
    for y in 0..W {
        for x in 0..W {
            src[(x, y)] = if (x + y) % 2 == 0 {
                ColorIndex::Dark
            } else {
                ColorIndex::Bright
            };
        }
    }

    let encoded = indexed_to_rle(&src);
    // 15 row-wrap boundaries have matching end/start colors on an even-width checkerboard,
    // merging into 2-pixel runs: 1 header + 256 - 15 = 242 bytes.
    assert_eq!(encoded.bytes.len(), 242);
    let decoded: IndexedImage<N, W> = rle_to_indexed(&encoded, 0);
    assert_eq!(decoded, src);
}

#[test]
fn vertical_trim_skips_top_rows_and_round_trips() {
    let body = img(ART_BODY_TSHIRT, 8);
    let encoded_trimmed = indexed_to_rle(&body);

    let mut body_no_trim = body.clone();
    body_no_trim.vertical_trim = 0;
    let encoded_untrimmed = indexed_to_rle(&body_no_trim);

    assert!(
        encoded_trimmed.byte_len() < encoded_untrimmed.byte_len(),
        "trimmed ({}B) should be smaller than untrimmed ({}B)",
        encoded_trimmed.byte_len(),
        encoded_untrimmed.byte_len()
    );

    let decoded: IndexedImage<N, W> = rle_to_indexed(&encoded_trimmed, 8);
    assert_eq!(decoded, body);
}

#[test]
fn layer_compositing_transparent_vs_overwrite() {
    let head = img(ART_HEAD_ROUND, 1);
    let body = img(ART_BODY_TSHIRT, 8);
    let visor = img(ART_VISOR_SUNGLASSES, 3);
    let crown = img(ART_HAT_CROWN, 0);
    let sword = img(ART_ITEM_SWORD_RIGHT, 2);

    let mut composite = IndexedImage::<N, W>::new();
    for (layer, trim) in [(body, 8), (head, 1), (visor.clone(), 3), (crown, 0), (sword, 2)] {
        let encoded = indexed_to_rle(&layer);
        rle_on_indexed(&mut composite, &encoded, trim, false);
    }

    // Spot check each layer survived on the composite canvas.
    assert_eq!(composite[(4, 0)], ColorIndex::Accent4); // crown
    assert_eq!(composite[(4, 3)], ColorIndex::Dark); // visor frame over head
    assert_eq!(composite[(5, 4)], ColorIndex::EyesAccent3); // visor lens
    assert_eq!(composite[(7, 8)], ColorIndex::ShirtAccent1); // body shirt
    assert_eq!(composite[(13, 2)], ColorIndex::Bright); // sword blade

    // Now overwrite mode clears pixels covered by Empty inside bounding box.
    let visor_rle = indexed_to_rle(&visor);
    rle_on_indexed(&mut composite, &visor_rle, 3, true);
    assert_eq!(composite[(7, 3)], ColorIndex::Empty); // bridge gap cleared
}

#[test]
fn hex_round_trip_and_invalid_inputs() {
    let classic = img(ART_CHAR_CLASSIC, 2);
    let encoded = indexed_to_rle(&classic);
    let hex_str = encoded.to_hex();
    let parsed = OneByteRle::from_hex(&format!("  {hex_str} \n")).expect("valid hex");
    assert_eq!(parsed, encoded);

    assert!(OneByteRle::from_hex("").is_err());
    assert!(OneByteRle::from_hex("zzzz").is_err());
    assert!(OneByteRle::new_with_bytes(vec![]).is_none());

    // Arbitrary high header byte (0xFF -> sym=true, left_offset=0, enc_w=1, real_w=2) must not panic.
    let edge = OneByteRle::new_with_bytes(vec![0xFF, 0xE5]).unwrap();
    assert_eq!(OneByteRle::decode_header_v3(0xFF), (true, 0, 1));
    let mut dst = IndexedImage::<N, W>::new();
    rle_on_indexed(&mut dst, &edge, 0, true);
    assert_eq!(dst[(0, 0)], ColorIndex::Accent4);
    assert_eq!(dst[(1, 0)], ColorIndex::Accent4);
}

#[test]
fn fantasy_art_fixture_all_51_round_trip() {
    let text = include_str!("../fixtures/fantasy_art.txt");
    let mut count = 0usize;
    let mut sym_count = 0usize;
    let mut total_bytes = 0usize;
    let mut modular_bytes = 0usize;

    let mut in_asset = false;
    let mut name = String::new();
    let mut layer = String::new();
    let mut trim = 0u8;
    let mut sym_meta: Option<bool> = None;
    let mut rows: Vec<&str> = Vec::new();

    let mut verify_asset = |name: &str, layer: &str, trim: u8, sym_meta: Option<bool>, rows: &[&str]| {
        assert_eq!(rows.len(), W, "asset {name} must have {W} rows");
        let row_arr: [&str; W] = rows.try_into().expect("16 rows");
        let src = img(row_arr, trim);
        let encoded = indexed_to_rle(&src);
        let decoded: IndexedImage<N, W> = rle_to_indexed(&encoded, trim);
        assert_eq!(decoded, src, "Mirror-RLE v3 round-trip failed for asset {name}");

        if let Some(expected_sym) = sym_meta {
            assert_eq!(
                encoded.is_symmetric(),
                expected_sym,
                "symmetry mismatch for asset {name}"
            );
        }
        if encoded.is_symmetric() {
            sym_count += 1;
        }
        total_bytes += encoded.byte_len();
        if layer != "composite" {
            modular_bytes += encoded.byte_len();
        }
        count += 1;
    };

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") || (line.starts_with('#') && line.len() != W) {
            continue;
        }
        if line == "[asset]" {
            if in_asset && !rows.is_empty() {
                verify_asset(&name, &layer, trim, sym_meta, &rows);
            }
            in_asset = true;
            name.clear();
            layer.clear();
            trim = 0;
            sym_meta = None;
            rows.clear();
            continue;
        }
        if !in_asset {
            continue;
        }
        let is_pixel_row = line.len() == W && line.bytes().all(|b| b".#WSCPEA".contains(&b));
        if is_pixel_row {
            rows.push(line);
        } else if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "name" => name = v.trim().to_string(),
                "layer" => layer = v.trim().to_string(),
                "trim" => trim = v.trim().parse().expect("valid trim"),
                "symmetric" => sym_meta = Some(v.trim().eq_ignore_ascii_case("true")),
                _ => {}
            }
        } else if let Some((k, v)) = line.split_once(':') {
            match k.trim() {
                "name" => name = v.trim().to_string(),
                "layer" => layer = v.trim().to_string(),
                "trim" => trim = v.trim().parse().expect("valid trim"),
                "symmetric" => sym_meta = Some(v.trim().eq_ignore_ascii_case("true")),
                _ => {}
            }
        }
    }
    if in_asset && !rows.is_empty() {
        verify_asset(&name, &layer, trim, sym_meta, &rows);
    }

    assert_eq!(count, 57, "expected 57 assets in fixtures/fantasy_art.txt");
    assert_eq!(sym_count, 32, "expected 32 symmetric assets");
    assert_eq!(modular_bytes, 801, "expected 801B for 49 modular layers in Mirror-RLE v3");
    assert_eq!(total_bytes, 1449, "expected 1449B total for 57 assets in Mirror-RLE v3");
}

#[test]
fn starter_art_round_trips_and_prints_stats() {
    let fixtures: [(&str, [&str; W], u8); 6] = [
        ("char_classic_untrimmed", ART_CHAR_CLASSIC, 0),
        ("char_classic_trimmed", ART_CHAR_CLASSIC, 2),
        ("head_round", ART_HEAD_ROUND, 1),
        ("body_tshirt", ART_BODY_TSHIRT, 8),
        ("hat_crown", ART_HAT_CROWN, 0),
        ("item_sword_right", ART_ITEM_SWORD_RIGHT, 2),
    ];

    for (name, rows, trim) in fixtures {
        let src = img(rows, trim);
        let rle = indexed_to_rle(&src);
        let decoded: IndexedImage<N, W> = rle_to_indexed(&rle, trim);
        assert_eq!(decoded, src, "round-trip mismatch for {name}");

        let mask = SqOneBitMask::from_indexed(&src).expect("valid 16x16 mask");
        assert_eq!(mask.bytes.len(), 32);

        println!(
            "ASSET {name}: trim={trim} header=0x{:02x} (off={}, w={}) rle_bytes={} hex={}",
            rle.bytes[0],
            rle.header_offset,
            rle.real_width(),
            rle.byte_len(),
            rle.to_hex()
        );
    }
}

#[test]
fn legacy_v1_sample_character_matches_art_classic() {
    // Original hex string from sixteenbit/README.md (v1 header: 3b off, 5b width -> 0x48 = off=2, w=9).
    let legacy_hex =
        "481220042001216221016041604160016040c060c040600166016122610280628001608660018403a403a002a003a002a002210221";
    let raw = hex::decode(legacy_hex).unwrap();
    let v1_off = (raw[0] >> 5) as u8;
    let v1_w = (raw[0] & 0x1F) as u8;
    assert_eq!((v1_off, v1_w), (2, 8));

    // Re-pack just the header into v2 (4b off, 4b width); run bytes are identical!
    let mut v2_bytes = raw.clone();
    v2_bytes[0] = (v1_off << 4) | v1_w;
    let v2 = OneByteRle::new_with_bytes(v2_bytes).unwrap();

    let decoded: IndexedImage<N, W> = rle_to_indexed(&v2, 0);
    // Note: in v1 README sample, the bounding box included 1 empty col on each side (x=2..=10)
    // because offset=2, real_width=9. Verify decoded matches ART_CHAR_CLASSIC shifted by x+1.
    let mut expected = img(ART_CHAR_CLASSIC, 0);
    expected.shift(0, 0);
    assert_eq!(decoded, expected);
}

// ============================================================================
// SqOneBitMask Unit Tests
// ============================================================================

#[test]
fn sq_onebit_16x16_round_trip() {
    let checker = SqOneBitMask::from_fn(16, |x, y| (x + y) % 2 == 0).unwrap();
    assert_eq!(checker.bytes.len(), 32);
    assert_eq!(checker.bytes[0], 0b1010_1010);
    assert_eq!(checker.bytes[2], 0b0101_0101);

    let hex_str = checker.to_hex();
    let parsed = SqOneBitMask::from_hex(&hex_str).unwrap();
    assert_eq!(parsed, checker);
    assert_eq!(parsed.size, 16);
    assert_eq!(parsed.get(0, 0), Some(true));
    assert_eq!(parsed.get(1, 0), Some(false));
    assert_eq!(parsed.get(16, 0), None);
}

#[test]
fn sq_onebit_8x8_and_validation() {
    let m8 = SqOneBitMask::new(8).unwrap();
    assert_eq!(m8.bytes.len(), 8);

    assert_eq!(SqOneBitMask::new(0), Err(SqOneBitError::InvalidSize(0)));
    assert_eq!(SqOneBitMask::new(12), Err(SqOneBitError::InvalidSize(12)));
    assert_eq!(
        SqOneBitMask::from_bytes(vec![]),
        Err(SqOneBitError::InvalidByteLength(0))
    );
    assert_eq!(
        SqOneBitMask::from_bytes(vec![0u8; 10]),
        Err(SqOneBitError::InvalidByteLength(10))
    );
    assert!(matches!(
        SqOneBitMask::from_hex("not-hex"),
        Err(SqOneBitError::InvalidHex(_))
    ));
}

// ============================================================================
// ProceduralMask Unit Tests
// ============================================================================

#[test]
fn procedural_masks_match_spec() {
    assert_eq!(ProceduralMask::from_id(0), Some(ProceduralMask::Solid));
    assert_eq!(ProceduralMask::from_id(1), Some(ProceduralMask::HStripe));
    assert_eq!(ProceduralMask::from_id(2), Some(ProceduralMask::VStripe));
    assert_eq!(ProceduralMask::from_id(3), Some(ProceduralMask::CrossDots));
    assert_eq!(ProceduralMask::from_id(4), None);

    for y in 0..4 {
        for x in 0..4 {
            assert!(ProceduralMask::Solid.sample(x, y));
            assert_eq!(ProceduralMask::HStripe.sample(x, y), y % 2 == 0);
            assert_eq!(ProceduralMask::VStripe.sample(x, y), x % 2 == 0);
            assert_eq!(ProceduralMask::CrossDots.sample(x, y), (x + y) % 2 == 0);
        }
    }
}

#[test]
fn flood_fill_replaces_contiguous_region_only() {
    let mut canvas = IndexedImage::<N, W>::new();
    // Draw a 5x5 closed box at x=2..=6, y=2..=6
    for i in 2..=6 {
        canvas[(i, 2)] = ColorIndex::Dark;
        canvas[(i, 6)] = ColorIndex::Dark;
        canvas[(2, i)] = ColorIndex::Dark;
        canvas[(6, i)] = ColorIndex::Dark;
    }
    canvas.flood_fill(4, 4, ColorIndex::Accent4);
    assert_eq!(canvas[(3, 3)], ColorIndex::Accent4);
    assert_eq!(canvas[(5, 5)], ColorIndex::Accent4);
    assert_eq!(canvas[(2, 2)], ColorIndex::Dark); // boundary untouched
    assert_eq!(canvas[(0, 0)], ColorIndex::Empty); // outside untouched
    // No-op when filling with same color or out of bounds
    canvas.flood_fill(4, 4, ColorIndex::Accent4);
    canvas.flood_fill(99, 99, ColorIndex::Bright);
    assert_eq!(canvas[(4, 4)], ColorIndex::Accent4);
}

#[test]
fn palette_collection_has_16_distinct_palettes() {
    use sixteenbit_encoding::types::PaletteCollection;
    let palettes = PaletteCollection::<u8>::default();
    assert_eq!(PaletteCollection::<u8>::COUNT, 16);
    assert_eq!(palettes[0].name, "Classic Hero");
    assert_eq!(palettes[15].name, "Vintage Sepia");
    for i in 0..16u8 {
        let p = &palettes[i];
        let mut seen = vec![p.bg1.0, p.bg2.0];
        for ci in [
            ColorIndex::Dark,
            ColorIndex::Bright,
            ColorIndex::Skin,
            ColorIndex::ShirtAccent1,
            ColorIndex::PantsAccent2,
            ColorIndex::EyesAccent3,
            ColorIndex::Accent4,
        ] {
            let rgb = p[ci].0;
            assert!(
                !seen.contains(&rgb),
                "palette {i} ({}) has duplicate RGB {rgb:?}",
                p.name
            );
            seen.push(rgb);
        }
    }
}

#[test]
fn palette_get_and_collection_bounds() {
    use sixteenbit_encoding::types::PaletteCollection;
    let palettes = PaletteCollection::<u8>::default();
    assert!(palettes.get(0).is_some());
    assert!(palettes.get(15).is_some());
    assert!(palettes.get(16).is_none());

    let p0 = palettes.get(0).unwrap();
    assert_eq!(p0.get(ColorIndex::Empty), None);
    assert_eq!(p0.get(ColorIndex::Dark), Some(&p0[ColorIndex::Dark]));
    assert_eq!(p0.get(ColorIndex::Accent4), Some(&p0[ColorIndex::Accent4]));
}

#[test]
#[should_panic(expected = "ColorIndex::Empty")]
fn palette_index_empty_panics_cleanly() {
    use sixteenbit_encoding::types::Palette;
    let p = Palette::<u8>::default();
    let _ = p[ColorIndex::Empty];
}

#[test]
fn palettes_fixture_matches_rust_palette_collection() {
    use sixteenbit_encoding::types::PaletteCollection;
    let text = include_str!("../fixtures/palettes.txt");
    let palettes = PaletteCollection::<u8>::default();

    let parse_hex = |s: &str| -> [u8; 3] {
        let b = hex::decode(s.trim().trim_start_matches('#')).expect("valid hex rgb");
        [b[0], b[1], b[2]]
    };

    let mut parsed_count = 0usize;
    let mut cur_id: Option<u8> = None;
    let mut cur_name = String::new();
    let mut cur_colors: [Option<[u8; 3]>; 9] = [None; 9];

    let check_entry = |id: u8, name: &str, colors: [Option<[u8; 3]>; 9]| {
        let p = palettes.get(id).expect("palette id in range");
        assert_eq!(p.name, name);
        let slots = [
            ColorIndex::Dark,
            ColorIndex::Bright,
            ColorIndex::Skin,
            ColorIndex::ShirtAccent1,
            ColorIndex::PantsAccent2,
            ColorIndex::EyesAccent3,
            ColorIndex::Accent4,
        ];
        for (i, ci) in slots.into_iter().enumerate() {
            assert_eq!(p[ci].0, colors[i].expect("missing fg slot"), "P{id} {ci}");
        }
        assert_eq!(p.bg1.0, colors[7].expect("missing BG1"), "P{id} BG1");
        assert_eq!(p.bg2.0, colors[8].expect("missing BG2"), "P{id} BG2");
    };

    for raw in text.lines() {
        let line = raw.trim();
        if line == "[palette]" {
            if let Some(id) = cur_id.take() {
                check_entry(id, &cur_name, cur_colors);
                parsed_count += 1;
            }
            cur_name.clear();
            cur_colors = [None; 9];
            continue;
        }
        if let Some(v) = line.strip_prefix("#:") {
            cur_colors[0] = Some(parse_hex(v));
        } else if line.is_empty() || line.starts_with('#') {
            continue;
        } else if let Some((k, v)) = line.split_once(':') {
            match k.trim() {
                "id" => cur_id = Some(v.trim().parse().expect("valid palette id")),
                "name" => cur_name = v.trim().to_string(),
                "W" => cur_colors[1] = Some(parse_hex(v)),
                "S" => cur_colors[2] = Some(parse_hex(v)),
                "C" => cur_colors[3] = Some(parse_hex(v)),
                "P" => cur_colors[4] = Some(parse_hex(v)),
                "E" => cur_colors[5] = Some(parse_hex(v)),
                "A" => cur_colors[6] = Some(parse_hex(v)),
                "BG1" => cur_colors[7] = Some(parse_hex(v)),
                "BG2" => cur_colors[8] = Some(parse_hex(v)),
                _ => {}
            }
        }
    }
    if let Some(id) = cur_id.take() {
        check_entry(id, &cur_name, cur_colors);
        parsed_count += 1;
    }
    assert_eq!(parsed_count, 16);
}

#[test]
fn enumerate_pixels_size_hint_and_fused() {
    let mut img = IndexedImage::<N, W>::new();
    img[(3, 2)] = ColorIndex::Dark;

    let mut it = img.enumerate_pixels();
    assert_eq!(it.size_hint(), (N, Some(N)));
    for expected_idx in 0..N {
        let (x, y, p) = it.next().expect("pixel");
        assert_eq!((x as usize, y as usize), (expected_idx % W, expected_idx / W));
        if (x, y) == (3, 2) {
            assert_eq!(*p, ColorIndex::Dark);
        }
        let rem = N - 1 - expected_idx;
        assert_eq!(it.size_hint(), (rem, Some(rem)));
    }
    assert!(it.next().is_none());
    assert!(it.next().is_none());

    let mut mut_it = img.enumerate_pixels_mut();
    assert_eq!(mut_it.size_hint(), (N, Some(N)));
    let refs: Vec<_> = mut_it.by_ref().collect();
    assert_eq!(refs.len(), N);
    assert_eq!(mut_it.size_hint(), (0, Some(0)));
    assert!(mut_it.next().is_none());
}

#[test]
#[should_panic(expected = "out of bounds")]
fn indexed_image_x_oob_panics() {
    let img = IndexedImage::<N, W>::new();
    let _ = img[(W, 0)];
}

#[test]
#[should_panic(expected = "bounding box exceeds 16px width")]
fn encode_header_v3_rejects_overflow_box() {
    let _ = OneByteRle::encode_header_v3(false, 10, 10);
}

#[test]
#[should_panic(expected = "symmetric header requires width >= 2")]
fn encode_header_v3_rejects_sym_width_1() {
    let _ = OneByteRle::encode_header_v3(true, 0, 0);
}

#[test]
#[should_panic(expected = "run_length out of range")]
fn run_byte_new_rejects_zero() {
    let _ = RunByte::new(ColorIndex::Dark, 0);
}

#[test]
#[should_panic(expected = "run_length out of range")]
fn run_byte_get_rejects_invalid_direct_field() {
    let bad = RunByte {
        color: ColorIndex::Dark,
        run_length: 0,
    };
    let _ = bad.get();
}

#[test]
#[should_panic(expected = "push_header must be called before push_pixel_run")]
fn push_pixel_run_before_header_panics() {
    let mut rle = OneByteRle::new();
    rle.push_pixel_run(&RunByte::new(ColorIndex::Dark, 1));
}

#[test]
#[should_panic(expected = "header already pushed")]
fn double_push_header_panics() {
    let mut rle = OneByteRle::new();
    rle.push_header_v3(false, 0, 0);
    rle.push_header_v3(false, 0, 0);
}

#[test]
fn indexed_image_shift_moves_and_clips_cleanly() {
    let mut img = IndexedImage::<16, 4>::from_ascii(&["#W..", ".S..", "....", "...A"], 0).unwrap();
    let orig = img.clone();
    img.shift(0, 0);
    assert_eq!(img, orig);

    img.shift(1, 1);
    assert_eq!(
        img.to_ascii(),
        vec!["....", ".#W.", "..S.", "...."]
    );

    let mut neg = orig.clone();
    neg.shift(-1, -1);
    assert_eq!(
        neg.to_ascii(),
        vec!["S...", "....", "..A.", "...."]
    );

    let mut cleared = orig;
    cleared.shift(4, 0);
    assert_eq!(cleared.to_ascii(), vec!["....", "....", "....", "...."]);
}

#[test]
fn indexed_image_from_ascii_rejects_invalid_inputs() {
    assert!(IndexedImage::<16, 4>::from_ascii(&["...."; 3], 0).is_err());
    assert!(IndexedImage::<16, 4>::from_ascii(&["...", "....", "....", "...."], 0).is_err());
    assert!(IndexedImage::<16, 4>::from_ascii(&["...Z", "....", "....", "...."], 0).is_err());
}

#[test]
fn palette_default_matches_collection_slot_zero() {
    use sixteenbit_encoding::types::{Palette, PaletteCollection};
    let def = Palette::<u8>::default();
    let col = PaletteCollection::<u8>::default();
    let p0 = col.get(0).unwrap();
    assert_eq!(def.name, p0.name);
    assert_eq!(def.bg1, p0.bg1);
    assert_eq!(def.bg2, p0.bg2);
    for c in [
        ColorIndex::Dark,
        ColorIndex::Bright,
        ColorIndex::Skin,
        ColorIndex::ShirtAccent1,
        ColorIndex::PantsAccent2,
        ColorIndex::EyesAccent3,
        ColorIndex::Accent4,
    ] {
        assert_eq!(def.get(c), p0.get(c));
    }
}
