# Native popup request-to-visible benchmark

This optional comparison measures the existing `native_popup_clock` example
without changing its widgets, native grab, popup lifecycle, or production
renderer. It does not assert a latency target and is not part of CI.

## Build comparable examples

Build `native_popup_clock` twice (for example, in clean temporary archives of
`4fd65d6` and `642df35`, the parent and revision that removed redundant font
initialization). Use the same Rust toolchain, Cargo flags, locked dependencies,
profile and installed fonts. Keep the same widgets and popup dimensions across
variants to isolate a performance change. For those older revisions, copy only
the timestamp instrumentation (`trace_open_request` and its call), not the
current calendar/world-clock UI. For an optimized build, enable the existing
backend diagnostic by changing its guard inside
`initialize_surface_backend` **only in those temporary archives**:

```rust
if cfg!(debug_assertions) || std::env::var_os("RUTTER_POPUP_LATENCY").is_some() {
    eprintln!("rutter: initialized {} backend", backend.backend_type());
}
```

This lets the driver reject fallback on the parent or any popup without
changing backend selection. Apply the same instrumentation to both revisions.
Build sequentially with a separate `CARGO_TARGET_DIR` per archive, and keep
both executables. Sharing the target directory across archives can cause Cargo
to reuse an old binary. For a before/after comparison, verify the hashes are
different before running the measurements:

```sh
CARGO_TARGET_DIR="$VARIANT_TARGET_DIR" CARGO_BUILD_JOBS=1 CARGO_PROFILE_RELEASE_DEBUG=0 \
  CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  cargo build --release --locked --offline --example native_popup_clock
```

The driver requires the same Linux tools as the
[minimization smoke](MINIMIZED_SURFACE.md), and optionally uses `wayland-info`
to record whether the compositor advertises `wp_presentation`. It never starts
Cargo, uses an inherited Wayland display, or installs a compositor. Set
`FRAYM_BINARY`, `XVFB_BINARY`, `BEFORE_BINARY`, and `AFTER_BINARY` to the paths
of the already-built tools and example executables:

```sh
sha256sum "$BEFORE_BINARY" "$AFTER_BINARY"
python3 -m unittest discover -s tests/native -p 'test_popup_latency.py' -v
python3 tests/native/popup_latency.py \
  --fraym "$FRAYM_BINARY" --xvfb "$XVFB_BINARY" \
  --before "$BEFORE_BINARY" --after "$AFTER_BINARY" \
  --processes 3 --opens 9 --keep
```

The runs use the top-panel example in the same private FRAYM/Xvfb session at
1600×1200 and 1× scale. Each process owns a new parent; the clock opens and
closes repeatedly on that parent via native pointer input and outside
dismissal. Both variants are required to use software EGL on Wayland; the
driver excludes Vulkan ICDs and rejects runs that did not initialize OpenGL.
Process order alternates by pair.
Discard no slow samples from a completed comparison. The first popup in each
fresh process is reported separately; this is **not** a cold OS/font-cache
measurement. Min, median, nearest-rank p95 and max for reopens are reported
along with the median width of the observation intervals.

## Timing boundaries

The example emits `RUTTER_POPUP_OPEN_NS` in realtime nanoseconds immediately
before returning `SurfaceCommand::Open`. This excludes the native input
delivery and popup request preparation. The driver waits for the genuine
layer-parented xdg-popup, required grab and configured rectangle, then polls
X11 readback of the nested FRAYM host window for a small strip of actual UTC
clock ink. A uniform clear-only buffer is not counted as content.

The result is an **interval**: the request (or the start of the last empty
readback, whichever is later) through the end of the first readback containing
ink. The reported latency statistics use the upper bounds. They include
compositor scheduling, protocol-trace overhead, and observer sampling delay;
a realtime clock step invalidates a run. Protocol traces and raw intervals are
retained in the private artifact directory on failure and with `--keep`.

An EGL submit, Wayland configure or frame callback alone is not the endpoint.
This is direct pixel observation of nested compositor output, **not**
`wp_presentation.presented`, GPU scanout, or input-to-photon latency. The
driver does not request presentation feedback even if an environment advertises
it. Hardware/native sessions, other backends and compositors need their own
measurements; see `decisions/DEVLOG.md` for runs actually performed.
