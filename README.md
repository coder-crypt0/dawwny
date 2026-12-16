# dawwny

**A native music studio that your agents can play.**

[![Native workspace](https://github.com/coder-crypt0/dawwny/actions/workflows/ci.yml/badge.svg)](https://github.com/coder-crypt0/dawwny/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-94ad68)](LICENSE)

Compose, record MIDI performances, quantize notes and cycle song sections in a native arrangement editor or connect your own AI through MCP. Both edit the same musical document. Rust synthesizers turn it into sound, with no Electron, Chromium, WebView, bundled model, cloud account, or mandatory sample-library download.

**v0.1 is a working native prototype for MIDI composition.** It is not yet a full replacement for Logic Pro or another production DAW. Native plugins, audio recording/tracks, automation, and remote access are on the roadmap.

![The native arrangement and piano roll](docs/images/studio.png)

## What works

| Studio | Agent control | Audio |
| --- | --- | --- |
| Arrangement and draggable MIDI clips | Local stdio MCP connector | Native device playback |
| Piano roll: add, move, delete notes | Read the project and revision | Keys, pad, bass, lead, drum synthesis |
| 38 Studio instruments, two-bar previews and favorites | Atomic musical command batches | Dawn resonators, mapped kits, supersaw and optional SF2 |
| Track mixer, mute, solo, pan | Stale-edit conflict protection | Sample-clock loop transport |
| Autosave, open, save copy, undo/redo | Automatic UI refresh after agent edits | Streaming 24-bit WAV export |
| MIDI import/export | MIDI and WAV export tools | No whole-song PCM buffer |

New sessions start with **Velvet Dawn**: a 16-bar arrangement for felt piano, a pad, finger bass, drums and nylon guitar. Press **Ctrl+F**, search for an instrument, then play its two-bar preview before committing. For sampled instruments, open **Sounds → Samples…** and choose a local SoundFont. Nothing downloads on launch.

The [original demo](examples/demo.dawwny.json) still opens with its original sounds. The new shelf replaces the old variant grid for browsing; saved sessions, favorites and the original 2,310 preset IDs still work. [Studio sounds and examples](docs/sound-library.md).

## Run locally

The portable release targets Windows x64. Studio has also been built on Linux x64 and tested there with offline rendering, a virtual audio output and an offscreen display. Hardware playback on Linux and macOS builds remain unverified.

For the Studio sounds described here, build this branch using the instructions below. A successful Windows push workflow also keeps a seven-day **dawwny-windows-x64** artifact; it is not a new release.

**[Download the earlier v0.1.0 Windows release](https://github.com/coder-crypt0/dawwny/releases/download/v0.1.0/dawwny.exe)** and double-click it. The portable release is one executable with the studio, stock instruments, effects and MCP connector included. No installer or companion server is needed. Sessions and preferences save under `%LOCALAPPDATA%/dawwny`; moving the EXE does not move or delete your work. Third-party notices are embedded and available from the session menu → **About dawwny & licenses**.

### Build from source

Install Rust 1.88 or newer and your platform's native build tools. Windows requires Visual Studio C++ Build Tools and the Windows SDK.

```sh
cargo run -p dawwny-app
```

For optimized binaries, including the MCP connector:

```sh
cargo build --release --workspace --locked
```

Open `target/release/dawwny.exe` on Windows. UI and MCP defaults use the same user data directory, independently of the working directory. Select an explicit shared file when using agents:

```sh
dawwny --project /path/to/session.dawwny.json
dawwny --mcp --project /path/to/session.dawwny.json --export-dir /path/to/exports
```

Use **Agent connection → Copy MCP configuration** to get the correct executable and session paths for your client. The model runs in your chosen client; dawwny supplies musical tools. [MCP setup](docs/mcp.md).

## Make something

Press **Space** to play. Select a clip to open its piano roll. Double-click an empty lane to create a clip, then click in the piano roll to add notes. Drag clips and notes to move them; right-click a note for pitch, length, velocity, and delete controls. Toggle **Sounds** (or press **L**) to search and filter the library, favorite sounds, audition a separate preview, or use a sound on the selected track. See the [studio guide](docs/studio-guide.md) for project controls.

Edits save locally after a short debounce. Space pauses/resumes at the current position; Stop returns to the beginning. Click or drag the arrangement ruler to seek. Mute, solo, gain, pan, and master changes apply during playback; saved agent edits preserve the musical position. Ctrl+K opens musical typing and native MIDI input selection. MIDI import supports constant-tempo 4/4 note sequences, not another DAW's complete instrument/controller state.

[Studio guide](docs/studio-guide.md) · [Sound library](docs/sound-library.md) · [Sound design](docs/sound-design.md) · [Interface design](docs/interface-design.md) · [Project format](docs/project-format.md) · [Architecture](docs/architecture.md) · [Roadmap](docs/roadmap.md)

## Built to stay small

The UI draws natively through egui/Glow. CPAL owns audio output. The engine compiles notes into event metadata and streams samples through a fixed 128-voice pool, with bounded delay/reverb buffers. Optional SF2 instruments use shared sample banks and bounded layer voices. The UI repaints on interaction, at about 30 Hz during playback, and polls for agent edits when idle. A client starts the same EXE with `--mcp` for agent access; the studio does not start a server in the background.

Release binaries are single-digit MiB. A dedicated test counts allocations and frees inside the sample loop and requires zero. Exact measured baselines and their limits are documented as part of each release; development caches are separate from the distributed app.

## Workspace and verification

```text
crates/
  core/    Project types, validation, transactions, persistence, MIDI
  audio/   Streaming DSP, device playback, WAV rendering
  app/     Native arrangement, piano roll, sound editor, mixer
  mcp/     Local agent tools and protocol integration tests
docs/      Design decisions, guides, roadmap, measurements
examples/  Original editable demo session
```

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --release -p dawwny-audio --example render -- exports/velvet-dawn.wav
```

Tests cover validation, atomic edits, concurrent writers, MIDI round trips, audible DSP controls, bounded rendering memory, callback allocations, WAV data, GUI state/undo/conflicts, and a real MCP client/server exchange.

For a separate process check after building, run `python scripts/smoke-mcp.py --binary target/release/dawwny.exe --mode studio`. Native UI captures use the optional `capture` feature and `DAWWNY_SCREENSHOT_PATH`; that feature is excluded from normal builds. The screenshots show the real application with a local Dawn showcase session. Use `--view sound --expanded` to open the full sound designer.

After building, `python scripts/package-windows.py` stages **only** `artifacts/windows-x64/dawwny.exe` and prints its SHA-256. It checks the GUI subsystem, Windows DLL imports and embedded licenses. `python scripts/smoke-standalone.py` opens a copied EXE from a temporary folder containing no companion files, verifies user-data storage and clean shutdown, and exercises its MCP mode. [Release process](docs/releases.md).

No hosting is configured. Future remote control will use Hostinger when that part of the project is implemented. Native VST3 support will require a separate crash-isolated plugin host; this build does not scan or load installed plugin binaries.

## License

[MIT](LICENSE). Third-party crates retain their own licenses.

Sampled instruments: [native SoundFont import and optional piano/orchestral/guitar/drum bank](docs/sample-instruments.md).
