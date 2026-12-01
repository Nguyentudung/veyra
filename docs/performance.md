# Performance, threading, and benchmarks

Veyra keeps the UI, media engine, and ALSA output in separate execution
domains. The UI thread never decodes media. The media engine owns the FFmpeg
format/codec contexts, while FFmpeg can create its own decoder workers for a
single video stream. This preserves packet and frame ordering without sharing
an `AVCodecContext` across Rust threads.

## Decoder CPU threading

Video decoding is multi-threaded by default. Veyra configures FFmpeg before
`avcodec_open2`; the actual active mode and effective number of threads appear
in the Statistics panel and Lua `veyra.get_statistics().video` table.

| Environment variable | Default | Meaning |
| --- | --- | --- |
| `VEYRA_VIDEO_THREADS` | `auto` | `auto` leaves one logical CPU free on systems with up to five CPUs and two on systems with six or more, capped at 8; `1` selects a single decoder thread; a positive number is capped at available logical CPUs. |
| `VEYRA_VIDEO_THREAD_MODE` | `auto` | `auto` lets FFmpeg use every thread type supported by the codec; `frame` emphasizes throughput; `slice` can reduce decoding latency when the stream supports slice threading. |

Frame threading can buffer extra decoded frames, so use
`VEYRA_VIDEO_THREAD_MODE=slice` or `VEYRA_VIDEO_THREADS=1` when seek/start
latency is more important than peak decode throughput. A codec that does not
support the requested mode automatically falls back to its supported mode;
playback does not fail solely because of a threading preference.

## Runtime paths

- The default renderer is the GPUI-compatible software path: FFmpeg software
  decode, `sws_scale` to BGRA, then a GPUI `RenderImage` upload. The optional
  `VEYRA_VIDEO_RENDERER=vulkan-readback` path is an off-screen YUV conversion
  experiment that still reads BGRA back to CPU memory; it is not the default
  and is not zero-copy.
- The software scaler allocates uninitialised output because `sws_scale`
  overwrites visible rows. It scales no larger than 1600×900 and, once the UI
  reports a device-pixel canvas, no larger than that visible canvas. Source
  images are never upscaled by this policy.
- Source PTS still paces decoding. For sources faster than the UI's existing
  16 ms mailbox poll interval, only frames that can be useful at that handoff
  cadence enter the BGRA conversion/allocation/upload path. Decoding and the
  media clock continue for every source frame; this removes work that would
  otherwise be overwritten in the one-frame latest-wins mailbox.
- The worker-to-UI mailbox holds one owned frame. Replacing an unread frame
  releases its CPU allocation outside the mailbox lock; GPUI drops the old
  image atlas entry when it accepts the next image.
- Audio uses a bounded one-second PCM queue and a dedicated ALSA writer thread,
  so a blocking `snd_pcm_writei` does not block demuxing or video conversion.
- Lua script directory scanning and runtime creation are deferred until a
  stream has its first frame (or one second for audio-only media). Explicit
  reload/console use starts it immediately.
- Source-paced video parks the media thread until its deadline; it does not use
  a busy-spin tail.
- Benchmark telemetry is opt-in and sampled at the existing 250 ms statistics
  cadence, so ordinary launches do not incur file-writing work.

## FPS telemetry semantics

The benchmark keeps media progress separate from delivery and display timing.
None of these values alone is a universal physical-display presentation counter.

- **CFR media-clock FPS estimate** (`media_clock_fps_estimate`) is emitted for
  both Veyra and mpv as nominal ffprobe source FPS × `Δmedia_time / Δwall_time`.
  It is available in headless runs and is the common FPS panel/chart metric.
  It is intentionally absent for VFR or unknown-rate media rather than being
  fabricated from an unreliable nominal FPS.
- **Veyra delivery FPS** (`delivery_fps`) is the delta of its
  `rendered_frames` output counter across the measurement window. It represents
  frames handed to GPUI as `RenderImage` values per second, not confirmed
  compositor scanout.
- **mpv display-sync telemetry** has no presentation-FPS label. When active,
  `display_sync_scheduled_cadence_fps = estimated_display_fps / vsync_ratio`
  is a scheduler/source cadence that may exceed physical refresh because drops
  can contribute zero vsync. Under Xvfb/no vblank it is absent with
  `no_display_sync`. The benchmark instead still reports its CFR media-clock
  rate and the explicitly modelled `source_frame_admission_fps_estimate`.
- Drop counters remain available regardless of display sync. Veyra's
  `frame_drop_count` is `processed_frames - delivered_frames`, so it includes
  intentional latest-wins mailbox coalescing. mpv records separate output
  (`vo_frame_drop_count`) and decoder (`decoder_frame_drop_count`) deltas.
  Treat them as diagnostics, not one interchangeable total.

## RAM telemetry and headless runs

PSS is the primary cross-process footprint metric; RSS is supplementary. The
benchmark also records `Pss_Shmem` so GPU-driver/memfd texture allocations are
visible separately from anonymous application heap.

`make benchmark-headless` is marked `headless_diagnostic`. Xvfb/Mesa can run
Veyra through Vulkan/lavapipe shared memory while mpv falls back to an X11 VO;
that makes absolute RAM samples useful for diagnosis but not an honest Veyra vs
mpv RAM ranking. Use `make benchmark` in a normal desktop session with matched
backend/VO/AO policy for an end-to-end footprint comparison.

`--mpv-video-sync` selects the mpv `--video-sync` policy; its default is
`display-resample`, which asks mpv for display-synchronised telemetry when the
video output supports it. Keep the same policy for every run and retain it in
the JSON configuration:

```sh
python3 -B benchmarks/benchmark.py --runs 5 \
  --mpv-video-sync=display-resample
```

Use a normal, vsync-capable graphical session when comparing display timing.
Xvfb/Mesa remains suitable for controlled smoke diagnostics and common CFR
media-clock FPS, but not for cross-player renderer RAM or physical-display FPS.

## Repeatable benchmark workflow

Run deterministic checks with:

```sh
make test
```

Run the desktop comparison (build time is excluded from the startup result):

```sh
make benchmark
# Equivalent with an explicit threading experiment:
python3 -B benchmarks/benchmark.py --build-veyra --runs 5 \
  --veyra-threads 4 --veyra-thread-mode frame
```

The comparison needs a graphical Linux session that both Veyra and mpv can
use. For headless automation, run it in a runner configured with Xvfb/Mesa,
for example:

```sh
make benchmark-headless
```

`benchmark-headless` clears inherited Wayland socket variables, forces
GPUI/winit to X11, and records `--headless` before starting Xvfb. Do not simply
wrap `make benchmark` in `xvfb-run` from a Wayland shell: winit can otherwise
select the parent Wayland session instead of the Xvfb display.

The JSON artifact records startup, process CPU, RSS/PSS/PSS-shared, Veyra
delivery telemetry (including rendered/processed frames, output-delta FPS,
interval and jitter, conversion timings, drop counters, and effective decoder
threads), and mpv media-clock, drop, VO/AO, and display-sync diagnostics. Under
Xvfb/no vsync the display-sync cadence is absent, while CFR media-clock FPS is
still reported for both players.
Performance runs are intentionally informational rather than a hard CI gate:
GPU drivers, CPU frequency policy, and desktop compositors make small
cross-machine deltas unreliable. Compare several runs on the same idle host
and keep the JSON artifact with the change being evaluated.
