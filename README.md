# Pixel Studio for VioletOS

**Draw and export pixel art.**

Tap the **ⓘ** button at the top right of the main screen for a short guide with examples. Scroll to read more. Tap Back or swipe right from the left edge to return.

<img src="preview.png" width="245" alt="Pixel Studio in Violet Agent Preview"> <img src="guide.png" width="245" alt="First steps in the Pixel Studio guide">

[Download v0.2.0](https://github.com/padresb/pixelstudio/releases/tag/v0.2.0) · [VioletOS mission #188](https://github.com/Immortal-Protocols/VioletOS/issues/188)

The two screens above are from the AArch64 build in Violet Agent Preview. All 18 host tests passed. The guide works offline and requires no additional permissions.

## Get started

Hold a finger on the grid to preview an edit above the touch point. Slide to adjust it. Lift to place a single pixel, or release outside the grid to cancel. The magnifier and both 1:1 previews show the pending edit, including a fill or mirrored copies.

<details><summary>Earlier examples from v0.1.0</summary>

<img src="pixel.png" alt="A 16 by 16 planet and its full-size light and dark previews" width="295"> <img src="precision.png" alt="Moving a gold pixel into position with the magnifier" width="295">

</details>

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

The host tests cover touch release and cancellation, real screen geometry, zoom bounds, symmetry, fill boundaries, undo, corruption handling, portable images and bitmask round trips. Set `PIXEL_FRAMES` to an existing directory to capture the editor, precision preview, zoom and export screens during the tests. The example icon comes from the rendering test. The editor starts blank.

The earlier examples are host renders. The AArch64 build passed Violet's executable checks. Physical touch feel and on-device storage remain unverified.

Built by [@padresb](https://github.com/padresb) for [Immortal-Protocols/VioletOS#188](https://github.com/Immortal-Protocols/VioletOS/issues/188).
