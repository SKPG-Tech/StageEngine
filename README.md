# StageEngine

A desktop audio cue player for live stage productions, built with Rust.

StageEngine lets operators organize, trigger, and control audio cues during theatre shows, events, and performances. It provides a structured cue list with groups, real-time waveform display, trim markers, looping, and simultaneous playback.

## Features

- **Cue list** with drag-and-drop reordering, inline rename, and per-cue notes
- **Groups** to organize cues into collapsible folders
- **Simultaneous playback** of multiple cues
- **Waveform viewer** with zoom (scroll wheel), pan (middle mouse), and draggable start/end/playhead markers
- **Trim controls** via waveform markers or sliders
- **Looping** with finite count or infinite mode
- **Per-cue gain** (-40 to +40 dB) and **master volume** control
- **Keyboard shortcuts** -- Space to play and advance, Enter to play in place, P to pause, Escape to stop all, arrow keys to navigate
- **File import** via file picker or drag-and-drop (MP3, WAV, OGG, FLAC)

## Building

Requires [Rust](https://rustup.rs/) (edition 2024).

```sh
cargo build --release
```

## Tech Stack

| Crate | Purpose |
|---|---|
| [iced](https://iced.rs) | GUI framework |
| [rodio](https://github.com/RustAudio/rodio) | Audio playback |
| [rfd](https://github.com/PolyMeilex/rfd) | Native file dialogs |
| [serde](https://serde.rs) | Serialization |
| [lucide-icons](https://lucide.dev) | UI icons |

## Project Structure

```
src/
  main.rs              Entry point
  app.rs               Application state, message handling, keyboard shortcuts
  audio/
    mod.rs             Data models (Cue, CueGroup, CueEntry, WaveformData)
    playback.rs        Audio engine (rodio sink management, play/stop/seek/loop)
    waveform.rs        Waveform generation from audio files
  ui/
    mod.rs             UI module exports
    central_panel.rs   Cue list view
    side_panel.rs      "Now Playing" sidebar with mini waveforms
    bottom_panel.rs    Detail panel (info tab, time & loops tab)
    waveform.rs        Waveform canvas widget (zoom, pan, markers)
```
