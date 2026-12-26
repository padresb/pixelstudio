# Pixel Studio for VioletOS

Hold a finger on the grid to preview an edit above the touch point. Slide to adjust it. Lift to place a single pixel, or release outside the grid to cancel. The magnifier and both 1:1 previews show the pending edit, including a fill or mirrored copies.

<img src="pixel.png" alt="A 16 by 16 planet and its full-size light and dark previews" width="295"> <img src="precision.png" alt="Moving a gold pixel into position with the magnifier" width="295">

## Drawing

- Keep separate 9×9, 16×16 and 32×32 icons. Each size saves independently. Undo remembers the last 32 changes per icon during a session.
- Use **+** and **−** for three levels of whole-cell zoom. Choose **Pan** to drag a zoomed grid, then go back to **Pencil**, **Erase** or **Fill**.
- Mirror X reflects columns, Mirror Y reflects rows. Fill follows four connected neighbors of the same color.
- **Mono** shows an ink mask in the light and dark Elfenbein previews. Switching back restores the colors of unchanged pixels. New marks in Mono use black. Picking any color exits Mono.

## Files

**Export** creates numbered files in `/data/pixelstudio/`. PNG keeps transparency, PPM flattens onto white, and the Rust array stores one `u32` per row with bit 0 at the left edge. **Clear canvas** is in the same menu and can be undone. A damaged save stays untouched. Use Export to keep new work if the app reports an unreadable save.

## Verification

Put this repository in `apps/pixelstudio` in a Violet Agent Rust workspace, then run

```sh
cargo test --offline -p pixelstudio
./build pixelstudio
```

The 14 host tests cover touch release and cancellation, real screen geometry, zoom bounds, symmetry, fill boundaries, undo, corruption handling, portable images and bitmask round trips. Set `PIXEL_FRAMES` to an existing directory to capture the editor, precision preview, zoom and export screens during the tests. The example icon comes from the rendering test. The editor starts blank.

The screenshots are host renders. The AArch64 build passed Violet's executable checks. Physical touch feel and on-device storage remain unverified.

Built by [@padresb](https://github.com/padresb) for [Immortal-Protocols/VioletOS#188](https://github.com/Immortal-Protocols/VioletOS/issues/188).
