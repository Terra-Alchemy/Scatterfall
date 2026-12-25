# Making the Mac version

Nothing here has been built or tried on a Mac yet. The Windows version is 0.5 (build 0.5.6).

## Should carry over as it is
- `engine/src/lib.rs` and `looks.rs`: all motion, drawing and looks, in plain Rust.
- `engine/src/*.wgsl`: shader code, which wgpu translates for Metal.
- `plugin/src/lib.rs`: controls and After Effects glue. The `after-effects` library ships ready-made Mac bindings.

## Needs changing
1. **Entry points**, `plugin/build.rs`. Next to the Windows line add:
   ```rust
   #[cfg(target_os = "macos")]
   Property::CodeMacIntel64("EffectMain"),
   #[cfg(target_os = "macos")]
   Property::CodeMacARM64("EffectMain"),
   ```
2. **wgpu features**, `engine/Cargo.toml`: add `"metal"` beside `"dx12"`.
3. **Graphics card choice**, `Gpu::open` in `engine/src/gpu.rs`:
   - It asks only for `Backends::DX12`; a Mac needs `Backends::METAL`.
   - It turns away anything that is not a `DiscreteGpu`. Apple chips report `IntegratedGpu`, so allow that on a Mac or it will always use the processor.
4. **Packaging**: a Mac plug-in is a signed `.plugin` folder, not one file. `AdobePlugin.just` in the [after-effects library](https://github.com/virtualritz/after-effects) has `[macos]` steps that build for both chip types, make the bundle, sign it and copy it to `/Library/Application Support/Adobe/Common/Plug-ins/7.0/MediaCore/`. After Effects 25.2 and later refuse unsigned plug-ins; the recipe signs locally if there is no Apple certificate.
5. **Memory guard**, `plugin/src/room.rs`: it relies on Windows refusing memory when it runs out. macOS usually promises memory it does not have, so check whether the guard still helps.

## Suggested order
1. `xcode-select --install`, then Rust from rustup.rs.
2. `cargo test --release -p scatterfall-engine` before changing anything. The drawing should pass on the processor; the graphics card test skips itself when no card is accepted.
3. Make changes 1 and 4 and get the plug-in to load, set to **Render With: Processor**.
4. Make changes 2 and 3, then run the tests again. `card_matches_processor` compares every shape, blend and order.
5. In After Effects run `tests/ae_controls.jsx` (File > Scripts > Run Script File) and render its queue. Start with no project open, or it stops without doing anything.

Keep the match name `SCTR Scatterfall` and the names in `enum Ctl` unchanged, or projects will not open across Windows and Mac.
