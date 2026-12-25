# The Mac version

`build-mac.sh` makes `dist/Scatterfall.plugin` for Apple and Intel Macs. It needs Xcode's command line tools and Rust with both Mac targets:

    rustup target add aarch64-apple-darwin x86_64-apple-darwin
    cargo test --release --workspace
    ./build-mac.sh

The script does not install anything. With After Effects closed, copy the plug-in over (this asks for your Mac password):

    sudo ditto dist/Scatterfall.plugin "/Library/Application Support/Adobe/Common/Plug-ins/7.0/MediaCore/Scatterfall.plugin"

To uninstall, delete that `Scatterfall.plugin`.

## State
- Tests pass on an Apple chip, including `card_matches_processor` on Metal. Both chip types' builds load outside After Effects.
- Not yet tried in After Effects. Start with no project open, run `tests/ae_controls.jsx` (File > Scripts > Run Script File) and render its queue.
- Not run on an Intel Mac.

## How it differs from Windows
- Graphics use Metal. Apple chips count as a suitable card; an Intel Mac needs a separate card, or the processor draws.
- After Effects 25.2 and later refuse unsigned plug-ins. The script signs for the Mac it runs on. To give the plug-in to others, set `SIGN_ID` to a Developer ID certificate and have Apple notarize the result.
- `plugin/src/room.rs` relies on the system refusing memory when it runs out. macOS usually promises memory it does not have, so there it only limits how many frames run together; it is unlikely to refuse a frame that is too large.

Keep the match name `SCTR Scatterfall` and the names in `enum Ctl` unchanged, or projects will not open across Windows and Mac.
