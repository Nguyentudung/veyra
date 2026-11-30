# Veyra

Detailed technical documentation is organized in [docs/architecture.md](docs/architecture.md), [docs/playback.md](docs/playback.md), [docs/ui.md](docs/ui.md), [docs/platforms.md](docs/platforms.md), [docs/development.md](docs/development.md), [docs/performance.md](docs/performance.md), and [docs/roadmap.md](docs/roadmap.md).

Veyra is a native desktop media player written in Rust with GPUI. It is one
Cargo crate: first-party domains live as Rust modules under `src/`, and
`src/main.rs` is the executable entry point.

The main modules are:

- `src/app` — application bootstrap.
- `src/ui` — GPUI desktop interface and overlay composition.
- `src/playback` — engine façade and worker orchestration.
- `src/video` — FFmpeg/ALSA demuxing, decoding, rendering, and audio output.
- `src/statistics` and `src/scripting` — playback metrics and Lua tools.
- `src/playlist` and `src/utils` — reusable application helpers.
- `src/cache` — bounded memory reservations used by media queues.

## Features

- Local audio playback through FFmpeg/libswresample and ALSA
- Local video decoding through FFmpeg/libswscale and in-window GPUI image presentation
- Pause/resume, relative seeking, previous/next track navigation, mute, volume, and native fullscreen
- Video-first desktop layout with floating transport controls and an opt-in playlist overlay
- Playlist selection and wraparound playlist model
- Error presentation and cleanup when switching media

Open media with the **Open media** button in the empty state. `zenity` is used as the Linux file chooser.

## Build on Ubuntu

Install development/runtime dependencies:

```sh
sudo apt install ffmpeg libavformat-dev libavcodec-dev libavutil-dev libswscale-dev libswresample-dev libasound2-dev zenity clang libclang-dev
cargo run
```

Run the app with `cargo run` and all unit tests with `cargo test`.

## Benchmark Veyra against mpv

The test-data harness is documented in [benchmarks/README.md](benchmarks/README.md).
It is deliberately outside `src/`, because it is not part of the shipped
application. It uses Python plus `matplotlib` to write a JSON log and PNG chart
under the repository-root `log/` directory, including CFR media-clock FPS,
delivery/drop telemetry, and PSS shared-memory diagnostics. To build Veyra if
needed and run on the active desktop:

```sh
make benchmark
```

For headless Xvfb automation, use `make benchmark-headless` instead; it forces
the X11 backend rather than inheriting a Wayland socket and labels the result as
diagnostic-only for cross-player renderer RAM and physical-display FPS.

## Architecture and research

`src/playlist/lib.rs` contains application-owned playlist logic. `src/video/` owns the isolated media worker, FFmpeg format/codec contexts, ALSA output, resampling, and the synchronized one-frame mailbox. `src/ui/lib.rs` is the GPUI state/view boundary: it turns the worker's portable BGRA frame into a GPUI `RenderImage` and never performs decode or audio work. The interface contains the video canvas, floating transport controls, timeline, volume control, Statistics view, options menu, and Lua console.

VLC, FFmpeg, Symphonia, and GStreamer source were evaluated for separation of input/demux, codec modules, clocks, outputs, and playlist orchestration. FFmpeg was selected for the Ubuntu MVP because its low-level libraries provide broad container/codec coverage. Veyra does not copy VLC, FFmpeg, Symphonia, or GStreamer source or assets.

## Dependency and license audit

- Veyra: Apache-2.0.
- GPUI: 0.2.2, used for the native window, layout, input, and image presentation.
- FFmpeg shared libraries: LGPL-2.1-or-later in the Ubuntu configuration; exact build flags must be audited before redistribution. Some optional configurations are GPL, and codecs may carry separate patent obligations.
- ALSA library: LGPL-2.1-or-later.
- `bindgen`: build-time dependency used for generated FFmpeg/ALSA FFI.
- Veyra links to system shared libraries and does not ship codec binaries.

## Memory management

`src/cache` provides an RAII `MemoryBudget`. The audio queue is limited to one
second of 48 kHz stereo PCM and a 512 KiB allocation budget; reservations are
released when chunks are dropped or played. The software presentation path also
downscales its BGRA copy above 1600×900 pixels, bounding each CPU image at about
5.5 MiB before GPUI uploads it. This limits application-owned media buffers;
RSS also includes GPUI, FFmpeg codec contexts, ALSA buffers, shared libraries,
and allocator overhead, which a cache cannot reclaim while active.

## Current limitations

Clock reporting and duration display, bounded packet/frame queues, drag-and-drop event wiring, subtitle/audio-track selection, and late-frame dropping remain next milestones. The current worker keeps decoding and blocking audio I/O off GPUI's event loop and publishes frames through a bounded latest-wins mailbox.
