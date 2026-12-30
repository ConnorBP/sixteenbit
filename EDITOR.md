# SIXTEENBIT Studio (Pixel Editor)

16x16 indexed-color pixel editor built with Bevy 0.12 and `bevy_egui` 0.23, styled with `Palette 0` colors to match the website.

## Status

- [x] Pencil, Fill bucket, Eraser, and Move tools
- [x] Flip Horizontal and Clear Canvas actions
- [x] Per-component layer zones (`Head` default, `Hat`, `Eyes`, `Body`, `Item`, `Full`) with live zone box (`U`), trimmed-row dim overlay, anchor ghost silhouette (`O`), and `In zone` / outside-pixel count
- [x] `Auto` trim helper, asset slug auto-prefixing (`<layer>_<name>`), `Export [asset]` matching `gen_art_sol.py`, and `Export [palette]` matching `palettes.txt`
- [x] 32-step `Undo`/`Redo`, live `Mirror X` draw mode (`M`), pixel grid toggle (`H`), keyboard shortcuts, nudge pad, `Flip H`/`Flip V`, and `Crown`/`Wizard`/`Imp` sample presets
- [x] Live Mirror-RLE v3 hex encoding, byte count, savings %, `SYM`/`ASYM` badge, and inline decode status
- [x] Copy hex and copy formatted `[asset]` fixture block to clipboard
- [x] Paste hex string to decode back onto the canvas
- [x] 16-palette switcher with live swatches and backdrop preview selector
- [x] Live inspector (`16x16`, filled pixel count, active tool, active color hex)
- [ ] File Open / Save dialogs
- [ ] Import an arbitrary image and snap colors to the closest palette index
- [ ] Import, edit, and export custom palettes as JSON
- [ ] Component DNA builder and layered preview inside the editor
