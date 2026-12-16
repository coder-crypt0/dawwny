# Studio instruments

Start with the decision that matters for the session: **Dawn** makes sound locally from oscillators and modeled resonances. **Samples…** plays an SF2 bank that you supply. For the sound of a recorded piano, orchestra or acoustic guitar, use the bank. The native models are not recordings.

## Play before applying

Open **Sounds** with **L** or jump to its search field with **Ctrl+F**. The play triangle auditions a two-bar phrase at 112 BPM, with note lengths, register and velocity chosen for the role. Compare a bass line with another bass line or switch kits without changing the beat. Preview runs separately from the transport and is unavailable while recording.

Double-click the name or choose **Use sound** to load an instrument. It replaces the selected patch, including its effects, without changing clips, fader or pan. With no track selected in an empty project, the studio creates a track. To play your own notes, press **Ctrl+K**. The Sound editor lets you change the source, filter, envelope and effect rack.

| Try this | Listen for | Preset ID |
| --- | --- | --- |
| Felt piano | Softer hammers and more body at low velocity | `studio.felt` |
| Parlour upright | Shorter decay and a brighter attack | `studio.upright` |
| Tine electric | A hard attack gives the tine more bite | `studio.tine` |
| Nylon fingerstyle / Steel six | Round, woody plucks vs a brighter string | `studio.nylon` / `studio.steel` |
| Finger bass / Picked bass | Steady fundamental vs a tighter attack | `studio.finger` / `studio.bass-pick` |
| Pocket kit / Damped kit / Live room kit | Different attacks, tails and room sizes | `studio.kit` / `studio.brushed` / `studio.room-kit` |
| Sevenfold / Wide arc | A centred supersaw lead and a slower pad | `studio.stack` / `studio.arc` |
| Low bow / Chamber bow | A close bass line and sustained harmony | `studio.cello` / `studio.bow` |

All 38 entries are complete voices rather than a cartesian product of the same settings. Audition trims are static and do not change the patch level in a session. Turn the preview down before comparing against an unusually loud third-party bank.

## Drum map

Use General MIDI keys 35–81. On Damped kit, 38 is the compact brush tap and 40 is the longer sweep. Start with 36 for kick, 38 for snare, 39 for clap and 42 for closed hat. Hit 46 for an open hat, then 42 or 44 to choke it. Export writes mapped kits on MIDI channel 10. If a session uses more than one kit, some players apply one kit program to the entire channel. A MIDI file carries performance data and program hints, not the Dawwny patch or effects. Load the JSON project to recover the full sound.

## Existing projects and agents

The normal browser and MCP `list_sounds` show Studio instruments only. Existing favorites and all 2,310 old IDs still resolve, including `amber_keys` and `factory.soft-sub.00`. Use `get_sound` to inspect a full patch, then `apply_sound_preset` to load it. Older builds cannot understand new source parameters: keep a separate copy if you need to return to one.

[Sound design](sound-design.md) · [Local sample banks](sample-instruments.md) · [MCP commands](mcp.md)

## Reproduce the checks

Run these commands from the repository root:

```sh
cargo run --release --locked -p dawwny-audio --example studio_audit
cargo run --release --locked -p dawwny-audio --example probe_studio
cargo run --release --locked -p dawwny-audio --example audit_bank -- --full --studio
```

The first command writes the actual two-bar previews, the editable starter, MIDI, a full mix and four matched-note before/after pairs to `artifacts/studio/`. For the same starter with sampled voices, append `-- --soundfont sample-banks/GeneralUser-GS.sf2`. That project stores the local path, not the sample data.

The second command checks three touch levels at three registers per pitched voice and all 47 drum keys in each kit, plus four-note groups. The third checks finite samples, headroom, DC, audibility and distinct quantized outputs over the full release tail. Omit `--studio` to include the compatibility archive. These checks catch technical faults; they do not measure how natural a performance sounds.
