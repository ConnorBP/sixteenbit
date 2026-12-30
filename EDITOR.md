# SIXTEENBIT Studio (Pixel Editor)

16x16 indexed-color pixel editor built with Bevy 0.12 and `bevy_egui` 0.23, styled with `Palette 0` colors to match the website.

## Status

- [x] Pencil, Fill bucket, Eraser, and Move tools
- [x] Flip Horizontal and Clear Canvas actions
- [x] Live Mirror-RLE v3 hex encoding, byte count, and `SYM`/`ASYM` badge
- [x] Copy hex and copy formatted `[asset]` fixture block to clipboard
- [x] Paste hex string to decode back onto the canvas
- [x] 16-palette switcher with live swatches and backdrop preview selector
- [x] Live inspector (`16x16`, filled pixel count, active tool, active color hex)
- [ ] File Open / Save dialogs
- [ ] Import an arbitrary image and snap colors to the closest palette index
- [ ] Import, edit, and export custom palettes as JSON
- [ ] Component DNA builder and layered preview inside the editor
