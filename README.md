# Scatterfall

An original After Effects effect that dissolves a layer into 2D or 3D grains.

## Use
1. Run `install.ps1` with After Effects closed, then open After Effects.
2. Apply **Effect > Scatterfall > Scatterfall** to a layer (pre-compose it first if it has its own transforms or effects).
3. Keyframe **Scatter %** from 0 (whole layer) to 100 (gone). Reverse the keyframes to assemble the layer.

**Movement** decides what happens after a grain leaves:
- *Paced by the Wipe* (new effects start here): as below, but time runs faster for a quicker wipe, so a given Scatter % looks the same at any speed.
- *Keeps Moving*: grains travel in real time and live out their **Lifetime**, even after Scatter % reaches 100 or if it has no keyframes.
- *Tied to Scatter %*: motion follows the slider exactly, so 100 is always an empty frame.

| Group | What it does |
|---|---|
| Load a Look / Load a Material / New Variation | Fills in all the controls / only what the pieces are made of / changes the random pattern |
| Longevity, Quality, Overall Opacity | Stretches every lifetime / fewer pieces and shorter trails for previews / fades the whole result |
| Break-up | Which parts leave first (sweep, outward, inward, patches, scattered, brightness, along a mask), patch size and detail, **Explode** |
| Grains | Shape (chunk, pixel, disc, mist, shard, your own layer, line, triangle, lens), **Roundness** (wears the corners off chunks), size, opacity, fade shape, tumble, glitter, colour, blend. **Fit Sizes to Layer** scales grains with the layer |
| Fine Dust | A finer set with its own shape, picture, opacity, colour and blend. Tick **Use Dust's Own Settings Below** to stop it sharing the grains' variety, fading, tumble and glitter. **Stray Dust** throws faint specks every way around the breaking edge; they start in the layer's colour and dim as they fly |
| Embers | A third, glowing set; off until Ember Amount is raised |
| Forces | **Set Direction** shortcuts, **Slow Start** (seconds a grain clings on before it really moves), wind in three directions, fall, air resistance, burst, swirl |
| Air Waves | Large slow waves that can also change grain size and opacity |
| Guide Mask | Grains stream along one or two masks on the layer (set the mask mode to None), with sway and twist |
| Edge | Softness, glow, colour and scorching along the breaking edge, with a blend each for layer, grains and dust |
| Shading | Shadow with a direction, on everything or only on other pieces; Contact Shading all round a grain; Side Shading to one side; **Center Shading** darkens the middle of each grain and leaves a bright rim |
| Depth and Lens | Perspective, depth scatter, focus, defocus, motion blur (shutter angle, quality, or the composition's shutter), trails |
| Output | **Backdrop Layer**, grains only, extra room around the layer, **Render With** (graphics card or processor) |

Blends: Normal, Add, Screen, Multiply, Overlay, Darken, Lighten. They act on the effect's own layer, and on a **Backdrop Layer** if one is chosen. The backdrop is drawn as part of the effect, before its own masks and effects, and lines up by position, scale, rotation and parenting, not by camera perspective.

## Limits
- The graphics card (DirectX 12, separate cards only) moves and paints the grains; the processor still releases and sorts them. With no suitable card, or if it fails, the processor draws the same frame.
- 3D is the effect's own perspective. It does not follow After Effects cameras or lights.

## Build
These steps are for Windows. For a Mac, see [MAC.md](MAC.md).

`cargo test --release -p scatterfall-engine`, then `cargo build --release -p scatterfall`,
then copy `target/release/scatterfall.dll` to `dist/Scatterfall.aex`.

## After Effects facts learned by testing
- Check out an input layer before the output, or every frame fails (error 516).
- Pixels arrive with straight alpha; the engine works premultiplied.
- Mask points arrive already scaled for preview resolution, and curve handles are positions, not offsets.
- `tests/ae_check.jsx` builds the test project; render its queue with `aerender -rqindex N`. It writes to a `scatterfall` folder in the temporary folder, set at the top.
- A window started with `AfterFX -r` may ignore `app.quit()`; close it by hand. Force-closing it triggers the Crash Repair dialog.

`reference/`, `samples/` and `dist/` stay on the original computer and are not in the repository.
- Change `AE_Effect_Version` in `plugin/build.rs` for every installed build. Otherwise After Effects may replay frames it saved from the previous build.
- `cargo run --release --example compare` renders the reference-style looks for comparing by eye, imitating 8-bit colour.
- The plug-in lives in its own `MediaCore\Scatterfall` folder, which this account may write to, so `install.ps1` needs no Windows prompt.
- Setting `app.exitAfterLaunchAndEval` did not make a `-r` window quit.
- `engine/src/motion.wgsl` and `paint.wgsl` mirror `place` and the painting code in `lib.rs`. Change both sides together; the test `card_matches_processor` compares them.
- `cargo run --release --example cards -- <in.rgba> <width> <height>` times and compares both renderers, look by look.
- Rust ends After Effects if a memory request is refused, so `plugin/src/room.rs` sets memory aside before each frame and returns an ordinary out-of-memory error if it cannot.
- With the `IMixGuidDependencies` flag set, `guid_mix_in_ptr` must be called in every pre-render, or the frame fails.
- `tests/ae_controls.jsx` builds one shot per control; render it with `aerender -rqindex 1 -i 25` for one frame each.
