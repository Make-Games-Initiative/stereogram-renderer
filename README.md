# stereogram-renderer

A real-time autostereogram renderer written in Rust with wgpu. Each frame, a 3D scene is rendered to a depth texture, and a stereogram pass turns that depth into a single-image stereogram (SIRDS, the "Magic Eye" kind) that you view by diverging your eyes. A horror-face effect can push a moving face out of the stereogram, driven by per-frame face masks made with MediaPipe.

## How it works

1. **Depth pass** (`src/renderer/depth_pass.rs`, `src/shaders/depth.wgsl`): renders the demo scene into a depth texture.
2. **Background / stereogram pass** (`src/renderer/background/`, `src/renderer/stereogram_pass.rs`): repeats a pattern strip across the screen and shifts it horizontally by the depth at each pixel, so the hidden scene appears in 3D. There are four background styles, cycled with `B`:
   - **Calm Depth** (default): a raymarched procedural scene used as the pattern, with several presets and an adjustable overlay
   - **Rainbow Noise**: animated rainbow noise
   - **Static Image**: an image as the repeating pattern. It starts with a gray checkerboard placeholder, and the app has no image loader wired to a key yet (`StaticImagePass::upload_image` exists for that).
   - **3D Viewport**: the same SIRDS algorithm with an earthy, architectural palette
3. **Horror face pass** (`src/renderer/horror_face_pass.rs`, `src/shaders/horror_face.wgsl`): while `F` is held, a face fades in and warps the stereogram, playing back a sequence of face-silhouette masks. If there are no matching depth frames, depth is derived from the silhouettes.
4. **Debug pass**: `Tab` shows the raw depth buffer in grayscale.

`src/renderer/datamosh_pass.rs` and `src/shaders/datamosh.wgsl` hold a datamosh (block-motion corruption) effect. It is created and resized with the renderer, but the current frame loop does not draw it yet.

`src/scene/` is a small demo scene: one walled room and a first-person camera with wall collision, so there is something to look at and walk around in.

## Requirements

- Rust (stable, 2021 edition)
- A GPU and driver supported by wgpu (Vulkan, Metal or DX12)

## Build and run

```bash
cargo run --release
```

Run it from the repository root so it finds `assets/face/`. Set `RUST_LOG=info` to see what it loads and the values the keys below change.

## Controls

| key | action |
|---|---|
| left click | capture the mouse for looking around |
| `Esc` | release the mouse |
| `W` `A` `S` `D` + mouse | move and look |
| `B` | cycle background style |
| `[` / `]` | narrower / wider stereogram pattern (60 to 200 px) |
| `1` / `2` | previous / next Calm Depth pattern |
| `3` / `4` | weaker / stronger pattern overlay |
| `F` (hold) | bring up the horror face |
| arrow keys | move the face's light |
| `-` / `=` | less / more face shading |
| `Tab` | toggle depth debug view |
| `F11` | toggle fullscreen |

## Face masks

The renderer loads `assets/face/face_silhouette/mask_00000.png`, `mask_00001.png`, ... and, if present, matching `assets/face/depth/depth_00000.png`, ... frames. The repository includes a 265-frame silhouette sequence (made with the script below) so the effect works out of the box. If the folder is missing, the renderer runs without the face effect.

To make your own from a video of a face, use the script in `scripts/`:

```bash
cd scripts
python -m venv .venv && . .venv/bin/activate
pip install -r requirements.txt
python generate_face_masks.py my_face.mp4 output/
```

It needs the MediaPipe Face Landmarker model, `face_landmarker.task`. Download it from the MediaPipe Face Landmarker page (https://ai.google.dev/edge/mediapipe/solutions/vision/face_landmarker) and put it next to the script. If the file is missing, the script downloads it from Google's model storage on first run.

The script writes:

```
output/
  frames/               RGB frames extracted from the video
  face_silhouette/      whole-face mask per frame: where the face's depth distorts the stereogram
  face_silhouette.mp4
  features/             eyes + mouth mask per frame: where the face's texture shows through
  features.mp4
  preview/              mask overlays on sample frames
```

Copy `output/face_silhouette/` to `assets/face/face_silhouette/`. For real depth instead of depth derived from the silhouette, export a depth video of the same clip (for example from Record3D) as `assets/face/depth/depth_00000.png`, ... with the same frame count. The renderer does not use `features/` yet.

## License

MIT. See [LICENSE](LICENSE).

Some shader snippets are adapted from MIT-licensed work by David Hoskins and Inigo Quilez; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
