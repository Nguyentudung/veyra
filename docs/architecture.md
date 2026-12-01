# Veyra architecture

Status labels: **Implemented**, **Partially Implemented**, **Planned**, and **Needs Verification**.

## Structure

```text
.
├── Cargo.toml
├── src/                         # shipped application source
│   ├── main.rs
│   ├── app/{Cargo.toml,src/}
│   ├── cache/{Cargo.toml,src/}
│   ├── playback/{Cargo.toml,src/}
│   ├── playlist/{Cargo.toml,src/}
│   ├── scripting/{Cargo.toml,src/}
│   ├── statistics/{Cargo.toml,src/}
│   ├── ui/{Cargo.toml,src/}
│   ├── utils/{Cargo.toml,src/}
│   ├── video/
│   │   ├── Cargo.toml
│   │   ├── build.rs
│   │   ├── wrapper.h
│   │   └── src/{audio,decoder,rendering,...}
│   └── player/                  # bundled Lua command examples
├── benchmarks/                  # test-data collection, not part of the app
│   ├── benchmark.py
│   └── render_chart.py
├── assets/
├── docs/
├── third_party/
└── video_test/
```

`src/main.rs` declares the root modules and starts `app::run`. `src/app/mod.rs` is the application bootstrap. `src/ui/mod.rs` owns the complete GPUI video-first view, floating overlays, input handlers, chooser integration, and the playback-to-image handoff. `src/playback/mod.rs` exposes the playback façade; `src/video/` owns native media and device implementation details. `src/playlist/mod.rs` owns track data and selection. `benchmarks/` stays outside this tree because it only collects test data.

## Engine boundaries

- `src/video/commands.rs`: worker command protocol.
- `src/video/state.rs`: public playback snapshot.
- `src/video/worker.rs`: command consumption, decoder replacement, pause loop, and shutdown.
- `src/video/mailbox.rs`: one-frame, latest-wins frame handoff and coalesced UI wakeups.
- `src/video/decoder/demuxer.rs`: libavformat container and packet ownership.
- `src/video/decoder/codec.rs`: stream selection and AVCodecContext lifecycle.
- `src/video/decoder/seek.rs`: seek and codec flush operations.
- `src/video/audio/`: audio decode, resampling, volume scaling, and ALSA output.
- `src/video/rendering/`: software BGRA conversion, optional Vulkan readback experimentation, canvas-aware presentation sizing, and timestamp pacing.
- `src/video/ffi.rs`: generated native bindings boundary.

```mermaid
flowchart LR
  UI[GPUI interface] -->|Command| W[video worker]
  W --> D[demuxer]
  D --> AC[audio codec]
  D --> VC[video codec]
  AC --> R[resampler]
  R --> A[ALSA output]
  VC --> S[software BGRA renderer]
  S --> F[BGRA frame]
  F --> I[GPUI RenderImage]
  I --> UI
```

## Ownership and concurrency

`Engine` in `src/playback/mod.rs` owns a command sender, mutex-protected snapshot handle, `FrameMailbox`, and one named `veyra-media-engine` thread. The worker in `src/video/worker.rs` owns `Decoder`; dropping/replacing it releases FFmpeg, swscale, swresample, and active ALSA resources. Each active audio output also owns a bounded-queue ALSA writer thread. GPUI never receives native decoder or device pointers. The mailbox is latest-wins: publishing a new frame replaces an older unpresented frame; GPUI similarly replaces its prior `RenderImage`. `PresentationClock` in `src/video/rendering/decoder.rs` applies decoded PTS values in stream time-base seconds before presentation admission, so packet decode speed does not determine playback speed.

The architecture is intentionally simple, but timing synchronization, bounded queues, and a formal playback state machine remain incomplete.
