# sixteenbit

Rust library (`sixteenbit_encoding`) and Bevy pixel editor (`SIXTEENBIT Studio`) for 16x16 indexed-color pixel art stored in compact Mirror-RLE v3 bytecode. These assets are combined on-chain in `sixteenbit-eth` using a 32-bit DNA integer.

![SIXTEENBIT Studio pixel editor](./docs/studio.png)

## Running

Build and run the pixel editor (`SIXTEENBIT Studio`):

```shell
cargo run --bin editor --release
```

Build the web version into `sixteenbit-react` (needs `wasm-bindgen` CLI 0.2.88):

```shell
scripts/build_studio.sh
```

Run tests and checks:

```shell
cargo test
cargo test --no-default-features
cargo clippy --all-targets -- -D warnings
```

The `sixteenbit_encoding` library has no Bevy dependency and compiles cleanly with `--no-default-features`.

## What's Inside

- `src/encodings/onebyte_rle.rs`: `OneByteRle` (Mirror-RLE v3, 1 byte per run, bijective 1-byte header encoding offset, width, and horizontal mirror symmetry). Backward-compatible with v2 headers.
- `src/encodings/sq_onebit.rs`: `SqOneBitMask` for square 1-bit masks (multiples of 8).
- `src/types/mod.rs`: `ColorIndex` (0 = empty, 1..=7 = palette slots), `IndexedImage`, `Palette`, and `PaletteCollection` (16 palettes matching `sixteenbit-eth` and `sixteenbit-react`).
- `src/bin/editor.rs`: `SIXTEENBIT Studio` (`Palette 0` dark UI, 16-palette switcher, 5 backdrop styles, Pencil/Fill/Eraser/Move tools, Flip Horizontal, Clear Canvas, live Mirror-RLE v3 hex encoder/decoder, `[asset]` fixture export).
- `fixtures/palettes.txt` and `fixtures/fantasy_art.txt`: source-of-truth palettes (432 B) and 43 modular fantasy layers (582 B packed Mirror-RLE v3) plus 8 composite sprites.

## Mirror-RLE v3 Format

Every asset is stored on a 16x16 grid with 7 colors + transparency (`ColorIndex::Empty`):

- **1-byte header** (`hi = header >> 4`, `lo = header & 0x0F`):
  - If `hi + lo <= 15` (136 states, asymmetric): `offset = hi`, `width = lo + 1`.
  - If `hi + lo >= 16` (120 states, horizontally mirror-symmetric): `offset = 15 - hi`, `width = 16 - lo` (only the left half is stored and mirrored on decode).
- **1 byte per run**:
  - Top 3 bits (`byte >> 5`): `ColorIndex` (0 = empty, 1..=7 = palette slot).
  - Bottom 5 bits (`byte & 0x1F`): `run_length - 1` (lengths 1..=32).
  - Trailing empty pixels are omitted.

## 32-Bit DNA Layout (Shared With `sixteenbit-eth`)

| Bits | Field | Range |
| --- | --- | --- |
| 0..3 | `paletteId` | 0..15 |
| 4..5 | `backdropId` | 0..3 |
| 6..9 | `headId` | 0..5 |
| 10..13 | `hatId` | 0..12 (`0` = None) |
| 14..17 | `eyesId` | 0..4 |
| 18..21 | `bodyId` | 0..9 |
| 22..25 | `itemId` | 0..10 (`0` = None) |
| 26..27 | `maskId` | 0..3 |
| 28 | `eyeDir` | 0..1 |
| 29 | `mirrorX` | 0..1 |

See [EDITOR.md](./EDITOR.md) for editor status and remaining goals.
