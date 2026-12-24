# Development Log

## [2026-12-24T09:08:28-03:00] - Resize the World-Clock Popup In Place - 0.61.0

**Context:** Make the clock popup grow or shrink as cities are pinned or removed and fix the calendar padding's nightly float-literal warnings.

**Challenge:** Resizing must not reacquire a grab, retire the current surface, or treat the requested size as the drawable geometry. Existing apps should retain their popup behavior unless they opt in.

**Decision:** Add a defaulted `MultiWindowAppLogic::popup_size` hook, validate logical and physical dimensions, and issue only changed requests against the existing native popup. On X11, send position and size in one geometry request; on Wayland, reuse `xdg_popup.reposition` and leave allocation to the configure path. The example requests 580/620/694/768 logical pixels for zero/one/two/three clocks, capped thereafter, while smaller outputs retain scrolling. Type both padding values as `f32`. Keep the release version and amend the previous commit as requested.

**Files Changed:** Multi-window popup configuration and runtime, in-memory popup tests, vendored X11 popup placement, calendar padding, native clock example and layout tests, native popup drivers, `README.md`, and `docs/NATIVE_POPUPS.md`.

**Validation:** The 12 example tests, 14 focused popup runtime tests and 15 Python driver tests passed. The broader `multi_runner` and `native_menu` test runs passed (77 and 38 tests, respectively). The isolated Xvfb/FRAYM smoke verified 620→694→620 logical pixels and dismissal without additional roles or grabs at the top and bottom edges (`/tmp/opencode/rutter-dynamic-popup-j79kizp5`). Stable all-target/all-feature Clippy passed with `-D warnings`; nightly library Clippy passed with `-D float_literal_f32_fallback`. Root and vendored X11 formatting checks passed. X11 native behavior was not exercised.

## [2026-12-24T03:11:42-03:00] - Fit Three World Clocks and Round the ComboBox Toggle - 0.61.0

**Context:** Prepare the calendar and native world-clock changes for a minor release, including the final popup and ComboBox refinements.

**Challenge:** Three clock rows and the close action should fit without a scrollbar at the default size, while smaller outputs still need a scrollable document. The toggle should round visually without changing its pointer target or the editor's text reserve.

**Decision:** Request a 384×768 logical popup with vertical resize permitted and keep document scrolling for overflow. Align the demo's close action at the bottom. Paint a rounded toggle using the theme radius and keep the original toggle rectangle for hit testing. Publish the additive calendar and clock APIs in 0.61.0 without dependency changes.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, popup example and layout tests, the ComboBox renderer and raster tests, native probe/benchmark geometry, and `docs/NATIVE_POPUPS.md`.

**Validation:** The focused popup capacity regression verified that three city rows fit without scrolling and the fourth overflows at 320/384/800 logical pixels; the example's short-viewport Close hit-test also passed. Both ComboBox integration tests passed, including rounded corners in both themes and writing directions at 1×/1.5×/2×. All-target/all-feature Clippy with `-D warnings`, formatting, seven popup-latency driver unit tests, version consistency, and `git diff --check` passed. The full suite was not repeated for this commit at the user's request, and the enlarged popup was not retested in the native compositor matrix.

## [2026-12-24T00:37:55-03:00] - Prototype an Uncompressed GeoNames City Catalog - 0.61.0

**Context:** Let the native calendar example test a larger offline city directory without decompression, and avoid duplicate entries.

**Challenge:** GeoNames has repeated projected rows and homonyms across regions. Some IANA representative cities are also present under a regional timezone or a different spelling. Passing 34,000 entries directly to the ComboBox would repeat database-sized ranking during paint and input.

**Decision:** Embed a 395,618-byte versioned binary from the attributed GeoNames 2026-12-24 `cities15000` snapshot. A generator reduced 34,304 rows to 34,180 using city, country, region, and timezone identity. Decode the shared tables once, retain IANA coverage, and merge matching representatives without collapsing different cities in the same timezone. Keep administrative disambiguation for homonyms and validate pinned timezone identifiers. Cache at most 48 suggestions per edited draft and map each result back to its stable catalog index.

**Files Changed:** `examples/apps/native_popup_clock/{city_binary,city_catalog,world_clocks,main}.rs`, its `tzdb/` asset and generator, `tests/native/native_popup_smoke.py`, and `docs/NATIVE_POPUPS.md`.

**Validation:** First focused run caught duplicate labels where the sources disagreed (Ceuta, Vincennes, Matamoros, Petersburg). Added representative corrections and distinction by region, and retained a global unique-label assertion. Confirmed GeoNames attribution and timezone compatibility; regenerated the asset from the documented archive and verified byte identity with `cmp`. The final locked/offline `native_popup_clock` example tests (11), all-feature Clippy for the example (`-D warnings`), example build, formatting, 15 Python native-driver tests, and `git diff --check` passed. The isolated Xvfb/FRAYM smoke searched Seattle, added and removed clocks, and verified reopen (`/tmp/opencode/rutter-world-clock-ofl__21c`). Broader Rust suites were not rerun because this experiment does not change shared runtime code. This remains demo-only, with no dependencies, public API, version or lockfile changes.

## [2026-12-23T23:19:40-03:00] - Refine Calendar and Search World Clock Locations - 0.61.0

**Context:** Follow up item 74 with a tinted today marker, a trash action, minute-resolution world clocks, and searchable worldwide locations.

**Challenge:** Hiding seconds alone does not stop `Widget::clock` from updating at second boundaries. The example's separate UTC header still needs its existing behavior, and a larger catalog must not allocate a widget for every possible city.

**Decision:** Cache world-clock text in application state and refresh it on a minute-boundary wakeup only while the popup is open. Keep the UTC header independent. Use a native ComboBox to search public-domain IANA tzdata 2025b tables with 418 representative locations in 247 countries and territories, matching the existing `chrono-tz` rules. Retain stable focus paths only for previously pinned rows and give each SVG trash button a city-specific accessible label. The tint stays inside the day outline, leaving focus and other dates' selection unchanged.

**Files Changed:** `src/widgets/calendar/widgets.rs`, `tests/calendar_widget_tests.rs`, `examples/apps/native_popup_clock/` (minutes, catalog, IANA tables, layout tests), `tests/native/native_popup_smoke.py`, `README.md`, and `docs/NATIVE_POPUPS.md`.

**Validation:** Eight focused example tests and the focused calendar outline/fill raster test passed. The authenticated Xvfb/FRAYM top-panel smoke at 1× passed keyboard search for Iceland, add/remove, stable minute text across second ticks, and reopening (`/tmp/opencode/rutter-world-clock-ut6fn_ic`). The smoke waits for the retained city's pixels on reopen rather than assuming a fixed first-paint delay. All-target/all-feature Clippy with `-D warnings`, formatting, `git diff --check`, and 15 Python tests passed. The all-target Rust test command hit the 600-second tool limit after 11 test binaries passed; the remaining integration and example targets completed separately with the same flags. Across both runs, 30 test binaries completed: 1,754 passed, 0 failed, 44 ignored. No changes to dependencies, lockfile, version, or generated code.

## [2026-12-23T10:59:47-03:00] - Calendar Today Outline and Native World Clocks - 0.61.0

**Context:** Show a single persistent outline for today's date and add an editable world-clock section below the calendar in the native clock example.

**Challenge:** Keep day selection and keyboard focus distinct from today's marker, and make multiple living clocks and their controls fit a scrollable popup without shifting sibling focus identities on removal.

**Decision:** Keep the same composed calendar and date-picker APIs; use the system-local date for the outline, a fill for selection elsewhere, and bold digits when today is selected. Extend the existing `ClockFormat` so layout, paint and AccessKit use the same time, localized weekday/date and instant-specific UTC offset. Compose the section with a fixed catalog of ten IANA cities and keep selections in the example's state, not global toolkit state or disk. Keep the 32px panel and native popup routing; grow the scrollable popup to 384×560 logical pixels.

**Files Changed:** `src/widgets/calendar/{date,widgets}.rs`, `src/widgets/time/clock.rs`, `examples/apps/native_popup_clock/`, `tests/calendar_widget_tests.rs`, native popup drivers and docs.

**Validation:** Focused Rust runs passed for `calendar_widget_tests` (8), `native_popup_clock` (6), and the two `world_clock` formatting tests. Taffy tests covered 320/384/800px widths and 220px short viewports; Skia raster checks covered the date outline and clock paint in both themes at 1×/1.5×/2×. A native top-panel smoke on authenticated private Xvfb/FRAYM with software OpenGL verified calendar interactions, keyboard city choice, add/remove, ticking, persistence across reopens, and dismissal by Escape, outside click and scrolled Close. Logs: `/tmp/opencode/rutter-world-clock-oz_9lff4`. `cargo +stable test -p rutter --all-targets --all-features --locked --offline`: 1,752 passed, 44 ignored. All-target/all-feature Clippy with `-D warnings`, `cargo +stable fmt -p rutter -- --check`, the 15 native-driver Python unit tests and `git diff --check` passed.

**Limits:** The updated labwc edge/scale matrix and non-Linux or physical-display acceptance were not run. The fixed demo city catalog is not saved to disk. No new dependency, lockfile, version, fork or generated changes.

## [2026-12-23T02:33:55-03:00] - Prewarm Native Wayland Panel Popup Fonts - 0.61.0

**Context:** Bring the successful popup font prewarm prototype into the runtime for native arbitrary-content popups from visible Wayland panels and layer surfaces.

**Challenge:** The prototype moved about 119 ms of work before the click, but did it on the UI thread. A native grab must still use the original input event, and a live renderer cannot share mutable text or image caches with other surfaces.

**Alternatives:** Doing the preparation on the event-loop idle callback is simpler but can delay the next input. Retaining a hidden popup would alter the native lifetime and consume graphics resources. Neither is used.

**Decision:** Start at most one speculative CPU font preparation per runner once it has a visible Wayland panel or layer surface and no arbitrary popup. Transfer only a uniquely owned Skia font collection with Skia's checked send wrapper. Take it once with `try_recv`; pending, unavailable, and failed preparation leave the existing cold path in place. Create the popup, layout, cache and GPU resources normally and replenish the spare separately. No changes to role, grab, focus, first buffer, or public API.

**Files Changed:** `src/engine/multi_runner/{popup_fonts,startup}.rs`, `src/engine/{mod,multi_runner}.rs`, `src/render/{rich_text,image_cache}.rs`, the multi-runner and rich-text unit tests, and `docs/NATIVE_POPUPS.md`.

**Validation:** The two `popup_fonts` unit tests and the prepared/cold text metrics and raster comparison passed. `cargo +stable test -p rutter --all-targets --all-features --locked --offline`: 1,746 passed, 44 ignored. All-target/all-feature Clippy with `-D warnings`, package formatting, 14 existing Python driver tests and `git diff --check` passed. The current all-feature library fixture also passed the OpenGL minimization smoke's three cycles and both Weston Terminal controls (`/tmp/opencode/rutter-minimized-nrq8t2pq`).

**Native measurement:** Built the current tree and `56e5cdc` under the same locked/offline optimized release profile overrides as the popup timing benchmark, with identical example instrumentation and temporary font-path diagnostics. Discarded the first comparison when hashes revealed that the shared release cache had reused the baseline binary; cleared only Rutter's scratch release artifacts and verified distinct binaries and the worker diagnostic before restarting. On private Xvfb/FRAYM 0.5.5 with software EGL, `popup_latency.py --processes 3 --opens 9 --keep` measured 24 reopens each: request-to-visible median **409.41 → 295.65 ms** (−113.76 ms, −27.8%), p95 **435.33 → 307.23 ms**. Injected button press to visible median was **433.56 → 313.93 ms**. All 27 openings in the new binary consumed warmed collections; worker preparation took 112.84 ms median. With a separate scratch-only four-second worker delay, both native openings used the cold path and drew visible content before the worker completed (382.05 and 405.54 ms from request).

**Limits:** Pixel readback from nested FRAYM is not physical presentation timing; the compositor did not advertise `wp_presentation`. Quasar, hardware, and non-Linux sessions were not exercised. Artifacts: `/tmp/opencode/rutter-popup-latency-ugzgw4zo` (normal), `/tmp/opencode/rutter-popup-latency-ylxci_zz` (delayed), `/tmp/opencode/rutter-native-popup-prewarm.06AHne` (isolated builds and driver). No changes to version, dependencies, lockfile or generated files.

**Commit preparation:** Recorded the completed Rutter scope in the ignored local popup-font report and documented separate Cargo target directories and distinct executable hashes for before/after builds. Rechecked the three focused Rust regressions, all 14 native-driver unit tests, all-target/all-feature Clippy with `-D warnings`, formatting, and whitespace.

## [2026-12-22T11:58:50-03:00] - Measure Native Popup Content Visibility - Unreleased

**Context:** Follow up the redundant font initialization fix with a native before/after measurement of the existing clock popup.

**Challenge:** Separate the application request from input delivery and distinguish the first content visible on the nested output from a configure, clear buffer or swap acknowledgement.

**Decision:** Add opt-in request timestamps to the unchanged clock example and use private X11 readback of the nested FRAYM output to bracket the first visible clock ink. Require native popup geometry, layer ownership, grab, the same OpenGL backend and real dismissal on every open. Compare the exact parent and fix revisions with the same example instrumentation and profile; alternate process order and separate first opens from reopens.

**Files Changed:** `examples/apps/native_popup_clock/main.rs`, shared owned-FRAYM startup in `tests/native/minimized_surface_smoke.py`, and new `tests/native/{popup_latency.py,test_popup_latency.py,POPUP_LATENCY.md}`.

**Validation:** `python3 -m unittest discover -s tests/native -p 'test*.py' -v` passed 14 tests. On 0.60.2, `cargo +stable test -p rutter --example native_popup_clock --all-features --locked --offline` passed all three example tests, and the corresponding `cargo +stable clippy` command passed with `-D warnings`. Python syntax compilation, `cargo +stable fmt -p rutter -- --check` and `git diff --check` passed. Re-ran `tests/native/minimized_surface_smoke.py` with the previously compiled minimization fixture and the shared session setup: OpenGL passed all three cycles and both Weston Terminal controls (`/tmp/opencode/rutter-minimized-yi7t3_yw`). Verified the temporary archives against the historical lockfiles and identical example and backend diagnostics. Built both with Rust 1.95.0 using `cargo +stable build --release --locked --offline --example native_popup_clock` and the identical profile overrides in `tests/native/POPUP_LATENCY.md`.

**Native measurements:** Ran `python3 tests/native/popup_latency.py --fraym … --xvfb … --before … --after … --processes 3 --opens 9 --keep` once, with three fresh processes per revision and eight reopens per process. Both binaries ran sequentially on the same 1600×1200/1× private Xvfb/FRAYM 0.5.5 session (`44f8f05`, Linux x86_64, software OpenGL, FRAYM renderer llvmpipe LLVM 20.1.2). All 54 native layer-parented popups configured, grabbed input, showed clock text and were dismissed via outside clicks. Statistics use the **upper bounds** of the request-to-visible intervals:

| Open | Revision | n | Min (ms) | Median (ms) | p95 (ms) | Max (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| First in process | `4fd65d6` | 3 | 353.52 | 369.24 | — | 426.47 |
| First in process | `642df35` | 3 | 334.53 | 342.22 | — | 360.06 |
| Reopen | `4fd65d6` | 24 | 352.25 | 394.02 | 424.96 | 428.59 |
| Reopen | `642df35` | 24 | 347.66 | 368.68 | 412.88 | 414.57 |

The reopen upper-bound median fell by 25.34 ms (6.4%); the three pairs of process-level reopen medians all favored the corrected revision. Median reopen intervals were 6.48 ms wide before and 6.41 ms after. First-in-process numbers are descriptive only; OS and font caches were not flushed. Raw intervals, protocol traces and Wayland globals: `/tmp/opencode/rutter-popup-latency-7vyg7p3o`. Comparable binaries: `/tmp/opencode/rutter-popup-latency-build.LsZ1Ia`.

**Limits:** FRAYM did not advertise `wp_presentation` in this session. X11 pixel readback measures what appeared on the nested compositor output; it is not a presentation timestamp, physical-display latency or the share of latency spent in fonts. No claim for Quasar, real FRAYM hardware sessions, other backends/compositors, or manual/cross-platform visual acceptance. There was no layout, accessibility, runtime renderer, public API, dependency, version or lockfile change.

## [2026-12-22T11:48:08-03:00] - Prepare Native Minimization Coverage Commit - 0.60.2

**Context:** Package the expanded Wayland minimization regression in a new commit at the user's request.

**Challenge:** Synchronize release metadata without changing dependency resolution or implying acceptance on untested backends and sessions.

**Decision:** Bump the patch version without changing the production presentation policy or the public API. Keep `.gitignore` and the locally renamed `[DONE]_` issue out of the commit; the report still documents the remaining validation limits.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, and the native test and documentation files recorded below.

**Validation:** Locked/offline Cargo metadata resolved Rutter 0.60.2 for Linux and FreeBSD. Package formatting, Python syntax compilation, and Git whitespace checks passed. The prior regression validation is recorded below. Tests were not rerun for the version bump, at the user's request for this commit only.

## [2026-12-22T11:34:39-03:00] - Expand Native Minimized-Wayland Acceptance - Unreleased

**Context:** Revalidate the existing nonblocking Wayland EGL presentation fix on current Rutter and expand the native regression beyond the original OpenGL-only fixture.

**Challenge:** Confirm actual composited input and presentation on an isolated Wayland session, not just successful redraw dispatch or an inherited renderer fallback.

**Decision:** Keep the production swap policy unchanged. Require the selected backend for both surfaces, start the first minimize cycle via the real xdg-toplevel request, and keep compositor IPC minimize/restore tests for the other cycles. An opt-in independent Weston Terminal checks both minimizing an unrelated client and focusing/typing into it while Settings stays minimized. Report an early fixture exit with the backend initialization diagnostic instead of timing out.

**Files Changed:** `src/engine/multi_runner/minimized_integration.rs`, the test-only backend accessor in `src/engine/runner.rs`, `tests/native/minimized_surface_smoke.py`, `tests/native/test_minimized_surface_smoke.py`, and `tests/native/MINIMIZED_SURFACE.md`.

**Validation:** Built FRAYM 0.5.5 at `44f8f0585450f0bcbcaaa9a71eb5e35c94fb7fa2` using `cargo +stable build --locked --offline --bin fraym` in a clean temporary archive. The Rutter 0.60.1 fixture was built from `3f3ed09` plus these test changes with locked/offline all-feature Cargo options. `python3 -m unittest discover -s tests/native -p test_minimized_surface_smoke.py -v` passed 8 tests; `cargo +stable test -p rutter --lib --all-features --locked --offline gl::tests -- --test-threads=1` passed 14; the `engine::multi_runner` filter passed 74 (10 ignored). All-target/all-feature Clippy with `-D warnings`, package formatting, and whitespace checks passed.

**Native evidence:** `tests/native/minimized_surface_smoke.py` passed three cycles per backend on private Xvfb/FRAYM with `--backend opengl --terminal /usr/bin/weston-terminal` and independently with `--backend softbuffer`. Each run captured `xdg_toplevel.set_minimized`, nine publications and nine panel activations while Settings remained minimized, stable Settings identity, and the final draft `aaaa`. OpenGL also passed both unrelated-terminal controls. Artifacts: `/tmp/opencode/rutter-minimized-t7em13op` (OpenGL), `/tmp/opencode/rutter-minimized-67ge1csu` (Softbuffer). `--backend vulkan` with `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json` failed explicitly before any minimize cycle because Skia could not create its Vulkan direct context; artifacts `/tmp/opencode/rutter-minimized-mvmd_ac9`. Tested binary SHA-256: FRAYM `8285c098c92dfb78f7f5e1c27bbf622b69a69a9bb61fa97eaae05c7e438f1fa9`; Rutter fixture `fcf98ef5d164baf3e7ef81c76572a567fcbe96c91f8f6a94fe4b88612bc76edb`.

**Limits:** Quasar's pinned Rutter revision `742091c` already contains `3a83112`, but Quasar was not rebuilt or tested in the intended hardware session. Delayed popup-grab recovery, hide/show or occlusion, titlebar-button input, and non-Linux acceptance were not exercised. The full suite was not rerun for this test-only change. No production rendering, dependency, version, lockfile, or installed binary changes.

## [2026-12-22T02:01:04-03:00] - Prepare Content-Sized Overlay Commit - 0.60.1

**Context:** Package the modal and dialog card sizing fix in a new patch commit.

**Challenge:** Synchronize version metadata without changing dependency resolution or including the ignored local issue report.

**Decision:** Bump the patch version because the fix preserves public constructors, variant shapes, and callback contracts. Leave `.gitignore` and the local renamed report out of the commit.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, and the overlay layout, rendering, input, accessibility and test changes recorded below.

**Validation:** Locked/offline Cargo metadata resolved Rutter 0.60.1 for Linux and FreeBSD; formatting and whitespace checks passed. At the user's request, tests were not rerun for the version bump. The correction was already tested before the bump.

## [2026-12-22T01:43:31-03:00] - Size Modal and Dialog Cards to Their Content - Unreleased

**Context:** Remove the fixed 200 px card height from short forms and confirmations.

**Challenge:** The previous painter derived the card and action rectangles after layout; input, scrolling, overlays, and AccessKit did not all use those same rectangles.

**Alternatives:** An opt-in compact variant would preserve the 200 px appearance but would duplicate widget traversal and leave the existing layout/paint divergence in place. The existing constructors can instead use the resolved content geometry without changing their signatures or widget paths.

**Decision:** Lay out synthetic card and viewport nodes inside the existing blockers. Resolve the horizontal constraints before measuring height; the first visual review caught a clipped dialog line and wrapped modal action that the preliminary flex-basis measurement missed. Modals keep application-owned form padding and scroll overflowing content. Dialog text shares the regular wrapped paragraph renderer and scrolls separately from the action row. Pointer, wheel, drag, focus reveal and AccessKit use the resolved geometry, with full labels and description retained for accessibility.

**Files Changed:** `src/layout/overlay_card.rs`, `src/layout.rs`, renderer and hit testing, scroll/focus runtime, AccessKit projection, overlay regressions, and README.

**Validation:** The final locked/offline `overlay_card` filter passed 6 tests, including viewport geometry at 320/800 px, localized wrapping, RTL, the validated field's focus reveal, fixed dialog actions, wheel/keyboard routing, clipped raster output, and AccessKit bounds. The initial `dialog` and `modal` filters passed 9 and 34 tests respectively. Formatting, whitespace checks, all-targets/all-features Clippy with `-D warnings`, and the locked/offline binary build passed. The `dialog` and `modal_toast` demos passed the final X11 Weston/Xwayland smoke at 1×, 1.5×, and 2× in both themes. The visual review verified the full two-line confirmation and both wrapped modal buttons in the 800×600 window, plus keyboard scroll and a working fixed footer at 320×125. The original broader run was stopped after the visual defect was found; the final locked/offline all-features suite passed 2,031 tests with 44 ignored on the corrected source before the version bump. Ferrous Files, native Wayland, non-Linux systems, and a real screen reader were not tested.

## [2026-12-21T11:52:33-03:00] - Prepare the Context Menu Sizing Commit - 0.60.0

**Context:** Package configurable context menu height in a new release commit.

**Challenge:** Synchronize release metadata without changing dependency resolution or including the ignored local issue report.

**Decision:** Use a pre-1.0 minor release for the public `ContextMenuWith` variant. Existing constructors and defaults are unchanged; exhaustive matches must add the variant. Keep `.gitignore` and the local `[DONE]_` report out of the commit.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, and the implementation, demo and tests recorded below.

**Validation:** Locked/offline Cargo metadata resolved Rutter 0.60.0 for Linux and FreeBSD. Package formatting and Git whitespace checks passed. Tests were not rerun for the version bump, at the user's request for this commit only. Feature validation is recorded below.

## [2026-12-21T11:47:45-03:00] - Configure Context Menu Panel Height - Unreleased

**Context:** Let applications show long context menus without forced scrolling when there is room for all commands.

**Challenge:** Overlay and native requests must size the root and its children consistently, but painting, hit tests, and scrolling must use the final available bounds.

**Alternatives:** Adding a field to `Widget::ContextMenu` would simplify traversal but break existing direct construction. The separate configured variant preserves the existing constructor and variant shape; downstream exhaustive `Widget` matches need a new arm.

**Decision:** Add `ContextMenuOptions` and `Widget::context_menu_with`, sharing the original menu identity and navigation. Keep the 320 logical-pixel default for context menus and dropdowns, preserve native drawable guards, and clamp scroll against viewport or configured bounds. The demo uses 480 px to display its 416 px of content.

**Files Changed:** `src/widget/mod.rs`, `src/widgets/dropdown_menu/geometry.rs`, `src/render/context_menu_overlay.rs`, native menu request wiring and widget traversals, the context menu demo, README, and regression tests.

**Validation:** The locked/offline `context_menu` test filter passed 74 tests (4 ignored), including the 14-row case, short-view wheel and keyboard reveal, native configure shrink, and light/dark raster coverage at 1×, 1.5×, and 2×. Locked/offline all-targets/all-features Clippy with `-D warnings`, the binary build, formatting, and whitespace checks passed. The X11 demo on isolated Weston/Xwayland showed the full 416 px native menu, including the focused and disabled rows, and the last command was activated in both themes at all three scales. Native Wayland, Ferrous Files, non-Linux systems, and screen readers were not tested.

## [2026-12-21T11:25:48-03:00] - Prepare the HiDPI Fix Commit - 0.59.1

**Context:** Release the HiDPI glyph placement and sizing fix from item 73 as a patch.

**Challenge:** Synchronize version metadata without changing the dependency graph or including ignored local reports.

**Decision:** Bump the patch version because the renderer correction preserves the public API and input behavior. Keep `.gitignore` and the local issue report out of the commit.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, and the rendering fix and regression tests recorded below.

**Validation:** Locked/offline Cargo metadata, package formatting, and staged whitespace checks passed. At the user's request, tests were not rerun for this commit only; pre-bump validation is recorded below.

## [2026-12-21T11:07:31-03:00] - Correct HiDPI Glyph Placement and Size (73) - Unreleased

**Context:** Fix the local report of overlapping editor glyphs and dialog text drawn outside its card at fractional and high display scales.

**Challenge:** Cosmic-text expects a device-pixel offset and Swash returns a device-sized bitmap, while the canvas and caret, selection, and dialog geometry use logical pixels.

**Decision:** Scale the origin and each baseline before rasterization, then draw all glyph formats through the same logical destination rectangle. Preserve existing color and mask behavior and leave text measurement, editing, and hit testing unchanged. Construct the Skia image from owned, length-checked pixel data rather than uploading to a raw bitmap pointer.

**Files Changed:** `src/render/pipeline.rs`, `src/render/hidpi_text_tests.rs`, `src/render/mod.rs`, and the local HiDPI issue status.

**Validation:** The two new rendering regressions failed on the original painter and passed after the fix. `cargo +stable test -p rutter --lib --all-features --locked --offline hidpi_ -- --test-threads=1` passed all three HiDPI tests; the `render::` filter passed 230 tests (4 ignored), and `input_state_integration_tests` passed 29. Package formatting, locked/offline all-targets/all-features Clippy with `-D warnings`, the binary build, and whitespace checks passed. Isolated Weston/Xwayland screenshots verified typed text, wrapped messages, and the delete confirmation at 1×, 1.5×, and 2× in both themes. No unfiltered suite, Ferrous Files, native Wayland, or non-Linux run was performed.

## [2026-12-21T01:50:41-03:00] - Prepare Wayland Clipboard and Virtual Activation Commit - 0.59.0

**Context:** Version and commit the native Wayland clipboard fix (71) and opt-in virtual collection activation (72) in Rutter.

**Challenge:** Keep release metadata synchronized and document the new public selection variant without including unrelated local files or the separate downstream FreeBSD recipe (71.1).

**Decision:** Use the established pre-1.0 minor-bump convention for new public enum variants. Preserve the existing constructors and note the exhaustive-match change. Keep `.gitignore` and the separate `quasar_panel` work out of this commit.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, and the Rutter implementation, demo, documentation, and test files recorded below.

**Validation:** Locked/offline Cargo metadata for Linux and FreeBSD, package formatting, and staged whitespace checks passed. At the user's request, tests were not rerun for this commit only. Pre-bump validation and its limits are recorded below.

## [2026-12-21T00:37:10-03:00] - Activate Virtual Multiselection Items (72) - Unreleased

**Context:** Let applications open items in index-based virtual lists and grids without interpreting selection changes as activation requests.

**Challenge:** A second press may target another item or begin a drag, and selection updates may rebuild the source before the release. Existing selection-only policies must keep their behavior.

**Decision:** Add the opt-in `VirtualSelectionWith::multiple_with_activation` policy and dispatch only after both unmodified clicks complete on the same collection and source index. Recheck live bounds and item eligibility on release. Enter and the AccessKit custom action use the active item without rewriting selection. Keep the original `VirtualSelection` enum and constructors unchanged; exhaustive matches on the captured enum require the new `MultipleWithActivation` arm. The vlist demo reports selection and opening separately and reserves an outer scrollbar gutter.

**Files Changed:** `src/widget/{mod.rs,virtual_items.rs,id/structure.rs}`, virtual collection runtime and input in `src/engine`, `src/accessibility/mod.rs`, `src/render/mod.rs`, `examples/widgets/vlist_demo.rs`, `README.md`, and activation regressions.

**Validation:** Locked/offline all-feature tests passed: the `virtual` library filter (67 passed, 2 ignored), `captured_collection` (6), `virtual_selection_widget_tests` (5), the final `virtual_activation` filter (3), the `vlist_demo` filter (3), and the new `multiple_with_activation` doctest. Package formatting, all-targets/all-features Clippy with `-D warnings`, the demo build, and Git whitespace checks passed. An isolated Weston/Xwayland smoke verified the single-click and double-click status at 800px and reviewed captures at 320px in light and dark. The full unfiltered suite, non-Linux desktops, and a real screen reader were not exercised for this change.

## [2026-12-20T22:57:12-03:00] - Enable the Native Wayland Clipboard (71) - Unreleased

**Context:** Allow Rutter layer-shell apps to initialize on Wayland sessions that expose clipboard data control but have no X11 display.

**Challenge:** Engine startup requires an `arboard::Clipboard`; without arboard's Wayland backend even a compositor that offers data control cannot satisfy that requirement.

**Alternatives:** Making the clipboard optional at startup would also address compositors without data control, but would require changing the clipboard contract exposed by app updates or introducing a project-owned service.

**Decision:** Enable arboard's `wayland-data-control` feature on Linux and FreeBSD, preserving the existing X11 fallback and public API. Exercise clipboard round-trip and panel startup without `DISPLAY` on the private FRAYM smoke path. Document that sessions without either usable backend still fail. Keep the downstream Git pin unchanged until a fetchable revision exists.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `docs/WAYLAND_LAYER_SHELL.md`, `tests/native/layer_shell_smoke.py`, and `src/engine/multi_runner/layer_shell_integration.rs`. `README.md` clarifies the separate virtual multiselection activation limitation (72).

**Validation:** Locked/offline Cargo metadata resolved the Linux and FreeBSD targets with the new feature. `cargo +stable test -p rutter --lib --all-features --locked --offline multi_runner -- --test-threads=1` passed 74 tests (10 ignored), and Clippy with `--lib --tests --all-features --locked --offline -- -D warnings`, formatting, Python AST parsing, and whitespace checks passed. The owned FRAYM smoke with `--wayland-clipboard-only` passed a text round-trip and rendered four layer-shell panels plus Settings without `DISPLAY`. The full FRAYM run reached those milestones but failed its later work-area assertion: after closing the top panel, Settings moved from y=80 to y=40 rather than y=0. Native FreeBSD compilation and the full test suite were not run.

## [2026-12-11T00:45:08-03:00] - Prepare the File Tree Commit - 0.58.0

**Context:** Bump Rutter and commit the navigable FileTree foundation from item 70.1.

**Challenge:** Synchronize version metadata without changing dependency resolution or including unrelated local edits.

**Decision:** Follow the established pre-1.0 minor-bump convention for new public enum variants. Document the exhaustive-match changes and keep the rest of item 70.1 open. Exclude local changes to `.gitignore` and `examples/widgets/drawer_demo.rs`.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, `docs/FILE_TREE_PLAN.md`, `decisions/DEVLOG.md`, and the FileTree implementation, demo, and tests described below.

**Validation:** Locked/offline Cargo metadata for `x86_64-unknown-linux-gnu` resolved Rutter 0.58.0; Cargo changed only the root package version in the lockfile. Package formatting, locked/offline all-targets/all-features Clippy with `-D warnings`, nine locked/offline all-features FileTree library and demo tests, and staged whitespace checks passed. The full suite and native smoke checks were run before the version-only bump, as recorded below.

## [2026-12-10T13:36:01-03:00] - Implement the Navigable File Tree Foundation (70.1) - Unreleased

**Context:** Deliver the first stage of item 70.1 and demonstrate the public widget with in-memory data, without implementing filesystem commands in Rutter.

**Challenge:** Keep row identity, focus reveal, hit testing, and accessible actions consistent when branches expand, reorder, scroll, or become disabled.

**Decision:** Use a validated, cheaply cloned snapshot and a flattened projection of expanded rows. The app owns selection and expansion and receives typed requests. Paint only intersecting rows, but expose the expanded hierarchy to AccessKit with clipped bounds and stable IDs. Keep the scrollbar at the physical right, like `ScrollView`, while mirroring row contents and inline navigation in RTL. Multi-selection, command permissions, editing, and transfers remain separate stages.

**Files Changed:** `src/widgets/file_tree*`, `src/render/file_tree.rs`, `src/accessibility/file_tree.rs`, widget identity/layout and engine input/scroll integration, `examples/widgets/file_tree_demo.rs`, `README.md`, and `docs/FILE_TREE_PLAN.md`.

**Validation:** `cargo +stable fmt -p rutter -- --check`, locked/offline all-targets/all-features Clippy with `-D warnings`, and Git whitespace checks passed. The `file_tree` filter passed nine tests, including nested scrolling, disabled actions, model topology, and raster coverage in both directions and themes at 1×, 1.5×, and 2×. The unfiltered all-targets/all-features suite passed 1,732 tests (44 ignored), and `--doc --all-features` passed 336 doctests. Xephyr/X11 with OpenGL exercised both demos at 800×600 dark and 320×450 light/dark, including keyboard expansion, reveal of the last of 200 fixtures, and opening it. Initial narrow captures showed the outer scrollbar overlapping RTL content and a truncated checkbox label. After reserving a separate gutter and shortening the label, the demo layout regression, Clippy, the binary build, and both native smoke runs passed again. Wayland, physical touch, and a real screen reader were not exercised.

## [2026-12-08T23:01:13-03:00] - Plan the Full File Tree (70.1) - Unreleased

**Context:** Extend item 70 from a navigable file tree to an explorer with file operations and selectively disabled items.

**Challenge:** Make editing, batch actions, and transfers obey the same restrictions across mouse, keyboard, and accessibility without making the widget responsible for filesystem access.

**Decision:** Plan typed requests against stable node keys and let the application perform operations and report results. Distinguish disabled items and subtrees from individual unavailable commands, preserve controlled selection, and require confirmation for deletion. Stage implementation around model and viewport, commands, transfers, and demo acceptance.

**Files Changed:** `docs/FILE_TREE_PLAN.md` and this log.

**Validation:** Reviewed the existing controlled widget, virtual viewport, context menu, text input, and drag/drop patterns. Reviewed the documentation diff and Git whitespace checks. No Rust source, dependencies, lockfile, version, or generated files changed; compilation, lint, and tests do not apply to this planning-only change.

## [2026-12-07T23:29:17-03:00] - Prepare the Toast Commit - 0.57.0

**Context:** Bump the package version and commit the actionable, asynchronous, and compact legacy toast work from item 67.2.

**Challenge:** Synchronize the release metadata without changing dependencies or rerunning the already completed test suites for this commit.

**Decision:** Use the next `0.x` minor version, following the project's pre-1.0 convention for public enum additions. Existing `Widget::toast` calls and direct `Widget::Toast` construction still compile; exhaustive `Widget` matches need a `ToastWith` arm. Keep the unrelated local `.gitignore` edit out of the commit.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, `decisions/DEVLOG.md`, and the toast implementation, demo, and regressions recorded below.

**Validation:** Locked/offline Cargo metadata for `x86_64-unknown-linux-gnu` resolved Rutter 0.57.0; the lockfile changed only the root package version. Unfiltered offline metadata could not fetch the uncached iOS dependency. Package formatting, locked/offline all-targets/all-features Clippy with `-D warnings`, and Git whitespace checks passed. Tests and doctests were not rerun at the user's request for this commit only. The previous validation was 1,723 tests and 335 doctests passed, with 44 tests ignored.

## [2026-12-07T12:41:21-03:00] - Modernize Compact Toasts Without Changing Their API - Unreleased

**Context:** Bring the existing four toast kinds in `modal_toast` in line with the compact notification reference without requiring applications to migrate to `ToastWith`.

**Challenge:** Add a status icon and a real close control while preserving the legacy constructor, variant fields, owner IDs, positioning options, and timeout behavior.

**Alternatives:** Adding an `icon` field to `Widget::Toast` would break direct enum construction. Migrating only the demo to `toast_with` would leave other legacy callers unchanged visually.

**Decision:** Derive distinct vector glyphs from `ToastKind` and share responsive geometry, painting, hit testing, and accessibility with richer notifications. The compact card has a themed surface and omits the former visual countdown strip; timers are unchanged. Closing emits the existing callback once, if provided, and latches until the view hides or removes the toast. During a focus trap the card remains visible but passive. Narrow text may ellipsize, with the full message published to AccessKit outside the focus trap. Custom SVGs still use `toast_with`.

**Files Changed:** `src/render/toast.rs`, `src/render/mod.rs`, `src/engine/`, `src/accessibility/mod.rs`, `src/widget/`, `examples/widgets/modal_toast_demo.rs`, and `README.md`.

**Validation:** Stable, locked/offline Cargo checks passed sequentially: 37 targeted tests, all-targets/all-features tests (1,723 passed, 44 ignored), 335 doctests, Clippy with `-D warnings`, demo build, package formatting, and `git diff --check`. Raster and geometry tests covered both themes, LTR/RTL, and 1×/1.5×/2× scales. On Xephyr/X11, verified all four cards and mouse dismissal at 800×600 in dark mode, and the light error card at 800×600 and 320×450. No Wayland, physical touch, or live screen-reader validation. No dependency, version, lockfile, generated-file, or Git index changes.

## [2026-12-07T11:12:04-03:00] - Add Actionable and Promise Toasts (67.2) - Unreleased

**Context:** Add notifications with titles, descriptions, SVG icons, actions, and asynchronous loading, success, and error states.

**Challenge:** Keep a single toast ID across task phases, wake the event loop when work settles, and keep painting, hit testing, keyboard focus, and accessibility in agreement without changing the legacy toast API.

**Decision:** `toast::promise` runs a runtime-independent future on a native worker, while `toast::track` preserves the result of a future driven by the caller's executor. The engine observes completion and starts the timeout only in the terminal phase. Closing does not cancel the task or let completion reopen the toast. Actions send their own message and close the toast without `on_dismiss`. A shared overlay planner supplies responsive geometry and mirrors controls in RTL while retaining physical corners. Rich toasts stay out of focus traps; AccessKit publishes a polite status and actionable buttons. The original `Widget::Toast` remains supported; exhaustive `Widget` matches need a `ToastWith` arm.

**Files Changed:** `src/widgets/toast.rs`, `src/widget/`, `src/engine/`, `src/render/toast.rs`, `src/render/mod.rs`, `src/accessibility/mod.rs`, `examples/widgets/modal_toast_demo.rs`, and `README.md`.

**Validation:** Sequential stable, locked/offline Cargo commands passed: 35 targeted tests, full all-targets/all-features tests (1,721 passed, 44 ignored), 335 doctests, all-targets/all-features Clippy with `-D warnings`, package formatting, and the demo build. `git diff --check` passed. Geometry and raster checks covered both directions, both themes, and 1×/1.5×/2× scales. Xephyr/X11 with software OpenGL at 800×600 verified Undo, success and error updates without further input, and dismissal during loading; a 320×450 capture verified that controls reflow below the content. Wayland, physical touch, and a live screen reader were not tested. No version, dependency, lockfile, generated-file, or Git index changes.

## [2026-12-07T03:35:16-03:00] - Prepare the Configurable Tabs Commit - 0.56.0

**Context:** Commit the tab bar improvements from item 67.1 as Rutter 0.56.0.

**Challenge:** Synchronize the release metadata while preserving existing tab constructors, documenting the new exhaustive-match requirement and excluding the unrelated local `.gitignore` edits.

**Decision:** Advance from 0.55.1 to 0.56.0 under the project's pre-1.0 convention. Mark `Widget::TabBarConfigured` as a source compatibility change for downstream exhaustive matches and reserve 1.0.0 for the stable release. Regenerate `Cargo.lock` with Cargo; only the root package version changes. Do not tag, push or publish.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, and this log, together with the tab implementation, demos and regressions documented below.

**Validation:** Locked/offline all-features Cargo metadata resolved Rutter 0.56.0 for Linux. Package formatting, locked/offline all-targets/all-features Clippy with `-D warnings`, and Git whitespace checks passed. Tests and doctests were not rerun for this commit at the user's request; this is a one-time exception. The entry below records the suite and live demo checks performed before the version bump.

## [2026-12-07T03:11:36-03:00] - Scrollable, Vertical and Configurable Tabs - Unreleased

**Context:** Item 67.1 adds wheel scrolling, vertical orientation, a pill variant, per-item disabled states, decorative SVG icons and RTL support to native tab bars.

**Challenge:** Keep painting, pointer coordinates, keyboard reveal and AccessKit bounds in sync as tabs move through a clipped strip. Scrolling must preserve the controlled selection and still let the containing document scroll at the strip boundary.

**Alternatives:** Shrinking every tab to fit preserves a single row but makes labels and targets unusable as the count increases. Reversing the item list for RTL simplifies placement but changes callback indices and identities. Moving selection with the wheel makes it impossible to inspect hidden tabs without changing the panel.

**Decision:** Use shared one-axis geometry with 96 logical pixels as the horizontal minimum extent when space permits and 40 logical pixels per vertical item. Store the logical offset in a separately registered strip viewport, preserving existing tab IDs and the public `TabState` shape. Mirror coordinates and directional input, not the model. Preserve the existing constructors and add `Widget::tab_bar_configured`; exhaustive `Widget` matches need a new `TabBarConfigured` arm. Use shared spacing tokens in both demos, including a document gutter that keeps RTL headings and tabs clear of the scrollbar. Retain full accessible labels when visible labels ellipsize.

**Files Changed:** Tab API and geometry in `src/widgets/tab_bar.rs` and `src/widget/`; rendering and hit testing in `src/render/`; event routing and focus reveal in `src/engine/`; tab roles and bounds in `src/accessibility/`; CLI demos in `examples/widgets/tab_demo.rs` and `src/main.rs`; README and runner/raster regressions.

**Validation:** Sequential locked/offline Cargo validation covered six targeted tab tests and all library, binary, integration and example targets (1,714 passed, 44 ignored), plus 335 doctests. Package formatting, all-targets/all-features Clippy with `-D warnings`, the demo build and Git whitespace checks passed. Raster checks exercised light and dark themes at 1x, 1.5x and 2x. Reviewed `tabs` and `tabs_rtl` via Xephyr/X11 with software OpenGL at 800×600 and 320×450; exercised horizontal and vertical wheel scrolling, disabled clicks, activation of revealed tabs, Home navigation and theme switching. No real screen-reader, Wayland or non-Linux runtime validation. No version, dependency, lockfile or generated-file changes.

## [2026-12-07T01:53:01-03:00] - Prepare the Shortcut Tooltip Fix Commit - 0.55.1

**Context:** Commit the shortcut tooltip dismissal fix as Rutter 0.55.1.

**Challenge:** Keep version metadata synchronized while preserving the existing tooltip API and excluding the unrelated local `.gitignore` change.

**Decision:** Use a patch version because the fix preserves widget focus, public API signatures, and dependency versions. Regenerate the lockfile with Cargo; only the root package version changes.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, and this log, together with the tooltip fix and regressions documented below.

**Validation:** Locked/offline all-features Cargo metadata resolved Rutter 0.55.1 for Linux. Package formatting, locked/offline all-targets/all-features Clippy with `-D warnings`, and Git whitespace checks passed. Tests and doctests were not rerun for this commit at the user's request; this is a one-time exception. The preceding entry records validation of the fix before the version bump.

## [2026-12-06T21:59:39-03:00] - Dismiss Shortcut Tooltips Without Clearing Focus - Unreleased

**Context:** After clicking Help in the Kbd demo, the tooltip stayed visible when the pointer moved away and when the user clicked blank scroll content.

**Challenge:** The button legitimately retains focus on those clicks. The tooltip must stop using that focus as a visibility trigger without breaking keyboard activation or discovery.

**Alternatives:** Clearing focus on an outside press would also interrupt keyboard interaction with the retained control. Using hover alone would remove keyboard discovery.

**Decision:** Separate shortcut-hint eligibility from the routed focus ID in the paint pass. A mouse press suppresses the focus-triggered hint but leaves hover and ordinary focus effects intact. Tab navigation or an accessibility focus action restores the hint. Keep the legacy tooltip unchanged.

**Files Changed:** Runner pointer, keyboard and accessibility routing; engine and renderer focus metadata; shortcut tooltip and scroll regressions; internal render fixtures; `README.md` and public tooltip documentation.

**Validation:** Ran four targeted shortcut tooltip regressions, then sequential locked/offline all-features tests for all targets (1,709 passed, 44 ignored) and doctests (335 passed). All-targets/all-features Clippy with `-D warnings`, the demo binary build, package formatting, and Git whitespace checks passed. Reproduced the original behavior on Linux Xephyr/X11, then verified hover, leaving Help after a click, outside dismissal of the keyboard-opened hint, and Tab rediscovery in both demos at 800×600. No real screen-reader or Wayland validation. No version, lockfile, dependency, or API signature changes.

## [2026-12-06T02:45:44-03:00] - Place Shortcut Hints Inside Text Fields - 0.55.0

**Context:** Move the demo's Ctrl+Enter keycaps inside the Command field and commit the completed Kbd feature as Rutter 0.55.0.

**Challenge:** The field, not the keycaps, must own focus and editing. Its caret, selection, and horizontal scroll must use the same reserved width as painting, with the hint on the logical trailing edge in both directions.

**Alternatives:** A sibling addon cannot share the field border. Painting an overlay without changing the editor viewport would let the text or caret run underneath it.

**Decision:** Use `Widget::TextInputWithKbd` as a native single-line field with the existing field identity. Share the hint geometry between rendering and editor runtime, and omit the visual hint when the editor would be too narrow. Keep the full shortcut in the field's accessible description. Bump the pre-1.0 minor version and document the new exhaustive-match arms.

**Files Changed:** `Cargo.toml`, Cargo-generated `Cargo.lock`, `README.md`, the Kbd demo and demo layout checks, and the widget, layout, rendering, input runtime, hit-testing, and accessibility modules.

**Validation:** Locked/offline Cargo metadata resolved Rutter 0.55.0 and the lockfile changed only the root package version. Package formatting, all-targets/all-features Clippy with `-D warnings`, the demo binary build, and Git whitespace checks passed. On Xephyr/X11 with OpenGL, reviewed both demos at 800×600 and 320×450. Confirmed that Ctrl+Enter submits from the field, the hint mirrors inside the border, and long text and the caret stay clear of the keycaps. Tests, including the new inline geometry regression, were not run for this commit at the user's request; this is a one-time exception. No new dependencies, migrations, or generated changes beyond the root lockfile version.

## [2026-12-06T02:06:21-03:00] - Add Passive Keyboard Keycaps - Unreleased

**Context:** Display single keys and chords on their own and in buttons, field addons, and tooltips, with LTR and RTL demos.

**Challenge:** Keep measurement and painting in sync when caps wrap or ellipsize, follow local direction without changing logical reading order, and present hints without introducing focus stops or implying that a shortcut is registered.

**Decision:** Share a retained shaped-text layout between the native `Kbd` leaf and the shortcut tooltip. Expose a chord as one passive label or as part of its owning control's description. Use `ButtonContent` and a centered field addon container for composition. Keep the legacy tooltip behavior and child identity; the shortcut tooltip is in-surface, opens on hover or direct focus, and stays inside the live clip. The demos bind shortcuts through `AppLogic::shortcut` and reserve a document gutter for the physical scrollbar.

**Files Changed:** `src/widgets/kbd.rs`, `src/widget/`, `src/layout.rs`, `src/render/`, `src/accessibility/mod.rs`, engine/widget visitors, `examples/widgets/kbd_demo.rs`, shared demo layout and CLI registration, and `README.md`.

**Validation:** Ran targeted keycap, tooltip, and demo regressions. Sequential locked/offline all-feature Cargo runs covered the library (1,234 passed, 44 ignored), binary (158 passed), integration and example targets (315 passed), and doctests (335 passed). All-targets/all-features Clippy with `-D warnings`, the demo binary build, package formatting, and `git diff --check` passed. Raster regressions cover both themes and 1×/1.5×/2× scales. Reviewed both demos at 800×600 and 320×450 in Linux Xephyr/X11 with OpenGL: checked tooltip placement, narrow scrolling and theme switching, and verified Ctrl+S, Ctrl+Enter and F1. No Wayland, physical touch, or real screen-reader validation was performed. The new public variants require downstream exhaustive matches to add arms; no version, dependency, lockfile, or data migration changes.

## [2026-12-05T23:06:13-03:00] - Prepare the Direction and Disabled-State Commit - 0.54.0

**Context:** Record the subtree direction API, disabled-interaction fixes, and seven updated widget demos in the 0.54.0 commit.

**Challenge:** Keep the package version and documentation synchronized without changing dependencies or including the local `.gitignore` edit.

**Decision:** Advance from 0.53.0 to 0.54.0 under the project's pre-1.0 convention, reserving 1.0.0 for the stable release. Mark the new `Widget::DirectionProvider` arm as a source compatibility change. Do not tag, push, or publish.

**Files Changed:** `Cargo.toml`, the root package entry in `Cargo.lock`, `README.md`, and this log, together with the item 69 implementation and examples documented below.

**Validation:** All-features Cargo metadata resolved Rutter 0.54.0 in locked/offline mode with the Linux target filter. The lockfile changed only the root package version. Package formatting, locked/offline all-targets and all-features Clippy with `-D warnings`, and Git whitespace checks passed. Tests were not rerun for this commit at the user's request; this is a one-time exception.

## [2026-12-05T22:50:26-03:00] - Demonstrate Disabled Widget States (69) - Unreleased

**Context:** Make the disabled state interactive in the Popover, ScrollView, Table of Contents, Table, Carousel, VirtualList and VirtualGrid demos.

**Challenge:** The restoring control must remain reachable outside each disabled subtree, even in the short scrollable demo pages. The two carousels and two grids must remain independent.

**Decision:** Use a shared checkbox layout with room for the focus ring and apply `Widget::enabled` to the target only. All demos start enabled and retain their selections across toggles. The Popover clears its open flag on disable so it does not reopen on enable. The sectioned grid also exposes a separate first-folder toggle without removing that item or changing its key.

**Files Changed:** Seven demo modules and the shared layout in `examples/widgets/`, the actual-grid runner regressions, and `README.md`.

**Validation:** Ran the all-features demo binary test suite (155 passed), targeted `actual_vgrid` library tests (5 passed, 1 opt-in profile ignored), all-targets/all-features Clippy with `-D warnings`, the demo binary build, formatter check and `git diff --check`. Verified pointer disable, blocked activation and re-enable in the final Popover (320×450) and VirtualGrid (800×600) demos in dark theme on Linux Xephyr/X11 with OpenGL. No new dependencies, version bump or data migration.

## [2026-12-05T15:12:03-03:00] - Subtree Direction and Disabled Interactions (69) - Unreleased

**Context:** Support mixed LTR/RTL interfaces without replacing the window locale, and stop retained interactions when a subtree becomes disabled.

**Challenge:** Layout, painting, keyboard and pointer routing, keyed virtual items, and portaled menus must agree about direction without changing widget paths or IDs. A clipped open popover must be able to reappear on scroll, but a disabled popover must stop intercepting input. Disabling a live scroll viewport must stop its gesture or animation without resetting its offset.

**Decision:** Resolve `Widget::DirectionProvider` into the existing Taffy nodes, letting the nearest provider win. Use the resolved direction for inline geometry, text, and horizontal navigation. Carry the owner direction with collected dropdown anchors and resolve context-menu direction structurally. Preserve physical Drawer edges, vertical key semantics, and numeric AccessKit actions. Reconcile retained scroll interactions and popover input eligibility on publication without discarding disabled widgets' labels or values. The public `Widget` variant requires a new arm in exhaustive matches; no migrations or dependencies changed.

**Files Changed:** Widget wrappers, Taffy layout, render and hit geometry, AccessKit nodes, engine publication and input routing, menu portals and native placement, virtual widget visitors, regressions, and `README.md`.

**Validation:** Ran targeted provider/disabled and Select accessibility regressions, then `cargo +stable test -p rutter --all-targets --all-features --locked --offline -- --test-threads=1` (1,694 passed, 44 ignored) and the all-features doctests (335 passed). All-features build, all-targets/all-features Clippy with `-D warnings`, package formatting and `git diff --check` passed. Raster tests cover mixed directions at 1×, 1.5× and 2×. Opened the RTL Menubar demo's File popup on Linux in Xephyr/X11 with OpenGL at 320×450 and 800×600 and inspected the captures. This was a dark-theme X11 smoke check, not Wayland, physical touch, a real screen reader, or a cross-platform visual review.

## [2026-12-05T03:03:22-03:00] - Prepare the Drawer Commit - 0.53.0

**Context:** Bump Rutter and commit the completed Drawer feature, including the floating presentation and 30% demo side panels.

**Challenge:** Keep the manifest, Cargo-generated lockfile and README in sync, while leaving the unrelated local `.gitignore` change outside the commit.

**Decision:** Advance from 0.52.0 to 0.53.0, following the project's pre-1.0 minor-version convention and reserving 1.0.0 for the stable release. Downstream exhaustive matches must handle `Widget::Drawer`, `HitResult::DrawerConsume` and `HitResult::DrawerHandle`. Do not tag, push or publish.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md` and this log for the version bump; the same commit includes the Drawer implementation, launchers and regression tests documented below.

**Validation:** Linux-filtered Cargo metadata with all features in locked/offline mode resolved Rutter 0.53.0. The lockfile diff contains only the root package version. Package formatting, all-target/all-feature locked/offline Clippy with `-D warnings`, and Git whitespace checks passed. No tests were rerun for this commit at the user's request; this one-time exception does not supersede the validation recorded for the feature below.

## [2026-12-05T02:58:06-03:00] - Round Floating Drawer Corners - Unreleased

**Context:** Give floating Drawers rounded corners without changing the docked style.

**Challenge:** Keep the fill, children, and swipe grip inside the same curved outline, and preserve the free-edge shadow during drag.

**Decision:** Apply the theme's medium radius to all four floating corners. Clip the panel's fill, content, and grip to that shape and form the gradient shadow from the difference between two rounded shapes. Docked Drawers retain square corners. This is a paint change only: panel bounds, pointer routing, and accessibility geometry remain rectangular.

**Files Changed:** `src/render/{mod.rs,drawer.rs}`, `src/widget/drawer.rs`, `src/engine/runner/drawer_tests.rs`, `examples/widgets/drawer_demo.rs`, `README.md`, and this log.

**Validation:** Sequential stable, locked/offline Cargo: `--lib drawer` passed (16), `--bin rutter drawer` passed (4), and `--lib render::` passed (215, 4 ignored), including raster checks on all four sides, both themes, and 1×/1.5×/2× scales. All-target/all-feature Clippy with `-D warnings`, binary build, package formatting, and Git whitespace checks passed. A native Xephyr X11/OpenGL capture at 320×460 confirmed rounding only in floating mode and a 96-pixel width in both modes. The full suite was not rerun for this paint-only change; Wayland was not checked. No version, dependency, lockfile, generated-file, or index changes.

## [2026-12-05T02:30:03-03:00] - Add Floating Drawers and 30% Demo Side Panels - Unreleased

**Context:** Make the main demo side drawers 30% wide and demonstrate opt-in floating placement on all four edges.

**Challenge:** Keep the requested opening-axis extent and live drag geometry while leaving a visible gap, and keep the demo controls usable in a 96-pixel side panel at 320 pixels.

**Decision:** Add `DrawerOptions::floating` (default `false`). Position the panel inside responsive 2.5% insets without shrinking the full-host extent below the 95% cap; retain the full host for modal scrim, hit routing and dismissal. Keep the free-edge shadow and use the same cap for the drag preview. In the narrow demo panels, use compact captions with full accessible names and open the nested panel from the bottom so its handle does not consume more width. Existing `DrawerOptions` literals that enumerate every field need to add `floating`.

**Files Changed:** `src/widget/drawer.rs`, `src/layout.rs`, `src/engine/runner/drawer_tests.rs`, `examples/widgets/drawer_demo.rs`, `README.md`, and this log.

**Validation:** Sequential stable, locked/offline Cargo with one build job and dev/test debug info disabled. Focused `--lib drawer` (15), `--bin rutter drawer` (4), and the shared spacing check passed. Full `test -p rutter --all-targets --all-features` passed (1,681 passed, 44 ignored), as did `test -p rutter --all-features --doc` (335), all-target/all-feature Clippy with `-D warnings`, binary build, package formatting and Git whitespace checks. Coverage includes four physical edges in LTR/RTL, small hosts, clipped raster and AccessKit bounds, backdrop routing and live drag. Native Xephyr X11/OpenGL at 320×460 confirmed the left panel stayed 96 pixels wide in both modes, moved 8 pixels off the left edge when floating, and the nested panel could be opened and closed by click. Wayland, physical touch and a live screen reader were not tested. Version, dependencies, lockfile, generated files and Git index were unchanged.

## [2026-12-04T13:17:13-03:00] - Add a Subtle Drawer Edge Shadow - Unreleased

**Context:** Visually separate the Drawer from the content behind it.

**Challenge:** The shadow should follow the moving panel without extending the hit target, escaping a nested host, or introducing a filtered layer during drag.

**Decision:** Draw a short, host-clipped gradient along the free edge, between the modal scrim and the panel. Adjust opacity for light and dark surfaces. No layout, input, or public API changes.

**Files Changed:** `src/render/drawer.rs`, `src/render/mod.rs`, `src/engine/runner/drawer_tests.rs`, and this log.

**Validation:** Sequential stable, locked/offline Cargo with one job and dev/test debug info disabled. `test -p rutter --lib drawer` passed (12), `test -p rutter --bin rutter drawer` passed (3), all-target/all-feature Clippy with `-D warnings`, binary build, formatting and Git whitespace checks passed. Raster checks cover all edges, both themes and 1×/1.5×/2×, including clipping and scrim composition. An isolated X11/OpenGL capture confirmed the gradient next to the bottom Drawer in the default dark theme. The full suite was not rerun for this Drawer-only paint change. No changes to version, dependencies, lockfile, generated files or index.

## [2026-12-04T12:38:39-03:00] - Reuse the Drawer Drag Preview Layout - Unreleased

**Context:** Reduce layout work during a Drawer drag after fixing the zero-width demo openers.

**Challenge:** The paint-only preview cloned the full Taffy tree and computed layout on every redraw, even when the pointer position and panel extent had not changed.

**Decision:** Retain a scratch layout for the active gesture and rebuild it only for a new base layout revision or logical viewport size. Reflow it only when the preview extent changes. Keep committed geometry, focus and release handling on the live tree; release and cancellation discard the preview.

**Files Changed:** `src/engine/drawer_runtime.rs`, `src/engine/runner/drawer.rs`, `src/engine/mod.rs`, `src/engine/runner/drawer_tests.rs`, and this log. The accompanying demo opener fix is recorded below.

**Validation:** Sequential stable locked/offline Cargo with one build job and debug info disabled. `test -p rutter --lib drawer` passed (11). `test -p rutter --all-targets --all-features` passed (1,676 passed, 0 failed, 44 ignored), and `test -p rutter --all-features --doc` passed (335). All-target/all-feature Clippy with warnings denied, binary build, package formatting and Git whitespace checks passed. Native X11/OpenGL smoke on a disposable Xephyr display confirmed that the bottom drawer at 800×600 moved from `y=210` to `y=165` and then `y=100` while the mouse was held, and settled at `y=60` after release without further input. This confirms native behavior, not a latency measurement. Wayland and physical touch were not tested. No new API changes beyond the existing Drawer work; version, dependencies, lockfile and index were unchanged.

## [2026-12-04T12:15:32-03:00] - Restore Drawer Demo Pointer Openers - Unreleased

**Context:** The launched Drawer demo showed no openers, and clicking where they belonged did not open a panel.

**Challenge:** The plain `Button` is an unmeasured layout leaf. The wrapping rows supplied a minimum height but no width, so the opener and inline panel actions collapsed horizontally. The first opener measured `(24, 284)–(24, 320)` at 800×600 and could neither paint nor dispatch `Message::Open`. The outside-dismiss checkbox also had no allocated height.

**Decision:** Use measured label content with the demo's existing wrapping rows, retain the labels and callbacks, and give the checkbox a usable height. Keep the controlled Drawer IDs and skip constructing the main and nested panel documents while each is closed, reducing allocation and validation work when the view is reconstructed. No public API or drag implementation changed.

**Files Changed:** `examples/widgets/drawer_demo.rs` and this log.

**Validation:** The new demo hit-test-to-raster regression failed before the fix at the zero-width opener and passed afterward on all four edges, with LTR/RTL, light/dark, widths 320/800 and raster scales 1×/1.5×/2×. Sequential stable, offline, locked Cargo with one job and debug info disabled: `test --bin rutter drawer` (3 passed), `test --lib drawer` (10 passed), `test --bin rutter all_example_sources_use_the_shared_spacing_vocabulary` (1 passed), `build --bin rutter`, and `clippy --bin rutter -- -D warnings`. Formatting and Git whitespace checks passed. Native `rutter drawer` on disposable nested Xephyr/OpenGL: XTEST click `(60, 310)` left the pre-fix window unchanged, while the same click opened the top panel after the fix; window captures also confirmed bottom/nested open and close, and the light `drawer_rtl` launcher opening the physical left edge at 320×460. Input was confined to the disposable display. General lag was not profiled; native drag, Wayland, touch hardware and live assistive technology were outside this check. No dependencies, version, lockfile or index changes; the full suite was not run.

## [2026-12-04T02:31:16-03:00] - Add the Native Drawer Overlay - Unreleased

**Context:** Add a controlled edge panel with nested drawers, three interaction modes, swipe navigation, and vertical snap points.

**Challenge:** Pointer blocking and focus trapping must be independent. Panel content, overlays, scrollbar hits and accessibility must share the host-relative geometry without letting a transient gesture change the published application model.

**Alternatives:** Reusing the centered Modal directly would couple backdrop blocking to focus trapping and require translating its card geometry separately for each edge. Instead, the Drawer has a dedicated edge layout and reuses existing rendering, popup, and scroll infrastructure.

**Decision:** Use an absolute, zero-flow host and a Taffy-positioned panel on a physical edge. Reserve the inward handle strip; mouse and touch gestures preview a temporary layout and commit a typed request on release. Cancelled or stale gestures do not commit. Use app-controlled visibility and vertical snap selection. Modal mode blocks the local backdrop, non-modal mode leaves it interactive, and trap-only mode keeps keyboard focus without taking away background pointer or wheel input. Outside dismissal is independent of Escape and swipe. Nested drawers are bounded by their immediate hosts. Programmatic opening, closing and snap settlement are not animated.

**Files Changed:** Drawer model and geometry in `src/widget/drawer.rs`; runtime, input and tests in `src/engine/{drawer_runtime.rs,runner/drawer.rs,runner/drawer_tests.rs}`; integrations in layout, render, accessibility and widget traversal; `examples/widgets/drawer_demo.rs` and the demo launcher; README and this log.

**Validation:** Sequential locked/offline stable Cargo checks with `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`. Focused `cargo +stable test -p rutter --lib drawer --locked --offline -- --test-threads=1` passed (10 tests after the drag preview); `--bin rutter drawer` passed (2 tests), and the shared spacing check passed (1 test). The full suite, `cargo +stable test -p rutter --locked --offline --all-targets --all-features -- --test-threads=2`, passed with **1,674 passed, 0 failed, 44 ignored**; `--all-features --doc` passed with **335 passed**. All-target/all-feature Clippy with `-D warnings`, `cargo +stable fmt -p rutter -- --check` and `git diff --check` passed. Responsive demo geometry covers widths 320/800, a short host, both themes and both directions. Runtime and software raster checks cover focus, pointer/wheel policy, Escape priority, clipping, drag and cancellation; native touch hardware, real screen readers and manual desktop rendering were not checked. No dependency, version, lockfile or generated-file changes. `Widget` and `HitResult` gain public variants; exhaustive matches must be updated. No staging or commit; existing `.gitignore` edits were preserved.

## [2026-12-04T01:08:16-03:00] - Bump Rutter for Avatar and Avatar Group - 0.52.0

**Context:** Bump the project version and commit the completed Avatar work after the separate Menubar and Badge commits.

**Challenge:** Keep the package, lockfile and documentation version synchronized without upgrading dependencies. Do not rerun tests for this commit, per the user's one-time request.

**Decision:** Advance from 0.51.0 to 0.52.0 as explicitly requested and reserve 1.0.0 for the stable release. New public enum variants still break downstream exhaustive matches. Preserve the user's `.gitignore` edits outside the commit. Do not tag or publish.

**Files Changed:** `Cargo.toml`, `Cargo.lock` (only the root package version), `README.md`, this log, and the Avatar implementation, demos and tests documented below.

**Validation:** `cargo +stable metadata --locked --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu`, `cargo +stable fmt -p rutter -- --check`, `cargo +stable clippy -p rutter --locked --offline --all-targets --all-features -- -D warnings`, and Git whitespace and staged-scope checks. Unfiltered offline metadata could not fetch the uncached `accesskit_ios`; host-filtered metadata passed without a download. No tests were rerun for this commit; earlier results are recorded below.

## [2026-12-04T00:54:37-03:00] - Keep Avatar Focus Clear of Status and Notifications - Unreleased

**Context:** The user confirmed the avatar dropdown works and showed the focus outline crossing the online dot and notification count.

**Challenge:** The outline was painted last, over both decorations. Moving it behind them alone could still let it show through translucent custom colors.

**Decision:** Paint the outline after the portrait, excluding both decoration shapes (including the status border) from the outline's clip. Restore the canvas before painting the decorations. This preserves the visible focus cue outside their footprints without moving them or changing dropdown geometry, theme colors, or public APIs.

**Files Changed:** `src/render/avatar.rs`, `tests/unit/avatar_render_unit_tests.rs`, and this log.

**Validation:** The raster regression failed before the fix, changing pixels inside both badges. After the fix it passed for all five presets, light/dark, LTR/RTL, and 1x/1.5x/2x; the ring still changes pixels on the opposite side. Sequential stable locked/offline tests passed with `--lib avatar` (12), `--test avatar` (3), and `--bin rutter avatar` (2). All-target/all-feature Clippy with `-D warnings`, package formatting check, and `git diff --check` passed. No manual desktop or GPU verification was performed. No version, dependency, lockfile, vendor, or generated-file changes; nothing staged or committed.

## [2026-12-03T23:52:04-03:00] - Finalize Avatar and Demonstrate Size Changes - Unreleased

**Context:** Finish the Avatar and Avatar Group work after the separate Menubar and Badge commits. Use the Avatar size property to resize the user-menu trigger in the demo.

**Challenge:** A Taffy style sets the allocation, not the portrait itself. Resizing the portrait needs to preserve the dropdown owner and keep layout, paint, pointer bounds, popup placement and accessibility in agreement.

**Decision:** Use `Avatar::with_size(AvatarSize)` in the controlled demo and retain `with_diameter` for custom sizes. The existing dropdown state and routing serve the single avatar trigger, including ordinary native-popup eligibility. Passive portraits have no focus stop. Groups size their keyed portraits and optional counter consistently, wrap in logical order with `spacing::SM`, and count only explicitly omitted members. Borrowed raster input uses the shared decode limits and a bounded validation memo; source fallback is alternate image, explicit initials, then silhouette.

**Files Changed:** Avatar model, Taffy context, renderer and image cache, accessibility and widget IDs, dropdown collection and runtime, public and memory-window/raster tests, demo and registry, README and this log.

**Validation:** Sequential stable Cargo commands used `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0` and locked/offline resolution.

- `cargo +stable test -p rutter` with `--lib avatar` (**11 passed**), `--test avatar` (**3 passed**), `--bin rutter avatar` (**2 passed**) and `--bin rutter all_example_sources_use_the_shared_spacing_vocabulary` (**1 passed**), all with `--locked --offline -- --test-threads=1`. Demo geometry covers all preset diameters at widths 320/800, a short viewport, both themes and LTR/RTL. Memory-window tests include size-dependent pointer, accessibility bounds and popup anchors with unchanged trigger identity, scroll reveal, nested menus and keyed collections. Software raster checks include 1x/1.5x/2x crop, circle clipping and alternate images.
- `cargo +stable test -p rutter --locked --offline --all-targets --all-features -- --test-threads=2`: **1,661 passed, 0 failed, 44 ignored**. `cargo +stable test -p rutter --locked --offline --all-features --doc -- --test-threads=2`: **335 passed**. Logs: `/tmp/opencode/rutter-avatar-suite.log` and `/tmp/opencode/rutter-avatar-doc.log`.
- `cargo +stable clippy -p rutter --locked --offline --all-targets --all-features -- -D warnings`, `cargo +stable build -p rutter --bin rutter --locked --offline`, `cargo +stable fmt -p rutter -- --check` and `git diff --check` passed.

**Compatibility / limits:** Exhaustive matches need arms for `Widget::Avatar`, `Widget::AvatarGroup` and `RutterContext::Avatar`; no new `WidgetState` variant. No manual desktop, real screen-reader, compositor/GPU or non-Linux acceptance was performed. No version, dependency, lockfile, vendor or generated-file changes. The user's `.gitignore` edits were preserved; nothing was staged or committed.

## [2026-12-03T23:17:24-03:00] - Isolate Badge for the Requested Commit - Unreleased

**Context:** Commit Badge separately after Menubar without including Avatar work.

**Challenge:** Badge and Avatar share widget, runtime, and rendering files. The exact staged snapshot needed verification independently of the working tree.

**Decision:** Stage only Badge and its animation-liveness fixes. Validate the index exported to `/tmp/opencode/rutter-badge-index/`; leave Avatar and `.gitignore` unstaged. Keep version 0.51.0 and existing dependencies and lockfiles.

**Files Changed:** Badge model, layout, render and runtime integration, accessibility and identity support, demo, public/runner/raster tests, README and this log.

**Validation:** Sequential one-job, stable, locked/offline commands using `--manifest-path /tmp/opencode/rutter-badge-index/Cargo.toml -p rutter`, the workspace target directory and disabled dev/test debug info: `cargo +stable test ... --lib badge` (**24 passed**), `--test badge` (**2 passed**), `--bin rutter badge` (**3 passed**) and `--bin rutter all_example_sources_use_the_shared_spacing_vocabulary` (**1 passed**), all with `-- --test-threads=1`. `cargo +stable clippy ... --all-targets --all-features -- -D warnings`, `cargo +stable fmt ... -- --check` and `git diff --cached --check` passed. Earlier complete-suite evidence is below; no manual acceptance was performed for this commit.

## [2026-12-03T23:10:36-03:00] - Isolate Menubar for the Requested Commit - Unreleased

**Context:** The user requested separate Menubar and Badge commits before continuing Avatar.

**Challenge:** All three features share modified Rust files, while `.gitignore` belongs to the user. Testing the current working tree alone would not validate the staged feature boundary.

**Decision:** Build the Menubar index snapshot explicitly without rewriting the working tree. Include the shared menu glyph-fallback fix; exclude all Badge/Avatar implementation hunks and the user's ignore changes. Materialize the index with `git checkout-index` under `/tmp/opencode/rutter-menubar-index/` for isolated validation. Keep version 0.51.0 unchanged; new public enum variants retain the previously documented exhaustive-match compatibility implications.

**Files Changed:** Menubar model, geometry, runtime, painting, accessibility, identity, scroll and popup integration, example, regression tests, README and this log. The staged diff contains no Badge/Avatar feature references or `.gitignore`.

**Validation:** Resource-intensive operations ran sequentially with `CARGO_BUILD_JOBS=1`, stable, locked/offline Cargo and `CARGO_PROFILE_DEV_DEBUG=0` (tests also `CARGO_PROFILE_TEST_DEBUG=0`). Commands used `--manifest-path /tmp/opencode/rutter-menubar-index/Cargo.toml -p rutter` and the existing workspace target directory: `cargo +stable test ... --lib menu --locked --offline -- --test-threads=2` (**206 passed, 15 existing ignored**); `cargo +stable test ... --bin rutter menubar --locked --offline -- --test-threads=1` (**1 passed**); `cargo +stable test ... --bin rutter all_example_sources_use_the_shared_spacing_vocabulary --locked --offline -- --test-threads=1` (**1 passed**); `cargo +stable clippy ... --locked --offline --all-targets --all-features -- -D warnings` and `cargo +stable fmt ... -- --check` passed. Inspected staged diff/status/recent commits and ran `git diff --cached --check`. Earlier whole-suite/doctest evidence remains documented below; it was not rerun for this staging-only step. No new dependencies, lockfiles, generated files or manual desktop acceptance.

## [2026-12-03T13:45:51-03:00] - Finalize Badge Composition and Animation Liveness - Unreleased

**Context:** Complete independent review and whole-project validation of the native Badge feature without changing version 0.51.0.

**Challenge:** Two review findings reproduced: a disabled keyed collection lost its visible Badge animation states on clean refresh, and a passive spinner badge inside enabled keyed `ButtonContent` missed first-publication animation registration. Carousel presentation width was also left unset under disabled ancestors, preventing subsequent liveness discovery.

**Decision:** Traverse disabled wrappers transparently for presentation-state liveness while preserving their input suppression. Synchronize disabled list/carousel presentation viewports as already done for grids. Seed existing Anim states from the shared stateful-ID collector for only the visible materialized keyed item before callback metadata traversal; this reaches passive descendants without crossing `ButtonContent`'s interaction boundary or registering child callbacks/focus. Retain existing phases and reject incompatible state ownership. The shared seed path also covers existing Spinner/indeterminate ProgressBar presentation seeds without a new state kind. Do not enumerate the entire virtual source.

**Files Changed:** `src/engine/mod.rs`, `src/engine/runner/badge_tests.rs`, `README.md` and this log. Preserve the earlier Badge, Menubar and glyph-fallback implementation and the user's `.gitignore` modification.

**Validation:** All resource-intensive commands ran sequentially with one Cargo build job. Test commands used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`; all-target Clippy and bin build used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0`.

- Read-only independent review reported the two lifecycle findings and no other concrete blockers in Badge interaction, shaping, RTL, clipping or appearance. Added regression tests without weakening existing assertions: disabled collections retain an exact sentinel phase on clean refresh and remain nonactionable; passive badges inside keyed buttons animate on the first publication without becoming focus/callback owners. Both tests cover list, grid and carousel and verify retirement after removing keys, without sleeps.
- `cargo +stable test -p rutter --lib badge_ --locked --offline -- --test-threads=1`: reproduced both failures before the fix (**20 passed, two failed**). An intermediate run exposed the disabled carousel's missing presentation viewport; corrected it too.
- `cargo +stable test -p rutter --lib badge --locked --offline -- --test-threads=1`: final **24 passed**, including 13 new Badge library tests and existing drag-badge matches.
- `cargo +stable test -p rutter --locked --offline --all-targets --all-features -- --test-threads=2`: **1,645 passed, zero failed, 44 existing ignored tests across 29 targets** (1,184 library and 461 binary/integration/example tests). Includes two public Badge tests, both Badge demo tests and the updated example registry. Full local output: `tool_23cbd6af3001C7g7qHtZsoGGoB`.
- `cargo +stable test -p rutter --locked --offline --all-features --doc -- --test-threads=2`: **335 passed** (333 main-group plus two compile-fail tests).
- `cargo +stable clippy -p rutter --locked --offline --all-targets --all-features -- -D warnings` and `cargo +stable build -p rutter --locked --offline --bin rutter`: passed.
- `cargo +stable fmt -p rutter`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Reviewed feature/render/identity/accessibility/layout diffs and actual geometry/raster tests against widget-design. `git diff -- Cargo.toml Cargo.lock vendor` and `git diff --cached --stat` were empty; inspected working-tree status.

**Compatibility / limits:** Badge remains passive by default; actions use Enter/Space and links Enter with application-owned navigation. New public `Widget::Badge` and `RutterContext::Badge` variants require downstream exhaustive matches to add arms. Retained shaping and cached SVG artwork preserve logical slots, full accessible labels and host-font fallback. Geometry/raster coverage includes 320/800px widths, short viewports, both themes/directions and 1x/1.5x/2x, with single-line clipping intentional and full labels accessible. No manual desktop, compositor, hardware-GPU, real screen-reader or non-Linux acceptance was performed; software raster does not establish those results. No new dependencies, version bump, lockfile, vendor or generated-file changes, implicit URL opening or stored-data migration. Nothing staged or committed.

## [2026-12-03T13:07:52-03:00] - Add Native Compact Badge Labels and Actions - Unreleased

**Context:** Implement compact status/category badges, optional decorative SVG/spinner slots, paired custom appearance, message-based actions/links, RTL and responsive demonstrations.

**Challenge:** Intrinsic shaping, bounded paint, full accessible names and conditional interaction must agree without a new widget subsystem or per-row font discovery. Lazy keyed items learn their viewport after the initial state pass, so first-visible spinner badges also need animation registration during metadata publication.

**Decision:** Add validated `Badge<'a, Msg>` and `Widget::badge(Badge, Style)` as a dedicated native leaf with appended identity tag 58 and an owned `RutterContext::Badge`. Reuse retained single-line RichTextRenderer helpers, the bounded SVG/image cache, button message cache, existing Enter-only link policy, disabled compositing, scroll reveal and scoped keyed paths. Keep five variants matching existing theme tokens (Primary, Secondary, Success, Danger, Outline); support other palettes through a paired background/foreground override, validated border width/radius and accessible-label override. Require nonblank visible text after canonical control normalization; no icon-only or nested interactive children. One existing Anim state serves both slots; register newly materialized keyed badges at publication and retire state through existing liveness collection. Share the small spinner primitive with Spinner, retaining its stroke/radius/color/sweep behavior; construct arcs in local coordinates so equal-phase badge slots rasterize identically at translated positions. Default Taffy inset is SM horizontally/XS vertically, replaced by supplied nonzero padding rather than accumulated; XS slot gaps, 12px label/artwork dimensions and a painted 32px interactive minimum have distinct responsibilities. All-zero padding selects the compact default, and application layout constraints can override the minimum.

**Files Changed:** New `src/widgets/badge.rs`, `src/render/badge.rs`, `src/engine/runner/badge_tests.rs`, `tests/badge.rs`, `tests/unit/badge_render_unit_tests.rs` and `examples/widgets/badge_demo.rs`. Integrated through `src/{lib.rs,layout.rs,main.rs}`, `src/widget/{mod.rs,id/structure.rs}`, `src/widgets/{mod.rs,table_of_contents.rs}`, `src/render/{mod.rs,hit_test.rs}`, `src/engine/{mod.rs,runner.rs}`, `src/accessibility/mod.rs`, `examples/widgets/mod.rs`, `README.md` and this log. Registered `badge`/`badge_rtl` and increased the existing demo source-count convention by one.

**Validation:** All resource-intensive commands ran sequentially. Cargo check/test/Clippy commands below used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0` and stable, locked, offline resolution:

- `cargo +stable fmt -p rutter`: passed; run again after final Rust changes.
- `cargo +stable test -p rutter --lib badge --locked --offline -- --test-threads=1`: final **22 passed** (11 new native Badge tests plus existing drag-badge matches). Earlier runs exposed missing initial keyed spinner state and translated arc raster differences; fixed both without weakening assertions. Coverage includes matching shaped intrinsic metrics, replacement padding, actual interactive minima, full-size artwork beside short labels, non-overlapping slots under tiny constraints, 80/320/800px raster widths, long mixed-script/newline labels, both themes/directions, 1x/1.5x/2x scaling, focus/disabled composition, custom/theme palettes, original SVG colors/orientation, malformed/oversized SVGs, exact equal-phase spinner slot pixels and deterministic phase changes without sleeping. Memory-window tests exercise passive/action/link/disabled pointer, keyboard and accessible activation, full labels/roles/busy/decorative-node policy, latest messages before input, disabled/removed stale actions, animation retirement, ancestor scroll reveal and keyed list/grid/carousel movement/removal with retained font resources.
- `cargo +stable test -p rutter --test badge --locked --offline -- --test-threads=1`: **2 passed**, covering all exposed numeric validation including NaN/infinities, normalized nonblank labels, accessible override, public builders, real manual IDs, duplicate detection and passive-to-action ownership transitions.
- `cargo +stable test -p rutter --bin rutter badge --locked --offline -- --test-threads=1`: final **3 passed** (two new demo tests and one existing drag-demo match). Shared page tests cover 320/800px widths, 260/700px heights and both palettes; an additional actual RTL layout traversal verifies positive badge bodies, interactive minima, document bounds and no badge intersections.
- `cargo +stable test -p rutter --bin rutter all_example_sources_use_the_shared_spacing_vocabulary --locked --offline -- --test-threads=1`: **1 passed**, including the updated 36-source registry.
- `cargo +stable check -p rutter --locked --offline`: passed after final Rust changes.
- `cargo +stable clippy -p rutter --lib --locked --offline -- -D warnings`: passed after final Rust changes.
- Reviewed feature modules and integration diffs against the pre-existing working tree; final `cargo +stable fmt -p rutter -- --check`, `git diff --check` and `git status --short` inspections passed. `git diff --name-only -- Cargo.toml Cargo.lock vendor` returned no changes.

**Compatibility / limits:** Public `Widget::Badge` and `RutterContext::Badge` additions require downstream exhaustive-match arms. No new WidgetState variant or implicit URL opening, live-region announcements or spinner-driven disabling. Widget-design final review confirmed one padding owner, bounded single-line paint, mirrored logical slots without reflected artwork, wrapping demo rows, reserved header action space and scrollable intrinsic documents. No manual desktop, native compositor, hardware-GPU, real screen-reader or non-Linux acceptance was performed; software raster uses host font coverage. Full all-target/all-feature tests, doctests and all-target Clippy are reserved for the coordinating agent's final validation, per request. No dependencies, version (still 0.51.0), lockfiles, vendor or generated files changed. Pre-existing Menubar/glyphfix work and `.gitignore` were preserved; nothing staged or committed.

## [2026-12-03T12:17:32-03:00] - Shape Menu Labels and Resolve Arabic Fallback - Unreleased

**Context:** The user reported missing-character boxes in the Menubar View checkbox label `Show grid / إظهار الشبكة` and supplied a desktop screenshot.

**Challenge:** Popup rows used `Font::measure_str`/`Canvas::draw_str` with one sans-serif typeface, unlike the shaped Menubar triggers. This path cannot perform character-level fallback, Arabic joining or mixed-script bidi. Earlier raster assertions accepted any ink, including missing-glyph boxes.

**Alternatives:** Replacing the Arabic label would conceal the renderer bug and weaken the RTL demonstration. Selecting another single typeface would still omit Arabic shaping and bidi handling. Reusing the existing paragraph renderer fixes the shared menu path without adding fonts or dependencies.

**Decision:** Measure actual command/shortcut columns and paint their text with the retained `ImageRenderCache` paragraph renderer shared by overlay, native and context-menu painters. Add explicit single-line alignment independent of paragraph direction: command inline-start, shortcut inline-end, both with normal bidi, fallback and bounded ellipsis. Keep the legacy outer-panel sizing estimate and popup/hit/native geometry stable; no example text, messages, identities, icon/selection gutters, disabled states or accessibility labels were removed. Require a retained image/text cache rather than rediscovering fonts per row.

**Files Changed:** `src/render/{rich_text.rs,menu_row.rs,dropdown_menu_overlay.rs}`, `tests/unit/{rich_text_renderer_unit_tests.rs,dropdown_menu_overlay_unit_tests.rs}`, `README.md` and this log.

**Validation:** Resource-intensive operations ran sequentially. Test commands used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`; Clippy/build used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0`.

- `cargo +stable test -p rutter --lib menu_popup_text_matches_shaped_reference --locked --offline -- --test-threads=1`: reproduced the unshaped-paint mismatch before the fix, then **1 passed**. The exact Arabic checkbox and mixed-script shortcut are compared with an independently constructed Skia paragraph, asserting zero unresolved glyphs rather than merely counting ink. Covers overlay/native painter paths, 320/800px widths, short viewport, both themes/directions and 1x/1.5x/2x; checks retained renderer reuse.
- `cargo +stable test -p rutter --lib render::rich_text::tests --locked --offline -- --test-threads=1`: **15 passed, one existing profiling probe ignored**. New regression selects an installed Latin primary lacking Arabic, forces it into the paragraph's asset manager, requires fallback to resolve all glyphs, verifies Arabic RTL ranges using UTF-16 offsets, checks start/end alignment independently of bidi and single-line ellipsis under narrow bounds.
- `cargo +stable test -p rutter --lib menu --locked --offline -- --test-threads=1`: **206 passed, 15 existing opt-in tests ignored**, including context-menu fractional sizing, shortcut alignment, icon columns, native paint and Menubar interaction/geometry/raster/accessibility. Targeted counts overlap the full suite.
- `cargo +stable test -p rutter --locked --offline --all-targets --all-features -- --test-threads=2`: **1,628 passed, zero failed, 44 existing ignored tests across 28 targets** (1,171 library tests and 457 binary/integration/example tests). Full local output: `tool_23c6fd516001rwOEdgf9L2swqJ`.
- `cargo +stable test -p rutter --locked --offline --all-features --doc -- --test-threads=2`: **335 passed** (333 main-group plus two compile-fail tests).
- `cargo +stable clippy -p rutter --locked --offline --all-targets --all-features -- -D warnings` and `cargo +stable build -p rutter --locked --offline --bin rutter`: passed.
- `cargo +stable fmt -p rutter`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Focused read-only independent review found no blockers. Reviewed render/test diffs and documentation.

**Compatibility / limits:** Applied widget-design review to the changed popup text, maintaining row allocations and checking actual painted glyphs and separate columns. Text now ellipsizes and follows paragraph font metrics rather than the old raw baseline; external popup geometry and public APIs are unchanged by this fix. The tests use installed font coverage, not bundled deterministic font fixtures; they fail explicitly if required Arabic coverage is absent. Fallback cannot manufacture a script font missing from the host. No additional manual desktop, compositor, hardware-GPU, live-screen-reader or non-Linux acceptance was performed: validation used software raster and memory-window tests; the user's screenshot documents the original failure, not acceptance of the fix. No new dependencies, version bump (still 0.51.0), lockfile/generated-file changes or stored-data migration. The pre-existing `.gitignore` modification and uncommitted Menubar work are preserved; nothing staged or committed.

## [2026-12-03T11:15:48-03:00] - Reconcile Menubar Liveness and Foreground Actions - Unreleased

**Context:** Complete the Menubar review by fixing three reproduced interaction failures without changing the release version.

**Challenge:** Clean-layout ancestor scrolling left invisible popup rows actionable; passive popup hover reset pointer-selected horizontal overflow; accessibility scroll controls could operate behind a blocking overlay. Popover accessibility also paired content with its wrapper layout node, omitting a foreground Menubar's controls.

**Decision:** Collect trigger visibility, open popups and overflow-control ownership together using the existing live clipping and foreground-overlay traversal, including scoped virtual items. Reconcile this visibility on the clean-layout path, close suppressed menus and clear invisible Menubar popup-row focus without losing revealable roving triggers. Distinguish passive hover focus from explicit keyboard/accessibility reveal. Filter runtime overflow targets and accessible Click exposure by the same foreground scope, retaining disabled endpoint pointer consumption. Traverse popover content with its actual child node, retained open state and window-space placement; verify foreground control accessibility bounds against live pointer bounds within 1px. No assertion was removed or weakened to make the reproductions pass.

**Files Changed:** `src/engine/{mod.rs,runner.rs,runner/menubar.rs,runner/dropdown_pointer.rs}`, `src/render/select_overlay/{collector.rs,collector/virtual_items.rs}`, `src/accessibility/{mod.rs,menubar.rs}`, `src/engine/runner/menubar_tests/review.rs`, `README.md` and this log.

**Validation:** Resource-intensive commands ran sequentially. Tests used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`; Clippy used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0`.

- `cargo +stable test -p rutter --lib menubar_tests::review --locked --offline -- --test-threads=1`: first reproduced **five failures**, then **5 passed** after fixes. Covers keyboard/accessibility activation after clean ancestor scroll, persistent dismissal after restoring visibility, same/different-row passive hover in LTR/RTL, explicit focus reveal, stale background controls behind modal/dialog/popover and restored foreground controls.
- `cargo +stable test -p rutter --lib menubar --locked --offline -- --test-threads=1`: **31 passed**. An intermediate run caught disabled endpoint target removal; retained those pointer targets while keeping their actions disabled.
- `cargo +stable test -p rutter --lib dropdown_menu --locked --offline -- --test-threads=1`: **74 passed**; `cargo +stable test -p rutter --lib accessibility:: --locked --offline -- --test-threads=1`: **49 passed**. Directed counts overlap the full suite.
- `cargo +stable test -p rutter --locked --offline --all-targets --all-features -- --test-threads=2`: **1,626 passed, zero failed, 44 existing ignored tests across 28 targets** (1,169 library tests and 457 binary/integration/example tests). Full local output: `tool_23c3784ae0013ge14TLIswO1Ck`.
- `cargo +stable test -p rutter --locked --offline --all-features --doc -- --test-threads=2`: **335 passed** (333 main-group and two compile-fail tests).
- `cargo +stable clippy -p rutter --locked --offline --all-targets --all-features -- -D warnings`, `cargo +stable fmt -p rutter`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Reviewed the runtime/collector/accessibility diffs, regression tests, documentation, unchanged manifest/lockfile and empty staged diff.

**Compatibility / limits:** The complete suite includes the geometry/software-raster/theme/direction/scale coverage documented in the Menubar entry below. This is not manual visual, desktop-native, live-screen-reader, hardware-GPU, Wayland or non-Linux acceptance; those checks were not performed because this validation used memory windows/software rendering rather than a live desktop. Popups remain intentionally in-surface. Existing Dialog collection reserves a blocking menu scope without collecting child menu controls; this correction preserves that policy. The new public enum variants and exhaustive-match implications remain as documented below. No dependency, version (0.51.0), lockfile, generated-file or stored-data migration changes. The user's pre-existing `.gitignore` modification remains untouched. Nothing staged or committed.

## [2026-12-03T01:00:56-03:00] - Add Controlled Horizontal Menubar - Unreleased

**Context:** Implement feature 68.2: a horizontal application menubar with controlled checkboxes, exclusive radio groups, nested submenus, SVG icons, RTL, accessibility and keyed virtual-item integration.

**Challenge:** Keep one roving document Tab stop while preserving addressable keyed triggers and shared popup behavior. Measurement, paint, pointer targets, scroll reveal, popup anchors and accessible bounds must agree after model changes, local clipping and live virtual-ancestor scrolling.

**Alternatives:** Native popup surfaces would introduce native grab/session transitions during sibling switching. In-surface portals reuse the shared menu navigation and geometry while retaining one parent input/focus session, at the cost of constraining menus to the containing window.

**Decision:** Add validated `MenubarModel`/`MenubarMenu`, accessible options and a controlled `MenubarRadioGroup` accepting exactly one selected member key. Delegate commands, checkbox/radio activation and recursive submenu paths to DropdownMenu. Add transparent entry decoration for SVGs, shortcut hints and radio-group metadata without changing existing entry struct literals; display-only portal copies preserve presentation without retaining application messages. Keep natural-width triggers in a bounded single-row viewport with a retained logical horizontal offset, focus-driven reveal and mirrored RTL scroll controls. Share the resulting content-box geometry across paint, hit testing, popup collection, focus reveal and AccessKit. Track active keyed triggers through rebuilds and recover focus after removal. Give nested submenu arrows precedence over top-level switching; preserve shared disabled-row navigation and consumed outside dismissal. Explicitly exclude Menubar-owned dropdowns from native request selection, preserving standalone menu routing. Append identity tags and register trigger/group/control ownership without renumbering existing tags. Reuse item-local layout and renderer resources for nested keyed list/grid/carousel cells.

**Files Changed:** New `src/widgets/menubar/{mod.rs,model.rs,geometry.rs}`, `src/engine/menubar_runtime.rs`, `src/engine/runner/menubar.rs`, `src/render/menubar.rs` and `src/accessibility/menubar.rs`; public registration and identity in `src/{lib.rs,layout.rs,widget/,widgets/}`. Shared menu presentation, focus, scroll, native-policy, hit-test, portal and accessibility integration in `src/engine/`, `src/render/`, `src/accessibility/` and `src/widgets/dropdown_menu/`. New runner/virtual-item regressions in `src/engine/runner/menubar_tests{.rs,/virtual_items.rs}` and raster coverage in `tests/unit/{menubar_render_unit_tests.rs,dropdown_menu_overlay_unit_tests.rs}`. Added `examples/widgets/menubar_demo.rs`, example registry and launcher routes, README API/interaction/compatibility documentation and this log.

**Validation:** All resource-intensive operations ran sequentially. Cargo compilation/lint/test commands used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0`; tests and the final Clippy invocation additionally used `CARGO_PROFILE_TEST_DEBUG=0`. Initial implementation results (superseded by the final follow-up results below):

- `cargo +stable test -p rutter --lib menubar --locked --offline -- --test-threads=1`: exercised the targeted Menubar regressions, subsequently confirmed by the complete all-feature suite below. `cargo +stable test -p rutter --bin rutter menubar --locked --offline -- --test-threads=1`: **1 passed** for the actual responsive demo.
- `cargo +stable test -p rutter --all-targets --all-features --locked --offline -- --test-threads=1`: **1,612 passed, zero failed, 44 ignored across 28 targets** (1,155 library tests and 457 binary/integration/example tests). No test was newly ignored. The first attempt stopped during library testing at its 600-second command budget after a 5m18s compilation; a complete sequential retry with a longer timeout passed. Full retry output: `tool_239fced39001GOjRJgGN4nzObC`.
- `cargo +stable test -p rutter --all-features --doc --locked --offline -- --test-threads=1` was run; a concise final verification with `cargo +stable test -p rutter --all-features --doc --locked --offline --quiet -- --test-threads=1` confirmed **335 passed** (333 main-group tests and two compile-fail tests).
- Final `cargo +stable check -p rutter --locked --offline` and `cargo +stable clippy -p rutter --all-targets --all-features --locked --offline -- -D warnings`: passed.
- `cargo +stable fmt -p rutter` and final `cargo +stable fmt -p rutter -- --check`: passed. `git diff --check`: passed. Reviewed tracked diffs, new implementation/tests/examples, public compatibility notes, repository status and the empty staged diff; manifest, lockfile and vendor diffs are empty.

**Acceptance follow-up:** Reserve two visible previous/next inline buttons only when the natural trigger row overflows. Their compact 24px widths leave a 32px trigger viewport at 80px; smaller allocations divide available width. Both controls remain visible at endpoints, with disabled paint/semantics and consumed pointer hits. Buttons are separate accessible `Button` nodes with click actions and stable snapshot-reserved IDs, without extra document Tab stops or helper `Widget` variants. Their safe areas are excluded from trigger paint, hit regions and popup anchors. One click scrolls one trigger-viewport width, bounded to the content extent, without changing selection or opening a menu. The same bar's popup-dismiss route deliberately permits these clicks; popup surfaces and unrelated overlays keep pointer priority. Scrolling an open trigger entirely out of view closes that popup and restores its roving focus without resetting the offset. Local horizontal clipping may retain roving focus, but whole-bar ancestor clipping still suppresses focus and stale actions; keep that visibility separate from keyboard eligibility so Tab can reveal scroll ancestors. Normalize active-key/geometry changes before runtime geometry is published, ensuring reorder/removal/disable reveals the selected replacement in the same publication. The real runner confirms that horizontal keyboard switching opens a previously offscreen sibling before and after publication at 80px in both directions.

Radio groups must now remain contiguous within each menu level. Repeating a group after a command, separator or another group returns the existing `InvalidRadioGroup`; label consistency and exactly one selection remain required. Adjacent distinct groups and independently reused nested group keys remain valid. Entirely clipped grouped radio rows and empty groups are omitted from accessibility, restoring stable group IDs when scrolled into view. Documented the contiguous `into_entries()` contract and pointer overflow behavior in README and the example.

**Follow-up files changed:** `src/widgets/menubar/{mod.rs,model.rs,geometry.rs}`; `src/engine/{mod.rs,menubar_runtime.rs,scroll_runtime.rs,runner.rs,runner/menubar.rs,runner/accessibility_actions.rs,runner/menubar_tests.rs}` and new `src/engine/runner/menubar_tests/overflow.rs`; `src/render/{menubar.rs,hit_test.rs}`; `src/accessibility/{menubar.rs,dropdown_menu.rs}`; `src/widget/{mod.rs,id/mod.rs}`; `tests/unit/{menubar_render_unit_tests.rs,dropdown_menu_accessibility_unit_tests.rs}`; `examples/widgets/menubar_demo.rs`, `README.md` and this log.

**Follow-up final validation:** Same one-job, stable, locked/offline environment as above; all operations were sequential. Targeted counts overlap the full suite and are not a unique aggregate.

- `cargo +stable test -p rutter --lib menubar --locked --offline -- --test-threads=1`: **26 passed**, including pointer-only forward/back traversal of every enabled menu at 80/320px in LTR/RTL, long labels, popup dismissal/priority, unchanged roving selection, disabled endpoints, accessible control bounds/actions/IDs, stale controls, whole-bar ancestor clipping, unaffected container wheel scroll, narrow keyboard opening, same-publication rebuild reveal, contiguous-group validation and clipped-group restoration. Initial directed failures exposed a dropped locally clipped roving focus and an incorrect test assumption that RTL window coordinates start at zero; corrected runtime focus liveness and asserted safe areas in the actual window frame. A subsequent ancestor-visibility refinement initially blocked Tab reveal, then exposed missing focus clearing on the live-offset fast path; separate visible-bar geometry now handles both and the final directed run passes.
- `cargo +stable test -p rutter --lib dropdown_menu --locked --offline -- --test-threads=1`: **74 passed**.
- `cargo +stable test -p rutter --lib accessibility:: --locked --offline -- --test-threads=1`: **49 passed**.
- `cargo +stable test -p rutter --bin rutter menubar --locked --offline -- --test-threads=1`: **1 passed**.
- `cargo +stable clippy -p rutter --all-targets --all-features --locked --offline -- -D warnings`: passed after the final runtime/test corrections.
- `cargo +stable test -p rutter --all-targets --all-features --locked --offline --quiet -- --test-threads=1`: **1,621 passed, zero failed, 44 existing ignored tests across 28 targets** (1,164 library tests and 457 binary/integration/example tests). Repeated successfully after the final ancestor-visibility corrections and stricter raster text assertion; no correctness test was newly ignored.
- `cargo +stable test -p rutter --all-features --doc --locked --offline --quiet -- --test-threads=1`: **335 passed** (333 main-group tests plus two compile-fail tests).
- `cargo +stable fmt -p rutter`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Final review includes inline control arrow paint/hits at 1x/1.5x/2x, both themes/directions, and a trigger-text assertion restricted to the trigger viewport so button paint cannot substitute for text. Reviewed status, documentation, empty staged diff and unchanged manifest/lock/vendor paths. No manual acceptance is claimed.

**Widget-design review:** Applied the widget-design workflow and shared page/section helpers with spacing tokens. Geometry tests check natural target sizes, nonoverlapping adjacent edges within 1px, local clipping and RTL reveal at 80/320/800px; demo tests check distinct sections at 320/800px and 180px viewport height in both themes/directions. Software raster tests cover localized labels, focus, disabled states, clipping, separate icon/selection columns and shared overlay/native painter paths at 1x/1.5x/2x in both themes/directions. Memory-runner tests cover roving Tab/Shift+Tab, sibling pointer switching, nested arrows/Escape, controlled values, current messages, disabled/empty menus, reorder/removal, stale actions, zero-height allocation, ancestor reveal and open-popup accessibility. Nested keyed list/grid/carousel regressions check scoped identities, reordered actions, live popup offsets, clipped/restored visibility, hit bounds and resource reuse. Validation errors are model-construction errors, not field annotations. The 32px minimum trigger dimension, 14px typography and 16px SVG dimensions are control/typography choices rather than spacing tokens; narrow bars deliberately clip natural-width content and reveal triggers through keyboard/accessibility focus.

**Compatibility / limits:** New public `Widget::Menubar`, `RutterContext::Menubar`, `WidgetState::Menubar`, `DropdownMenuEntry::Decorated` and `HitResult::MenubarScroll` variants require downstream exhaustive matches to be updated. Split radio-group construction that was initially accepted is now rejected to preserve menu/accessibility order. No new dependencies, version bump (still 0.51.0), lockfile/generated-file changes or stored-data migration. Menubar popups intentionally remain in-surface; no native Menubar surface acceptance is claimed. Raster tests of the shared native painter do not establish compositor behavior. Manual visual review, live-screen-reader, hardware-GPU, Wayland and non-Linux acceptance were not performed. Horizontal overflow is reachable through visible pointer/accessibility scroll controls as well as keyboard reveal; closed bars leave container wheel handling unchanged. The pre-existing user `.gitignore` modification is preserved. Nothing staged or committed.

## [2026-12-02T23:08:20-03:00] - Prepare Breadcrumb Release - 0.51.0

**Context:** The user reported both Breadcrumb examples functional after manual testing and requested a version bump and commit.

**Challenge:** Synchronize release metadata without dependency upgrades, preserve the user's unrelated `.gitignore` modification, and clearly communicate the new public enum variants.

**Decision:** Bump the pre-1.0 minor version from 0.50.0 to 0.51.0 for the built-in Breadcrumb feature. Update the authoritative manifest and current README announcement, retain the 0.50.0 announcement as history, and refresh only the root package lock entry through Cargo. Mark the combined feature commit as breaking for downstream exhaustive `Widget` and `RutterContext` matches. Include the implementation, regression tests, examples and documentation in one commit; exclude `.gitignore`.

**Files Changed:** `Cargo.toml`, Cargo-refreshed `Cargo.lock`, `README.md` and this log, together with the Breadcrumb implementation, shared runtime/geometry integration, tests and examples described in the preceding development entry.

**Validation:** Resource-intensive checks ran sequentially for 0.51.0. Compilation/lint/test commands used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0`; tests additionally used `CARGO_PROFILE_TEST_DEBUG=0`:

- `cargo +stable update --workspace --offline --manifest-path "/home/p_daniel/Labs/Isolated_Environment/rustLang@Projects/rutter/Cargo.toml"`: passed. Reviewed the manifest/lock diff: only the root `rutter` package version changes from 0.50.0 to 0.51.0; no dependency version or checksum changes.
- `cargo +stable test -p rutter --locked --offline --all-targets --all-features -- --test-threads=2`: **1,594 passed, zero failed, 44 ignored** across 28 targets. Full local output: `tool_239af2b1d001sqJKB7RzB3sO8I`.
- `cargo +stable test -p rutter --locked --offline --all-features --doc -- --test-threads=2`: **334 passed** (332 main-group tests plus two compile-fail tests).
- `cargo +stable clippy -p rutter --locked --offline --all-targets --all-features -- -D warnings`: passed.
- `cargo +stable build -p rutter --locked --offline --bin rutter`: passed.
- `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Reviewed status, release metadata, implementation diffs and the recent ten commits; the index was initially empty.
- The user independently reported both `breadcrumb` and `breadcrumb_rtl` functional after manual testing; platform, backend, scaling and assistive-technology coverage were not specified. No additional native/manual smoke was performed by the agent for the version-only change.

**Compatibility / limits:** No new dependencies, stored-data migration or other generated-file changes. Exhaustive matches must handle `Widget::Breadcrumb` and `RutterContext::Breadcrumb`. The user's manual report supplements, but does not broaden, the automated coverage documented below into a cross-platform, hardware-GPU or live-screen-reader acceptance claim. No tag, push or publication was requested. The pre-existing `.gitignore` change remains excluded from the release commit.

## [2026-12-02T17:55:21-03:00] - Add Responsive Breadcrumb Navigation - Unreleased

**Context:** Add a built-in Breadcrumb with custom separators, grouped ancestors, allocated-width middle collapse, RTL, keyboard navigation and accessibility.

**Challenge:** Keep layout, painting, pointer targets, focus order, scroll reveal, popup anchors and accessibility in agreement after local width constraints, live ancestor scrolling and model changes. Taffy can skip measurement for explicitly sized leaves, so collapse cannot depend on a previously observed measurement width.

**Decision:** Validate unique nonzero application keys and exactly one terminal current page in `BreadcrumbModel`. Prepare and cache intrinsic paragraph metrics before layout, excluding derived metrics from context equality, then derive the visible path from the final allocated content box. Preserve the root/current endpoints and nearest ancestors; project the hidden contiguous range into the shared dropdown runtime, retaining hidden groups as submenus. Use stable keyed level IDs and explicit shared-menu trigger adapters. Ellipsize compact labels while retaining complete accessible names; stack targets with intrinsic document height when the remaining minimum targets cannot fit horizontally. Reconcile changed menu membership and use current application messages. Expose a navigation landmark, links, current-page metadata and menu-button semantics through AccessKit. Apply the widget-design workflow, spacing tokens and shared example page/section helpers; the 32px minimum target dimensions and 14px default explicit font size are control/typography decisions rather than spacing tokens.

**Review corrections:** Key automatic level ownership paths by application key rather than position, preserving insert/remove/reorder without weakening owner-relocation checks. Share visible item frames for keyed lists, grids and carousels; prepare item-local runtime geometry only for geometry-dependent content, with scoped IDs, retained renderer resources and window-space popup/accessibility geometry. Permanently intersect targets with their own allocation, removing fully clipped targets from keyboard and accessibility activation without treating scroll-revealable ancestor clipping as permanent. Recover focus within the same keyed path after collapse/expansion or menu dismissal rather than jumping to unrelated controls. Links activate with Enter, not Space; menu buttons retain Space activation. Added regressions for each finding, including nested virtual collections, stale accessibility actions, zero/partial-height constraints and neighboring focusable controls.

**Files Changed:** New `src/widgets/breadcrumb/{mod.rs,model.rs,geometry.rs,widgets.rs}`, `src/render/breadcrumb.rs` and `src/accessibility/breadcrumb.rs`; registration and identity in `src/widget/`, `src/widgets/mod.rs` and `src/lib.rs`; measurement in `src/layout.rs` and `src/render/rich_text.rs`; shared menu, focus, scroll, hit-test and accessibility integration in `src/engine/`, `src/render/{mod.rs,hit_test.rs,select_overlay/collector.rs}` and `src/accessibility/{mod.rs,dropdown_menu.rs}`. Added `tests/breadcrumb_widget_tests.rs`, geometry/raster unit modules and `src/engine/runner/breadcrumb_tests.rs`. Added `examples/widgets/breadcrumb_demo.rs`, example registry/launcher entries and README API/compatibility documentation; updated the exhaustive match in `src/widgets/table_of_contents.rs` and this log.

**Validation:** Resource-intensive commands ran sequentially. Cargo commands used `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0`; test commands additionally used `CARGO_PROFILE_TEST_DEBUG=0`. Initial targeted checks (before the review corrections) were:

- `cargo +stable check -p rutter --locked --offline`: passed.
- `cargo +stable test -p rutter --lib breadcrumb --locked --offline -- --test-threads=1`: **20 passed**, covering allocated widths/padding, 320/800px collapse and restoration, extreme-width stacking, large typography, RTL hit positions, grouped overflow, live scroll anchors/clipping/restoration, accessibility, real memory-runner keyboard/actions/state reconciliation, scroll reveal and raster rendering. Raster coverage includes long mixed-script labels, custom separators, focus, both themes and 1x/1.5x/2x; the default chevron is checked for mirrored paint. Validation errors are model-construction errors rather than field annotations.
- `cargo +stable test -p rutter --test breadcrumb_widget_tests --locked --offline`: **3 passed** for public model/API validation.
- `cargo +stable test -p rutter --bin rutter breadcrumb --locked --offline -- --test-threads=1`: **1 passed**, checking the actual demo at 320/800px, 180px viewport height, both themes and both directions.
- `cargo +stable test -p rutter --lib dropdown_menu --locked --offline -- --test-threads=1`: **72 passed** across shared menu runtime, accessibility, overlay paint/hits, geometry, navigation and identity. These include native-menu geometry tests, not an on-screen native popup acceptance test.
- `cargo +stable test -p rutter --lib accessibility:: --locked --offline -- --test-threads=1`: **48 passed**; `cargo +stable test -p rutter --lib layout::tests --locked --offline -- --test-threads=1`: **12 passed**. Some dropdown tests overlap these filters; counts are not a unique aggregate.
- `cargo +stable test -p rutter --doc breadcrumb --locked --offline`: **1 passed**.
- `cargo +stable test -p rutter --bin rutter widget_examples::tests --locked --offline -- --test-threads=1`: **3 passed**, including the updated example spacing registry.
- `cargo +stable clippy -p rutter --all-features --all-targets --locked --offline -- -D warnings`: passed after fixing a test-only default-field initializer warning.
- `cargo +stable fmt -p rutter`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Reviewed tracked implementation diffs, new modules/tests/examples and Git status.

Final validation after all review corrections:

- `cargo +stable test -p rutter --locked --offline --all-targets --all-features -- --test-threads=2`: **1,594 passed, zero failed, 44 ignored**, across 28 targets (1,138 library and 456 binary/integration/example tests). Existing opt-in tests remain ignored; no correctness test was newly ignored. Includes the final Breadcrumb runtime/geometry/raster regressions, four public API tests, the responsive demo and shared identity/menu/search/accessibility coverage. Full local output: `tool_2387e1e93001KfrwX7RkseWo9k`.
- `cargo +stable test -p rutter --locked --offline --all-features --doc -- --test-threads=2`: **334 passed** (332 main-group tests plus two compile-fail tests), including the public Breadcrumb example.
- `cargo +stable clippy -p rutter --locked --offline --all-targets --all-features -- -D warnings`: passed.
- `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Reviewed shared runtime/portal/identity changes and documentation; manifest/lockfile and staged diffs remain empty.

**Compatibility / limits:** New public `Widget::Breadcrumb` and `RutterContext::Breadcrumb` enum variants require updates to downstream exhaustive matches; README documents this source-compatibility effect. Explicitly constrained heights can clip content, so stacked paths should retain automatic height or live in a scroll view. Typography is explicit, defaulting to 14 logical pixels independently of theme typography. No new dependencies, version change (still 0.50.0), lockfile/generated-file change or stored-data migration. The `/tmp/opencode/with_xvfb.py` helper and Xvfb binaries were unavailable during implementation; tests above ran directly using memory-runner/software-raster coverage. No Breadcrumb native-window smoke command or manual visual review was run. Live-screen-reader, hardware-GPU, Wayland and non-Linux acceptance were not performed. Software raster and geometry tests do not establish those forms of acceptance. The user's pre-existing `.gitignore` change is preserved. Nothing staged or committed.

## [2026-11-17T15:47:14-03:00] - Prepare Combined Grid Features and Runtime Fixes Release - 0.50.0

**Context:** Bump the project version and commit features 66/66.1, their shared runtime fixes, tests, example and documentation together at the user's request.

**Challenge:** Synchronize the release metadata without upgrading dependencies, preserve previous release history and the user's unrelated `.gitignore` change, and verify the combined changes under the new version.

**Decision:** Use a minor bump from 0.49.0 to 0.50.0 for additive public grid-section and controlled keyed-grid multiselection APIs. Update the authoritative manifest and README announcement, and regenerate the root package lock entry through Cargo. Preserve existing public Widget variants/constructors and default single selection. Package the section geometry, resource reuse, focus/input fixes and regression evidence in one commit, excluding `.gitignore`. Correct the earlier follow-up's doctest aggregate from 336 to 333 using the actual Cargo result groups (331 plus two compile-fail tests).

**Files Changed:** `Cargo.toml` (authoritative version); `Cargo.lock` (Cargo-refreshed root package version only); `README.md` (0.50.0 announcement and compatibility notes); `docs/FEATURE66_1_PERFORMANCE.md` (corrected doctest total and release-validation scope); this log. The combined commit also includes the widget/engine/render/accessibility implementation, regression modules and `vgrid` example described in the preceding feature 66/66.1 entries.

**Validation:** All resource-intensive operations ran sequentially, with one build job where applicable:

- `cargo +stable update --workspace --offline --manifest-path "/home/p_daniel/Labs/Isolated_Environment/rustLang@Projects/rutter/Cargo.toml"`: passed; reviewed the lock diff, which changes only `rutter` from 0.49.0 to 0.50.0. No dependency version or checksum changed.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`: passed for 0.50.0.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,561 passed, zero failed, 44 ignored** across 27 targets. Local full output: `tool_1eacb0c70001q9sMKoqc2WJZlf`. Existing opt-in profiles remain ignored in the default run; their earlier explicit executions are documented below.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **333 passed** (331 main-group tests and two compile-fail tests).
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable build --locked --offline --bin rutter`: passed for 0.50.0. Repeated `python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/vgrid_responsiveness_probe.py`, then `python3 /tmp/opencode/with_xvfb.py env LIBGL_ALWAYS_INDIRECT=1 python3 /tmp/opencode/vgrid_responsiveness_probe.py`: both passed on the rebuilt binary (OpenGL-software and softbuffer). Each checked two explorer→original focus cycles, Select All repaint, 120 released motions per cycle, ping replies and normal close. Ping waits were **50.310 / 50.172 / 50.143ms** and **50.259 / 50.182 / 100.282ms**, with 50ms polling; close waits were **32.608 / 15.697ms** including teardown, not frame/input latency measurements.
- `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed after the version/README edits. Reviewed current status, relevant diffs and the recent ten commits before staging; the index was initially empty.

**Compatibility / limits:** No new dependencies, stored-data migration or newly identified breaking API change. The lockfile is updated only for the package version; no other generated files change. Source-index-based selection still requires application remapping after reorder/filtering. The software X11 probes do not establish manual visual, live-screen-reader, hardware-GPU, Wayland or non-Linux acceptance, or reproduce the user's original force-close prompt. No tag, push or publication is requested. The user's `.gitignore` remains modified outside the combined commit.

## [2026-11-17T14:29:24-03:00] - Fix Grid Focus Motion Work and Enable Sectioned Multiselection - Unreleased

**Context:** Follow up feature 66.1 on the actual explorer (ID 71) → original grid (ID 70) focus sequence, and enable mouse/keyboard multiselection in the explorer without removing functionality.

**Challenge:** The first font-resource correction did not eliminate clean-publication geometry reconciliation in hover and native-menu wait paths. Ordinary released motion still amplified keyed-item layout work; native liveness and frame cost needed separate evidence. Sectioned multiselection also had to preserve nested controls, disabled items, popup blocking, scrolling and accessible identity.

**Decision:** Gate hover/menu geometry consumers when publication is clean and they have no subscribers/live menu, preserving dirty/live reconciliation. Skip decorative root text in the interactive geometry pass, make same-cell drag continuation a no-op, and cancel captures on focus loss/pointer departure. Reuse shared section geometry for controlled keyed-grid selection, navigation, reveal, paint, hit testing and accessibility. Borrow selected indices and a stored captured callback independently to allow returned views while retaining `KeyedVirtualItems: Copy` without `Msg: Copy`. Resolve disabled nested items through visible ancestor windows rather than materializing the full outer source. Keep embedded controls authoritative for new presses and foreground popups/modal/rounded clips authoritative during capture and scrollbar hits.

**Files Changed:** `src/widget/{virtual_items.rs,mod.rs}` (selection APIs/eligibility); `src/engine/{mod.rs,runner.rs,scroll_runtime.rs,virtual_selection.rs,runner/{pointer_region.rs,native_menu.rs,virtual_selection.rs}}` (registration, event intake/capture, geometry-aware selection/scrolling); `src/render/{hit_test.rs,mod.rs}` and `src/accessibility/mod.rs` (input boundaries, selected paint and live-clipped cell semantics). Added runner regressions in `vgrid_demo_tests.rs`, `keyed_selection_tests.rs`, `keyed_popup_capture_tests.rs`, and `nested_keyed_selection_tests.rs`; extended geometry/render/accessibility fixtures and shared the actual demo layout/theme modules with existing dynamic-island tests. `examples/widgets/vgrid_demo.rs`, `README.md`, `docs/FEATURE66_1_PERFORMANCE.md` and this log document/demonstrate the behavior. Earlier uncommitted feature 66/66.1 changes remain preserved.

**Validation:** Resource-intensive commands ran sequentially with one Cargo build job, stable Rust and locked/offline resolution:

- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,561 passed, 44 ignored** (1,110 library and 451 binary/integration/example tests), after the final popup/nested/scrollbar fixes. Full local output: `tool_1ea7ec41c001pWPUi47fFHQTG9`. The new ignore is an explicit timing profile, run separately; no correctness test was newly ignored. Directed `actual_vgrid`, keyed selection and nested regressions were also exercised during implementation. The last nested-only run passed all four tests after correcting the expected legitimate outer-row fallback for a rejected disabled inner-item press.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **333 passed** across both doctest groups, including captured callbacks returned from a model-borrowing view and existing compile-fail cases. Aggregate corrected during 0.50.0 release validation.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`: passed after final code corrections.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --lib actual_vgrid_focus_motion_profile -- --ignored --nocapture --test-threads=1`: passed. Before the follow-up, 120 released motions plus wait boundaries required **240 geometry passes / 1,200 item-local layouts**, taking **233.523 / 233.028 / 229.245ms**. Final samples require **0 / 0**, taking **0.175 / 0.154 / 0.150ms** (median **0.154ms**, formerly **233.028ms**). The actual-demo regression asserts structural budgets over 320×360/800×720, both themes and 1x/1.5x/2x, not timing thresholds. Eight forced CPU-raster redraws still took **373.963 / 370.330 / 378.174ms**; this correction does not establish a frame-rate improvement.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable build --locked --offline --bin rutter`: passed. Then `python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/vgrid_responsiveness_probe.py` and `python3 /tmp/opencode/with_xvfb.py env LIBGL_ALWAYS_INDIRECT=1 python3 /tmp/opencode/vgrid_responsiveness_probe.py`: passed against the rebuilt actual binary, respectively OpenGL-software and softbuffer. The disposable probe now covers two section→original focus cycles, Select All pixel changes on both grids, 120 released motions per cycle, ping replies and normal close. Ping waits were **51.436 / 50.181 / 50.141ms** and **50.270 / 50.175 / 51.369ms** with 50ms polling, not precise input/frame latency; closes were **32.188 / 31.509ms**, including teardown.
- `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Reviewed the final example/API/runtime diff and documentation, module inclusion, clean version/lockfile diff, empty staged diff and Git status. The known `.gitignore` modification belongs to the user and was not edited.

**Compatibility / limits:** Additive APIs preserve default single selection, public widget variants/literals, source indices, item identities, callbacks and accessibility; lists/carousels ignore grid-only descriptors. Controlled selection is index-based and needs application remapping after reorder. The explorer now explicitly opts into multi selection and maintains its own state independently of ID 70. This supersedes the earlier feature 66 single-selection-only limitation. Headers remain nonselectable/nonsticky/noncollapsible. The page owns 24px block separation rather than stacking a heading margin. Native probes use isolated software X11; manual visual, real-screen-reader, hardware-GPU, Wayland and non-Linux acceptance were not performed, and the user's original force-close prompt remains unreproduced. Remaining redraw/O(visible-items) costs are reported rather than hidden. No dependencies, version bump (still 0.49.0), lockfile/generated-file changes or data migration. The user's `.gitignore` remains untouched. Nothing staged or committed.

## [2026-11-17T00:33:22-03:00] - Validate Grid Lag Fix and Native Demo Responsiveness - Unreleased

**Context:** Complete feature 66.1 validation after profiling and removing repeated font-resource initialization from keyed collection hot paths.

**Challenge:** Distinguish section geometry from the newly exercised preexisting widget-content path, and verify both correctness and real event-loop response without treating software timings as reproduction of the user's desktop hang.

**Decision:** Keep all section/demo behavior and accessibility. Independent read-only review found no actionable regression in retained-resource injection, standalone fallback lifetimes, nested keyed items, popup ownership or early dismissal checks. Retain deterministic resource-budget regressions and opt-in profiles; do not introduce machine-dependent timing assertions or production global caches. Supplement the controlled before/after fixtures with post-fix X11 input/paint/ping/close checks on the actual demo.

**Files Changed:** Resource plumbing and tests described in the preceding entry, `docs/FEATURE66_1_PERFORMANCE.md` (including the full-demo probe's scope/results), and this log. The prior uncommitted section implementation and the user's `.gitignore` modification remain preserved.

**Validation:** Resource-intensive operations ran sequentially, with one Cargo build job and locked/offline stable Rust:

- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`: passed.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,529 passed, 43 ignored** (1,078 library and 451 binary/integration/example tests). The two new ignores are explicit opt-in profiles, both executed separately during this task; no correctness regression was newly ignored. Local full output: `tool_1e77d1f13001e35vUuXIS1nczp`.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **331 passed**, including two compile-fail cases.
- Repeated `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --lib virtual_grid_retained_stage_profile -- --ignored --nocapture --test-threads=1`: passed. Additional three-run medians per eight frames: keyed flat paint **198.764ms**, accessibility **23.248ms**, hit/portal **1.221ms**, geometry **22.108ms**; sectioned paint **123.501ms**, accessibility **11.693ms**, hit/portal **1.249ms**, geometry **10.708ms**. These supplement, not replace, the documented before/after sample tables.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable build --locked --offline --bin rutter`: passed. Then `python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/vgrid_responsiveness_probe.py` and the same command with `env LIBGL_ALWAYS_INDIRECT=1` before the probe: passed on the actual demo's OpenGL-software and softbuffer backends. Wheel-driven pixel changes, event flood, `_NET_WM_PING` replies and normal `WM_DELETE_WINDOW` exit were checked. Final observed closes took **33.916ms / 63.735ms**, including process teardown; five ping waits were approximately **50/50/50/50/150ms**, with 50ms polling granularity, not precise frame/input latency. The disposable driver initially chose clipboard/retired backend windows; correcting it to reacquire the mapped final demo window resolved those harness failures without production changes.
- `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Reviewed scope, Git status, module inclusion, version/lock metadata and staged diff (empty).

**Compatibility / limits:** Public hit-helper signatures, sections, IDs, focus, callbacks and accessibility remain supported. No new dependencies, version bump (0.49.0), lockfile/generated-source changes, stored-data migration, staging or commits. Native probes use a private software X11 environment, not the user's compositor/GPU. The original force-close prompt was not reproduced. Full-demo stages were not separately profiled; inactive-accessibility behavior differs from the deliberately active profiling fixture. Manual visual, live-screen-reader, hardware-GPU, Wayland and non-Linux acceptance remain unverified. Remaining O(visible-items) layout and paint costs are reported rather than claimed eliminated.

## [2026-11-16T23:59:25-03:00] - Fix Keyed Virtual Collection Font Discovery Hot Paths (Feature 66.1) - Unreleased

**Context:** Investigate reported vgrid lag and an OS not-responding/force-close dialog after adding the section explorer, preserving all uncommitted feature 66 work.

**Challenge:** The old demo at `5500bec` used 1,200 string items; the new explorer exercises keyed widget cards. Existing keyed accessibility and hit paths constructed a cosmic FontSystem and a Skia paragraph renderer per item. Three painting search-discovery passes rebuilt visible cards and discovered fonts even without a focused search input. Native responsiveness cannot be inferred from software timings alone.

**Alternatives:** Considered retained virtual-item layout caches and offscreen traversal culling. The measured font-discovery cost dominated geometry by orders of magnitude, so avoided adding invalidation complexity or changing clipping/liveness traversal to address this bug.

**Decision:** Use existing font-independent item layout for accessibility and hits. Share a surface-owned RichTextRenderer through engine accessibility, ordinary/popover hits, runtime search exposure, popup hits, hover discovery and painting; nested traversals share the same operation resources. Standalone public hit helpers retain their signatures and lazily create at most one operation-local fallback renderer. Skip search discovery entirely only when focus/input/SearchState prerequisites cannot produce a popup or the state is dismissed; preserve empty-query ComboBox browsing, informational/no-result rows, full-tree blockers, live offsets, clipping and current captures. Add no production mutable-global/thread-local caches. Keep accessibility and both demo grids intact.

**Files Changed:** `src/render/{rich_text.rs,hit_test.rs,mod.rs,overlay_hover.rs,search_overlay.rs,select_overlay/collector.rs,select_overlay/collector/{search.rs,virtual_items.rs}}`; `src/accessibility/{mod.rs,search.rs}`; engine renderer injection in `src/engine/{mod.rs,runner.rs,runner/pointer_region.rs}`. New regression modules are `src/render/virtual_resource_tests.rs` and `src/engine/runner/virtual_search_tests/resource_budgets.rs`; existing internal test fixtures supply the new renderer argument or their own font/layout imports. `src/engine/virtual_grid_profile.rs` adds two ignored diagnostic profiles. Full methodology, all before/after samples and limitations are recorded in `docs/FEATURE66_1_PERFORMANCE.md`.

**Validation:** All resource-intensive commands ran sequentially, with stable Rust, locked/offline resolution, `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`. Display-dependent test commands were prefixed with `python3 /tmp/opencode/with_xvfb.py env` (the explicit job assignment overrides the wrapper's default).

- Before production edits, `cargo +stable test --locked --offline --lib virtual_grid_stage_profile -- --ignored --nocapture --test-threads=1` captured one eight-frame warm-up plus three eight-frame runs for strings, keyed-flat and keyed-sectioned scenes. The identical command/fixture was rerun after the fix. Before keyed-flat totals were paint **2885.862 / 3014.726 / 2903.441ms**, active accessibility **18793.419 / 19092.555 / 19201.530ms**, hit+portal **1833.458 / 1884.797 / 1889.623ms**, geometry **24.986 / 26.570 / 25.882ms**. After standalone medians were respectively **201.797 / 862.943 / 631.155 / 25.886ms**; these accessibility/hit paths still include one fallback font discovery per operation.
- Supplemental after-only `cargo +stable test --locked --offline --lib virtual_grid_retained_stage_profile -- --ignored --nocapture --test-threads=1` measured the engine's retained-resource entry points with the same scene/stages. Keyed-flat eight-frame totals: paint **202.365 / 206.197 / 205.265ms**, active accessibility **24.167 / 23.757 / 24.746ms**, hit+portal **1.181 / 1.176 / 1.281ms**, geometry **22.187 / 22.452 / 22.025ms**. Sectioned accessibility was **11.901 / 12.097 / 12.404ms** versus baseline **9551.842 / 9633.093 / 10140.783ms**. Sections occupy real space and reduce visible-card count, so their ratio to flat is not an isolated header-cost benchmark. Both keyed baselines were expensive: the section demo exposes pre-existing keyed costs rather than demonstrating a dominant section-geometry regression.
- `cargo +stable test --locked --offline --lib virtual_resource_tests -- --test-threads=1`: **2 passed**, including final strengthened checks. Impossible popups build zero cards/renderers; nested keyed list/grid standalone accessibility/hits allocate only one fallback and retained traversal/painting allocate zero renderers. Accessible nodes/IDs/bounds and hits match; cached/uncached wrapped rich-text pixels agree across 320/800px, LTR/RTL, both themes and 1x/1.5x/2x.
- Display-wrapped `cargo +stable test --locked --offline --lib warmed_virtual_search_portals -- --test-threads=1`: **1 passed**, including final exact accessible-popup-ID check. Warm publication, active portal discovery/hits/accessibility and all paint discovery passes construct zero renderers across list/grid/carousel, SearchBar/ComboBox and legacy/captured callbacks. Discovery/accessibility run with engine cosmic fonts mutably borrowed; empty-query ComboBox options remain available.
- Display-wrapped `cargo +stable test --locked --offline --lib virtual_search_tests -- --test-threads=1`: **7 passed**, including live offsets, restoration, stale/disabled/current-capture/blocker handling and the complete existing responsive popup raster matrix.
- Display-wrapped `cargo +stable test --locked --offline --lib grid_sections -- --test-threads=1`: **14 passed**; retained the full original section geometry, lazy-builder, raster, keyboard, scrollbar, accessibility clipping and portal tests without weakening matrix assertions.
- Display-wrapped `cargo +stable test --locked --offline --lib render:: -- --test-threads=1`: **195 passed, 4 existing ignored**. Includes public hit compatibility, nested/captured collections, rich fallback/RTL text, validation annotations, focus/disabled states, both themes and 1x/1.5x/2x raster checks. `cargo +stable test --locked --offline --lib accessibility:: -- --test-threads=1`: **43 passed**. Earlier standalone `font_resource_tests` also passed both existing layout/font-borrow and cached/uncached raster tests.
- Display-wrapped `cargo +stable test --locked --offline --bin rutter vgrid_demo -- --test-threads=1`: **3 passed**, covering the actual demo's responsive/reachable document, theme selector and original selection captions; this is structural validation, not a full-page timing or manual native smoke test.
- `cargo +stable clippy --locked --offline --lib -- -D warnings`, `cargo +stable fmt -p rutter`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Initial fixture compile errors and a failing unconstrained rich-button test fixture were corrected before these successful checks; production/public geometry contracts were not relaxed.

**Compatibility / limits:** Public APIs, widget behavior, section spacing/headers/IDs and current callback semantics are preserved. Test-only construction counters are not production caches or latency thresholds. Software CPU timings use the unoptimized test profile and do not reproduce the native OS hang, establish manual visual/real-screen-reader/hardware-GPU/non-Linux acceptance, or time the complete demo page and its outer/offscreen scroll composition. O(visible-items) layout/painting remains measurable; standalone helpers still pay lazy per-operation discovery. The user-requested complete all-target/all-feature test and Clippy passes remain for the parent validation pass; relevant render/accessibility/section/portal suites and library lint were run here. README and the earlier feature 66 DEVLOG entries remain preserved; this entry and the performance document are new. No dependencies, version (0.49.0), lockfiles or generated files changed. The preexisting unrelated `.gitignore` was untouched. Nothing staged or committed.

## [2026-11-16T14:05:32-03:00] - Validate Grid Section Headers Across Collection Infrastructure - Unreleased

**Context:** Complete feature 66 with broad regression validation after the section-header implementation and independent-review fixes below.

**Challenge:** The new keyed-grid geometry touches shared rendering, live item publication, scrolling, popup anchoring and accessibility; targeted header tests alone cannot establish compatibility with flat collections and other widgets.

**Decision:** Retain opt-in metadata on `KeyedVirtualItems` rather than adding public Widget variants or changing existing grid literals. Independent re-review confirmed both scrollbar and accessible-clipping findings resolved, with no further regression found in that scoped review. Keep the original flat multiselection demo and add the separate sectioned single-selection explorer; remove a redundant README construction example.

**Files Changed:** Section APIs and identity in `src/widget`, shared numeric geometry and runtime integration in `src/engine`, painting/hits/portals in `src/render`, header semantics in `src/accessibility`, the `vgrid` example, README and this log. The preceding entries give implementation and targeted-regression details.

**Validation:** All resource-intensive validation ran sequentially. The following commands actually passed:

- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,526 passed, 41 ignored**, comprising 1,075 library tests and 451 binary/integration/example tests. This includes all fourteen new feature regressions and the full responsive software-raster matrix. Local output: `tool_1e545e64a0017XD7osubKtQ5AU`.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **331 passed**, including two compile-fail cases and the new `with_grid_sections` example.
- `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Reviewed relevant diffs, new-file module inclusion, dependency/version metadata and Git status. The only preexisting unrelated change is `.gitignore`; it remains untouched.

**Compatibility / limits:** No new dependencies, version bump (still 0.49.0), lockfile/generated-source changes or data migration. Existing constructors, enum variants, flat multiselection, item keys and source-index callback contracts remain available. Sections are currently limited to single-selection keyed interactive grids; empty sections are omitted by applications, and headers are neither sticky nor collapsible. The documented minimum sectioned row pitch is 20px; empty metadata preserves the flat pitch. Geometry, hit routing, software raster, accessibility metadata and popup behavior have automated coverage as detailed below, not manual visual or real-screen-reader acceptance. Hardware-GPU, native OS-input smoke and non-Linux acceptance were not run for this feature; those checks are not replaced by software tests. Existing ignored tests remain ignored and extra geometry/publication overhead is not benchmarked. Nothing staged or committed.

## [2026-11-16T13:44:45-03:00] - Align Keyed Grid Scrollbars and Accessible Header Clips - Unreleased

**Context:** Follow-up review identified inconsistent flat-keyed scrollbar painting and unclipped accessible section-heading bounds.

**Challenge:** Keyed hit testing already used the minimum/clamped thumb geometry, while flat/empty-metadata painting used legacy thumb positioning and recomputed height. Section headings also exposed their full document rectangle through grid, window and ancestor clips; omitted nodes must not leave dangling child references.

**Decision:** Paint every keyed grid scrollbar with the exact thumb position and height returned by `GridGeometry`, including absent/empty section metadata. Retain the legacy unkeyed painting/drag path. Capture the keyed thumb extent for dragging; a thumb filling a viewport shorter than 20px has no draggable travel. Track a scoped, window-coordinate clip and ancestor ScrollView offset exclusively for new accessible section headings; intersect grid/window, ScrollView, TableOfContents document and outer keyed-collection/cell bounds. Retain full labels/stable IDs for partially visible headings and omit both nodes and child references when fully clipped. Document the existing nonempty-section minimum 20px row pitch (12px body + 8px gutter) explicitly in the README and public API.

**Files Changed:** `src/render/mod.rs`, `src/engine/{mod.rs,runner.rs,grid_geometry_tests.rs}`, `src/engine/runner/captured_collection_tests.rs`, `src/accessibility/{mod.rs,grid_section_tests.rs}`, `src/widget/{grid_sections.rs,virtual_items.rs}`, `README.md` and this log.

**Validation:** Commands ran sequentially with stable Rust, locked/offline resolution and `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`. Display-dependent tests used `python3 /tmp/opencode/with_xvfb.py env` before those environment assignments.

- `cargo +stable test --lib --locked --offline grid_sections_keyed_scrollbar_raster_hit_and_drag_share_clamped_thumb_bounds -- --test-threads=1`: passed. Actual raster thumb edges, pointer hit/no-jump behavior and runner drag offsets agree for None/empty/nonempty metadata, 120px/12px viewports, both themes and 1x/1.5x/2x raster scales. A filled short-viewport thumb remains stationary on drag.
- `cargo +stable test --lib --locked --offline grid_sections_accessibility -- --test-threads=1`: four passed after correcting the nested fixture to use scoped keyed IDs (and removing an invalid test-only WidgetState clone). Coverage includes scroll16/header32 bounds y0..16, horizontal/vertical window clipping, partial/complete ScrollView and TableOfContents clipping, sibling clip/offset restoration, outer virtual list/grid cell clipping, full labels, unique IDs and absence of dangling child references. Existing collection-node bounds are explicitly preserved.
- `cargo +stable test --lib --locked --offline grid_sections -- --test-threads=1`: all 14 passed in 202.70s, including the full existing responsive header raster matrix, runner/portal regressions, new clipping/scrollbar coverage and minimum-pitch geometry/hit/reveal regression.
- `cargo +stable test --lib --locked --offline scrollbar -- --test-threads=1`: 13 passed, including legacy grid raster/metrics, track/thumb hits, table axes and runner drag updates.
- `cargo +stable test --lib --locked --offline captured_collections_pointer_keyboard_fallback_refresh_and_retirement -- --test-threads=1`: one cross-family compatibility test passed.
- `cargo +stable test --doc --locked --offline with_grid_sections -- --test-threads=1`: one doctest passed.
- `cargo +stable clippy --lib --locked --offline -- -D warnings`, affected-file `rustfmt +stable --edition 2024 --config skip_children=true ...`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Final diff/status reviewed.

**Compatibility / limits:** Public APIs and existing non-heading accessibility bounds are preserved. The 20px sectioned pitch is documented existing behavior; absent/empty metadata keeps the original flat pitch. Raster evidence is software-only; no manual display, screen-reader, hardware-GPU or non-Linux acceptance was performed. The complete suite and all-target/all-feature Clippy remain delegated to the requested parent validation pass; scoped feature, compatibility and library lint checks were run instead. No dependencies, version (0.49.0), lockfiles or generated files changed. Preexisting work, including `.gitignore`, was preserved; nothing staged or committed.

## [2026-11-16T12:57:38-03:00] - Add Keyed Grid Section Headers - Unreleased

**Context:** Feature 66 adds labeled folder/file divisions to virtual grids without making headers selectable source items.

**Challenge:** Grid coordinates were independently calculated by painting, item liveness, hit testing, keyboard navigation, scrollbar dragging, live-offset geometry, popup collection and accessibility. Sections must reset columns after ragged ranges while retaining keyed descendant identities and current captured callbacks.

**Decision:** Add borrowed, validated `GridSection`, `GridSectionMetrics` and `GridSections` metadata through the private fields of Copy `KeyedVirtualItems`. Only keyed interactive grids (including captured callbacks) consume it. Numeric `GridGeometry` owns section offsets/ranges and is cached by the runtime; no view labels/builders are retained. Share that geometry across all grid consumers, reserve real header/section height, skip headers/gutters during selection/context targeting, account for headers in page navigation and reveal, and clamp after regrouping/filtering/reflow, including disabled presentation. Register stable header keys in a distinct ID namespace and the existing collision-checked identity snapshot. AccessKit publishes full labels as noninteractive level-2 headings in document order; painting ellipsizes and clips single-line labels at the same header allocation. Existing item paths never include section membership. Empty metadata follows flat geometry; existing public Widget variants/literals and VirtualGridState fields remain unchanged.

**Files Changed:** `src/widget/{grid_sections.rs,virtual_items.rs,mod.rs,id/mod.rs}`, `src/lib.rs`, `src/engine/{grid_geometry.rs,grid_geometry_tests.rs,mod.rs,runner.rs,scroll_runtime.rs}`, `src/render/{mod.rs,hit_test.rs,grid_section_tests.rs,select_overlay/collector/virtual_items.rs}`, `src/accessibility/mod.rs`, captured-collection and virtual-search runner tests, `examples/widgets/vgrid_demo.rs`, README and this log. The `vgrid` demo retains multiselection ID 70 and adds the sectioned file explorer at ID 71.

**Validation:** Resource-intensive commands ran sequentially, with stable Rust, locked/offline resolution, `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`. Display tests used `python3 /tmp/opencode/with_xvfb.py env` before those environment assignments (overriding the wrapper's default build-job count).

- `cargo +stable check --bin rutter --locked --offline`: passed, compiling the library and runnable example registry.
- `cargo +stable test --lib --locked --offline grid_sections -- --test-threads=1`: seven tests passed, including the raster matrix, in 213.44s. The initial 120s tool timeout was retried with a 600s limit. After adding the identity regression and disabled-presentation clamp, `cargo +stable test --lib --locked --offline grid_sections -- --test-threads=1 --skip grid_sections_raster_headers_are_clipped_and_accessible_at_all_sizes` passed seven tests; the previously passed raster test is the eighth distinct feature test.
- Geometry/hit tests cover ordered boundaries, duplicate/nonzero keys, source-count mismatch, empty metadata, invalid/overflowing metrics, ragged rows, real header height, source indices, nonselectable header/gutters, context metadata, scrollbar metrics, lazy 10,000-item builders, million-item numeric geometry, reflow, filtering and reveal. Runner tests cover focused/active-scroll keyboard navigation, End reveal, actual line-wheel events, fractional scroll, stable descendant IDs/current captured callbacks across regrouping, disabled filtering, and SearchBar/ComboBox popup positions/accessibility actions for both collection callback families.
- Raster checks cover 320/800px widths, a 96px viewport, light/dark themes, LTR/RTL long localized labels, enabled/disabled and focused state, two scroll positions, and 1x/1.5x/2x scales. Pixel differences between labeled/empty headers must remain inside header allocations with <=1 logical px tolerance; full semantic labels and unique IDs are checked separately. Header APIs have no validation-error state; popup regression fixtures retain their existing field annotations/errors.
- `cargo +stable test --bin rutter --locked --offline vgrid_demo -- --test-threads=1`: three tests passed (responsive/scrollable page, theme selector and original selection captions).
- `cargo +stable test --lib --locked --offline captured_collections_pointer_keyboard_fallback_refresh_and_retirement -- --test-threads=1`: one existing cross-family compatibility regression passed.
- `cargo +stable test --doc --locked --offline with_grid_sections -- --test-threads=1`: one doctest passed; README contains the same complete construction snippet.
- `cargo +stable clippy --lib --locked --offline -- -D warnings`, affected-file `rustfmt +stable --edition 2024 --config skip_children=true ...`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: passed. Final Git status/diff reviewed; preexisting `.gitignore` changes preserved.

**Compatibility / limits:** Opt-in, single-selection keyed interactive grids only; plain string/visual grids and flat multiselection retain their APIs. Sections must be nonempty and cover source order from index zero; applications omit empty groups after filtering. Headers are not sticky, collapsible or custom interactive widgets. Defaults are 32px header, 8px header/content gap and 24px inter-section gap; sectioned item rows reserve at least a 12px body plus the existing native gutter. The demo supplements its existing 16px page gap with an explicit 8px section-start margin to obtain 24px separation. No manual visual review, real screen-reader, hardware-GPU or non-Linux acceptance was performed; raster checks are software evidence only. Per the requested handoff, the complete suite and all-target/all-feature Clippy remain for the parent validation pass. No dependencies, version (0.49.0), lockfiles or generated files changed; no staging or commits.

## [2026-11-03T12:52:44-03:00] - Prepare Complete Captured Callback Release - 0.49.0

**Context:** The user requested a version update and commit for the completed callback migration following 0.48.0.

**Challenge:** Include the full validated implementation while preserving legacy APIs, clearly documenting source breaks, synchronizing root version metadata, and excluding the user's unrelated `.gitignore` change.

**Decision:** Prepare 0.49.0 following the project's pre-1.0 minor-release precedent for exhaustive-enum source breaks. Promote the README's pending callback documentation to release notes and preserve historical DEVLOG entries. Add fifteen Widget variants across choice/search, collections/carousels and pointer wrappers; table policies and composed controls reuse existing Widget families. Explicitly document that TableOptions no longer automatically satisfies UnwindSafe/RefUnwindSafe. Preserve legacy function-pointer fields, literals, Copy selection/drag policies and const constructors. Prepare an English breaking-change commit with an actual per-file description for each included path; exclude `.gitignore`, and do not tag or push.

**Files Changed:** Root `Cargo.toml`, Cargo-refreshed root `Cargo.lock`, README, this log and the callback API/runtime/traversal/accessibility/rendering/regression files described in the preceding entries. Lockfile changes only the root package version, not dependency resolution.

**Validation:** Repeated broad checks against **0.49.0**, sequentially, using stable Rust and one Cargo build job. Tests used `CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0` and display suites used the owned Xvfb wrapper.

- `cargo +stable metadata --offline --no-deps --format-version 1`: confirmed root 0.49.0. This no-deps invocation did not update the lockfile; `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable check --offline --all-targets --all-features` then refreshed the root lock entry and **passed**. Reviewed the lockfile diff: only 0.48.0 to 0.49.0 for rutter.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`: **passed**.
- `cargo +stable fmt -p rutter -- --check` and `git diff --check`: **passed**. Workspace/vendor formatting limitations remain as documented previously; no unrelated formatting changes.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,512 passed, 41 ignored** (1,061 library tests and 451 binary/integration/example tests). Local output: `tool_1a2110ffd001l6e0Aazvez09X8`.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **330 passed**, including two compile-fail cases.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable build --locked --offline --example native_popup_clock`: **passed**. `env LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 tests/native/native_popup_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --wlr-randr /tmp/opencode/graphics-tools/usr/bin/wlr-randr`: **12 scenarios passed** across four edges and 1x/1.25x/2x scales, checking native role/grab, bounds, ticking/calendar pixels, dismissal and reopen.
- Inspected Git status, recent commits, relevant source/documentation diffs and version/lockfile synchronization before staging. All 21 new source/test files have module inclusion links; the only out-of-scope tracked change is the preexisting `.gitignore`.

**Compatibility / limits:** Source breaks are the fifteen added exhaustive Widget variants and TableOptions unwind-safety auto traits; no stored-data migration, new dependencies, generated-source changes, custom ABI or borrowed drop-payload API changes. Captures remain owned Send + Sync + 'static snapshots; application updates validate identity/generation. Calendar/date/activity callbacks retain eager message construction, while interaction callbacks use current publication. Automated geometry/raster and native smoke evidence is not manual visual, real-screen-reader, hardware-GPU or non-Linux acceptance. Those environments remain unavailable, ignored tests remain ignored and additional publication/reconciliation work is unbenchmarked. The `.gitignore` change stays outside the release commit; no tag or push is authorized.

## [2026-11-03T12:16:04-03:00] - Complete Captured Widget Callback Validation - Unreleased

**Context:** Finish the remaining composed-widget, activity-action and pointer/drag callback migration, preserving all preceding uncommitted increments.

**Challenge:** Retain eager message construction for calendars/activity actions while refreshing interaction callbacks and live gesture eligibility, geometry and hover membership without unbounded callback-induced reconciliation.

**Decision:** Keep the additive APIs and shared composition described below. Independent review confirmed the three pointer-routing findings were resolved: target reconciliation re-hits after update-producing phases; both pointer wrappers expose descendant wheel/context-menu routing; hover membership is recalculated after each notification with explicit bounds and deferred correction. A source's terminal drop describes its eligible pre-update candidate; that update can revoke target delivery. Immutable gesture payloads are not silently replaced by newer declarations. Callback-only replacement instead refreshes context. The public message-callback sweep found no remaining function-pointer-only family without a captured alternative; intentional custom ABI hooks, paint hooks, matchers and item builders are outside this migration, and message-valued actions already carry context directly.

**Files Changed:** Final documentation in README and this log. The preceding entries identify implementation and regression files, principally `src/widgets/{calendar,time,color_picker}`, `src/activity/view.rs`, `src/pointer.rs`, application traits and multi-window adapter, pointer runtime/routing, shared widget traversal, and new composed/pointer runner and raster tests.

**Validation:** All resource-intensive commands and agents ran sequentially. Tests used stable Rust, locked/offline resolution, one build job, `CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`; display-dependent suites used the owned Xvfb wrapper rather than the inherited desktop.

- `cargo +stable fmt -p rutter -- --check` and `git diff --check`: **passed**. Earlier scoped formatter checks also passed. The earlier workspace-wide formatter attempt reported preexisting unrelated/vendor differences; those files were not reformatted.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`: **passed**.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,512 passed, 41 ignored** (1,061 library tests and 451 binary/integration/example tests), 29 additional passing tests since the collection/table increment. Local full output: `tool_1a1f0f8ac001fuf3pvKGg2MgkU`.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **330 passed**, including two compile-fail cases.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable build --locked --offline --example native_popup_clock`: **passed**. `env LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 tests/native/native_popup_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --wlr-randr /tmp/opencode/graphics-tools/usr/bin/wlr-randr`: **12 scenarios passed**, four edges at 1x/1.25x/2x, checking native role/grab, configured bounds, ticking/calendar month/day pixels, Escape/outside/Close and reopen. This validates the shared native calendar/popup regression, not OS-input coverage of every captured callback family.
- Reviewed relevant source/test/documentation diffs and Git status. Manifest/lockfile and staged diffs remain empty. The preexisting `.gitignore` diff is preserved.

**Design / limits:** Widget-design review and the preceding targeted tests cover representative legacy/captured IDs, geometry, hit positions, software rasters and accessibility metadata at 320/800 logical widths, short viewports, both themes, representative RTL and 1x/1.5x/2x. Event-level pointer tests also exercise 2x coordinates, callback-driven target movement/clipping/occlusion, retirement, bounded oscillation, selected-text revocation and wrapper routing. Composed raster parity alone does not establish that all legacy descendants have positive geometry or absence of overlap; existing focused widget geometry tests remain the independent evidence. Manual visual, real-screen-reader, hardware-GPU and non-Linux acceptance were not available. Ignored platform/native tests remain ignored, and additional publication/reconciliation work is not benchmarked. Native OS-input smoke above does not replace those missing checks.

**Compatibility:** Legacy function-pointer APIs, literals, unconditional Copy drag declarations and const constructors remain supported. Exhaustive Widget matches need the additional `PointerRegionWith` variant, beyond the preceding migration's variants. Calendar/date/activity callbacks still build snapshot messages eagerly; time/color/pointer callbacks retain owned `Send + Sync + 'static` captures. Selected-text captured hooks take precedence over legacy hooks and preserve source-surface forwarding; no borrowed drop-payload API or custom ABI change was introduced. Applications must validate captured identity/generation at update boundaries. README and DEVLOG changed; no new dependencies, version bump, lockfile/generated-file changes or stored-data migration. Version remains 0.48.0. Nothing staged, committed, tagged or pushed.

## [2026-11-03T11:55:38-03:00] - Reconcile Live Pointer Targets and Hover Membership - Unreleased

**Context:** Address independent-review findings in captured drag routing, pointer-wrapper traversal and hover refresh, with event-level regressions.

**Challenge:** Publishing fresh callbacks alone does not refresh target geometry or hover membership. Update-producing phases can move, clip or occlude a still-live target, reveal a child under a stationary pointer, or oscillate indefinitely.

**Decision:** Reconcile live hit geometry after transition and movement updates and before terminal source metadata, exiting before choosing a new candidate after an Exit update. Bound each target reconciliation to 16 transition notifications plus a balancing Exit, leaving no active target when exhausted. Bound each hover refresh to two notifications per ID and 64 overall; retain last-notified membership so deferred differences can correct on the next same-position motion. Keep source Dropped terminal: its target ID is a pre-update candidate, and its update can veto target Dropped by retiring either owner or changing live target geometry. Remove the obsolete release-target parameter. Make both pointer wrappers transparent to wheel/context-menu traversal and fix the corresponding popover, virtual-list-property, toast-dismissal and input-geometry omissions.

**Files Changed:** `src/engine/runner/pointer_region.rs`, `pointer_region_captured_tests.rs`, `pointer_region_legacy_tests.rs`, new `pointer_region_review_tests.rs` and `pointer_region_wrapper_tests.rs` under the same directory, `src/render/hit_test.rs`, README and this log. Preserve all other pending callback-migration work.

**Validation:** All heavy checks ran sequentially with 1800000ms timeouts. The following commands used `python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0` as their prefix:

- `cargo +stable test --locked --offline -j 1 --lib pointer_region -- --test-threads=1`: **37 passed**. Covers real WindowEvent press/motion/release coordinates at 2x scale, dirty epochs and fatal publication, per-phase moved/clipped/occluded targets, Exit-induced re-entry, second release-time Entered mutation, bounded target/hover oscillation, stationary child hover and fresh exits, captured-only and legacy-only selected-input retirement/fallback, both wrappers' real wheel/right-click routing and out-of-bounds popover clicks, descendant lookups, legacy lifecycle and software-raster parity. The final signature cleanup initially exposed one remaining legacy test argument; corrected it and reran successfully. An earlier selected-input fixture was corrected to arm through an actual pointer press.
- `cargo +stable test --locked --offline -j 1 --lib selected_text_drag -- --test-threads=1`: **5 passed**.
- `cargo +stable test --locked --offline -j 1 --lib pointer::tests -- --test-threads=1`: **16 passed**.
- `cargo +stable test --locked --offline -j 1 --doc pointer -- --test-threads=1`: **3 passed**.
- Scoped `rustfmt +stable --edition 2024 --color never --config skip_children=true --check` passed for the six review-touched Rust files. All edits used `apply_patch`.
- `git diff --check` passed. Reviewed relevant diffs and final Git status; `git diff -- Cargo.toml Cargo.lock` and `git diff --cached --stat` are empty.

**Design / limits:** Applied the widget-design workflow during final review; no spacing or paint redesign. Existing pointer parity coverage includes 320/800 widths, short viewport, both themes, long/RTL text, validation and disabled states, and 1x/1.5x/2x software rendering. Added routing tests cover open overlays and pointer positions, not an exhaustive keyboard/focus matrix or native OS-input acceptance. No manual visual, live screen-reader, hardware-GPU or non-Linux validation. Existing composed-widget parity can contain zero-height descendants; this work does not establish positive geometry for those unrelated compositions. Full suite and Clippy remain deferred to the main reviewer; repository-wide formatting remains affected by previously observed unrelated/vendor differences.

**Compatibility:** Legacy public pointer APIs remain unchanged; both wrapper families receive the traversal corrections. No new dependencies, version bump, lockfile/generated-file changes, stored-data migration, staging or commits. README and DEVLOG changed; preexisting `.gitignore` and unrelated pending changes are preserved.

## [2026-11-03T11:33:14-03:00] - Capture Pointer and Drag Callbacks Across Publications - Unreleased

**Context:** Add owned pointer, hover, drag and selected-text callbacks while preserving the pending choice/search/collection/table/composed changes and legacy pointer APIs.

**Challenge:** An active gesture must retain its source identity and payload without retaining stale continuation callbacks after a dirty publication. Earlier phase updates can remove, disable or replace either owner before later phases; selected text must retain its arm-time string without continuing from password/sensitive inputs.

**Alternatives:** Replacing public function-pointer fields would break literals, Copy and const contracts. Keeping only press-time captured callbacks would dispatch stale application context. Additive public configurations and private normalized callbacks preserve those contracts while permitting live continuation refresh.

**Decision:** Export `DragSourceWith`, `DropTargetWith`, `SelectedTextDragWith` and `PointerRegionConfigWith`, using bound-independent manual Clone and allocation-free legacy function adapters through `ChangeCallback::from_function`. Add `Widget::pointer_region_with` / `PointerRegionWith` with the same native ID family and shared layout/painting/child traversal. Add preferred `selected_text_drag_with` hooks to both application traits and forward the source surface in the multi-window adapter. Publish before gesture continuations and between update-producing phases; refresh callbacks, cancel immutable-payload/source changes, retire removed or kind-changed targets with terminal Exit, and re-hit/revalidate release targets. Clear source capture before terminal Drop so its update cannot cause duplicate teardown. Retired owners may receive cancellation/exit only. Refresh hover metadata before the empty-cache shortcut and before each changed-peer dispatch. Preserve selected strings from arm time, refresh declarations/badge at drag start, and reject sensitive/password state. Same-ID TextInput-to-password replacement is already an incompatible native ID-family transition; propagate that publication error into runner fatal state and clear capture/pending/badge rather than silently continuing. Keep the cohesive gesture state machine together; extract legacy and captured test modules.

**Files Changed:** `src/pointer.rs`, root exports in `src/lib.rs`, `src/app.rs`, `src/multi_window/mod.rs`, `src/engine/multi_runner/app_adapter.rs`, `src/widget/mod.rs`, `src/engine/runner/pointer_region.rs`, new `pointer_region_{captured,legacy}_tests.rs`, new `src/render/captured_pointer_tests.rs` and registration. Integrate the variant through engine caches, layout, ID/structure, virtual/custom traversal, hit testing, accessibility, scroll geometry, secondary-pointer/overlay collection, painting and table-of-contents traversal. Update README and this entry.

**Validation:** Resource-intensive commands ran sequentially with stable Rust, `--locked --offline -j 1`, `CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0` and 1800000ms tool timeouts. Each test/doctest command below used `python3 /tmp/opencode/with_xvfb.py env` for its owned display.

- `env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable check --locked --offline -j 1 --lib`: passed during implementation.
- `cargo +stable test --locked --offline -j 1 --lib pointer_region -- --test-threads=1`: final **27 passed**, including dirty callback epochs, per-phase retirement/freshness, removal/disable/payload/kind changes, hover peers, ownership release, fatal publication, selected string snapshots and sensitivity, legacy lifecycle and raster parity. An earlier run caught the existing same-ID password-family rejection; corrected the regression to require its controlled fatal-publication behavior.
- `cargo +stable test --locked --offline -j 1 --lib selected_text_drag -- --test-threads=1`: **5 passed**, including captured forwarding for two surface models and legacy source-surface routing.
- `cargo +stable test --locked --offline -j 1 --lib pointer::tests -- --test-threads=1`: **16 passed**, including non-Clone message API/legacy Copy literal coverage, captured ownership release and existing secondary-pointer tests matched by the filter.
- `cargo +stable test --locked --offline -j 1 --doc pointer -- --test-threads=1`: **3 passed**, including the new captured configuration example and existing legacy examples.
- Targeted `rustfmt +stable --edition 2024 --color never --config skip_children=true --check` passed on all affected Rust files. Formatting edits used `apply_patch` only. A repository-wide `cargo +stable fmt --all -- --check` attempted earlier reported unrelated/vendor formatting differences; used scoped checks rather than modifying them.
- `git diff --check`: passed. Reviewed final relevant diffs and Git status; `git diff -- Cargo.toml Cargo.lock` and `git diff --cached --stat` are empty.

**Design / limits:** Applied the widget-design skill and `docs/WIDGET_DESIGN.md` before editing and during final review. No density/spacing redesign. New parity tests compare validated identities, all layout rectangles, positive child geometry/containment/insets, accessible IDs/roles/labels/bounds/disabled state, child input hit coordinates and nonempty identical software rasters. Representative samples cover 320/800 widths, a 120px short viewport, light/dark, LTR/RTL, 1x/1.5x/2x, long localized input labels/placeholders, validation errors and enabled/disabled wrappers. This increment does not add an exhaustive overlay/focus/keyboard matrix. Manual visual, live screen-reader, hardware-GPU, OS-input and non-Linux acceptance were not performed. Full suite and Clippy remain deferred to the main reviewer as requested.

**Compatibility:** Exhaustive public `Widget` matches need `PointerRegionWith`. Legacy public shapes, function-pointer signatures, const constructors and unconditional Copy/Clone drag source/target contracts remain unchanged. Captures require owned `Fn + Send + Sync + 'static`; callback/configuration Clone does not require `Msg: Clone`. No dependencies, version bump, lockfile/generated-file changes, stored-data migrations, staging or commits. Preexisting `.gitignore` and unrelated pending work are preserved.

## [2026-11-03T11:03:50-03:00] - Capture Final Composed Widget and Activity Callbacks - Unreleased

**Context:** Add captured alternatives for calendar/date picker, time picker, color picker and the remaining activity-details action callback, preserving the existing uncommitted choice/search/collection/table work.

**Challenge:** Calendar and activity buttons build messages eagerly, whereas time/color controls retain callbacks for interaction. Preserve those semantics, legacy function-pointer signatures and const contracts, manual/structural identity, invalid drafts, timezone errors and custom-widget ABI.

**Alternatives:** Replacing legacy callback fields would break existing signatures/const uses. Duplicating composed views would risk layout and interaction drift. Private borrowed callbacks for eager views and normalized callback/leaf factories for retained views share composition while keeping legacy native leaf variants.

**Decision:** Add `Widget::{calendar_with, calendar_with_config_with, date_picker_with, date_picker_with_config_with, time_picker_with, color_picker_with}`, `TimePickerConfigWith`, `ColorPickerCallbacksWith` and `activity::view::details_with`. Calendar/date and activity callbacks are owned `Send + Sync + 'static` inputs invoked during construction; their captures can be released immediately after messages are built, even for a closed date picker. Time configuration retains three independent i64 callbacks and one usize callback, validates through the existing timezone validator, and composes `counter_with`/`select_with`. Color configuration accepts independent SV/hue/alpha/format/HEX closures and `[ChangeCallback<String, Msg>; 5]`, plus an optional ordinary copy message. Normalize private `ColorControl` callbacks through `ChangeCallback` for pointer, keyboard and accessibility dispatch; preserve the public custom-widget ABI. Share the existing composition, spacing, field annotations, validation, copy action and eleven IDs. Captures need not be Clone; configurations impose no message Clone bound. `time_picker_with` requires `Msg: 'static` to forward retained callbacks to the native captured constructors. Existing legacy methods retain their bounds and native leaf variants. Rebuild to refresh context and validate identity/generation in application update.

**Files Changed:** `src/widgets/calendar/widgets.rs`, `src/widgets/time/{widgets.rs,mod.rs}`, `src/widgets/color_picker/{widgets.rs,controls.rs,mod.rs,widget_tests.rs}`, `src/activity/view.rs`, root exports in `src/lib.rs`, new runner/render `captured_composed_tests.rs` and module registrations in `src/{engine/runner.rs,render/mod.rs}`, README and this entry. Changes to existing color-control tests only adapt their private callback construction.

**Validation:** All resource-intensive operations ran sequentially with stable Rust, `--locked --offline -j 1`, `CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0` and 1800000ms tool timeouts. Every runtime/raster/doctest command used `python3 /tmp/opencode/with_xvfb.py env` to own its disposable display; no inherited desktop or other agents were used.

- `env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable check --lib --tests --locked --offline -j 1`: passed after correcting a new test/input construction's raw-ID type.
- `cargo +stable test --lib --locked --offline -j 1 -- widgets::calendar widgets::time widgets::color_picker activity::view captured_composed --test-threads=1`: **82 passed**. This includes existing geometry/raster/control tests and the six new focused tests. Initial focused attempts caught a test-only key spelling and a HEX edit incorrectly aimed at the default RGB view; the corrected fixture edits active channels, switches through the real selector, then edits HEX.
- `cargo +stable test --lib captured_composed --locked --offline -j 1 -- --test-threads=1`: final **6 passed**, including expanded minute/second keyboard/accessibility edits, every CMYK channel, all emitted callback epochs and capture release. The intermediate focused date/time rerun also passed (**1 test**).
- `cargo +stable test --test calendar_widget_tests --test time_widget_tests --test color_picker_widget_tests --locked --offline -j 1 -- --test-threads=1`: **17 passed** (7 calendar, 4 time, 6 color).
- `cargo +stable test --doc --locked --offline -j 1 -- widgets::calendar::widgets widgets::time::widgets widgets::color_picker::widgets activity::view --test-threads=1`: **16 passed**, including four new captured API examples.
- Targeted `rustfmt +stable --edition 2024 --color never --config skip_children=true --check` on all affected Rust files and `git diff --check` passed; formatting changes were applied with `apply_patch` only. Final Git status and relevant diffs reviewed; `git diff -- Cargo.toml Cargo.lock` and `git diff --cached --stat` are empty.

**Design / limits:** Applied AGENTS, the widget-design skill and `docs/WIDGET_DESIGN.md` before editing and again during review. This preserves the existing density, hierarchy and layout ownership. New parity coverage compares validated IDs, complete layout geometry, accessibility IDs/roles/labels/bounds/values/disabled state, and nonempty software rasters for five composition families at 320/800 widths, a 240px short viewport, light/dark, representative RTL and 1x/1.5x/2x samples, including open date/time popovers, focused color controls, disabled views, localized text and RGB/HEX validation errors. Existing focused integration tests retain text/annotation, hit-target, wrapping and popup assertions rather than duplicating their matrices. Runner tests exercise published action IDs, date navigation/day selection, all time fields and timezone selection, custom color pointer/keyboard/accessibility input, native format/channel/HEX edits, invalid-draft persistence, copy actions, independent non-Clone captures, dirty rebuild epochs and ownership release. This is representative automated coverage, not an exhaustive state cross-product or manual visual, live screen-reader, hardware-GPU, OS-input or non-Linux acceptance. Full-suite and Clippy validation are explicitly deferred to the main agent as requested.

**Compatibility:** No new Widget variants, dependencies, version bump, lockfile/generated-file changes, stored-data migrations, staging or commits. `CalendarConfig` remains public Copy/const with the same shape; legacy `TimePickerConfig` and const `ColorPickerCallbacks::new` retain their APIs. Custom-widget ABI and pointer/drag APIs are untouched. The preexisting `.gitignore` and other worktree changes are preserved. README now lists these compositions and activity details as migrated; pointer/drag captures remain the next increment.

## [2026-11-03T02:28:33-03:00] - Validate Captured Collections and Tables - Unreleased

**Context:** Complete independent review and broad validation of the collection/carousel selection and table-policy increments below, together with the pending choice/search changes.

**Challenge:** Independent review found a shared routing gap: without a focused widget, keyboard input targeted the active list/grid but never the active carousel. Captured and legacy carousel runtime entries both inherited this omission.

**Decision:** Route no-focus active-scroll input through the existing `handle_carousel_key` before the list/grid fallback. This preserves current runtime callback lookup, direction-aware index computation, selected-card reveal and disabled-item checks instead of duplicating carousel navigation. Add an event-level regression for both captured carousel families, dirty callback publication, ArrowLeft/ArrowRight/Home/End, and disabled/removed suppression. Update the README's Unreleased summary so migrated collection/table policies are no longer listed as pending.

**Files Changed:** `src/engine/runner.rs`, `src/engine/runner/captured_collection_tests.rs`, `README.md`, and this log. The preceding entries describe the remaining API/integration changes for this increment.

**Validation:** All heavy operations ran sequentially. Tests used `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`, stable Rust and locked/offline dependency resolution; display tests used the owned Xvfb wrapper.

- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --lib --locked --offline captured_carousel_active_scroll_navigation -- --test-threads=1`: reproduced the missing dispatch before the production fix, then **1 passed** after it. Assertions retain no-focus state and verify current capture and retirement, not only callback direct calls.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`: **passed**.
- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,483 passed, 41 ignored**, comprising 1,032 library tests and 451 binary/integration/example tests. This includes 13 additional passing tests since the choice/search increment and the expanded keyed-popup fixtures. Full output: `tool_19fd89623001Ffh6JI2lEm8lIO` in the local tool-output directory.
- `env ... cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **325 passed**, including two compile-fail cases and the three new collection/table policy examples.
- `rustfmt +stable --edition 2024 --config skip_children=true src/engine/runner/captured_collection_tests.rs`, `cargo +stable fmt -p rutter -- --check` and `git diff --check`: **passed**. Reviewed status and relevant diffs; manifest/lockfile and staged diffs are empty. The preexisting `.gitignore` diff remains unchanged.

**Design / limits:** Applied the widget-design workflow during implementation and review; no geometry or spacing redesign. The preceding entries record representative geometry/raster, keyboard/pointer and published-accessibility coverage at 320/800 widths, both themes and 1x/1.5x/2x. Manual visual, real-screen-reader, hardware-GPU and non-Linux acceptance remain unavailable and unclaimed. Native OS-input popup smoke was not repeated in this increment; the earlier 12-scenario result belongs to the preceding choice/search work. Existing ignored native/platform tests remain ignored. Visible virtual-item reconstruction overhead remains unbenchmarked.

**Compatibility:** Legacy function-pointer fields, selection/sorting Copy policies, const constructors and `CarouselConfig` remain unchanged. Exhaustive `Widget` matches need the eight additional collection/carousel variants; table captures use existing `Widget::Table` through additive private-field options. As with the earlier CounterConfig migration, storing captured trait objects means `TableOptions` no longer automatically satisfies `UnwindSafe` or `RefUnwindSafe`, including legacy-only instances; this unavoidable source-compatibility effect is explicitly documented rather than asserting captured application state is unwind-safe. Captures require owned `Send + Sync + 'static` context; retained callbacks remain old snapshots, and updates must validate identity/generation. Calendar/date/time/color composition and pointer/drag callback migration remain pending. No dependencies, version, lockfile, generated files or stored-data migration changed. Version remains 0.48.0; nothing staged or committed.

## [2026-11-03T02:07:18-03:00] - Capture Table Selection and Sorting Policies - Unreleased

**Context:** Extend the existing `ChangeCallback` API to controlled table selection and sorting while preserving the pending choice/search and collection work.

**Challenge:** Preserve legacy `TableSelection` variants, function-pointer signatures, Copy/const contracts and the existing `Widget::Table`, while ensuring every interaction and read consumer observes the latest captured policy.

**Alternatives:** Replacing the legacy callbacks would break public variant fields and Copy/const use. Additive policies inside the already non-Copy, private-field `TableOptions` avoid additional Widget variants.

**Decision:** Export `TableSelectionWith` and `TableSortingWith` with message-bound-independent Clone implementations, legacy `From` adapters, owned `ChangeCallback` captures and helper parity. Reuse legacy selection and sort algorithms for public captured helpers. Add `TableOptions::selection_with`/`sorting_with` accepting typed `Into` configurations, and `effective_selection`/`effective_sorting` snapshots. The last builder for each policy replaces the other family and releases its callback; legacy accessors explicitly describe their legacy-only view. Normalize runtime callbacks directly to `ChangeCallback` and use effective policies for rendering, hit testing, focus interactivity, selection/sort accessibility metadata and dispatch. No table geometry or spacing redesign.

**Files Changed:** `src/widgets/table/{captured.rs,captured_tests.rs,config.rs,mod.rs}`, `src/lib.rs`, `src/engine/table_runtime.rs`, `src/widget/mod.rs`, `src/accessibility/table.rs`, `src/render/{table.rs,hit_test.rs}`, new runner/render `captured_table_tests.rs` and registrations in their existing `captured_native_tests.rs` modules; README and this entry.

**Validation:** Resource-intensive commands ran sequentially with stable Rust, offline/locked resolution, `-j 1`, `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` and 1800000ms tool timeouts. Display tests ran through `python3 /tmp/opencode/with_xvfb.py env` with that environment and `--test-threads=1`.

- `cargo +stable test --offline --locked -j 1 --lib table -- --test-threads=1`: **82 passed**. Initial attempts caught test-only input/action API mismatches and an invalid assumption that a disabled wrapper exposes its child's root ID. Corrected the fixture to use the real APIs and compare validated identity snapshots.
- `cargo +stable test --offline --locked -j 1 --lib captured_table -- --test-threads=1`: **6 passed**, repeated after ensuring the selected row is visible in the short raster viewport.
- `cargo +stable test --offline --locked -j 1 --test table_widget_tests -- --test-threads=1`: **2 passed**.
- `cargo +stable test --offline --locked -j 1 --doc widgets::table::captured -- --test-threads=1`: **2 passed**, including both new public policy examples.
- Targeted `rustfmt +stable --edition 2024 --check --color never --config skip_children=true` on all affected Rust files: **passed**. Formatting edits were applied through `apply_patch` only.
- `git diff --check`: **passed**; final relevant diffs and Git status reviewed. No `SKILL_RUST.md` or other Rust-specific rule file was found in the repository; followed AGENTS, the widget-design skill, project design documentation and the Rust 2024/MSRV configuration.

**Design / limits:** Runner tests use deliberately non-Clone captures, actual pointer and keyboard events and AccessKit-published cell/header IDs. They cover dirty rebuild epochs, old callback snapshots and owner release, none/single/multiple selection, toggle/Shift range, application-sorted source order, sort direction cycling and new-column activation, disable/removal and stale accessibility targets. Geometry, validated IDs, hit routes, selected/sort accessibility metadata and nonempty raster parity cover 320/800 widths, short viewports, both themes, representative RTL, focused/disabled states, long localized strings and 1x/1.5x/2x scaling. Tables have no field-validation or popup state. This is representative automated coverage, not manual visual, real-screen-reader, hardware-GPU or non-Linux acceptance. Full-suite and Clippy checks are intentionally deferred to the main agent's final validation.

**Compatibility:** Existing legacy definitions and const constructors are untouched. Captured policies require owned `Send + Sync + 'static` context, but neither captures nor messages must implement Clone. Retained snapshots keep old context and updates still own identity/generation validation. No new dependencies, version bump, lockfile changes, generated files, data migration, staging or commit. Existing changes, including `.gitignore`, are preserved.

## [2026-11-03T01:54:55-03:00] - Capture Virtual Collection and Carousel Selection - Unreleased

**Context:** Extend owned callback context to virtual list/grid single and multiple selection, keyed interactive content and both carousel forms.

**Challenge:** Preserve legacy callback fields, Copy/const selection policies, structural identity and native behavior while refreshing callbacks across rebuilds, keyboard routing and active selection drags.

**Decision:** Export `VirtualSelectionWith` and add eight captured widget variants with corresponding constructors. Normalize private selection caches through `ChangeCallback`, share existing layout/paint/accessibility paths and map captured structural identity to the matching legacy selection mode. Captures remain owned `Send + Sync + 'static` snapshots; retaining an old callback does not refresh its application context. Integrate keyed descendants and search-popup collection into the new variants.

**Files Changed:** Public API in `src/widget/mod.rs` and `src/lib.rs`; identity and item discovery in `src/widget/{id/structure.rs,virtual_items.rs}`; runtime in `src/engine/{mod.rs,runner.rs,runner/virtual_selection.rs,scroll_runtime.rs}`; layout, rendering, hit testing, accessibility, overlay collection and table-of-contents traversal; new `src/engine/runner/captured_collection_tests.rs` and `src/render/captured_collection_tests.rs`, their module registrations, and extended `virtual_search_tests.rs`; README and this entry. Existing pending choice/search work is preserved.

**Validation:** Heavy checks ran sequentially. Cargo used `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`, stable Rust and `--offline --locked`. Display tests used `python3 /tmp/opencode/with_xvfb.py env` with that environment and `--test-threads=1`.

- `cargo +stable check --offline --locked --lib --tests`: passed.
- `cargo +stable test --offline --locked --lib captured_collections -- --test-threads=1`: 6 passed.
- `cargo +stable test --offline --locked --lib virtual_selection -- --test-threads=1`: 8 passed.
- `cargo +stable test --offline --locked --lib carousel -- --test-threads=1`: 54 passed.
- `cargo +stable test --offline --locked --lib virtual_search_tests -- --test-threads=1`: 5 passed after extending captured keyed collection coverage.
- `cargo +stable test --offline --locked --doc VirtualSelectionWith`: 1 passed.
- `cargo +stable fmt --check` and `git diff --check`: passed before the documentation-only completion; final whitespace check repeated afterward.

**Design / limits:** Geometry, automatic/manual identity, focus IDs, accessibility metadata and nonempty pixel parity cover 320/800 widths, both themes, representative RTL, enabled/disabled states and 1x/1.5x/2x scaling. Runner coverage includes pointer/focused/fallback keyboard selection, range/rectangle drag, additive selection, callback refresh, disable/removal, keyed children and carousel tail visibility. Popup regressions cover captured keyed descendants. This is representative automated coverage, not an exhaustive state cross-product. Manual visual, real screen-reader, hardware GPU and non-Linux acceptance were not performed. The full all-target suite and Clippy were not rerun for this increment; targeted compilation, tests and formatting are the validation reported here.

**Compatibility:** Downstream exhaustive `Widget` matches must handle the eight new variants listed in README. Original `VirtualSelection` remains Copy and const-constructible; the captured policy is Clone without requiring `Msg: Clone`. Legacy literals, constructors and `CarouselConfig` remain unchanged. No new dependencies, version bump, lockfile changes, generated-file changes or stored-data migration. No staging or commit.

## [2026-11-03T00:43:40-03:00] - Capture Choice and Search Widget Callbacks - Unreleased

**Context:** Continue the native callback migration after 0.48.0 with Checkbox, Switch, Radio, TabBar, SearchBar and ComboBox, including independent draft and suggestion-selection context.

**Challenge:** Preserve legacy function-pointer fields, ID families, native dispatch and editing state, including the existing `SearchSuggestions` Copy/const contracts. Testing captured behavior exposed shared gaps in published tab accessibility, consecutive accessibility requests, PointerRegion input retention and window-level suggestion popups from keyed virtual items.

**Alternatives:** Replacing legacy callback fields or embedding captures in `SearchSuggestions` would break existing literal shapes or Copy contracts. Separate captured forms preserve those paths. Migrating draft callbacks alone would leave search/ComboBox selection unable to retain instance context, so both are covered together. Buttons and other message-valued actions already carry context directly and do not require lazy callback variants.

**Decision:** Add `Widget::{CheckboxWith, SwitchWith, RadioWith, TabBarWith, SearchBarWith, ComboBoxWith}` and `checkbox_with`, `switch_with`, `radio_with`, `tab_bar_with`, `search_bar_with`, `search_bar_with_suggestions_with`, and `combo_box_with`. Normalize private toggle/radio/tab/search metadata with `ChangeCallback`; preserve allocation-free legacy function callbacks, including zero-argument radio functions. Add `SearchSuggestionsWith` with an optional owned selection callback and `combo_box::ComboBoxWith` with matching presentation builders. Adapt legacy configurations through `From`/`Into` without changing their definitions. Keep native layout, painting, focus, automatic/manual identity, ranked-to-original index selection and controlled editor synchronization shared. Publish actionable tab children using real runtime tab IDs. Refresh dirty metadata between queued accessibility actions and propagate publication failures. Include PointerRegion children in retained input liveness. Collect search popups from visible keyed list/grid/carousel items into the actual window viewport, reusing full-tree overlay ownership and popup metadata for accessibility; block invisible selection after clipping or a higher overlay takes ownership. These fixes apply to legacy and captured forms.

**Files Changed:** Public APIs in `src/widget/{mod.rs,change_callback.rs}`, `src/widgets/search/{mod.rs,widgets.rs}`, `src/widgets/combo_box/mod.rs`, and `src/lib.rs`; identity in `src/widget/id/{mod.rs,structure.rs,search.rs}`; native runtime/dispatch in `src/engine/{mod.rs,runner.rs,scroll_runtime.rs,runner/search.rs,runner/accessibility_actions.rs}`; accessibility in `src/accessibility/{mod.rs,tab_bar.rs}`; native layout/rendering and popups in `src/layout{.rs,/field.rs}`, `src/render/{mod.rs,hit_test.rs,select_overlay/collector.rs,select_overlay/collector/search.rs,select_overlay/collector/virtual_items.rs}`; exhaustive leaf traversal in `src/widgets/table_of_contents.rs`; new/extended runner and raster tests in `src/engine/runner/{captured_native_tests.rs,captured_choice_tests.rs,captured_search_tests.rs,virtual_search_tests.rs,virtual_search_tests/{raster.rs,live_offsets.rs}}` and `src/render/{captured_native_tests.rs,captured_search_tests.rs}`; README and this log.

**Validation:** All resource-intensive work, including subagents and validation, ran sequentially. Cargo used stable Rust, locked/offline resolution and `CARGO_BUILD_JOBS=1`; tests additionally used `CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`, and Clippy/build used `CARGO_PROFILE_DEV_DEBUG=0`. Display-dependent tests used the owned Xvfb wrapper, not the inherited desktop.

- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --lib --locked --offline captured_choices -- --test-threads=1`: **6 passed** after correcting test-only key/type/lifetime mismatches found by the first compile.
- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --lib --locked --offline captured_ -- --test-threads=1`: initially **41 passed**. After adding the shared-path regressions, 46 passed and one fixture incorrectly inspected undo history before its deferred snapshot. Explicit edit-group snapshots, before publication and without sleeps, corrected the fixture; the isolated `pointer_region_controlled_combo` rerun passed. The final all-target suite below includes every corrected test.
- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --lib --locked --offline virtual_search -- --test-threads=1`: final **5 passed**. Earlier attempts exposed test-only import/padding/lifetime errors, incorrect raw-versus-keyed field IDs and a zero-width auto/percentage item root. Corrected fixture identity and fluid width without removing popup-painting, hit, accessibility or callback assertions. Final coverage includes list/grid/carousel legacy/captured popup painting beyond card bounds, pointer/keyboard/published accessibility selection, current captures, source indices, full-tree modal suppression, clipping/restoration and fractional live offsets against the cached page tree.
- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,470 passed, 41 ignored** (1,019 library tests plus 451 binary/integration/example tests). This is 29 additional passing tests relative to 0.48.0.
- `env ... cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`: **passed** after simplifying a new equivalent boolean clip predicate flagged by the first run; no lint suppression.
- `env ... cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **322 passed**, including two compile-fail cases.
- `env ... cargo +stable build --locked --offline --example native_popup_clock`: **passed**. `env LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 tests/native/native_popup_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --wlr-randr /tmp/opencode/graphics-tools/usr/bin/wlr-randr`: **12 scenarios passed**, four edges at 1x/1.25x/2x, verifying native role/grab, bounds, ticking/calendar pixels, dismissal and reopen. This shared-popup regression does not directly exercise every new captured control through OS input.
- Targeted `rustfmt --edition 2024 --config skip_children=true` checks on changed sources, `cargo +stable fmt -p rutter -- --check`, and `git diff --check`: **passed**. Reviewed relevant source/config/test diffs and Git status. Workspace/vendor formatting is not rerun; existing unrelated vendor limits remain documented in prior entries.

**Design / limits:** No spacing redesign or change to legacy dimensions. Geometry/raster comparisons cover 320/800 logical widths, short viewports, light/dark, LTR/RTL, 1x/1.5x/2x, long localized text, focused/disabled/error states, open/informational/empty-result popups and live scroll clipping. Tab tests use nodes actually published by AccessKit, not invented request targets. Tests verify native callback snapshots, ownership release, current context after dirty rebuilds, controlled caret/selection/history, optional informational suggestions, and same-batch accessibility disable/removal/error handling. This is structured automated coverage, not an exhaustive state cross-product or manual screen-reader acceptance. Manual visual, real screen-reader, hardware GPU and non-Linux checks were not performed because those environments were unavailable. Ignored native/platform tests remain ignored. Extra reconstructed virtual-item layout work is unbenchmarked; broader nested virtual/custom overlay combinations are not claimed as exhaustively covered.

**Compatibility / remaining scope:** Existing public fields, constructor signatures and legacy configuration traits remain unchanged; exhaustive `Widget` matches must add the six new variants. `SearchSuggestionsWith` is cloneable, not Copy; original `SearchSuggestions` stays Copy. The original ComboBox configuration already contained an owned error string and remains Clone, not Copy. Captures still require owned `Send + Sync + 'static` context; application updates must validate identity/epoch/generation and avoid ownership cycles. Collection/carousel selection, table policies, calendar/date/time/color composition and pointer/drag callbacks remain future increments; this work only supports the migrated controls nested inside those collections. No new dependencies, stored-data migration, version bump, lockfile change or generated-source change. Version remains 0.48.0. The user's `.gitignore` is untouched; no staging, commit, tag or push.

## [2026-11-02T19:23:27-03:00] - Extend Captured Native Callbacks and Prepare Release - 0.48.0

**Context:** Extend the preceding Counter/Select work to native TextInput, TextArea and Slider, then finish the requested version update and scoped commit.

**Challenge:** Preserve legacy literals, constructors, native editor state and ID families while dispatching the current published capture through editing, IME, pointer, keyboard and accessibility paths. Slider capture must not reuse stale callback or track geometry after rebuilding, scrolling or removing controls.

**Alternatives:** Replacing the existing function-pointer fields would break legacy direct construction. Reusing press-time slider geometry would miss layout/scroll changes; falling back to it when virtual-item geometry is absent would hide the regression rather than preserve live positioning.

**Decision:** Add `Widget::{TextInputWith, TextAreaWith, SliderWith}` and constructors `text_input_with`, `controlled_text_input_with`, `text_area_with`, `slider_with` and `try_slider_with`. Normalize runtime callback storage through `ChangeCallback` while leaving legacy function pointers allocation-free. Share measurement, painting, field annotations, password suppression, controlled synchronization, hit testing, ID families and accessibility with native legacy controls. Publish dirty views before IME commits and drag callback lookup, propagating publication errors. Track private slider generations, cancel invalid captures and derive live tracks from viewport geometry. Review found missing virtual-item geometry, a Select lookup traversal omission for `PointerRegion`, and fully clipped sliders inside partly visible items; fix each with regressions. Virtual list/grid/carousel geometry uses keyed item-local layouts and current collection offsets; require slider/clip intersection but retain the full frame for partially clipped value normalization. Simplify the existing password/missing-source drag guard without changing its truth table to satisfy strict Clippy. Prepare 0.48.0 following the project's pre-1.0 minor-release precedent for exhaustive-enum source breaks; regenerate the root lockfile version through Cargo metadata.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, `src/widget/{change_callback.rs,counter.rs,mod.rs,id/structure.rs}`, `src/lib.rs`, `src/engine/{mod.rs,runner.rs,scroll_runtime.rs,runner/pointer_region.rs,runner/counter.rs}`, new runner regressions in `runner/{captured_native_tests.rs,captured_virtual_slider_tests.rs,counter/captured_tests.rs}`, `src/layout{.rs,/field.rs}`, `src/render/{mod.rs,hit_test.rs,captured_native_tests.rs,select_overlay/collector.rs}`, `src/accessibility/mod.rs`, `src/widgets/table_of_contents.rs`, `tests/unit/controlled_text_input_engine_unit_tests.rs`, and this log. Earlier Counter/Select changes are included and preserved.

**Validation:** Heavy commands ran sequentially with stable Rust 1.95, one Cargo build job, locked/offline resolution and isolated owned displays, never the user's desktop. Cargo tests used `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`; Clippy/build used `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0`.

- `rustfmt +stable --edition 2024` on affected Rust sources and `cargo +stable fmt -p rutter -- --check`: passed. `git diff --check`: passed. Workspace-wide vendor formatting is not repeated; the preceding entry records unrelated vendor formatting limitations.
- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --lib --locked --offline captured_native -- --test-threads=1`: initially 13 passed. The first test-only compile exposed an old direct-call assumption in `echo_lifecycle_edit`; cloning the normalized callback and invoking `.call` fixed it.
- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --lib --locked --offline captured_ -- --test-threads=1`: 22 passed after the initial review fixes, then **23 passed** with the full-clipping regression. Coverage includes retained snapshots/release, native editing/selection/paste/history/Enter, controlled echo/caret/undo, password synchronization, IME freshness/disable/removal before redraw, slider pointer/keyboard/accessibility dispatch, legacy/captured transitions, generation cancellation, list/grid/carousel live widths and offsets, partial/full clipping, lookup wrappers/AUTO_ID, finite-range validation, and native geometry/raster parity.
- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --locked --offline --all-targets --all-features -- --test-threads=2`: initially 1,440 passed/41 ignored; rerun after the final clipping fix: **1,441 passed, 41 ignored** (990 library tests plus 451 binary/integration/example tests).
- `env ... cargo +stable clippy --locked --offline --all-targets --all-features -- -D warnings`: first failed on the previously documented `nonminimal_bool` in the password drag guard; after the equivalent simplification, passed, including a final run after the clipping fix. No warning suppression.
- `env ... cargo +stable test --locked --offline --all-features --doc -- --test-threads=2`: **322 passed**, including two compile-fail cases.
- `python3 /tmp/opencode/with_xvfb.py env ... cargo +stable test --lib --locked --offline --all-features selected_text -- --test-threads=1`: **5 passed**, including password/removed-source drag suppression after the boolean rewrite.
- `env ... cargo +stable build --locked --offline --example native_popup_clock`: passed. `env LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 tests/native/native_popup_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --wlr-randr /tmp/opencode/graphics-tools/usr/bin/wlr-randr`: **12 scenarios passed**, four edges at 1x/1.25x/2x, checking native role/grab, bounds, ticking, calendar pixel changes, dismissal and reopen. This smoke preceded the last slider-only clipping fix; the subsequent all-target suite covers that fix.
- `cargo +stable metadata --locked --offline --no-deps --format-version 1`: confirmed root 0.48.0. Manifest/lock diff changes only the root version; no dependency changes. Reviewed Git status, relevant diffs and recent commits.

**Design / limits:** No visual redesign or spacing-token change. New field tests compare legacy/captured IDs, layout and software rasters at 320/800 logical widths, 96/240 heights, light/dark themes, LTR/RTL, 1x/1.5x/2x, disabled/focused controls and long localized labels/errors. Open-popover lookups and native popup smoke are covered separately; this is not an exhaustive cross-product of every state. No manual display review, real screen-reader, hardware GPU or non-Linux acceptance was performed because those environments are not available in this validation setup. Ignored platform/native tests remain ignored; the minimized-surface hardware/Quasar acceptance from 0.47.2 is not rerun or claimed. The extra visible virtual-item layout work is not benchmarked; weighted/RTL virtual slider drag is not separately exercised beyond existing carousel geometry coverage.

**Compatibility:** Legacy public fields and constructor signatures remain intact. Downstream exhaustive `Widget` matches must add `SelectWith`, `TextInputWith`, `TextAreaWith` and `SliderWith`; `CounterConfig` matches must add `IntegerWith`/`FloatWith`, and its captured trait objects no longer imply `UnwindSafe`/`RefUnwindSafe`. Captures require `Send + Sync + 'static`, not `Copy`/`Clone`. New capture-preserving lookups supplement the unchanged function-pointer-only APIs. Native publication refresh does not authorize stale application messages; validate identity/epoch/generation in application updates and avoid ownership cycles. No new dependencies, stored-data migrations or generated-source changes. Version and root lockfile metadata change to 0.48.0; the user's `.gitignore` remains untouched and excluded from staging. No tag or push.

## [2026-11-02T14:11:05-03:00] - Document Callback Freshness and Verify Capture Release - Unreleased

**Context:** The user emphasized that Arc ownership neither refreshes context nor rejects obsolete native Counter/Select events.

**Challenge:** Separate framework lifetime/dispatch guarantees from the consuming application's draft-epoch and editor-lifecycle authorization without implying that a shared closure remains current.

**Decision:** Document immutable identity/generation snapshots and update-boundary validation on ChangeCallback. State explicitly that old callback clones and already-emitted messages retain old context, and warn against ownership cycles. Add a pure ownership regression for native captured Counter/Select: dropping the widget preserves a retained callback's context, and dropping the last callback releases that context. Existing native runtime regressions already verify dirty-view hold metadata refresh and cancellation after disable/removal/mode changes. Quasar's separate 17.21 integration validates draft epochs plus an editor generation retired on navigation, Settings close/reopen and instance reconfiguration; Rutter alone does not perform those domain checks.

**Files Changed:** `src/widget/change_callback.rs`, `src/engine/runner/counter/captured_tests.rs`, and this log, in addition to the preceding native API entry.

**Validation:** Targeted stable rustfmt passed. `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --lib --locked --offline captured_callback_ownership -- --test-threads=1` passed (1 pure test); the first test-only compile attempt incorrectly tried to clone Widget and was corrected to clone the native callback. `cargo +stable fmt -p rutter -- --check` and `git diff --check` passed. The preceding entry records the actual broader API/runtime validation, not a rerun after this documentation/ownership-test addition. Quasar's final integration passed its workspace tests (380 adapter tests), strict workspace Clippy and build, plus an isolated graphical Counter/Select save/repeat/restart probe; see its log for commands. All heavy operations were sequential. No new dependency/version/lockfile/generated-source changes, commits/staging/push, user-session operations or FRAYM changes. Existing .gitignore changes were preserved. The existing strict-Clippy/vendor-formatting limitations from the preceding entry remain.

## [2026-11-02T13:19:01-03:00] - Capture Per-Instance Native Counter and Select Callbacks - Unreleased

**Context:** Add native callbacks that retain immutable application source identity and draft epoch for Quasar's per-instance Apps messages, in the explicitly authorized Rutter repository at base `3a83112b8ba11b68a6e5c96b5aa4c1a140ecf800`.

**Challenge:** Existing public Counter parameters and Select literals store function pointers. Captured context must survive runtime-cache cloning and reach pointer, keyboard, accessibility and hold-repeat dispatch without stale scheduled callbacks or global state.

**Alternatives:** Replacing the existing public callback fields would simplify matches but break existing struct/enum literals. Additive native callback forms preserve those fields and constructors at the cost of extending the public enums.

**Decision:** Add `Widget::counter_with`, `try_counter_with`, `select_with` and `try_select_with`, accepting `impl Fn(N/usize) -> Msg + Send + Sync + 'static`. Share owned closures through `ChangeCallback`'s `Arc`; retain function pointers without allocation or new lifetime bounds in legacy paths. Counter uses the same `Widget::Counter` with new `CounterConfig::{IntegerWith, FloatWith}` parameter variants; `Widget::SelectWith` shares the existing native layout, rendering, overlay, identity, state and runtime dispatch. Hold repeat re-reads dirty/current published metadata and compares numeric mode/generation, never retaining a stale closure in scheduled work. Disabling/removal and numeric-mode round trips still retire a hold. Add a capture-preserving `render::hit_test::find_select_callback_with`; document the original function-pointer-only lookup's limits. `Send + Sync` callback bounds preserve Counter configuration auto traits. No globals or custom-widget substitutes.

**Files Changed:** `src/widget/{change_callback.rs,counter.rs,mod.rs,id/structure.rs}`, `src/lib.rs`, `src/engine/{mod.rs,runner.rs,runner/counter.rs,runner/counter/captured_tests.rs}`, `src/layout.rs`, `src/layout/field.rs`, `src/render/{mod.rs,hit_test.rs,select_overlay/collector.rs}`, `src/accessibility/mod.rs`, `src/widgets/table_of_contents.rs`, and this log.

**Validation:** All resource-intensive commands ran sequentially with one Cargo build job, stable Rust 1.95.0, locked/offline resolution, and artifacts in `/home/p_daniel/Labs/Isolated_Environment/rustLang@Projects/rutter/target`. Display-dependent tests used the existing isolated Xvfb wrapper, not the user's desktop session.

- `rustfmt +stable --edition 2024` on the affected Rust files: passed. `cargo +stable fmt -p rutter -- --check`: passed. `cargo +stable fmt --all -- --check`: failed on existing vendored Winit formatting and nightly-only vendor formatter options; no vendor files were edited.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo +stable test --locked --offline --lib captured_ -- --test-threads=1`: five initial captured regressions passed. Dependency compilation first hit 120-second and 600-second command timeouts (no compiler/build processes remained before retry); a subsequent attempt found an overly restrictive legacy callback lifetime conversion, corrected by retaining the function-pointer representation. Later final-source focused/broad runs below include the additional sixth regression and final callback bounds.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo +stable test --locked --offline --lib engine::runner::counter -- --test-threads=1`: **22 passed**. Six new tests cover non-Copy owned context, distinct integer/float controls and two Selects, real runner pointer events, keyboard/accessibility dispatch, current epoch on hold before redraw, retained old callback snapshots, invalid construction, legacy lookup, and hold cancellation after disable/removal/numeric-mode round trips.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo +stable test --locked --offline --all-features --lib -- --test-threads=1`: **973 passed, 41 ignored**.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo +stable test --locked --offline --test counter_widget_tests --test widget_phase3_tests -- --test-threads=1`: **7 + 54 passed**, including unchanged legacy constructors, literals, callbacks and layout behavior.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable clippy --locked --offline --all-features --lib --tests -- -D warnings`: failed solely on preexisting `clippy::nonminimal_bool` at `src/engine/runner/pointer_region.rs:175`. The same command without `-- -D warnings` completed with that single warning (duplicated for lib tests); no new-code warnings or lint suppressions.
- `env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo +stable test --locked --offline --all-features --doc -- --test-threads=1`: **322 passed**, including two compile-fail tests and the new captured-constructor examples.
- Reviewed the final tracked diff and new source files; `git diff --check` and final `git status --short` checked separately at completion.

**Compatibility / limits:** No existing public struct fields or constructor signatures changed. Adding `Widget::SelectWith` and `CounterConfig::{IntegerWith, FloatWith}` requires downstream exhaustive matches to cover the new variants. Captures are owned snapshots and must satisfy `Send + Sync + 'static`; no `Copy`/`Clone` bound is imposed on the closure. No new dependencies, version bump, Cargo.lock or generated-source changes. The user's preexisting `.gitignore` is preserved; this already-tracked log is updated. No commit/stage/push, Quasar edits/build, FRAYM edits/build, user-session exercise, exhaustive all-target test run, ignored native/hardware test, or non-Linux validation was performed.

## [2026-11-01T20:30:25-03:00] - Release Minimized Wayland Presentation Fix - 0.47.2

**Context:** The user requested a version update and commit for the second issue's runtime fix, explicitly waiving test reruns only for this commit preparation.

**Challenge:** Release the scoped OpenGL/Wayland fix without implying completed Quasar/hardware acceptance, while preserving the user's unrelated `.gitignore` change.

**Decision:** Bump 0.47.1 to 0.47.2 as a compatible patch, synchronize the README and Cargo-generated root lockfile version, and include only the presentation correction, regression coverage and documentation. Preserve prior release notes, implementation evidence and remaining acceptance limits. The Git-ignored local issue remains open for broader integration/hardware acceptance and is not force-added to Git.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, `src/engine/gpu/gl.rs`, `src/engine/multi_runner.rs`, `src/engine/multi_runner/minimized_integration.rs`, `tests/unit/gl_backend_unit_tests.rs`, `tests/native/{minimized_surface_smoke.py,test_minimized_surface_smoke.py,MINIMIZED_SURFACE.md}` and this log.

**Validation:** Reviewed Git status, relevant diffs and recent commit style. Cargo metadata with `--offline --filter-platform x86_64-unknown-linux-gnu --format-version 1` succeeded, as did the subsequent `--locked` check; verified `rutter` 0.47.2 and confirmed only the root version changes in `Cargo.lock`. `cargo fmt --all -- --check` and `git diff --check` passed. Tests, doctests, native smoke, builds and Clippy are intentionally not rerun during this preparation. The implementation entry below records prior actual validation: 1,418 tests passed (41 ignored), 320 doctests, 14 targeted GL tests, six driver tests, all-target/all-feature Clippy, a passing three-cycle native minimized-surface regression, a failing old-policy control and 12 passing popup scenarios. Those are historical implementation runs, not fresh runs of version 0.47.2.

**Commit checks:** `git diff --cached --check` passed. Reviewed all eleven explicitly staged files, including the full native fixture/driver diff; the only unstaged path is the user's pre-existing `.gitignore` modification.

**Compatibility:** No new dependencies, public API changes, stored-data migrations or generated source. The lockfile changes only Cargo-generated root version metadata. Wayland OpenGL explicitly rejects failure to configure interval zero; other window systems retain the previous best-effort policy. The test exemption applies only to this commit preparation. No tag or push is requested.

## [2026-11-01T20:19:07-03:00] - Keep Minimized Wayland GL Surfaces off Blocking Swap Pacing - Unreleased

**Context:** Address the second local issue, `issues/RUTTER_WAYLAND_MINIMIZED_SURFACE_BLOCKS_SHARED_EVENT_LOOP.md`, independently of the previously committed font initialization fix.

**Challenge:** OpenGL requested `SwapInterval::Wait(1)` on all window systems and synchronously swapped on the shared UI thread. Glutin 0.32.3 explicitly warns that this can wait until a hidden Wayland window becomes visible again. Wayland cannot reliably expose minimized state through winit visibility/occlusion queries; focus loss is not minimization. A cooperative event-loop deadline cannot interrupt the blocked native call.

**Alternatives:** A visibility/focus guard would miss compositor-side minimization and reject legitimate unfocused rendering. Interval zero alone would omit compositor pacing, while frame notification alone would retain a hide-between-callback-and-swap race. A presentation-thread redesign would add context/lifetime ownership complexity where winit already provides per-surface asynchronous callback pacing.

**Decision:** Select `SwapInterval::DontWait` using the actual Wayland raw window handle and require successful configuration. Notify winit immediately before every OpenGL buffer swap, including initial clear frames and native popup submissions. Its existing per-surface pending callback gate retains/coalesces redraw requests while allowing visible sibling events to proceed. Keep other window systems' existing best-effort wait-one policy. Do not change shared-model publication, native roles, focus/grab authorization, hidden-window ownership, CPU/Vulkan policy or the vendored event loop. Drivers may still override swap control or block for other resources; this is not a universal nonblocking graphics guarantee.

**Files Changed:** `src/engine/gpu/gl.rs`, `tests/unit/gl_backend_unit_tests.rs`, `src/engine/multi_runner.rs`, new `src/engine/multi_runner/minimized_integration.rs`, new `tests/native/{minimized_surface_smoke.py,test_minimized_surface_smoke.py,MINIMIZED_SURFACE.md}`, the Git-ignored local issue report and this log.

**Native regression:** The standalone driver invokes an already-built Rutter library test, not Cargo. One real OpenGL `MultiWindowRunner` owns Settings and an interactive layer panel. An authenticated private Xvfb/FRAYM session confirms actual minimized state, checks nine publications and nine native panel activations across three minimize/restore cycles, observes changing panel pixels while Settings remains minimized, and verifies the same Settings ID, latest-model heading and continued draft edits after restore. Command ACKs follow real Settings-first/panel redraw calls with positive sizes and no fatal error, rather than acknowledging redraw receipt. Explicit redraw injection deliberately stresses EGL even when compositor callbacks are withheld; input remains native XTEST. Protocol checks require both native roles and frame callbacks before each surface's first buffer attachment. A separate supervisor enforces a 150-second deadline and kills only the owned worker/compositor/client process group; each command also has an eight-second bound.

**Validation:** All resource-intensive operations ran sequentially; the previous commit's one-time test exemption is not reused.

- `rustfmt --edition 2024 src/engine/gpu/gl.rs tests/unit/gl_backend_unit_tests.rs src/engine/multi_runner/minimized_integration.rs`, `cargo fmt --all -- --check` and `git diff --check`: passed.
- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib gl::tests -- --test-threads=1`: **14 passed**, including Wayland interval selection/failure and preserved X11 best-effort policy; repeated on final source.
- `python3 -m unittest discover -s tests/native -p 'test_minimized_surface_smoke.py' -v`: **6 passed**, including watchdog ownership/cleanup, exact completion markers, compositor state, protocol callback order and private environment contracts.
- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib --no-run`, followed by `LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 tests/native/minimized_surface_smoke.py --fraym /home/p_daniel/Labs/Isolated_Environment/rustLang@Projects/fraym_compositor/target/debug/fraym --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --test-binary target/debug/deps/rutter-d22f2df5b28edef4 --keep`: native runs passed, including final-source run at `/tmp/opencode/rutter-minimized-0nidfao4` (three cycles). Earlier corrected-policy runs: `/tmp/opencode/rutter-minimized-onhhfi83`, `/tmp/opencode/rutter-minimized-03nbrcpz`. The final targeted Cargo run rebuilt that executable after the lint correction.
- **Negative control:** Temporarily reinstated wait-one swap and omitted pre-present notification in the new implementation, rebuilt the same fixture, and ran the same driver. It failed with `Timed out: completed redraw after publish 1` after compositor-confirmed Settings minimization, before any first-cycle success; artifacts `/tmp/opencode/rutter-minimized-q5nhqlrd`. Restored the correction immediately, rebuilt and reran successfully. This is a behavioral old-policy control, not a build of an independently audited old commit.
- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,418 passed, 41 ignored**, including the new native fixture ignored by default.
- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings`: passed after replacing the test fixture's modulo parity expression with `is_multiple_of(2)`; initial run rejected only that expression. Final native/targeted tests cover the lint correction.
- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=2`: **320 passed**, including two compile-fail cases.
- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --example native_popup_clock`, then `LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 tests/native/native_popup_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --wlr-randr /tmp/opencode/graphics-tools/usr/bin/wlr-randr --edges top bottom left right --scales 1.0 1.25 2.0 --keep`: **12 scenarios passed**, covering native role/grab, bounds, ticking, calendar pixels, Escape/outside/Close and reopen. Artifacts `/tmp/opencode/rutter-popup-4mkjw5o8`.

**Evidence / limits:** Rutter was rebuilt from base `642df35` plus this working-tree fix. Final default-feature native fixture SHA-256: `ea3bbc922eb10be30143e7f85d4afd9d75934f9da1ecdbdd7aea669bdcff9a17`; existing FRAYM binary SHA-256: `1f3286bd432de1cde3173e8756ff8a5ac695394375d2ffeba4986a87e7b7f281`. FRAYM itself was not rebuilt or proven equal to its current source. No new Quasar-pinned build, Apps-enabled/disabled Quasar acceptance, unrelated terminal-minimization/input control, minimize-time delayed popup authorization recovery, ordinary hide/show/occlusion matrix, CPU/Vulkan minimization, hardware GPU, non-Linux or manual visual acceptance was performed. The scoped fixture tests Linux software EGL at 1x/default theme; popup smoke additionally samples 1.25x/2x. Its test-only page owns 24px inset/16px gaps and a labeled 72px field allocation; the 64px full-width panel target is intentional. Responsive/error/theme/accessibility redesign is outside this backend-only production change. Keep the local issue open for the remaining integration/hardware acceptance, not `[DONE]`; do not publish private Xauthority files in retained artifacts.

**Compatibility:** Public APIs and serialized state unchanged; Wayland OpenGL now fails explicitly if interval zero cannot be configured. No dependencies, features, version, lockfile, generated source, installed binaries, staging or commits changed. The user's pre-existing `.gitignore` modification remains untouched.

## [2026-11-01T19:41:46-03:00] - Release Font Initialization Fix - 0.47.1

**Context:** The user requested a version update and commit for the font-cache correction, explicitly waiving test reruns only for this commit preparation.

**Challenge:** Release the compatible constructor optimization without implying that native presentation latency or the separate minimized-Wayland issue is resolved, and preserve the user's unrelated `.gitignore` change.

**Decision:** Bump 0.47.0 to 0.47.1 as a backward-compatible patch. Synchronize the manifest and README, regenerate the root lockfile version with Cargo metadata, and commit only the font/layout correction, regression tests, profiling probes and release documentation. Preserve the prior release notes and the implementation entry's measured results and limitations. The local issue remains open for native presentation-performance acceptance; the Git-ignored `issues/` directory is not added to the commit.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, `src/layout.rs`, `src/render/{mod,image_cache,font_resource_tests,image_cache_profile}.rs`, `tests/render_security_integration_tests.rs` and this log.

**Validation:** Inspected Git status, implementation/release diffs, new test/profiling files and recent commit style. `cargo metadata --offline --filter-platform x86_64-unknown-linux-gnu --format-version 1` succeeded; verified root package `rutter` 0.47.1 and confirmed the lockfile changes only its root version. `cargo fmt --all -- --check` and `git diff --check` passed. Tests, doctests, native smoke, benchmarks, builds and Clippy are intentionally not repeated during this preparation. Historical implementation validation below passed 1,415 tests (40 ignored), 320 doctests, all-target/all-feature Clippy and 12 native popup scenarios, with comparable release constructor measurements; these are not new runs of version 0.47.1. Inspect staged whitespace and locked metadata before committing.

**Commit checks:** Locked/offline Linux-filtered Cargo metadata and `git diff --cached --check` passed. Reviewed all ten explicitly staged paths and the staged release/profiling documentation. Only the pre-existing `.gitignore` modification remains unstaged.

**Compatibility:** No public signature, native-role/focus/grab policy, configuration, feature default or stored-data migration changes. No new dependencies or generated source. The lockfile update is Cargo-generated version metadata only. This test exemption does not apply to future work. No tag or push is requested.

## [2026-11-01T18:57:33-03:00] - Remove Redundant Surface Cache Font Initialization - Unreleased

**Context:** Address the first of the two new local issues, `issues/RUTTER_POPUP_FONT_INITIALIZATION_PERFORMANCE.md`, independently of the minimized-Wayland event-loop issue.

**Challenge:** Every surface cache constructed a second Cosmic Text font system solely to pass through recursive drawing into layout functions that ignored it. The real engine font system is already mutably borrowed during drawing; replacing the dummy with a nested borrow would be unsafe. Constructor savings must not be reported as native popup presentation latency.

**Alternatives:** Reusing the shared engine font handle would preserve unnecessary traversal plumbing and invite nested-borrow failures. Lazy dummy initialization would only defer the same work for virtual content. Neither is necessary because the internal layout implementation does not use Cosmic Text.

**Decision:** Extract crate-private font-independent tree construction and renderer-based measurement, keep the public layout signatures as compatibility wrappers, remove the cache's unused font system and all render-traversal forwarding. Preserve each cache's independent Skia rich-text renderer, frame-local combo exposure, image budgets and teardown. Keep the separate hit-testing font-construction opportunity outside this issue's scope. No widget composition, spacing, native roles, focus/grab policy, graphics backend or real text-input font system changes.

**Files Changed:** `src/layout.rs`, `src/render/{mod,image_cache}.rs`, new `src/render/{font_resource_tests,image_cache_profile}.rs`, `tests/render_security_integration_tests.rs`, the local issue report and this log. The issue directory is Git-ignored; its local status update is not a tracked change.

**Validation:** All resource-intensive commands ran sequentially. `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib font_resource_tests -- --test-threads=1` passed both new regressions. Public wrappers and internal paths have equal geometry in LTR/RTL at 320/800px while the real font system is mutably borrowed. A 24-case raster sample covers lists/grids, plain/rich/fallback-script text and an input, 320/800px, 120/300px viewports, both themes/directions and 1/1.5/2x; cached, uncached, repeated, cleared and independent-cache teardown draws have identical pixels. Expanded the existing virtual-input-state isolation test to grids as well as lists. The initial exhaustive raster matrix exceeded 180 seconds and was replaced with representative combinations and a retained measurement renderer; the final test passed in about 26 seconds.

- `python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=2`: **1,415 passed, 40 ignored** on an owned Xvfb display. An earlier single-test-thread run hit the 600-second tool limit after the library passed; the complete retry above succeeded.
- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings`: passed.
- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=2`: **320 passed**, including two compile-fail cases.
- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --example native_popup_clock`: passed.
- `LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 tests/native/native_popup_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --wlr-randr /tmp/opencode/graphics-tools/usr/bin/wlr-randr --edges top bottom left right --scales 1.0 1.25 2.0 --keep`: **12 scenarios passed**, three actual opens each, checking native roles/grabs, bounds, ticking and calendar pixels, input, Escape/outside/Close dismissal and reopens. Artifacts: `/tmp/opencode/rutter-popup-0e4gescl`. The first harness launch lacked the local shared-library path and failed before compositor startup; rerunning with the required path succeeded.
- `cargo fmt --all -- --check` and `git diff --check`: passed; reviewed the implementation diff and Git status. The user's `.gitignore` modification remains untouched.

**Constructor measurements:** Added ignored, non-gating probes using `Instant`/`black_box`, construction-only timing (drop excluded), three untimed warmups and 32 measured warm samples with min/median/p95/max. Before: audited `4fd65d6` implementation plus the profiling module only. After: this working-tree fix. Both use the same unoptimized Cargo test profile, `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0`, Linux x86_64, Intel i5-4590, rustc `1.97.0-nightly (20de910db 2026-05-02)`, the same installed fonts and no concurrent agent build/test. These are exploratory debug-profile measurements on a live machine, not release acceptance or timing assertions. Three fresh-process cache runs per revision, each containing 32 warm samples:

| Cache construction | First sample (ms) | Warm min / median / p95 / max (ms) |
| --- | ---: | --- |
| Before run 1 | 1950.643 | 59.627 / 62.405 / 63.474 / 63.718 |
| Before run 2 | 67.010 | 59.698 / 62.225 / 64.788 / 67.297 |
| Before run 3 | 65.431 | 60.281 / 62.351 / 64.508 / 64.586 |
| After run 1 | 16.243 | 8.130 / 9.188 / 10.042 / 10.664 |
| After run 2 | 10.661 | 8.396 / 9.176 / 9.675 / 9.935 |
| After run 3 | 9.708 | 8.447 / 9.204 / 9.980 / 11.710 |

The first before sample is an outlier, not evidence of a guaranteed cold-start gain; fresh process does not mean cold OS/fontconfig caches. Separate component warm medians before/after remained approximately 53ms for `FontSystem`, 9ms for `RichTextRenderer`, and 0.0001ms for the empty image LRUs. A separate shared-font engine probe on owned Xvfb (one process per revision, 32 warm samples, shared font discovery excluded) measured first 65.047 → 12.045ms and warm min/median/p95/max 61.582/63.210/65.477/66.039 → 9.239/9.915/10.745/12.280ms. Engine construction includes clipboard setup but no native window, graphics initialization, layout, frame submission or compositor presentation.

Reproduce the cache probe with `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib image_cache_constructor_profile -- --ignored --nocapture --test-threads=1`, and the engine probe with the same arguments/filter `shared_font_surface_constructor_profile` under an owned clipboard/display. For comparable optimized measurements use `CARGO_BUILD_JOBS=1 CARGO_PROFILE_RELEASE_DEBUG=0 cargo test --release --locked --offline --lib <filter> -- --ignored --nocapture --test-threads=1` on both revisions. No new benchmark dependency is required.

**Release measurements (completed after increasing the build deadline):** The user clarified that the first Skia build normally takes 10–20 minutes on this machine and subsequent builds reuse its artifacts. The initial two 600-second deadlines were insufficient, not evidence of an unavailable environment. Retrying the release cache command with a 1,800-second tool deadline completed in 9m53s; subsequent identical runs finished build checking in under one second. The same probe was attached to the unchanged `4fd65d6` implementation in a disposable detached worktree at `/tmp/opencode/rutter-font-baseline`, using the main workspace's `CARGO_TARGET_DIR` to reuse Skia and dependency artifacts. Only the test-module inclusion was added there; no legacy constructor was simulated. That baseline build completed in 6m57s without recompiling Skia. The temporary inclusion was removed and the clean worktree removed afterward. The corrected implementation was sampled first, the audited baseline afterward; both used the same release flags/toolchain/fonts and 32 warm samples after three untimed warmups, three fresh cache processes per revision. OS/fontconfig caches were not flushed. Release distributions (ms):

| Cache construction | First sample | Warm min / median / p95 / max |
| --- | ---: | --- |
| Before run 1 | 21.107 | 18.197 / 19.436 / 21.705 / 22.401 |
| Before run 2 | 23.858 | 18.068 / 19.334 / 20.882 / 22.488 |
| Before run 3 | 21.104 | 17.862 / 19.252 / 19.981 / 20.356 |
| After run 1 | 16.629 | 7.543 / 8.415 / 9.683 / 10.663 |
| After run 2 | 10.974 | 8.472 / 9.827 / 11.827 / 13.099 |
| After run 3 | 10.223 | 7.460 / 8.325 / 9.249 / 9.795 |

Separate release component warm medians across the runs were 10.99–11.80ms before / 11.00–11.29ms after for `FontSystem`, 8.26–8.51ms before / 8.25–8.97ms after for `RichTextRenderer`, and approximately 20ns for empty LRUs in either revision. One release shared-font engine process per revision on owned Xvfb measured first 20.571 → 9.159ms and warm min/median/p95/max 18.748/20.563/22.031/23.120 → 7.923/8.705/9.271/9.458ms. These support removal of constructor overhead in optimized builds, not a guaranteed cold-start or native presentation speedup. The retained probes remain ignored and non-gating.

**Limitations / remaining acceptance:** Request-to-first-presented-content timing was not instrumented; the native smoke's submitted buffers and visible pixels do not provide compositor presentation-feedback latency. No new FRAYM, hardware-GPU, manual visual, screen-reader or non-Linux acceptance is claimed. Keep the local issue open as implementation complete / native presentation-performance acceptance pending rather than renaming it `[DONE]`. The minimized-Wayland issue remains untouched. No version, dependencies, lockfile or generated-source changes; no commit or staging was requested for this fix.

## [2026-10-30T01:16:52-03:00] - Prepare Activity and Overlay Release Commit - 0.47.0

**Context:** The user explicitly requested a version update and commit, with a one-time exemption from rerunning tests for this commit.

**Challenge:** Commit the completed activity model, optional Unix IPC, reusable presentation, producer/host examples and optional native overlay without including the user's unrelated `.gitignore` changes or misrepresenting earlier validation as a new run.

**Decision:** Advance 0.46.0 to 0.47.0 for additive public functionality, leaving default features and existing widget/native APIs intact. Update the authoritative manifest and README release status, preserve the previous release's compatibility notes as history, and regenerate root package metadata with Cargo rather than editing the generated lockfile manually. Keep same-UID IPC and Wayland/layer-shell v4/alpha-rendering requirements explicit. Commit only the reviewed implementation, documentation and regressions; do not create a tag or push.

**Files Changed:** `Cargo.toml`, Cargo-generated `Cargo.lock`, `README.md` and this log for release preparation; the reviewed `src/activity*`, `src/lib.rs`, activity host/client example directories, `docs/{ACTIVITIES,DYNAMIC_ISLAND}.md` and `tests/native/activity_overlay_smoke.py` are included in the feature commit.

**Validation:** Reviewed Git status, relevant diffs, recent commit style and authoritative version occurrences. `cargo metadata --offline --filter-platform x86_64-unknown-linux-gnu --format-version 1` succeeded and regenerated root version 0.47.0, preserving resolved dependency versions. Metadata output is retained at `/tmp/opencode/rutter-0.47.0-metadata.json`. Tests are intentionally not rerun for this commit, as explicitly requested. Earlier activity validation passed 1,404 tests (38 ignored); the subsequent example-local overlay validation passed 54 targeted tests, 320 doctests, all-target/all-feature Clippy, formatting, an ordinary-window smoke and 14 real owned-labwc/Xvfb native checks. These are historical results, not a fresh validation of version 0.47.0. Perform final whitespace/formatting, locked metadata and staged-diff inspection before committing.

**Compatibility:** No new breaking change or stored-data migration is introduced by this release. Optional Unix `serde`, `serde_json` and `libc` are the feature's new direct dependencies; their package versions already existed transitively in the lockfile. The lockfile adds root dependency edges and the root version only; no generated source changes. `.gitignore` remains excluded. The test exemption applies only to this requested commit preparation, not future changes.

**Release checks:** `cargo fmt --all -- --check`, `git diff --check`, `git diff --cached --check` and locked/offline Linux-filtered Cargo metadata all passed. Inspected the staged paths, statistics and implementation/release diffs; only `.gitignore` remains outside staging. No test, doctest, build or Clippy rerun was performed during commit preparation.

## [2026-10-30T01:04:47-03:00] - Optional Native Overlay for the Activity Host - Unreleased

**Context:** The user requested an optional native overlay while preserving the activity host's ordinary-window default.

**Challenge:** Share the authoritative registry/IPC lifecycle across both presentations while keeping actual capsule bounds, transparent painting, rounded native input, scrollable producer controls and bounded keyboard focus consistent.

**Alternatives:** Replacing the ordinary window would remove a useful compatible fallback. Copying/importing the large native demo would couple activity publication to its animation/hover model. OnDemand-only focus was implemented initially, but a real owned-labwc run delivered Escape to the underlying fixture after clicking the host; adopted the native demo's bounded user-expansion policy instead of accepting that failure or repeatedly grabbing focus.

**Decision:** Add strict `dynamic_island_host <private-directory> [--overlay]` parsing and construct fallible static configuration before binding IPC. Preserve the default 800×700 ordinary window. Overlay uses a transparent, undecorated, nonresizable top-centered 420×300 Wayland layer-shell Overlay surface without work-area reservation, initially Empty input and OnDemand keyboard policy. Keep all native policy example-local, reusing public surface/input APIs without modifying engine/vendor/widget/transport code. The optional overlay starts collapsed, remains actionable when no activity exists, and offers selection/theme/errors/controls/Close in expanded details.

Use actual logical metrics for compact/expanded capsule viewport caps of 240×76/404×284 within an 8px inset; these are control/viewport dimensions, not text-height or spacing guarantees. One rectangle drives absolute layout and rounded native input. The capsule owns 16px padding, related detail groups own 12px gaps, and the complete natural document (including long headers) scrolls inside the viewport. Preserve ordinary IDs and use a separate stable overlay scroll ID. Deduplicate region publication, republish after metrics/native creation, and cancel deferred work on close. User expansion requests Exclusive once with a 750ms grant deadline; grant cancels it, timeout/focus loss falls back to OnDemand with details still open, and collapse/Close restores OnDemand. Producer updates never expand, grab focus or restart the grant deadline. Close clears native input before surface closure; both modes retain explicit supervisor shutdown and registry cleanup, including startup failure.

**Files Changed:** `examples/apps/dynamic_island_host/{main.rs,app.rs}` and example-owned `app/options.rs`, `app/overlay.rs`, geometry/raster/lifecycle tests and `app/overlay/focus.rs` with focus regressions; `tests/native/activity_overlay_smoke.py`; `README.md`, `docs/{ACTIVITIES,DYNAMIC_ISLAND}.md` and this log. The larger app file retains its cohesive host integration and preexisting owner-local tests; native CLI, geometry and focus policies are separate modules rather than growing the core view with platform logic.

**Validation:** Loaded widget-design, reviewed host/native APIs, code/configuration and existing changes, and ran every resource-intensive task sequentially:

```sh
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo build --locked --offline --features activity-ipc --example dynamic_island_host --example dynamic_island_client --example dynamic_island_probe
LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 -B tests/native/activity_overlay_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --keep
python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/activity_smoke.py
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --example dynamic_island_host -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --example dynamic_island_client -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --lib activity:: -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --bin rutter widget_examples::tests:: -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
cargo fmt --all -- --check
git diff --check
```

Final targeted Rust result: **54 passed** (14 host, 4 client, 33 activity model/IPC/view, 3 example-structure checks), plus **320 doctests**; all-target/all-feature Clippy, formatting and whitespace checks passed. Host tests cover strict CLI/config and unsupported protocol-version validation, actual layout/input agreement at 320/800px, short 120px hosts, both themes, long multilingual summaries/errors, compact/expanded state, 1x/1.5x/2x raster clipping and scroll-adjusted control hits, one-shot input publication/recreation, empty-host controls, surface-local Escape, deadline/grant/loss/fallback and producer updates that do not regrab focus. Real client/server reducer lifecycle/stale-action tests run in both presentations. Existing activity-view accessibility checks were retained; external example tests verify collapsed subtree removal and labels, not a newly exposed accessibility-tree API.

The owned-compositor smoke passed **14 checks** on nested labwc/Xvfb at 1100×800, 1x, light theme and short transfer text: actual layer role/configure/alpha composition, exact baseline pixels outside the capsule, rounded margin/corner click-through and interior consumption, native region expansion/collapse, real Escape/focus restoration, native wheel access to Pause/Resume with action-ID roundtrips, visible owner cleanup after disconnect, Close-host normal exit/peer EOF/socket removal/native-role destruction, and fresh endpoint reuse. It also starts the overlay on its owned X11 display without Wayland and verifies explicit rejection and endpoint cleanup. Evidence and compositor captures are retained under `/tmp/opencode/rutter-activity-0pild_tr`. The separate ordinary-window executable smoke again passed completed download, unknown-total upload, media publication, WM_DELETE_WINDOW exit and socket cleanup.

Early native attempts exposed the OnDemand focus issue and two harness assumptions. Fixed the host focus policy and kept Escape mandatory. Exact disconnect pixels originally compared unfocused baseline styling with widget-focused post-interaction styling; equivalent empty-host expand/collapse baselines now preserve the exact equality check (zero sampled pixel differences), rather than weakening cleanup acceptance. Shutdown may have one framed timeout error buffered before EOF after keepalives stop; the harness validates that bounded known terminal frame and still requires EOF, successful exit and socket removal. No production logging/test hooks were added.

**Limitations and compatibility:** The overlay requires Wayland/layer-shell v4 and alpha rendering; X11 fails explicitly without fallback. Missing-protocol/older-compositor behavior uses the existing fallible native path and config tests, but no missing-protocol compositor was launched. No hover or motion animation, output-selection flag, new FRAYM run, manual visual acceptance, live screen reader or non-Linux compile/runtime validation. Native scale/theme coverage above is limited; software geometry/raster coverage is not compositor acceptance. The complete all-target test suite was not rerun for this example-local integration (it passed in the preceding activity task); targeted suites, all-target Clippy and real native/ordinary smokes were run instead, without claiming equivalent coverage. No configured Python formatter/linter was found; the stdlib driver was validated by real execution. No new dependencies, core public API changes, migration, version bump, lockfile or generated-source changes in this task. Existing uncommitted activity work and the user's `.gitignore` edit were preserved. Nothing staged or committed.

**Final rerun:** The final native driver, including its corrected report limitation about missing-protocol compositors, again passed all 14 checks. Final evidence: `/tmp/opencode/rutter-activity-v3rstk7y`. Formatting/whitespace checks and final Git status inspection passed afterward; no staging or commits.

## [2026-10-29T17:34:29-03:00] - Owned Activities and Optional Dynamic Island IPC - Unreleased

**Context:** Request 64.11 needs transfer and media activities published in-process or by external producers, with semantic controls routed back to the producer.

**Challenge:** Keep the visual widget independent of transport and producer execution while bounding resources, preserving ownership, and reconciling GUI acceptance, cancellation, disconnection and shutdown across cloneable UI state.

**Alternatives:** Embedding sockets, worker lifetimes and producer callbacks in `DynamicIsland` would couple presentation to I/O and make state cloning unsafe. A separate registry with an optional transport keeps existing passive/interactive policies intact and supports in-process producers without enabling IPC.

**Decision:** Add validated owned `Transfer`/`Media` snapshots, opaque process-wide non-reused IDs, explicit registration/replacement/removal/selection, deterministic selection fallback, hard quotas and latest-snapshot action validation. Keep producer execution external. Add opt-in Unix `activity-ipc` with version-1 length-prefixed JSON, bounded frames/connections/action queues, deadlines, private same-UID filesystem endpoints and connection-owned handles. GUI ingress is bounded and FIFO; acceptance tickets are idempotent and expired/disconnected requests cannot later create resources. Retry disconnect cleanup under saturation and require hosts to apply explicit shutdown cleanup to the authoritative registry. Accepted actions survive snapshot/kind replacements FIFO; removal/disconnect discards pending actions, without execution acknowledgement or durable delivery guarantees. Trim excess retained text capacity after validation. Keep the supervisor outside UI-state clones.

Add reusable plain-text summary/details views and ordinary-window host/client apps. The host renders a real interactive capsule, activity-specific accessible selectors, wrapped controls, visible delivery errors and scrollable natural-height content. The header controls expansion; collapsed details disappear from hit testing and accessibility. The parent owns 24px page inset/section separation, details own 12px group gaps, and action rows own 8px gaps on both axes; control/progress dimensions are not spacing tokens. Producers simulate download/upload/media and consume typed actions; no network transfers or audio playback occur. The full activity guide is included in Rust module documentation so its Rust snippets are doctested.

**Files Changed:** `src/activity.rs` and `src/activity/{model,registry,tests,view,ipc}.rs` with owned submodules/tests; `src/lib.rs`; `examples/apps/dynamic_island_host/` and `dynamic_island_client/`; `Cargo.toml` and `Cargo.lock`; `README.md`, `docs/{ACTIVITIES,DYNAMIC_ISLAND}.md` and this log.

**Validation:** Loaded widget-design, inspected current code/configuration/diffs, performed sequential implementation/review tasks and targeted regression runs, then ran the following sequentially:

```sh
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --no-default-features --lib activity:: -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --no-default-features --doc activity -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo build --locked --offline --features activity-ipc --example dynamic_island_host --example dynamic_island_client
python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/activity_smoke.py
cargo fmt --all -- --check
git diff --check
cargo metadata --locked --offline --no-deps --format-version 1
```

The full all-target/all-feature suite passed **1,404 tests, 38 ignored** (962 library, 145 launcher, 256 integration, 41 example). Output: `/home/p_daniel/.local/share/opencode/tool-output/tool_1894290c0001CeeEOUgCW2anyp`. Final doctests passed **320** (318 ordinary/compile-only plus two compile-fail), including the guide snippets; feature-disabled activity tests passed **17**, with **4** focused doctests. Final Clippy, formatting, whitespace and metadata checks passed. Initial Clippy rejected one nested conditional, which was corrected before the successful runs. The full suite preceded the final documentation-only changes; final doctests and Clippy were rerun afterward.

Geometry/raster tests exercise 320/800px widths, short viewports, both themes, long/localized text, delivery errors, collapsed/expanded states, disabled wrappers, accessibility, scroll-adjusted action hits and 1x/1.5x/2x scaling. Real private-socket tests cover framing, malformed/oversized input, quotas, cross-connection ownership, accepted action FIFO across replacement, expiry, disconnected queued requests, saturated cleanup, endpoint identity and read/write deadlines. The host reducer integration exercises Pause/Resume/Cancel and Previous/Next through a real client/server connection and retained-registry shutdown.

The temporary smoke harness ran built host/client executables on an isolated Xvfb with software graphics. Download and unknown-total upload completed and retired; media published until an owned-display `WM_DELETE_WINDOW` closed the host normally. The socket was removed and the media client reported disconnection as expected. The first smoke attempt connected on socket creation before GUI initialization and hit the acceptance deadline; waiting for the host window made the rerun pass. Startup ordering and retry are documented. The harness and display resources live outside the repository; no inherited desktop/input was used.

**Limitations and compatibility:** IPC is Unix-only and trusts processes sharing the effective UID, not mutually distrusting applications; no TCP, peer-credential authentication, persistence or cross-platform transport. GUI producers must keep polling to avoid idle expiry. The new host is an ordinary window, not integration into the native layer-shell example, and uses immediate controlled expansion rather than hover/motion/focus-capture policy. No manual visual review, live screen reader, new FRAYM/native compositor acceptance or non-Linux compilation/runtime validation was performed; software raster/Xvfb tests do not establish those properties. An endpoint metadata failure immediately after bind can leave a failed-startup socket because no verified inode identity exists; this exceptional path was not fault-injected and manual inspection is documented rather than unlinking an unverifiable endpoint.

New direct dependencies are Unix-only and optional: `serde` derives the private wire representation, `serde_json` encodes/decodes framed JSON, and `libc` supplies effective-UID checks, bounded Unix connect and nonblocking disconnect probes. All already existed transitively in the lockfile; only root dependency edges changed, with no package version resolution changes. Existing public widget/native APIs and default features are preserved; no migration, version bump or generated-source change. Version remains 0.46.0. The user's unrelated `.gitignore` edit was preserved; nothing staged or committed.

## [2026-10-29T12:08:57-03:00] - Prepare Dynamic Island Release Commit - 0.46.0

**Context:** The user explicitly requested a project version update and commit, exempting this commit from rerunning tests.

**Challenge:** Include the completed Dynamic Island, animation, native hosting and example-organization work while preserving the user's unrelated `.gitignore` change and synchronizing authoritative version metadata.

**Decision:** Advance the pre-1.0 minor version from 0.45.1 to 0.46.0 for the new feature set and source-compatibility changes. Update the manifest and README release summary, regenerate the root package lock metadata through Cargo, and commit only the reviewed implementation/documentation/tests. Document new exhaustive-match variants, the pointer-region struct field and moved example paths. Keep previous DEVLOG entries historical.

**Files Changed:** `Cargo.toml`, Cargo-generated `Cargo.lock`, `README.md` and this log, alongside the already validated Dynamic Island/native runtime, animation, RichText, example and regression files included in this release commit.

**Validation:** Reviewed Git status, diffs and recent commit conventions. Tests are intentionally not rerun for this commit, as explicitly requested; the preceding validation passed 1,362 tests (38 ignored), 315 doctests, all-target/all-feature Clippy, formatting and whitespace checks before this version-only preparation. Unfiltered `cargo metadata --offline --format-version 1` regenerated the root lock version but could not finish because the uncached iOS-only `accesskit_ios v0.2.1` dependency is unavailable offline. `cargo metadata --locked --offline --filter-platform x86_64-unknown-linux-gnu --format-version 1` then succeeded, confirming version 0.46.0 with no dependency-resolution changes. Metadata and staged-diff review validate version/path consistency without claiming a new test run.

**Compatibility:** This pre-1.0 minor release adds public enum variants and `PointerRegionConfig::on_hover`, requiring updates to downstream exhaustive matches/direct struct literals. Native input-region/runtime layer-policy opt-ins remain Wayland-specific and fail explicitly on unsupported backends. No dependency-resolution changes, generated source edits or data migrations are intended; only the root package version changes in the lockfile. `.gitignore` is excluded from staging. No push is requested.

## [2026-10-29T11:55:21-03:00] - Organize Example Apps and Make Widget Demos Self-Contained - Unreleased

**Context:** The user requires only `apps` and `widgets` at the examples root, a flat widget directory with implementation/tests together, and each app's files grouped in its own directory.

**Challenge:** Preserve launcher composition, nested module visibility, test coverage, compile-time assets and existing Cargo example names while moving already modified/untracked sources without overwriting earlier work.

**Decision:** Group native applications under `examples/apps/{dynamic_island,dynamic_island_probe,native_popup_clock}/main.rs` with app-owned companion modules/tests. Register explicit Cargo example paths so existing `cargo run --example ...` commands and native smoke-test binary paths remain valid. Inline widget-specific functionality and tests in each owning demo, including clock, article and raster/geometry modules; remove the consumed separate sources. Split combined page/theme suites into owner-local cases while retaining reusable assertions in the existing shared layout/theme modules. Keep the cross-example spacing inventory inline in `widgets/mod.rs`, alongside regression tests for the requested filesystem structure. No widget subdirectories or external test imports remain. Larger owner files are intentional to satisfy the user's self-contained-file requirement rather than the repository's approximate file-size guideline.

**Files Changed:** `Cargo.toml`; `examples/apps/` entry points and companion modules/tests; widget demos, `layout.rs`, `theme_selector.rs` and `mod.rs`; consumed example-specific `tests/unit` sources; the runner's embedded demo fixture; `README.md` and this log. The fixture narrowly expects unused launcher-only theme test support because it embeds only the multi-window island demo.

**Validation:** Resource-intensive commands ran sequentially. Initial Clippy found an unused helper in the embedded fixture and a single-element loop; both were corrected. The first broad test run stopped at a newly added structure assertion matching its own source string; changed the check to recognize actual path-attribute lines, then reran the focused structure tests and complete suite successfully.

```sh
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --bin rutter widget_examples::tests:: -- --test-threads=1
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
cargo fmt --all -- --check
git diff --check
cargo metadata --locked --offline --no-deps --format-version 1
```

Final full-suite result: **1,362 passed, 38 ignored** (929 library, 145 launcher, 256 integration, 32 example); **315 doctests**, Clippy, formatting and whitespace checks passed. Test-count growth mostly reflects splitting combined suites into separately named owner cases, not newly invented behavioral coverage. Cargo metadata confirms all three preserved target names resolve to their app directories. Existing geometry, raster, theme, focus, scrolling, overlay and child-hit checks passed after consolidation. Full-suite output: `/home/p_daniel/.local/share/opencode/tool-output/tool_1881d8b19001fhd7GuVVvjo1of`.

**Limitations and compatibility:** Filesystem source paths and test filter/module names changed; external tooling referring directly to old paths must update. Runtime CLI names, visual composition and public APIs are unchanged by this reorganization. No native compositor smoke/manual visual, assistive-technology or non-Linux acceptance was rerun for this relocation; disposable Xvfb and software geometry/raster tests are not equivalent. No new dependencies, version, lockfile or generated-file changes. Earlier unrelated changes, including `.gitignore`, were preserved. Nothing staged or committed.

## [2026-10-29T10:26:23-03:00] - Two-Axis Capsule Expansion and Dual-Mode Widget Showcase - Unreleased

**Context:** Requests 64.8 and 64.9 require a small interactive pill that expands horizontally and vertically, plus a gallery example with a passive sliding clock above an interactive capsule. Recovered the existing implementation after conversation compaction, verified it and completed its documentation.

**Challenge:** Animated layout, painted bounds, input and scrollable child controls must agree throughout expansion and reversal. The passive clock must rotate separate hours/date/weekday summaries without continuous idle polling, stale accessibility text or slide offsets escaping the text clip.

**Decision:** Animate the native compact capsule from 240×76 to 404×252 logical pixels over 240ms, constrained to the actual host and retaining its horizontal center; share sampled geometry with native input. Add an ordinary-window launcher demo with the passive clock first and interactive playback second. Interpolate both interactive dimensions, keep details scrollable, and retain hover/header expansion, Pause/Resume and explicit collapse/Escape. Cycle local hours, date and weekday every three seconds using an outgoing upward slide followed by entry from below, 240ms per phase; refresh at minute boundaries with explicit deadlines and bounded late-wakeup handling. Expose the current complete clock snapshot to accessibility independently of outgoing visual text. Opt-in pointer-region hover observes visible scroll-adjusted bounds without replacing child control hits.

**Files Changed:** `examples/dynamic_island.rs` and its motion regressions; `examples/widgets/dynamic_island_demo.rs` and `dynamic_island_demo/{clock,tests,raster_tests}.rs`; launcher registration in `src/main.rs` and `examples/widgets/mod.rs`; pointer-region configuration, runtime, hit testing and runner regression coverage; gallery layout/theme tests; `docs/DYNAMIC_ISLAND.md`, `README.md` and this log.

**Validation:** Loaded widget-design and reviewed the recovered implementation, tests and relevant diffs. Ran the following sequentially:

```sh
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
cargo fmt --all -- --check
git diff --check
```

The full suite passed **1,299 tests, 38 ignored** (927 library, 84 launcher, 256 integration, 32 example); **315 doctests**, Clippy, formatting and whitespace checks passed. Geometry/raster regressions cover 320/800px widths, short hosts, both themes and 1x/1.5x/2x scaling; interaction regressions cover keyboard/accessibility routes, passive tab exclusion, scroll-adjusted hover and child hits. Clock tests cover separate slide phases, midnight/minute updates, late wakeups and current accessible text. Full-suite output: `/home/p_daniel/.local/share/opencode/tool-output/tool_187ccd775001NhTwFZSXbZKmbX`.

**Limitations and compatibility:** Validation used a private disposable Xvfb, not the inherited desktop. No new live FRAYM/Wayland animation capture, manual visual acceptance, screen-reader or non-Linux run was performed; compositor pacing remains unverified. Month/weekday names currently use English Chrono formatting, not locale-aware translation. The ordinary-window showcase is separate from the native layer-shell example and does not change its focus policy. The new public `PointerRegionConfig::on_hover` field defaults to `None` through `new`; downstream direct struct literals need the new field. No dependency, version, lockfile or generated-file changes for these requests. Existing unrelated changes, including `.gitignore`, were preserved; nothing staged or committed.

## [2026-10-29T02:07:12-03:00] - Reduce Dynamic Island Frame Work and Preserve Overdue Wakeups - Unreleased

**Context:** For request64.7 the user confirmed request64.6 works on FRAYM, but reported stutter during capsule expansion/retraction. This is user acceptance of the focus policy, not measured animation pacing.

**Challenge:** Repeated paragraph construction and native input publication add per-frame cost. A next-frame deadline becoming overdue during rendering was discarded by the once-per-cycle callback guard, potentially leaving progress dependent on another native event.

**Alternatives:** Enabling Skia's internal paragraph cache alone would not remove repeated paragraph layout or establish bounded owned retention. Caching measurement would risk changing its second-layout semantics. Broad publication/layout architecture changes or altering duration/vsync would increase scope without measured evidence.

**Decision:** Preserve a newly overdue wake obligation for the next cycle while retaining one callback per cycle and suppressing deadlines already stale at callback time. Reuse example-local rounded input bands and deduplicate effective native input updates, retaining redraw for text-only frames and forced republication for metrics/native creation. Cache only laid-out RichText paint paragraphs by full owned specification, exact width, direction and fallback color. Use LRU bounds of 32 entries, 64 KiB accounted owned-spec bytes and 16 KiB per entry, with oversized bypass and renderer-clear invalidation. Native Skia heap size is unavailable, so the byte accounting is not an exact native-heap cap. Preserve measurement, focus policy, geometry, semantic transitions and animation durations.

**Files Changed:** `src/engine/multi_runner/wakeup.rs`, `src/render/rich_text.rs`, `tests/unit/rich_text_renderer_unit_tests.rs`, `examples/dynamic_island.rs`, example tests and new `region_tests.rs`; `docs/DYNAMIC_ISLAND.md`, `README.md` and this log.

**Validation:** Loaded widget-design, reviewed scheduler/cache/input diffs and ran deterministic regressions. Sequential focused tests passed **65** across wakeup scheduling, RichText renderer, example, RichText integration and native input runtime tests; focused Clippy/rustfmt and whitespace checks passed. An explicitly invoked ignored CPU/raster probe ran before and after using `CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --lib rich_paragraph_cpu_profile --locked --offline -- --ignored --nocapture`. For 32 batches of 120 measure/draw frames in the unoptimized test profile, paragraph builds fell **7,680 → 3,852** (49.8%), median batch time **137,333 → 98,458µs** (28.3%), p95 **142,915 → 107,069µs**, minimum **131,686 → 95,097µs**, maximum **173,218 → 109,259µs**. These are local workload measurements, not compositor/frame-pacing or release-profile results; no timing thresholds were added to normal tests.

Final validation ran sequentially:

```sh
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
cargo fmt --all -- --check
git diff --check
```

The broad suite passed **1,279 tests, 38 ignored** (915 library, 77 launcher, 256 integration, 31 example); **315 doctests** and all-target/all-feature Clippy passed, as did formatting and whitespace checks. The added ignored test is the profiling probe, executed separately above. Tests cover cache hits/metrics/pixel equivalence, width/style/direction/color misses, bounds/eviction/clear/oversized bypass, overdue replacement/cancellation/stale suppression, text-only redraw without native input submission, metrics/native recreation and close input clearing. Existing geometry, raster, focus, accessibility and interaction regressions also passed. Full-suite log: `/home/p_daniel/.local/share/opencode/tool-output/tool_18604676d001T9I7X9EgOH7Lkx`.

**Limitations and compatibility:** No new live FRAYM/Wayland animation capture, GPU timing, manual visual, non-Linux or assistive-technology run was performed. The local probe does not prove the reported stutter is eliminated or establish its sole cause. Measurement/plain-text/single-line paths remain uncached, and real swap/frame-callback pacing remains to be measured. User confirmation supersedes prior unaccepted-focus status for their FRAYM environment only; the historical labwc OnDemand reacquisition assertion remains unchanged. No public API, dependency, version, lockfile or generated-file changes for this optimization. Existing changes including `.gitignore` preserved; nothing staged or committed.

## [2026-10-29T01:22:51-03:00] - Request Keyboard Focus During Hover Expansion With Bounded Fallback - Unreleased

**Context:** Request 64.6 reports that Escape only works after clicking the hover-expanded island. The user explicitly approved temporary Exclusive keyboard interactivity while expanded, restoring OnDemand when collapsed, with callback fallback to click focus when focus is not granted.

**Challenge:** OnDemand permits a compositor to require a click and offers no portable hover activation. Layer-shell has no explicit focus-denial response; a successful setter queues policy but cannot prove keyboard acquisition. The new report is distinct from the earlier labwc failure to reacquire even after a click.

**Alternatives:** Keeping OnDemand alone preserves click focus but cannot satisfy hover/Escape. Wayland `focus_window` is unsupported and activation tokens do not guarantee layer focus. Rather than silently changing policy, obtained user approval for the keyboard-capture side effect before implementation; this supersedes the earlier decision not to use Exclusive for this example.

**Decision:** Add a fallible runtime native layer keyboard-interactivity setter and `SurfaceCommand::SetLayerKeyboardInteractivity`, validating live role/version/retirement before native queuing and redraw. Store policy only after success, or defer suspended requests to recreation. Unsupported backends/ordinary surfaces fail contextually, preserving prior configuration. The example requests Exclusive once per expansion, restores OnDemand on collapse, and schedules a one-shot 750ms grant deadline unless already focused. Native focus acquisition cancels the deadline; no grant invokes the explicit `IslandDemo::focus_by_click_fallback` callback, restoring OnDemand with details still open. Focus loss invokes the same callback without repeated grabbing. Collapse/close cancel pending deadlines; passive remains None. A timeout is inference, not proof of compositor refusal. No synthetic keys or global keyboard grabs.

**Files Changed:** `examples/dynamic_island.rs`, new `focus.rs` and `focus_tests.rs`, example test wiring/assertions; multi-window command/error/configuration and runtime command handling, test surface fixtures and input-policy/native routing tests; local Winit core Window/layer-shell documentation, Wayland window/handles/popup implementation and retirement coverage; `docs/DYNAMIC_ISLAND.md`, `docs/WAYLAND_LAYER_SHELL.md`, `README.md`, fork metadata and this log.

**Validation:** Loaded widget-design and reviewed focus state transitions, native queueing and runtime persistence. Focused example tests passed **25**, input-policy runtime tests **8**, Wayland keyboard queue validation **1**, and opt-in private-Xvfb native routing/unsupported-setter test **1**. Focused root/Wayland Clippy and affected-file rustfmt passed. Final commands ran sequentially:

```sh
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -p winit-wayland --lib -- --test-threads=1
cargo fmt --all -- --check
git diff --check
```

The broad suite passed **1,270 tests, 37 ignored** (909 library, 77 launcher, 256 integration, 28 example); **315 doctests** and full root Clippy passed. Wayland library tests passed **14, 2 ignored**. Regressions cover hover/one-shot capture, Escape restoration, grant cancellation, timeout callback, focus-loss fallback without re-grab, later click-focus event, close cancellation, passive/surface isolation, native version/terminal validation and command success/defer/failure retention. Full-suite log: `/home/p_daniel/.local/share/opencode/tool-output/tool_185dc1674001ar8xJ3kUkLzs6P`.

**Limitations and compatibility:** No new live Wayland/FRAYM focus run or manual visual review was performed; private-Xvfb and deterministic native-queue tests do not establish compositor focus acceptance. Owned-compositor retirement/output-removal tests remain ignored because no owned compositor session was run in this stage. The earlier native probe/assertion remains unchanged and tests its original OnDemand policy, not this capture policy. This intentionally transfers keyboard away from other applications when the compositor grants Exclusive; restoring OnDemand does not itself guarantee which surface the compositor focuses next. Callback fallback cannot guarantee click focus on every compositor. New command/error variants require downstream exhaustive-match updates; setter has a default unsupported implementation. No dependencies, version, lockfiles or generated files changed. Existing changes including `.gitignore` preserved; nothing staged or committed.

## [2026-10-29T00:31:06-03:00] - Fix Wrapped Text Slides and Interrupted Summary Semantics - Unreleased

**Context:** Correct the remaining reproducible Dynamic Island text defects without weakening native focus policy or discarding existing work.

**Challenge:** The old fixed 44px translation did not clear wrapped RichText, reset-based progress jumped on interruption, and passive accessibility exposed the outgoing visual summary. Delayed wakeups also unnecessarily started a fresh entry after an already elapsed exit/entry interval.

**Alternatives:** Measuring another application-side layout tree would duplicate layout work and risk measurement/painting divergence. Bounds-relative paint offsets use the actual renderer allocation without introducing another measurement path. Forcing Exclusive keyboard focus would hide the native focus issue by stealing focus and was rejected.

**Decision:** Add an optional bounds-relative RichText translation, additive to existing logical-pixel translation, resolved against the content box at paint time with the original clip. Add an optional accessible-label override, defaulting to flattened spans; preserve both through owned conversion. The example animates explicit X/Y displacement and samples/retargets at event time rather than resetting progress. Passive updates retain the outgoing payload, coalesce incoming state and expose the current semantic summary. Exit completion starts entry at its actual phase boundary so late wakeups can finish both phases. Preserve interactive entry-only and immediate-close behavior, capsule geometry/input and None/OnDemand policies.

**Files Changed:** `src/widgets/rich_text/{mod,owned}.rs`, `src/render/mod.rs`, `src/accessibility/mod.rs`, `tests/unit/rich_text_unit_tests.rs`; `examples/dynamic_island.rs`, its existing tests and new `text_tests.rs`; `docs/DYNAMIC_ISLAND.md` and this log.

**Validation:** Loaded widget-design and reviewed implementation, accessibility, renderer and regression diffs. Focused tests passed: example **21**, RichText-filtered library **30**, Dynamic Island integration **3**, Dynamic Island-filtered library **12**. Focused Clippy, targeted rustfmt and whitespace checks passed. Final commands executed sequentially:

```sh
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
cargo fmt --all -- --check
git diff --check
```

The broad suite passed **1,264 tests, 37 ignored** (907 library, 77 launcher, 256 integration, 24 example); **315 doctests** passed, as did Clippy, formatting and whitespace checks. Full-suite log: `/home/p_daniel/.local/share/opencode/tool-output/tool_185ac1345001uBjUWP2ZBw8cBh`. New raster coverage verifies fully hidden wrapped text taller than 44px at all eight endpoints in both themes, 320/800 widths and 1x/1.5x/2x scales. Regressions cover event-time interruption continuity, perpendicular directions, passive coalescing, current AccessKit labels/defaults, owned metadata and delayed completion with no stale frame wakeup.

**Limitations and compatibility:** Read-only inspection found no obvious application error in the OnDemand mapping, native host configuration or Escape probe; this does not identify the internal native/compositor cause. Retain the existing failing native keyboard-reacquisition assertion and do not force Exclusive focus. No new Wayland smoke/manual visual, live screen-reader or non-Linux run was performed; automated Xvfb/software-raster tests do not provide equivalent acceptance. Offsets preserve normalized position, not exact pixel position through reflow/resize, and retargeting does not preserve velocity. Public APIs are additive and keep default painting/labels unchanged. No new dependencies, version bump, lockfile or generated-file changes; user `.gitignore` edits and all preceding work preserved. Nothing staged or committed.

## [2026-10-28T23:50:47-03:00] - Expand Interactive Dynamic Island on Hover Without Slide-Out - Unreleased

**Context:** Complete stage 64.5: interactive entry should expand without clicking, while only text slides in and the capsule retains expansion/contraction.

**Challenge:** Native hover observation must preserve child input, surface isolation and cached layouts for applications that do not use the hook. Repeated motion and Escape must not restart expansion, and interactive close must not wait for an outgoing animation.

**Decision:** Add the default optional `MultiWindowAppLogic::surface_pointer_hovered` observer with logical coordinates and explicit `Option<Vec<SurfaceCommand>>` publication semantics. `None` means no mutation or commands and preserves revisions/cache; `Some` publishes a change. Exclude native menus, retain child event delivery and avoid requesting focus. The example uses the same rounded bands as native input to latch membership, queues idempotent expansion on fresh entry, and clears the latch without collapsing on leave. Escape collapses without reexpanding until reentry. Header activation also expands idempotently. Interactive summaries replace immediately and use entry only; Close clears native input and closes immediately. Keep `--exit` accepted/validated but ignored for interactive mode; passive exit behavior remains unchanged.

**Files Changed:** `src/multi_window/mod.rs`, `src/engine/multi_runner/surface_events.rs`, hover test modules and test wiring/cache inspection in `src/engine/{multi_runner.rs,runner.rs}`; `examples/dynamic_island.rs` and its hover/motion tests; `docs/DYNAMIC_ISLAND.md`, `README.md` and this log. Earlier uncommitted native input, widget and animation work is preserved.

**Validation:** Loaded widget-design for final review. Focused host hover tests passed **6**, the private-Xvfb native mouse/leave/menu-isolation test passed **1**, and example hover regressions passed **3**. Review caught and corrected no-op hover publication invalidating layout caches; regressions cover that contract. The final broad suite passed **1,258 tests, 37 ignored** (905 library, 77 launcher, 256 integration, 20 example), followed sequentially by all-target/all-feature Clippy, **315 doctests**, formatting and whitespace checks:

```sh
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
cargo fmt --all -- --check
git diff --check
```

The broad-suite log is `/home/p_daniel/.local/share/opencode/tool-output/tool_185858add0016ObN8IWSU6WmXG`. Existing deterministic geometry/raster tests cover both themes, 320/800 widths, short hosts, long/localized text, focus/disabled states and 1x/1.5x/2x scales; they are not manual or non-Linux acceptance. Documentation now describes current text-only/hover behavior instead of the superseded capsule-slide example.

**Limitations and compatibility:** No new owned-Wayland-compositor or manual visual run was performed for hover/animation; the existing probe tests the earlier immediate click policy. Its labwc OnDemand keyboard-reacquisition failure remains unresolved, with the assertion retained and no Exclusive workaround. Updated FRAYM basic hosting is user-confirmed only, not acceptance of these changes. Passive wrapped vertical slides still use a fixed 44px distance, interrupted text transitions can jump, and passive exit accessibility can expose outgoing text. General animation primitives are host-driven values, not automatic transforms or opacity. Live assistive technology, non-Linux runtime and Quasar IPC remain unvalidated/unimplemented as applicable. The hover hook has a default implementation; existing input-region enum additions still require downstream exhaustive-match updates. No new dependencies, version bump, lockfile or generated-file changes. The user's `.gitignore` edits remain untouched; nothing staged or committed.

## [2026-10-28T13:08:33-03:00] - Correct Dynamic Island Text Animation - Unreleased

**Context:** The user clarified that directional slides should animate text inside a stationary capsule, while the capsule itself only expands and contracts; a reusable animation API was also requested.

**Challenge:** Text painting must move and clip independently of the capsule, its button hit geometry and the complete accessible summary, including when content wraps or transitions are interrupted.

**Decision:** Work in progress: add explicitly clocked reusable `rutter::animation` primitives and a clipped RichText visual offset, and adapt the example to animate its summary instead of translating the capsule. Preserve independent semantic labeling of the interactive header. The general API supplies sampled values, not automatic widget transforms, and callers remain responsible for layout, hits and accessibility.

**Files Changed:** `src/animation.rs`, `src/lib.rs`, `src/widgets/rich_text/`, `src/render/mod.rs`, `src/widgets/dynamic_island/`, `examples/dynamic_island.rs` and its tests, this log and a warning in `docs/DYNAMIC_ISLAND.md`.

**Validation:** Focused sequential tests passed: example **14**, general animation **4**, RichText integration **6**, island integration **3** and the translated semantic-label test **1**. Targeted example/tests Clippy, `cargo fmt --all -- --check` and tracked `git diff --check` passed. No full suite, native animated compositor probe, or manual visual review was run for this incomplete change.

**Outstanding:** Vertical text slide distance is fixed at 44px and may not fully clear wrapped text. Interrupting an active summary transition can jump. During a passive exit the accessible label can still expose the outgoing text rather than the current summary. The current motion documentation below the warning describes the superseded capsule-slide implementation and must be rewritten upon completion. No dependencies, version, lockfiles or generated files changed. User `.gitignore` remains untouched; nothing staged or committed.

## [2026-10-28T12:45:09-03:00] - Animate Dynamic Island Expansion and Directional Slides - Unreleased

**Context:** The user confirmed that the original Dynamic Island works on an updated nested FRAYM using OpenGL, despite Mesa/Haswell warnings, and requested animated expansion plus eight directional entry/exit effects.

**Challenge:** A fixed transparent native host requires the sampled animated layout and its native input region to agree throughout motion, resize and interruption. Hidden or disappearing controls must not retain actionable focus. Animation must stop scheduling frames when idle and remain controllable without movement.

**Alternatives:** An engine-wide animation/transform system would affect unrelated widgets and require synchronized paint, hit testing and accessibility across the framework. Scaling a Skia canvas alone would desynchronize those paths from native input. A fixed-rate continuously ticking animation would waste work at rest.

**Decision:** Add opt-in, explicitly clocked `DynamicIslandMotion` and eight `DynamicIslandSlide` variants, separate from immediate semantic expansion state. Smoothstep samples elapsed time, supports zero duration, late wakeups and interruption from current geometry, and reconciles resize while retaining usable dimensions. The example samples once per wake and shares the resulting rectangle for layout and native rounded input. Its 240ms expansion/collapse and 280ms entry/exit use 16ms deadlines only while active; `--no-animation` restores immediate behavior. Collapse removes details immediately; exit disables controls and native input before closing after motion. Slides cross fixed host edges, not physical monitor edges. `SlideInUp` comes from below and `SlideInDown` from above. No automatic reduced-motion preference or general-purpose widget animation API is claimed.

**Files Changed:** `src/widgets/dynamic_island/motion.rs` and `motion/tests.rs`, module/crate exports and `focus_tests.rs`; `examples/dynamic_island.rs`, its existing tests and `motion_tests.rs`; `docs/DYNAMIC_ISLAND.md`, `docs/WAYLAND_LAYER_SHELL.md`, `README.md` and this log. Existing uncommitted Dynamic Island/input-region implementation remains intact.

**Validation:** Loaded the widget-design skill and reviewed geometry, raster, hit testing, wakeups and existing native limitations. A focused independent review found a resize-induced minimum-padding mismatch and an expired-entry sampling inconsistency; both were fixed with regressions. Focused motion tests passed **6**, example tests **11**, and widget integration tests **3**. The final broad suite after those fixes passed **1,241 tests, 36 ignored** (894 library, 77 launcher, 256 integration, 14 example):

```sh
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --check
```

The complete all-feature doctest run passed **315** before the final two internal geometry fixes; focused motion/example regressions and the broader suite were rerun after them. Deterministic tests cover all eight endpoint/midpoint directions, reversal, late samples, zero duration, idle wakeups, resize, short-host geometry, layout/input agreement, focus/disabled state and raster checks across both themes, 320/800 widths and 1x/1.5x/2x scales. The full-suite log is `/home/p_daniel/.local/share/opencode/tool-output/tool_1830fae0d001dXA0j9N2t7sPGR`. An intermediate focused invocation used unavailable `python`; it was successfully rerun with `python3`.

**Limitations:** User confirmation applies to the earlier nonanimated example, not the newly implemented animation. The native driver tests immediate geometry rather than animation; animated compositor input, frame pacing and manual visual review remain unvalidated. The previous labwc OnDemand focus-reacquisition failure remains unresolved and is not evidence of failure in updated FRAYM. Non-Linux runtime and live assistive technology remain untested. No new dependencies, version bump, lockfile or generated-file changes; `.gitignore` remains the user's preexisting change. Nothing staged or committed.

## [2026-10-28T02:39:36-03:00] - Add Fixed-Mode Dynamic Island and Explicit Surface Input Regions - Unreleased

**Context:** Implement request 64.3 as a reusable passive or interactive capsule, with a transparent native host for future FRAYM/Quasar integration.

**Challenge:** Transparent pixels do not imply click-through. Native layer geometry is immutable, while the painted capsule and its input shape change with expansion and actual surface metrics. Initial input policy must precede the first buffer commit, including resume, rather than briefly mapping a passive host with full rectangular input.

**Alternatives:** A new custom leaf or `Widget` variant would duplicate existing controls, focus and accessibility. Resizing the layer role for expansion would conflict with its immutable geometry contract. Forcing exclusive keyboard focus to hide the observed OnDemand gap would steal focus from ordinary applications and was rejected.

**Decision:** Compose existing widgets around application-owned `DynamicIsland` state, with private fixed mode and fallible expansion/view operations. Passive instances accept summary text, never expand and have no action/tab stop. Interactive details contain real controls and disappear from layout/hits/accessibility while collapsed. Use shared spacing tokens, wrapped natural text, bounded width and stable reconstruction IDs. Expansion is immediate; animation and Quasar IPC/content sources remain future work.

Add validated Full/Empty/rectangle-union input policies (maximum 256 rectangles, checked signed logical coordinates) to the local Winit fork and Rutter multi-window configuration/commands. Wayland uses SCTK regions and intentional frame commits; unsupported platforms reject opt-in requests, while the Full default avoids unsupported calls. Persist successful updates and defer suspended updates until recreation. An engine setup hook applies initial policy before resize/render/presentation, dropping failed initialization resources before route registration. A rounded-band helper uses explicit live capsule bounds, with <=1 logical pixel optical approximation and bounded radius/work; it does not infer or publish layout automatically.

The example keeps a fixed 420×300 transparent Overlay host and updates the capsule/input inside it, with compact 8px outer inset, 16px capsule padding and 12px group separation. Interactive overflow scrolls; the passive demo intentionally uses short summaries. None/OnDemand keyboard policy remains separate from pointer input and alpha. Alpha is not blur. No exclusive focus workaround or unrelated compositor change was made.

**Files Changed:** `src/widgets/dynamic_island/`, crate/widget exports, `tests/dynamic_island_widget_tests.rs`; `examples/dynamic_island.rs` and its tests; `examples/dynamic_island_probe.rs`, `tests/native/dynamic_island_smoke.py`; multi-window configuration/commands/runtime and new `input_region_tests.rs`; engine setup/resume path and in-memory native/graphics fixtures (including required constructor updates in existing tests); `vendor/rutter-winit/winit-core/src/window/input_region.rs`, core Window trait and Wayland implementation/retirement tests; `docs/DYNAMIC_ISLAND.md`, README, layer-shell docs, fork metadata and this log.

**Validation:** Loaded widget-design and reviewed the relevant implementation, rules, tests, configuration and final diff. A read-only review found the first-frame input ordering defect; it was fixed and covered before final validation. Focused input-policy tests passed **6**, and multi-runner tests passed **63, 8 ignored**. Final checks ran sequentially, with two Cargo jobs and locked/offline resolution:

```sh
CARGO_BUILD_JOBS=2 python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
cargo fmt --all -- --check
git diff --check
CARGO_BUILD_JOBS=2 cargo build --locked --offline --example dynamic_island_probe
LD_LIBRARY_PATH="/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" python3 tests/native/dynamic_island_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --keep
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml --locked --offline -p winit-core --lib -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml --locked --offline -p winit-wayland --lib -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml --locked --offline -p winit-core -p winit-wayland --all-targets -- -D warnings
```

The final all-target suite passed **1,230 tests, 36 ignored** (888 library, 77 launcher, 256 integration, 9 example); **315 doctests** passed. Root/fork Clippy, formatting and whitespace checks passed. Fork tests passed **18 core**, **13 Wayland with 2 ignored**. Geometry/raster coverage includes 320/800px, short viewport, both themes, LTR/RTL, long/localized summaries, nested validation annotations, focus/disabled behavior, child IDs and 1x/1.5x/2x. No island-specific popup is introduced. Earlier intermediate fixture visibility/redraw-expectation failures were corrected before the passing focused runs. A final direct vendor rustfmt check mistakenly selected edition 2021 and failed on existing 2024 syntax/formatting; rerunning on all six affected vendor Rust files with `--edition 2024 --config skip_children=true` passed without file changes.

The final native smoke **failed overall**, retaining its keyboard assertion: passive click-through (including painted capsule), rounded interactive exclusion, header/action clicks, expand/collapse/reopen routing and actual GL alpha pixels all passed. Native pixel coverage is 1100×800 at 1x. Initial None/OnDemand delivery matched policy; after a click-through, later capsule clicks arrived and expanded it but no new native `wl_keyboard.enter` arrived, so Escape reached the underlying surface. This establishes a native/compositor focus gap, not its internal cause or a universal labwc defect. Evidence is retained at `/tmp/opencode/rutter-island-0u6083yu/` (earlier run `/tmp/opencode/rutter-island-p8k73xl9/`). No inherited desktop display/input was used. The full-suite log is `/home/p_daniel/.local/share/opencode/tool-output/tool_180fca92b001f2SsdeObjR2Zq4`.

**Limitations and compatibility:** Current FRAYM smoke was not run because the available checkout had no `target/debug/fraym`; no external build or modification was performed. Its user-reported update must not inherit the historical layer-shell deadlock diagnosis without testing. Current FRAYM, non-Linux runtime, manual visual and live assistive-technology acceptance remain pending. New `SurfaceCommand::SetInputRegion` and `MultiWindowRunError::InputRegion` cases require downstream exhaustive matches to be updated; no new Widget variant or stored-data migration. No new dependencies, version bump, lockfile or generated-file changes. Preserve the user's preexisting `.gitignore` edits; nothing staged or committed.

## [2026-10-26T23:44:10-03:00] - Keep Native Menu Paint Ownership Across Pending Updates - Unreleased

**Context:** Follow up on the user's remaining Wayland DropdownMenu ghost, reported only when submenus exceed the parent viewport, with the supplied 20.24-second screen recording.

**User acceptance:** After the fix, the user explicitly confirmed that the problem was successfully resolved. This is user-reported acceptance in their environment, not an agent-performed compositor capture or cross-platform validation.

**Challenge:** Current-frame readiness also controlled parent-overlay suppression. Invalidating an already-presented native surface cleared readiness and resolved layout, restoring the viewport-constrained overlay while the native surface still retained its previous pixels. The two placement policies diverge outside the parent. This is independent of the deadline/placement transaction defects repaired in the preceding entry.

**Alternatives:** Keeping stale layout or marking the popup ready would incorrectly authorize stale input geometry. Suppressing fallback from allocation would break initial pending/first-frame-failure behavior. A potential old-buffer viewport stretch was also inspected in the Wayland fork: configure queues a viewport destination but deliberately does not commit; no offending old-content commit was established, so no speculative fork change was made.

**Decision:** Track paint ownership on each live native menu surface, acquired only by the first successful matching presentation. Keep ownership across later pending updates, passing suppression independently of resolved layout through internal runner/engine/render calls. Keep readiness strict for input and accessibility. Failure, timeout, retirement and replacement release ownership with the surface, preserving usable fallback and existing dismissal/error behavior. No spacing, hierarchy, typography, IDs or callbacks change.

**Files Changed:** `src/engine/runner/native_menu.rs`, `native_menu/presentation.rs`, `src/engine/runner.rs`, `src/engine/mod.rs`, `src/render/mod.rs`; new `native_menu/reconciliation_tests/paint_ownership_tests.rs`, test module/fixture visibility wiring; `tests/unit/native_menu_render_unit_tests.rs` and the context-menu decoration render call site; `docs/NATIVE_POPUPS.md`; this log. Preserve all preceding uncommitted transaction fixes and constructor updates.

**Validation:** Read the widget-design skill, relevant implementation, tests and native-popup documentation. Inspected the recording using a 2fps contact sheet and a 30fps sheet around 9.7–10.5 seconds, generated in `/tmp/opencode` without altering the source. Frames show a transient change in menu extent/appearance, but do not identify which surface produced each pixel. The deterministic code path establishes duplicate-paint exposure; the recording alone does not prove it explains every visual artifact.

The implementation subagent ran focused reconciliation tests (**20 passed**), native-menu raster tests (**5 passed**), targeted rustfmt and `cargo clippy --lib --tests -- -D warnings`, all sequentially. Final broader validation ran sequentially with two Cargo jobs, locked/offline resolution and `CARGO_PROFILE_TEST_DEBUG=0`:

```bash
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/with_wayland63_8.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib --all-features native_wayland63_8_dropdown_revalidates_after_old_timeout_then_selects_submenu -- --ignored --test-threads=1
python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/with_wayland63_8.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib --all-features native_wayland_dropdown_stays_at_parent_anchor_during_submenu_expansion -- --ignored --test-threads=1
python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/with_wayland63_8.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib --all-features native_first_frame_failure_keeps_overlay_pending_and_reports_failure -- --ignored --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --check
git status --short
```

The full suite passed **1,210 tests, 36 ignored** (877 library, 77 launcher, 253 integration and 3 example tests). All three separately invoked native probes passed on owned headless Weston/pixman plus isolated Xvfb; no inherited desktop input or display was used. An initial full-suite invocation waited on a build lock and exceeded the tool's 120-second limit during compilation; verified no Cargo/compiler process remained, then reran with a longer limit successfully. Final Clippy, formatting and whitespace checks passed. New parent raster coverage exercises out-of-parent panels at 320/800px, short viewport, light/dark, LTR/RTL and 1x/1.5x/2x; five new runner tests cover pending ownership and release without sleeps. Intermediate subagent fixture/import failures were corrected before the passing focused reruns.

**Coverage limits and compatibility:** No post-fix compositor pixel capture, manual visual acceptance, non-Linux test or new localization/validation-error matrix was performed. Native probes check actual configure/GL presentation and selection boundaries, not screenshot pixels. Initial allocation still paints fallback until the first valid native frame, so asynchronous initial handoff overlap is not claimed eliminated. Doctests and the remaining ignored native probes were not rerun for this internal paint-routing followup; the preceding entry's results are historical, not new coverage. Public APIs, input readiness, security/grab policy, dependencies and stored formats are unchanged. DEVLOG and popup documentation updated; no version bump, lockfile/generated-file/vendor changes, staging or commit. The user's `.gitignore` edit remains untouched.

## [2026-10-26T15:32:34-03:00] - Wayland DropdownMenu Ghost Placement and Stale Timeout (New 63.8) - Unreleased

**Context:** Implement the new Wayland `xdg_popup` DropdownMenu report: wrong-position/transient menu followed by `native menu unavailable; overlay_usable=true: popup configure/presentation timed out`. This reuses number 63.8 independently of the earlier ScrollView work.

**Challenge:** A ready popup retained an old configure deadline; parent invalidation revoked readiness without creating a fresh budget. Separately, reconciliation updated desired panels/origin before `about_to_wait` issued their placement, so popup redraw/input could authorize new content at the old rectangle. Resource-intensive validation must run sequentially, and native tests must use owned displays.

**Alternatives:** Hiding the parent overlay immediately on native allocation would remove visible fallback content before any successful native frame; retain the existing presentation/hit contract instead. Renewing the timeout on every resolve/publication would conceal genuine stalls. A vendored reposition-token redesign was considered unnecessary for these demonstrated client defects; preserve the existing configure snapshot contract and serialize requests in the runner.

**Decision:** Store an optional pending deadline and clear it only after successful presentation with matching geometry. Content invalidation starts a budget only when none is pending; repeated invalidation/polls do not renew it. Issue desired placement from the common resolution guard before frame/input authorization. Keep one asynchronous request in flight, coalesce newer desired placements, and issue the newest request after acknowledgement with a fresh request budget. Do not paint intermediate desired content at the previous placement. Reread synchronous configured geometry, preserve compositor-adjusted position/size/scale, and reject readiness when geometry changes during presentation. Keep configure/presentation timeout phases distinct without parsing error strings, and report geometry-read failures immediately with operation context. Preserve callback routing, usable overlay fallback, dismissal and observable unusable reopens.

**Files Changed:** `src/engine/runner/native_menu.rs`, its `presentation.rs`/`reconciliation.rs` and new `transaction.rs`; `reconciliation_tests.rs` and new `reconciliation_tests/transaction_tests.rs`; `src/engine/runner/native_integration.rs` (real >2-second Wayland regression and X11 fixture readiness guard); `src/engine/test_surface.rs` (controlled synchronous/asynchronous snapshots, request/frame observation and configure-during-frame); existing MemoryWindow/RasterPopup constructor sites in multi-runner, counter, navigation, scroll, carousel and combo-box tests (defaulted fixture fields only); `docs/NATIVE_POPUPS.md`; this log.

**Validation:** Read AGENTS, widget-design, `docs/WIDGET_DESIGN.md`, native popup contracts and `vendor/rutter-winit/RUTTER_FORK.md`, plus relevant fork APIs. Initial Git status contained only the user's `.gitignore` edit. Before production edits, the new stale-deadline regression failed with the exact reported `overlay_usable=true` timeout. Intermediate fixture compilation exposed Window's Send/Sync requirement, two additional constructor sites and a private presentation method; corrected these with Arc/Mutex-backed test state, explicit defaults and normal runner event delivery.

Commands ran sequentially. Cargo tests used two build jobs, locked/offline resolution and `CARGO_PROFILE_TEST_DEBUG=0`; the Xvfb wrapper also sets `CARGO_BUILD_JOBS=2`:

```bash
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib wayland63_8_ready_popup -- --test-threads=1
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib native_menu::reconciliation_tests -- --test-threads=1
cargo fmt --all
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib native_menu -- --test-threads=1
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
cargo fmt --all -- --check
git diff --check
git status --short
```

The final native-menu filter passed **31 tests, 2 ignored**. The full suite passed **1,204 tests, 36 ignored** (871 library, 77 launcher, 253 integration and 3 example tests). All **313 doctests** passed. Formatting, final all-target/all-feature Clippy with warnings denied and whitespace checks passed. Full-suite coverage includes existing menu raster/transparent-gap/clipping, keyboard, accessible-model, narrow/desktop, theme and scale tests. Seven new deterministic regressions cover completed-deadline retirement, pending deadlines not extending, genuine configure/presentation expiry, callback-once/usable fallback, unusable dismissal/reopen, placement before redraw/button/pointer at 1x/1.5x/2x, serial acknowledgement/coalescing, synchronous adjusted geometry and geometry changing during a frame. No sleeps were added to unit tests.

A temporary `/tmp/opencode/with_wayland63_8.py` harness starts owned Weston headless/pixman inside the isolated Xvfb wrapper's environment, with a new private runtime/socket and software GL. No inherited desktop/socket or session bus was used. Each of these native Wayland filters passed in its own Cargo process using:

```bash
python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/with_wayland63_8.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib --all-features <filter> -- --ignored --test-threads=1
```

- `native_wayland63_8_dropdown_revalidates_after_old_timeout_then_selects_submenu`: hold a real native dropdown open for 2.1 seconds, invalidate the parent, successfully present, expand and select the submenu.
- `native_wayland_dropdown_stays_at_parent_anchor_during_submenu_expansion`.
- `wayland_cpu_dropdown_falls_back_to_overlay_and_selects_submenu`.
- `native_first_frame_failure_keeps_overlay_pending_and_reports_failure`.
- `native_configure_before_redraw_pointer_selects_the_new_scrolled_row`.

The X11 filters `native_dropdown_selects_a_rutter_entry_on_its_popup_window`, `native_dropdown_submenu_selects_a_rutter_entry` and `native_dropdown_dismisses_on_outside_click_without_selection` each passed with the same Cargo flags under `/tmp/opencode/with_xvfb.py`, without the Wayland harness. An initial combined `native_dropdown_` run passed dismissal but the other two hit Winit's one-event-loop-per-process `RecreationAttempt`; reran separately. The separate submenu run exposed the fixture's unconditional inspection of a queued, not-yet-presentable redraw; added a readiness guard before geometry assertions/clicks, retaining all bounds and selection assertions, then it passed. An initial Xvfb-only first-frame-failure probe returned `NoCompositor` because it explicitly requires Wayland; rerunning on owned Weston passed. These were corrected harness/fixture failures, not weakened production checks.

**Coverage limits and compatibility:** Widget-design final review preserves spacing, hierarchy, IDs, callbacks and configured paint/hit geometry; no composition or typography values changed. New native tests exercise a 400×220 parent at 1x; deterministic placement/input tests exercise 1x/1.5x/2x, and the full suite retains existing responsive/theme/raster matrices. No new exhaustive native 320/800px, short-viewport, RTL, long/localized-label, disabled or validation-error matrix, live screen-reader, non-Linux or manual visual review was performed. Wayland native tests use synthetic runner input and verify actual configure/GL presentation boundaries, not compositor screenshot pixels. X11 uses XTEST only on the owned display. A transient parent/native overlap can remain while compositor presentation catches up: retaining the parent fallback until a matching native frame is intentional, and no claim that every visible ghost is eliminated is made. Configure acknowledgement retains the fork's serial-change/serial-less-geometry contract; no new per-request protocol token guarantee is claimed. Other ignored native suites, Vulkan/native GPU and unrelated clock/calendar compositor pixel probes were not run because they are outside the repaired menu transaction boundary; their coverage is not inferred from these checks. Public APIs and security/grab policy are unchanged; timeout reason strings now identify the phase and snapshot-read errors are surfaced immediately. No new dependencies, migrations, version bump, lockfile/generated-file or vendor/fork metadata changes. DEVLOG updated; no staging or commit. The user's `.gitignore` edit is preserved.

## [2026-10-26T15:00:36-03:00] - Prepare the ScrollView Fix Version and Commit - 0.45.1

**Context:** The user requested a version update and commit for requests 63.7/63.8 and the card/scrollbar spacing followup, explicitly waiving another test run this time.

**Challenge:** Include the document sizing, input routing, nested scrollbar and scale corrections with their regressions, synchronize metadata and preserve the user's `.gitignore` edit outside the commit.

**Decision:** Bump 0.45.0 to 0.45.1 for the scrolling fixes. Let Cargo synchronize Rutter's lockfile version, update README status and use an English fix title without release wording. Preserve public API signatures, explicit document sizing and priority for focused editors, collections and portals. Do not tag or push.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, `examples/widgets/scroll_demo.rs` and its geometry tests, `src/layout.rs`, `src/widget/mod.rs`, `src/engine/scroll_runtime.rs`, runner keyboard/wheel/drag and native-menu integration, `src/render/hit_test.rs`, and runner scroll regression modules.

**Validation:** `CARGO_BUILD_JOBS=2 cargo check --offline --lib`, `cargo fmt --all -- --check` and `git diff --check` passed sequentially. Reviewed the manifest/lockfile diff: only Rutter's version changed, with no dependency resolution changes. Tests were not rerun, as explicitly requested; prior targeted/full-suite and Clippy evidence belongs to the implementation entries below. No new dependencies, stored-data migrations or generated files other than the synchronized lockfile are involved. The intentional intrinsic-height and focus-scoped navigation compatibility effects remain documented below and in README.

## [2026-10-26T14:01:28-03:00] - Separate Scroll Demo Cards and Nested Scrollbar Lanes - Unreleased

**Context:** Follow up on 63.7/63.8: list cards in the real ScrollView demo occupied the scrollbar's painted lane.

**Challenge:** The translucent 8px track sits 2px inside the physical right edge. On narrow pages, the inner and outer tracks also coincided, so the page's topmost track intercepted inner scrollbar presses. Horizontal spacing must preserve the intrinsic 2636px document, 300px viewport, 2336px maximum offset and actual card hit bounds.

**Decision:** Reserve `SCROLLBAR_W + 2 + spacing::SM` (18 logical px) as physical-right document padding, leaving an 8px card-to-track gap. Give the inner viewport the same physical-right margin and an auto/stretch width, retaining its 400px maximum; this separates the two tracks without overflowing the narrow page. Padding and margin own different relationships (cards/internal track and inner/outer tracks). Keep item height, gaps, IDs, selection and existing navigation. This is localized to the demo; no shared ScrollView API, layout or renderer changes were needed.

**Files Changed:** `examples/widgets/scroll_demo.rs`; extend the already-uncommitted `examples/widgets/scroll_demo_geometry_tests.rs`; this log. Preserve all preceding 63.7/63.8 changes and the user's `.gitignore` edit.

**Validation:** Read widget-design and `docs/WIDGET_DESIGN.md` before editing and reviewed the final geometry/paint evidence against them. Initial regression runs exposed the coincident outer track; after reserving its lane, raster checks exposed the Ghost button's existing centered 1px border and a final selected item outside the short page's visible region. The raster assertion explicitly allows <=1 logical px at the card edge for border/antialiasing, while requiring the remainder of the gutter and track to match the unselected reference exactly. Reveal the final item through the outer viewport for the bottom raster comparison, and clamp simulated ancestor positions to their real scrollable range rather than using impossible offsets on tall pages.

Commands ran sequentially, with two Cargo jobs, locked/offline resolution and test debug info disabled:

```bash
rustfmt --edition 2024 examples/widgets/scroll_demo.rs examples/widgets/scroll_demo_geometry_tests.rs
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features task63_real_scroll_demo -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --bin rutter --all-features scroll_demo -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --lib --all-features scroll_regressions -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --bin rutter --all-features all_launcher_demos_reflow_and_retain_reachable_documents -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --check
git status --short
```

The final demo run passed **2 tests**, including the enhanced real-demo matrix; all **22 scroll runner regressions** and the **1 all-launcher responsive-layout matrix** passed. Clippy with warnings denied, formatting and diff whitespace checks passed. The demo matrix covers 320/800px widths, 260/700px heights, both themes and 1x/1.5x/2x software raster output. It asserts equal positive-width cards, unchanged vertical extents and gaps, separate scrollbar lanes, correct card identity immediately inside the painted edge, inert selection gutter, exact inner track-jump destination and unchanged thumb press offset through live inner/outer positions. Selected versus unselected raster references include the first selected card and final selected card, prohibit card background under the translucent bar and retain the existing scroll-clipping regression. The unchanged runner tests verify subsequent drags, keyboard focus navigation and scale-normalized input.

**Coverage limits and compatibility:** Software raster and isolated Linux Xvfb checks are automated evidence; no manual desktop, screen-reader or non-Linux acceptance was performed. The demo uses its actual Portuguese labels and selected/unselected states; no new localized/long-label, RTL, disabled, validation or popup matrix was run for this spacing-only followup. Full suite and doctests were not repeated because production changes are confined to the example; targeted interaction/paint/layout checks and all-target/all-feature Clippy were run instead. Narrow cards intentionally become narrower to reserve the two physical-right lanes. No dependencies, public API, version, lockfile, generated files or migrations changed. DEVLOG updated; nothing staged or committed.

## [2026-10-26T13:38:19-03:00] - Restore ScrollView Input and Nested Track Navigation (63.7/63.8) - Unreleased

**Context:** Repair mouse scrolling and keyboard navigation in the ScrollView demo, and existing scrollbar track jumps/drags in nested examples.

**Challenge:** Default row cross-axis stretching allocated the demo's auto-height document only 300px, hiding its actual 2636px extent from runtime geometry. Focused buttons suppressed generic scroll keys; nested scrollbar traversal omitted live ancestor offsets; physical pixel-wheel and drag distances were applied to logical geometry without scale conversion.

**Alternatives:** An example-only `align_items: FlexStart` would repair this demo but leave the same intrinsic-height failure in other vertical ScrollViews. Removing the keyboard focus guard would target a hovered viewport unrelated to the focused control. Fixed/estimated content heights and a new public jump controller were unnecessary: the existing track-click destination calculation already provides jump-to-position behavior.

**Decision:** Keep the existing ScrollView styles and widget paths, but prevent vertical document stretching in row viewports and flex shrinking in column viewports during blueprint construction. Preserve explicit heights and non-stretch child alignment. Reuse the live focus-reveal geometry pass to retain the nearest focused scroll ancestor; portaled content keeps its independent scope. Route only unconsumed focused-widget navigation to that owner, after application shortcuts, menus, virtual controls and editors. Without focus, retain pointer-selected viewport navigation. Add Home/End boundaries alongside 40px arrows and 90%-viewport page steps, canceling conflicting smooth scrolls. Keep the small keyboard policy in a private runner module and remove duplicate generic-scroll branches from the older virtual-navigation fallback.

Scrollbar traversal now applies each ancestor's live offset while retaining viewport clipping. Test the viewport's own bar before its document, matching paint order, and traverse PointerRegion wrappers. Popup content hits cannot start a drag on a document track behind the popup. Normalize pixel-wheel deltas at dispatch using the current surface scale (configured popup scale for native menus); line deltas remain 40 logical pixels per line. Store drag anchors in logical coordinates. No new public API or runtime dependency is needed.

**Files Changed:** `src/layout.rs`; `src/engine/scroll_runtime.rs`; `src/engine/runner.rs`; new `src/engine/runner/scroll_navigation.rs`; `src/engine/runner/native_menu.rs`; `src/render/hit_test.rs`; ScrollView API documentation in `src/widget/mod.rs`; runner fixtures/regressions in `src/engine/runner/scroll_regressions.rs` and new `scroll_requests.rs`; example guidance in `examples/widgets/scroll_demo.rs` and new `scroll_demo_geometry_tests.rs`; `README.md`; this log.

**Validation:** Read AGENTS, widget-design and `docs/WIDGET_DESIGN.md`; initial Git status contained only the user's `.gitignore` edit. Before production edits, four new runner regressions all failed with the expected symptoms: 300px rather than 2636px content, focused-button arrows leaving offset zero, nested track targeting the outer viewport, and a 40-logical-pixel wheel producing 60px at 1.5x. The nested fixture was subsequently narrowed so its track does not coincide with the outer track painted above it. A follow-up test setup needed publication after the button callback before measuring an independent scroll, because normal focus reveal runs on publication. Intermediate builds caught a popup-scale field assumption and a missing Skia trait import; both were corrected. The initial `python` wrapper command could not run because only `python3` is installed.

Resource-intensive commands ran sequentially, with `CARGO_BUILD_JOBS=2` (also set by the isolated Xvfb wrapper), locked/offline dependency resolution and test debug information disabled:

```bash
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib task63_ -- --test-threads=1
cargo fmt --all
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features task63_ -- --test-threads=1
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-targets --all-features -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=1
python3 /tmp/opencode/with_xvfb.py env CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib scroll_regressions -- --test-threads=1
cargo fmt --all -- --check
git diff --check
git status --short
```

The completed targeted request run passed **14 tests** (13 runner tests and one real-demo matrix). The full suite passed **864 library tests, 77 launcher tests, 253 integration tests and 3 example tests**, with **35 existing ignored tests**. **313 doctests** passed (311 ordinary/compile and two compile-fail). Clippy passed with warnings denied; final formatting and whitespace checks passed, and Git status was reviewed. After strengthening the exact nested track midpoint assertion, all **22 scroll regressions** passed, including prior Tab/Shift+Tab, popup-anchor reconciliation, smooth-scroll and pointer-identity coverage.

Geometry evidence includes exactly 60 non-shrinking 40px items, 4px gaps, intrinsic height 2636px, 300px viewport and maximum offset 2336px; wheel movement exposes the correct next button hit. The real demo's geometry/raster matrix covers 320/800px widths, 260/700px viewport heights, both themes and 1x/1.5x/2x rendering, requiring selected content to visibly move without painting outside its viewport. Runner event tests cover clicked-button arrows/page/boundaries, focused inner versus outer ownership, editor/virtual-selection priority, portaled focus isolation, popup interception above a track, clipped nested tracks, exact inner track destination, virtual-list/grid jumps and subsequent drags through two live scrolled ancestors, invariant logical wheel/drag distances across scales, and unfocused pointer-selected navigation. Existing full-suite tests cover localized/long strings, disabled controls, validation annotations, RTL and open overlays; the new demo matrix itself uses the demo's actual Portuguese labels and selected states rather than claiming every such combination.

**Coverage limits and compatibility:** Isolated Linux Xvfb, memory-window runner events and software raster tests are automated evidence, not manual desktop, screen-reader, native popup or non-Linux acceptance. The 35 ignored tests remain explicit limitations: 34 specialized native/compositor/driver tests and one opt-in CPU profiling probe were not requested with `--ignored` and were not run. Layouts relying on a scroll document being vertically stretched/compressed now retain its intrinsic height; focused buttons intentionally gain nearest-ancestor document navigation, and scaled pixel input now has consistent logical distance. Public signatures, IDs, selection callbacks and serialization remain compatible. No new dependencies, version bump, lockfile, generated files, migration, staging or commit; the user's `.gitignore` edit is preserved.

## [2026-10-26T13:00:16-03:00] - Prepare the Editor Navigation Version and Commit - 0.45.0

**Context:** The user requested a version update and commit for feature 63.6, explicitly waiving another test run this time.

**Challenge:** Synchronize package metadata and include word/page navigation with its regression coverage while leaving the user's unrelated `.gitignore` edit outside the commit.

**Decision:** Advance 0.44.5 to 0.45.0 for the new editor functionality. Let Cargo synchronize Rutter's lockfile version, update README status and use an English feature title without release wording. Preserve public API signatures and document intentional Ctrl word-start and multiline page-key behavior. Do not tag or push.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, `src/input/state/{mod,navigation}.rs`, `src/engine/runner.rs` and `src/engine/runner/input_navigation_tests.rs`.

**Validation:** `CARGO_BUILD_JOBS=2 cargo check --offline --lib`, `cargo fmt --all -- --check` and `git diff --check` passed sequentially. The manifest/lockfile diff changes only Rutter's version, with no dependency resolution changes. Tests were not rerun, as explicitly requested; the preceding implementation entry records the earlier targeted/full-suite and Clippy evidence. No new dependencies, stored-data migrations or generated files other than the synchronized lockfile are involved. Platform modifier semantics and paging limitations remain documented in README and the implementation entry below.

## [2026-10-26T12:53:18-03:00] - Add Word-Start and Viewport Page Navigation (63.6) - Unreleased

**Context:** Implement Ctrl+Left/Right word-start jumps, anchored Ctrl+Shift selection and viewport-aware TextArea Page Up/Down without changing text or undo history.

**Challenge:** The existing Ctrl bindings used character motions. Cosmic-text 0.18.2's NextWord/RightWord lands at word ends, and its built-in page motions depend on a buffer height while Rutter intentionally keeps the document buffer unbounded. Paging must use wrapped visual rows and the live text body, excluding field annotations. Repeated paging also exposed an upstream layout-cursor edge case: after reaching a wrapped document end, another downward motion could return to an early row.

**Alternatives:** Direct LeftWord/RightWord would retain directional handling but violate the requested next-word-start destination. Giving the editor buffer a viewport height would enable its page motions but introduce a second internal scrolling model alongside Rutter's painting offsets. Reusing Up/Down over a viewport-sized number of visual rows preserves the existing document and editor column behavior.

**Decision:** Add a focused private input-state navigation module. Reuse the existing direct `unicode-segmentation` dependency over borrowed buffer lines; skip separators and empty lines, preserve Unicode word starts and use the shaped paragraph direction to interpret Left/Right consistently with plain arrows. No additional plaintext document copy is needed for word movement, including passwords. Reset the editor's vertical preferred column on horizontal word moves. For pages, traverse `floor(visible_h / line_height)` visual rows, with a minimum of one, retaining Cosmic-text's preferred glyph column across short lines. Advance Rutter's scroll offset and use the existing caret-reveal/clamping path; guard document boundaries before and during traversal. Existing runtime viewport metadata already excludes label/error rows and text padding, so no layout or painting changes are required.

Route word/page movements through the same Shift-anchor path, keeping the anchor when reversing, shrinking to zero or crossing it. Unshifted navigation clears selection. Closed single-line editors consume page keys while retaining caret/selection and parent scroll; open suggestion popups keep their established priority. Application shortcuts still run first and can consume the event. Navigation does not dispatch `on_change` or schedule snapshots. Existing Ctrl+Home/End, Ctrl+Up/Down, ordinary arrows, committed IME insertion, disabled-input routing, password copy/drag restrictions and Command handling remain in place. The new word modifier is explicitly Ctrl on all platforms; no public API signatures change.

**Files Changed:** `src/input/state/navigation.rs`, its registration in `src/input/state/mod.rs`, `src/engine/runner.rs`, `src/engine/runner/input_navigation_tests.rs`, `README.md` shortcut documentation, and this log.

**Validation:** Read AGENTS, widget-design and `docs/WIDGET_DESIGN.md`; inspected shared input state/limits, Cosmic-text motion implementation, application shortcut/modifier routing, IME commit handling, disabled metadata, search/combobox publication and annotation-free wrapping/viewport metrics. Resource-intensive validation ran sequentially with two Cargo jobs, locked/offline resolution and test debug info disabled:

```bash
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib input::state::navigation -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --lib input_navigation -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --lib navigation -- --test-threads=2
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-targets --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=2
cargo fmt --all -- --check
git diff --check
git status --short
```

Early targeted runs caught the wrapped-end paging regression, an affinity-sensitive cursor assertion and test-fixture setup issues (initial undo history, widget-family reuse and opening suggestions); these were corrected. The final targeted `navigation` run passed **33/33**, including **11 new regressions** (six state tests and five runner tests). The first full-suite invocation hit the terminal's 120-second timeout; process inspection confirmed no test/build/Xvfb children remained before retrying sequentially with a longer timeout. The completed full run passed **851 library tests (35 existing ignored), 76 demo-runner tests, 253 integration tests and 3 example tests**. **313 doctests** passed (311 ordinary/compile and two compile-fail). Clippy with warnings denied, formatting and diff checks passed.

Coverage includes exact next-word-start destinations; punctuation/repeated spaces/empty lines; UTF-8, combining marks, CJK and Hebrew RTL; empty/minimal inputs; repeated selection growth/reversal/shrink/cross-anchor across logical lines; wrapped page rows and stable document boundaries; preferred column recovery across short lines; caret visibility at 320/800px text widths and 20/80px short viewports; exact annotation-free runtime height; real runner event routing through consumed/ignored application shortcuts; no navigation callbacks/snapshots; undo without intermediate navigation entries; single-line parent-scroll isolation; password masking/history; disabled publication; open search/combobox selection preservation across republication; and committed IME replacement of a word selection. Existing full-suite geometry/raster checks cover field annotation containment and both themes/scales. No new paint geometry was introduced, so no new raster fixtures were needed.

**Coverage limits and compatibility:** Automated display-dependent checks used isolated Xvfb, not manual desktop or native non-Linux acceptance. No new manual visual, screen-reader or preedit-composition acceptance is claimed. Cosmic-text retains a preferred glyph column rather than a pixel-exact x coordinate for proportional fonts; paging deliberately preserves that existing capability. Single-line page keys now preserve selection instead of clearing it incidentally. No dependencies, version, lockfiles or generated files changed; no migrations or public API breaks. The user's pre-existing `.gitignore` edit was preserved. Nothing staged or committed.

## [2026-10-26T12:21:24-03:00] - Prepare the Table-of-Contents Fix Version and Commit - 0.44.5

**Context:** The user requested a version update and commit for request 63.5 and its viewport/gutter followup, explicitly waiving another test run this time.

**Challenge:** Include the static article, source attribution, layout corrections and regression coverage while synchronizing metadata and leaving the user's `.gitignore` edit outside the commit.

**Decision:** Bump 0.44.4 to 0.44.5 for the example and reading-layout corrections. Let Cargo synchronize Rutter's lockfile version, update README status and use an English fix title without release wording. Preserve existing IDs, navigation controls, callbacks and offline execution. Do not tag or push.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, `examples/widgets/table_of_contents_{demo,article}.rs`, `src/widgets/table_of_contents/styles.rs`, `tests/unit/all_examples_layout_unit_tests.rs` and `tests/unit/table_of_contents_demo_unit_tests.rs`.

**Validation:** `CARGO_BUILD_JOBS=2 cargo check --offline --lib`, `cargo fmt --all -- --check` and `git diff --check` passed sequentially. The manifest/lockfile diff changes only Rutter's version, with no dependency resolution changes. Tests were not rerun, as explicitly requested; prior regression, full-suite and Clippy evidence belongs to the implementation entries below. No new dependencies, public API signatures, stored-data migrations or generated files other than the synchronized lockfile are involved. Source attribution and the viewport minimum-height behavior are documented below and in README.

## [2026-10-26T12:01:42-03:00] - Fill the TOC Reading View and Reserve Its Scrollbar Gutter (63.5 Follow-up) - Unreleased

**Context:** The collapsed dark reading demo left a large empty area below its fixed 420px article viewport, and wrapped paragraphs could paint underneath the scrollbar.

**Challenge:** The shared example page deliberately keeps its outer document intrinsic. Simply growing the TOC cannot fill an indefinite-height parent; its full article also contributed to automatic minimum sizing. Short windows still need reachable navigation and an article viewport, rather than compressed or hidden text. Existing uncommitted article, attribution, README, hierarchy tests, earlier log entry and user `.gitignore` changes were preserved.

**Alternatives:** Changing the shared page's sizing policy would affect every demo. A screenshot-derived height would fail on resize. The selected example-local minimum height keeps the shared page helper intact. Initial sizing regressions exposed both the article's intrinsic minimum contribution and a zero-basis viewport whose 44px minimum overflowed its parent's measured allocation; the final bounded viewport sizing addresses both.

**Decision:** Opt only this page's outer document into `min-height: 100%`, preserving auto/intrinsic height when its header, navigation and minimum viewport exceed the window. Give the TOC auto height and flex growth instead of its earlier fixed 420px viewport. In the shared TOC's bounded/flex viewport style, declare layout overflow hidden (the renderer already clips this scroll viewport), and use the existing 44px minimum for its preferred height and flex basis as well. This prevents the full article from inflating automatic ancestor minima and makes the minimum viewport part of the measured outer document. Fixed-height and intrinsic TOC policies remain intact; no root public API changed.

Reserve physical-right article padding of `SCROLLBAR_W + 2 + spacing::SM` (18 logical pixels): the actual renderer/hit track is 8px wide, inset 2px from the physical right edge in both LTR and RTL, with 8px of clear separation before it. The same padded text width drives layout and rasterization; live heading offsets naturally reflect rewrapping. ID 320, theme control, controlled accordion, two-column option, all 11 headings, paragraphs, attribution and callbacks remain present. No navigation/animation coordinate code was changed.

**Files Changed:** `examples/widgets/table_of_contents_demo.rs`, `src/widgets/table_of_contents/styles.rs`, `tests/unit/table_of_contents_demo_unit_tests.rs`, and this log. The prior article module, README and generic launcher-test changes were retained without further edits.

**Validation:** Applied AGENTS, widget-design and `docs/WIDGET_DESIGN.md`; inspected Git status/diffs, shared page flow, layout core, bounded TOC styles, physical scrollbar paint/hit geometry and existing navigation tests. Resource-intensive commands ran sequentially:

```bash
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --bin rutter table_of_contents_demo -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --bin rutter every_article_link -- --test-threads=2
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-targets --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=2
```

Initial targeted runs failed while resolving the minimum-size issues described above. Another failure identified a raster assertion that sampled a final 4px line-leading fragment of a wrapped heading as if it must contain ink; the check now partitions the complete text allocation into evenly sized bands, preserving ink coverage without demanding glyphs in line leading. The final targeted run passed **6/6** tests. The complete Xvfb run passed **840 library tests (35 existing ignored), 76 demo-runner tests, 253 integration tests and 3 example tests**. Clippy with warnings denied and **313 doctests** passed. Final `cargo fmt --all -- --check`, `git diff --check` and `git status --short` checks passed; status retained the same pre-existing files plus the focused TOC style edit.

Geometry covers **18 page arrangements**: 320/800/1920px widths, 260/700/981px heights and both accordion states. It checks the article's bottom within 1px of the 24px page inset when it fits, no outer double-scroll in those arrangements, exact retained 12/24/32px relationships, padded section bounds, intrinsic article height, and outer scroll reachability when navigation plus minimum article exceed a short viewport. Existing article navigation coverage checks all 11 pointer targets against live rewrapped heading offsets at 272/680px document widths, clamps the destinations, and reaches the last heading and attribution footer. First/last heading and footer raster ink/clipping checks pass in both themes. New **96 raster/reference pairs** cover LTR/RTL, both document widths, both accordion states, first/bottom article offsets, both themes and 1x/1.5x/2x scaling; every gutter pixel matches the same scrollbar/layout without article ink. Existing full-suite keyboard/focus, wheel/drag, TOC runtime and smooth-scroll tests also passed.

**Coverage limits and compatibility:** No manual desktop, real screen-reader or non-Linux acceptance is claimed; display-dependent enabled tests used isolated Xvfb and raster comparisons use software surfaces. The new article tests verify deep destination coordinates, pointer hits and scroll-clamped reachability, not a timed end-to-end keyboard animation through this particular article. The existing runtime/keyboard/smooth-scroll tests provide the interaction coverage. Validation/disabled/popup states do not belong to this reading interface. Bounded TOCs now correctly include their existing minimum viewport in intrinsic ancestor sizing, which can increase an overflowing ancestor's measured document height; this is intentional so short-window content remains reachable. No new dependencies, version, lockfile, generated-file, migration or security changes. No staging or commit.

## [2026-10-26T11:26:43-03:00] - Expand the Table-of-Contents Reading Demo (Request 63.5) - Unreleased

**Context:** Replace the very short TOC sample with a medium-length factual article so smooth scrolling has meaningful destinations, and improve the internal navigation/document separation.

**Challenge:** Retain intrinsic document height, the 420px document viewport, two-column controlled accordion, theme selector, ID 320 and existing accessibility/navigation behavior on narrow and short surfaces. Attribution must remain readable without becoming an extra TOC entry.

**Alternatives:** Copying Wikipedia passages would require treating the reproduced/adapted prose as separately licensed content. An original factual summary provides realistic reading material without importing article prose or media. Changing shared widget spacing would affect unrelated consumers; the example's own style can express the needed relationship.

**Decision:** Store the static original English summary in the focused `table_of_contents_article.rs` example module. Its 11 semantic headings comprise one H1, five H2 sections and five H3 subsections, with 13 distinct paragraphs and a test-enforced 700–1,100-word body. Facts were checked against the actual `functions.webfetch` response for https://en.wikipedia.org/wiki/Solar_System; its footer explicitly identifies Creative Commons Attribution-ShareAlike 4.0. The visible footer credits Wikipedia contributors, identifies the original shortened/reorganized factual summary and source URL, and names the source's CC BY-SA 4.0 license. README explains that no source prose/media is reproduced and the original wording retains the project's existing code license. No revision identifier is asserted. No network access occurs in the example or its tests.

The shared page remains the sole owner of the 24px (`spacing::XL`) header-to-navigation gap. The example owns a new 32px (`TWO_XL`) navigation-to-document gap and 32px between independent article sections; shared section groups retain 12px (`MD`) heading/paragraph gaps. Text remains naturally wrapped and non-shrinking. No core widget, renderer, theme density or navigation runtime changes were needed. The launcher geometry test now recognizes the TOC's navigation and article as separate regions and recursively checks article groups, rather than incorrectly applying compact-group spacing to that boundary.

**Files Changed:** `examples/widgets/table_of_contents_demo.rs`, new `examples/widgets/table_of_contents_article.rs`, new `tests/unit/table_of_contents_demo_unit_tests.rs`, `tests/unit/all_examples_layout_unit_tests.rs`, `README.md`, and this log.

**Validation:** Read AGENTS, widget-design skill, `docs/WIDGET_DESIGN.md`, shared page layout, TOC geometry/styles, target resolution, runtime/focus and existing geometry/hit/raster tests before editing. Resource-intensive commands executed sequentially:

```bash
git status --short
git diff -- .gitignore
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --bin rutter table_of_contents_demo -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-targets --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=2
cargo fmt --all -- --check
git diff --check
git status --short
```

The targeted run passed **5/5** tests (three new regressions plus two existing tests). Geometry covers 320/800px page widths, 260/700px heights and both accordion states (eight combinations), aligned groups, positive text bounds, exact 12/24/32px gaps within 1px tolerance, a 420px viewport and intrinsic content taller than four document viewports. Navigation checks all 11 link hit coordinates against actual heading offsets at 272/680px document widths, clamps each destination while retaining visible heading bounds, and verifies the attribution footer reaches the viewport bottom. Twelve software raster scenes cover first/last destination headings and wrapped attribution in both themes at those widths; text bands contain ink and the navigation gap and area below the document viewport remain clear, without font-shape snapshots.

The first full-suite attempt exceeded the tool's 120-second timeout during library tests; process inspection confirmed it had terminated before retrying. The next attempt passed the library but found the generic launcher test's compact-group assumption at the new navigation/document gap. After the semantic hierarchy-test correction, the final full all-target/all-feature run passed **840 library tests (35 existing ignored), 75 demo-runner tests, 253 integration tests and 3 example tests**, including all launcher layout/theme tests and existing TOC geometry, accessibility, hit, runtime/focus, smooth-scroll and general keyboard/scroll regressions. Warnings-denied Clippy, **313 doctests**, formatting and whitespace checks passed. Final scoped diff/status inspection includes the two new untracked task files, the four modified tracked task files (including this log), and the unchanged pre-existing `.gitignore` edit. Although the user's ignore rules name `decisions`, this existing tracked log remains visible to Git and was updated without staging.

**Coverage limits and compatibility:** New article-specific rasters use 1x scale; the full existing rendering suite also exercises fractional/high-DPI cases, but the article itself was not visually reviewed at 1.5x/2x. No manual desktop, real screen-reader or non-Linux acceptance is claimed; display-dependent enabled tests used isolated Xvfb. New article tests exercise hit targets and destination geometry, not a timed end-to-end keyboard animation; existing runtime/focus/smooth-scroll and keyboard regressions passed. Narrow TOC titles retain the widget's existing single-line ellipsis/accessibility behavior. The article introduces no validation fields, disabled controls or popup states; broader existing coverage passed. No new dependencies, public API/security changes, migration, version bump, lockfile or generated-file changes. No staging or commit was performed.

## [2026-10-26T11:07:54-03:00] - Prepare the Controls Fix Version and Commit - 0.44.4

**Context:** The user requested a version update and commit for request 63.4, explicitly waiving another test run this time.

**Challenge:** Include the authorized internal paint fixes and example focus clearance, synchronize package metadata and preserve the user's unrelated `.gitignore` edit outside the commit.

**Decision:** Bump 0.44.3 to 0.44.4 for the compatible control-rendering fixes. Let Cargo synchronize Rutter's lockfile version, update README status and use an English fix title without release wording. Preserve control hit allocations, popup anchors, callbacks and IDs. Do not tag or push.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, `src/render/mod.rs`, `examples/widgets/controls_demo.rs`, `tests/unit/control_edge_render_unit_tests.rs`, `tests/unit/controls_demo_layout_unit_tests.rs` and `tests/unit/widget_spacing_unit_tests.rs`.

**Validation:** `CARGO_BUILD_JOBS=2 cargo check --offline --lib`, `cargo fmt --all -- --check` and `git diff --check` passed sequentially. The manifest/lockfile diff changes only Rutter's version, with no dependency resolution changes. Tests were not rerun, as explicitly requested; the regression, full-suite and Clippy results below belong to the preceding implementation validation. No new dependencies, public API changes or stored-data migrations are involved; optical changes and shared Select/dropdown rendering effects are documented below. No generated files other than the synchronized lockfile changed.

## [2026-10-26T10:59:19-03:00] - Contain Compact Control Edges and Reserve Demo Focus Space (Request 63.4) - Unreleased

**Context:** After notification and explicit authorization, correct the clipped checkbox/radio edges and thin Select border reported in the Controls demo, including its narrow dark presentation.

**Challenge:** Centered strokes escaped the checkbox/radio bodies at the scroll viewport's start edge. Select clipped its own boundary-centered border and focus outline. Switch normal paint was already contained; its external focus outline still needed local viewport clearance. Preserve field-body hit geometry, popup anchors, IDs and callbacks.

**Alternatives:** Moving the shared page inset or changing global focus painting would affect unrelated demos and controls. Keeping compact-control focus external and giving these demo sections their own safe area preserves the existing focus convention and localizes layout changes.

**Decision:** Inset checkbox and radio stroke paths by half their stroke width, retaining their original body centers, label positions and hit allocations. Inset the Select border by 0.5px and its focus path by 2.5px to contain the shared outline's 1.75px extent plus antialias fringe. This also applies to dropdown-menu triggers that reuse Select painting. Keep the shared focus renderer unchanged. Each Controls demo section owns 8px (`spacing::SM`) padding inside the scroll document; section headings and their controls share the same start edge, while the page title and shared page inset retain their existing positions. Existing 12px within-section and 24px between-section gaps remain. Stroke-path offsets are optical containment corrections, not spacing tokens.

**Files Changed:** `src/render/mod.rs`, `examples/widgets/controls_demo.rs`, `tests/unit/control_edge_render_unit_tests.rs`, `tests/unit/widget_spacing_unit_tests.rs`, `tests/unit/controls_demo_layout_unit_tests.rs`, and this log.

**Validation:** Loaded widget-design, read `docs/WIDGET_DESIGN.md`, inspected existing layout/render/focus/hit/overlay tests, and reviewed the final scoped diff. Resource-intensive commands ran sequentially:

```bash
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib control_edge_render_tests -- --test-threads=2
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib widget_spacing_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --bin rutter controls_demo -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-targets --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features --doc -- --test-threads=2
cargo fmt --all -- --check
git diff --check
git status --short
```

The first raster run failed on the original unchecked checkbox edge, reproducing the issue before production edits. Intermediate raster runs exposed Select focus/antialias and clip-fast-path differences; the final comparison permits at most 8/255 channel difference inside the clip (Skia rounded-edge coverage changes), with exact equality outside it. The final raster test passed its 1,152 clipped/reference pairs across four controls, both themes, 320/469/800px viewport scenarios, 1x/1.5x/2x scales, both value/open states, focus and empty/long localized compact-control labels. Select's reference bypasses its internal clip so truncated paint cannot disappear from both images. Select option text is long; its label remains covered by existing field tests. Switch geometry uses the unchanged filled track, not a speculative normal-stroke fix.

Targeted spacing tests passed **18/18**, including enabled/disabled control paint and allocation-edge hits, Select label/body hit separation and open-popup anchor geometry. Demo tests passed **2/2**, including all seven controls at 320/469/800px widths, 260/700px heights, local horizontal focus clearance and hits after page scrolling. The full all-feature/all-target run passed **840 library tests (35 existing ignored), 72 demo-runner tests, 253 integration tests and 3 example tests**, with no failures. This includes existing compact global-focus, keyboard/scroll/overlay, annotation/validation, menu and all-launcher geometry/raster coverage. Warnings-denied Clippy passed. Doctests passed **313/313**. Final formatting and whitespace checks passed; status showed only these task files and the pre-existing `.gitignore` edit.

**Compatibility and limitations:** No new dependencies, public API changes, serialized-data changes, migrations or security-policy changes. Hit allocations, body coordinates, Select popup anchors, callbacks, manual IDs and the Switch's label-before-track ordering are preserved. Compact-control outlines remain intentionally external and require clearance from their containing view; this demo now explicitly provides it. Normal checkbox/radio optical outer dimensions now match their declared 18px bodies, and Select borders/focus are intentionally fully visible inside the allocation. Linux software raster/Xvfb checks are not manual visual, physical-device, screen-reader or non-Linux acceptance; those were not performed in this headless workflow. No version bump, lockfile or generated-file edits. The user's `.gitignore` changes are preserved; nothing is staged or committed.

## [2026-10-26T10:35:17-03:00] - Prepare the Carousel Fix Version and Commit - 0.44.3

**Context:** The user requested a version update and commit for request 63.3 and its weighted-navigation followup, explicitly waiving another test run this time.

**Challenge:** Include both carousel fixes and their regression coverage while synchronizing package metadata and leaving the user's unrelated `.gitignore` edit outside the commit.

**Decision:** Bump 0.44.2 to 0.44.3 for the navigation corrections. Let Cargo synchronize the lockfile's Rutter version, update README status and use an English fix title without release wording. Preserve configurable snapping, explicit selection callbacks and weighted selection placement. Do not tag or push.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, `examples/widgets/carousel_demo.rs`, `src/engine/runner.rs`, `src/widgets/carousel/{config.rs,state.rs}` and `tests/unit/carousel_runner_unit_tests.rs`.

**Validation:** `CARGO_BUILD_JOBS=2 cargo check --offline --lib`, `cargo fmt --all -- --check` and `git diff --check` passed sequentially. The manifest/lockfile diff changes only Rutter's version, with no dependency resolution changes. Tests were not rerun, as explicitly requested; earlier test and Clippy results in the entries below belong to the implementation validation, not this version update. No new dependencies, public API signatures or stored-data migrations are involved; the intentional selection/reveal and keyboard-origin behavior changes are documented below. No generated files other than the synchronized lockfile changed.

## [2026-10-26T09:46:12-03:00] - Extend Viewport-Based Keyboard Origin to Weighted Carousels - Unreleased

**Context:** The followup to request 63.3 requires weighted keyboard navigation to follow the current viewport after scrolling an explicit selection out of view, matching uncontained navigation.

**Challenge:** Distinguish stale selection from still-visible weighted transition frames without changing weighted selection placement or turning wheel movement into selection callbacks.

**Decision:** Apply the existing frame-visibility filter in `CarouselState::current_index` to both layouts. Keep a visible explicit selection as the keyboard origin, including partially visible entering frames; otherwise use the viewport's rounded prominent index. Weighted `select` continues positioning its target in the prominent slot. Document the shared navigation rule on `CarouselConfig`. Retain the historical uncontained entry below as the record of the earlier scope. No spacing, layout, typography or painting changes are required for this extension.

**Files Changed:** `src/widgets/carousel/state.rs`, `src/widgets/carousel/config.rs`, `tests/unit/carousel_runner_unit_tests.rs`, and this log. The runner regression file remains untracked from the preceding work; existing request 63.3 runner/demo edits are preserved.

**Validation:** Loaded the widget-design skill and read `docs/WIDGET_DESIGN.md`; reviewed shared frame geometry, directional hit testing, callback dispatch and the final diff. Ran resource-intensive checks sequentially, with no detached work:

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --lib carousel -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --lib -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --test carousel_widget_tests -- --test-threads=2
cargo fmt --all -- --check
git diff --check
git status --short
```

The initial targeted run passed 53 tests and failed the unfinished weighted runner regression because it incorrectly expected duplicate selection callbacks at collection boundaries. Corrected the regression to require unhandled/no-callback boundary arrows, preserving established behavior; the targeted rerun passed **54/54**. The all-feature library suite passed **838 tests, with 35 existing ignored and no failures**. Carousel integration tests passed **7/7**; warnings-denied all-target/all-feature Clippy passed. The first final format check found one assertion needing wrapping; `cargo fmt --all` and the subsequent format/whitespace checks passed. Weighted state coverage checks fractional prominent-index rounding, stale selection retention without callbacks, a partially visible entering selection, and visible source item 3 taking priority over prominent item 4. The runner regression exercises actual directional layout hits and application callbacks in LTR/RTL at 320/800px widths in a short 100px viewport: click, forward/reverse fractional wheel input, both arrow directions, visible-selection priority at position 4.25, Home/End, tail return and no duplicate boundary callbacks. The targeted/full library runs also pass the existing 48-case uncontained selection raster matrix across both themes and 1x/1.5x/2x scales; this is not new weighted raster evidence.

**Compatibility and limitations:** The weighted keyboard origin intentionally changes only when the explicit selection is no longer visible. Weighted selection placement, wheel callback behavior, public signatures, IDs, focus ownership, accessibility metadata and configuration formats are preserved. No new dependencies, migration, security-policy changes, version bump, lockfile or generated-file changes. `.gitignore` is preserved; nothing is staged or committed. All requested automated checks ran; full binary/demo/doctest suites were not rerun for this followup (the broader test run here is explicitly `--all-features --lib`). Automated Linux in-memory-window/Xvfb coverage is not manual visual, physical native input-event, real screen-reader or non-Linux acceptance. No new weighted theme/scale, long-label, disabled or focus-paint matrix was added because rendering is unchanged; validation-error and popup states do not apply to this carousel interaction change.

## [2026-10-25T22:00:17-03:00] - Restore Free Uncontained Carousel Navigation (Request 63.3) - Unreleased

**Context:** Selecting a visible uncontained carousel card moved it into the leading slot, while keyboard navigation after scrolling could return to an old offscreen selection. The demo also explicitly enabled snapping.

**Challenge:** Keep explicit source-item selection, callbacks and painted highlights aligned without treating wheel movement as selection; preserve fractional offsets, mirrored geometry, trailing clamps, large indices and weighted-carousel behavior.

**Decision:** For uncontained layouts, retain the viewport position when the selected item's frame intersects the viewport, including partially visible cards. Reveal an offscreen target at the nearest edge: leading alignment for earlier targets, trailing alignment for later targets, clamped to the collection's scroll range. Reuse carousel frame geometry to determine visibility. Keyboard navigation retains a visible explicit selection as its origin and otherwise uses the current viewport's prominent index. This changes only crate-private state/runner signatures. Weighted selection retains its existing leading/prominent positioning and selection-origin behavior. The uncontained demo now uses free fractional scrolling and a truthful status caption; IDs 810/811 and callbacks are preserved. Existing card spacing, page/group composition and painting remain suitable for this interaction fix; no spacing or typography changes were needed. Document the intentional interaction behavior on `CarouselConfig` and clarify that opt-in scroll snapping remains supported independently of selection.

**Files Changed:** `src/widgets/carousel/{state.rs,config.rs}`, `src/engine/runner.rs`, `examples/widgets/carousel_demo.rs`, `tests/unit/carousel_runner_unit_tests.rs`, and this log.

**Validation:** Loaded the widget-design skill and read `docs/WIDGET_DESIGN.md` before editing; reviewed geometry, painting, hit mapping and composition again at completion. Resource-intensive commands ran sequentially:

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --lib carousel -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --check
git status --short
```

The targeted command passed 51 tests initially and 52 after completing reverse/tail, RTL and actual layout-hit coverage. The first full-suite invocation was interrupted by the shell's 120-second timeout during compilation; process inspection confirmed termination before retrying with a longer timeout. The complete retry passed **836 library tests (35 existing ignored), 71 binary/demo tests, 253 integration tests (including all 7 carousel integration tests), and 313 doctests**. Warnings-denied Clippy, formatting and whitespace checks passed. Eight new regressions cover visible second/third and partially visible selection, free fractional wheel movement without callbacks, keyboard origin after scrolling away from selection, reverse input, Home/End, fractional trailing clamp, opt-in snapping and exact source indices through `usize::MAX`. Runner tests exercise published runtime caches, stateful hit testing, selection dispatch and application callbacks using an in-memory window and disposable Xvfb clipboard service. RTL wheel/key mapping is composed explicitly with state rather than changing the application's global locale. The raster test checks **48 selection comparisons** across 320/800px allocations, a short 100px viewport, LTR/RTL, both themes, and 1x/1.5x/2x scaling: every changed pixel must belong to the selected source card's horizontal bounds (<=1 logical px tolerance), and the highlight must actually change. Hits at all intersecting frame centers resolve to their source indices in the same directional Taffy tree. Existing focus-owner, offscreen focus-fallback, weighted rendering/hits, accessibility and demo responsive/scroll tests also pass.

**Compatibility and limitations:** Public constructors, configuration types, IDs and callbacks are compatible. Uncontained selection intentionally stops promoting visible items to the first slot; keyboard origin intentionally follows the viewport when explicit selection is offscreen. Scrolling never emits selection. Explicit `with_item_snapping(true)` still snaps scroll input, while selecting an already-visible card preserves its offset. No migration, new dependency, security-policy change, version bump, lockfile or generated-file change is involved. The unrelated user `.gitignore` edit is untouched; nothing is staged or committed. Automated Linux software-raster/Xvfb evidence is not manual visual, real screen-reader, full native RTL input-event or non-Linux acceptance. The new raster matrix uses unfocused enabled cards and representative bilingual labels, not a dedicated focus/disabled/arbitrarily-long-text matrix; carousel validation-error and popup states do not apply to this fix. No manual display review was performed.

## [2026-10-25T21:37:46-03:00] - Prepare the Calendar Fix Version and Commit - 0.44.2

**Context:** The user requested a version update and commit for request 63.2, explicitly waiving another test run this time.

**Challenge:** Synchronize package metadata while retaining the calendar fix's prior validation evidence and leaving the user's `.gitignore` edit outside the commit.

**Decision:** Bump 0.44.1 to 0.44.2 for the calendar rendering correction. Let Cargo synchronize Rutter's lockfile version, update README status, and commit the fix and regression tests with an English title without release wording. Do not tag or push. The composed-tree and default foreground compatibility considerations remain documented in the preceding fix entry below.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, `src/widgets/calendar/{widgets.rs,styles.rs,widget_tests.rs}`, `src/render/mod.rs`, `src/widget/mod.rs`, `tests/calendar_widget_tests.rs` and `tests/unit/button_content_render_unit_tests.rs`.

**Validation:** `CARGO_BUILD_JOBS=2 cargo check --offline --lib`, `cargo fmt --all -- --check` and `git diff --check` passed sequentially. Reviewed the manifest/lockfile diff: only Rutter's version changed, with no dependency resolution changes. Tests were not rerun, as explicitly requested; the full-suite, targeted raster and Clippy results below belong to the preceding fix validation, not this version update. No new dependencies or generated files other than the synchronized lockfile were introduced.

## [2026-10-25T21:30:14-03:00] - Restore Complete Calendar Labels and Responsive Headings (Request 63.2) - Unreleased

**Context:** The Portuguese May 2028 screenshot showed only days 1–9, truncated Sunday (`Do` instead of `Dom`), and clipped month/year text.

**Challenge:** Generic button painting reserves 32 logical pixels horizontally, leaving insufficient text space in seven-column calendars. Calendar text also used character-count width estimates and fixed estimated heights instead of the paragraph renderer's real intrinsic metrics. The demo has only 272px of calendar width at a 320px viewport, so restoring intrinsic month/year widths also requires a genuine navigation safe area.

**Alternatives:** Keeping generic day buttons would require changing their padding globally. A fixed wider heading would still collide with navigation in narrow layouts. Calendar-owned button content and wrapping the existing heading row keep the density local and preserve all four navigation targets.

**Decision:** Use centered, intrinsically measured `ButtonContent` day labels at the existing built-in 16px body size. Remove estimated widths/heights from month, bold year and weekday labels. Let the month/year row wrap with its existing 4px sibling gaps and natural height; prevent the 34px navigation buttons from shrinking. Retain the dense calendar's 8px outer padding, 4px grid gaps and 36px day targets rather than changing theme spacing. To preserve primary/on-primary contrast, muted adjacent-month labels and hover colors, default `ButtonContent` content foreground now follows the existing text-button variant colors; explicit child text colors still override it. This foreground behavior is documented on the public variant.

**Files Changed:** `src/widgets/calendar/{widgets.rs,styles.rs,widget_tests.rs}`, `src/render/mod.rs`, `src/widget/mod.rs`, `tests/calendar_widget_tests.rs`, `tests/unit/button_content_render_unit_tests.rs`, and this log.

**Validation:** Loaded the widget-design skill and read `docs/WIDGET_DESIGN.md` before editing; reviewed geometry, composition, containment and interaction evidence again at completion. Commands executed sequentially (including development reruns):

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --test calendar_widget_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --test calendar_widget_tests open_date_picker_matches -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib button_content_render_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --example native_popup_clock -- --test-threads=2
cargo fmt --all -- --check
git diff --check
git status --short
```

The complete all-feature run passed **828 library tests (35 existing ignored), 71 binary/demo tests, 253 integration tests (including all 7 calendar tests), and 313 doctests**. The separately targeted popup and foreground tests passed (1 each), all 3 native clock example tests passed, and warnings-denied Clippy passed. Initial development runs exposed a private focus accessor in the integration test (moved the legacy-ID comparison into calendar unit tests), fractional-scale paragraph edge quantization, and an incorrect disabled-hover expectation in the new foreground test; these were resolved before the full successful run. Reference raster comparisons allow at most 12/255 RGB edge-coverage difference between unbounded and bounded Skia paragraphs, while requiring complete intrinsic width/height, nonempty reference glyphs and comparing every pixel around each label. Popup-versus-standalone content comparison is exact.

Coverage includes Portuguese May 2028, Portuguese `Setembro` and English `September`; full labels 9/10/28/31, `Dom`/`Sun`, month and bold year; 272/320/340/800px calendar allocations, both themes and 1x/1.5x/2x scaling (72 standalone raster/geometry cases). The 272/340px cases represent usable demo calendar widths at 320/800px viewports. Geometry checks recursively reject sibling intersections and out-of-parent children with <=1px rounding tolerance and require positive dimensions. All 42 day callbacks, accessible labels, selected/current/adjacent variants and unique focus/hit owners are checked at each width. Unit coverage compares each new day control's focus ID with its legacy Button ID at the same path and validates month reconstruction stability. Open Portuguese date-picker content matches the validated standalone raster across both themes/scales and both demo widths in a 420px-high viewport (12 cases), with exact date hits for 9/10/28/31. Foreground tests cover all button variants, hover, focus, disabled compositing, custom accents and explicit text colors (48 cases). Existing all-demo responsive/scroll and native short-popup tests also pass.

**Compatibility and limitations:** Calendar constructors, labels, callbacks and navigation/day control paths are retained; day nodes change from `Button` to `ButtonContent` with new descendant container/text accessibility leaves. Legacy day focus IDs are preserved, but downstream code inspecting composed enum trees or comparing strict snapshots from the old implementation must account for the new structure. Other uncolored `ButtonContent` descendants now use variant foreground colors; explicit colors are retained. Calendar day typography is explicitly 16px (matching built-in body typography), rather than the generic button's runtime `Theme.font_body`. No stored-data migration, dependency, security-policy, version, lockfile or generated-file changes are involved. Software raster tests and disposable Xvfb suite execution are automated Linux evidence, not manual visual, real screen-reader or non-Linux acceptance. Arbitrarily long custom locale strings, RTL calendar rendering, a dedicated calendar Tab/Shift+Tab traversal scenario, and calendar-specific disabled/error UI were not added to this matrix; calendars have no native validation-error state. The unrelated `.gitignore` edit is preserved, and nothing is staged or committed.

## [2026-10-25T20:41:09-03:00] - Prepare the Tab Outline Fix Version and Commit - 0.44.1

**Context:** The user requested a version update and commit for request 63.1, explicitly waiving another test run this time.

**Challenge:** Synchronize version metadata without changing dependency resolution and preserve the user's unrelated `.gitignore` edit outside the commit.

**Decision:** Bump 0.44.0 to 0.44.1 because this is a backward-compatible rendering fix. Let Cargo update the lockfile's Rutter version, update README status and retain the earlier regression evidence below. Commit the fix and regression coverage with an English title without release wording; do not tag or push.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log, `src/render/mod.rs` and `tests/unit/focus_ring_render_unit_tests.rs`.

**Validation:** `CARGO_BUILD_JOBS=2 cargo check --offline --lib`, `cargo fmt --all -- --check` and `git diff --check` passed sequentially. The manifest/lockfile diff changes only Rutter's version; no dependency changes or other generated files are involved. Tests were not rerun, as explicitly requested; the prior 2 render tests, 67 integration tests and all-target/all-feature Clippy results belong to the preceding fix validation, not this version update. No new API compatibility, security or migration concerns were introduced.

## [2026-10-25T19:59:25-03:00] - Remove the Selected Tab's Redundant Outline - Unreleased

**Context:** Request 63.1 asks to remove the enclosing indicator around the selected tab, which already has an underline.

**Challenge:** The enclosing indicator is the focus outline, also shown after a pointer click. Removing all tab focus painting would hide keyboard focus when it moves to a tab that has not been selected.

**Decision:** Suppress the outline only when the focused tab is the active tab. Preserve the existing underline, label colors, geometry, hit targets, focus IDs, callbacks and outline on focused inactive tabs. No spacing or public API changes are needed.

**Files Changed:** `src/render/mod.rs`; `tests/unit/focus_ring_render_unit_tests.rs`; this log.

**Validation:** The new raster regression reproduced the original defect before the fix and passed afterward. It compares focused-selected and unfocused rendering pixel-for-pixel, checks the retained underline and verifies that inactive focus remains visible for both tab indices, light/dark themes, 320/800px widths and 1x/1.5x/2x scaling in a 48px-high strip. Commands run sequentially:

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib focus_ring_render_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --test phase4_integration_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
git diff --check
```

Both focus-render tests and all 67 phase-four integration tests passed, as did formatting and warnings-denied Clippy. The full test suite was not rerun for this localized paint condition. Manual visual, real screen-reader and non-Linux acceptance were not performed; long/localized tab labels and unrelated disabled/error/popup states were not added to this regression matrix. No dependencies, package version, lockfile or generated files changed. The user's existing `.gitignore` modification remains untouched; no commit was requested.

## [2026-10-25T19:05:41-03:00] - Prepare the ComboBox Version Update and Commit - 0.44.0

**Context:** The user requested a version update and a commit of requests 62 and 62.1, without release/version wording in the commit title.

**Challenge:** Include the complete ComboBox implementation and rendering fixes while synchronizing package metadata, preserving historical validation entries and leaving the user's `.gitignore` change outside the commit.

**Decision:** Advance the experimental pre-1.0 minor version from 0.43.0 to 0.44.0 for the new widget/API. Update the authoritative manifest and let Cargo refresh only Rutter's lockfile version entry. Update README project status and preserve prior migration guidance. Use an English feature commit describing each committed file, with a BREAKING CHANGE footer for downstream exhaustive `Widget` matches. Do not add release wording to its title, create a tag, push or publish packages.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log; the commit also includes the ComboBox source, engine/render/accessibility integration, responsive demo and regression tests described in the preceding entries.

**Validation:** Commands actually executed after the version update, sequentially:

```bash
CARGO_BUILD_JOBS=2 cargo check --offline --all-targets --all-features
git diff -- Cargo.toml Cargo.lock
cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --example native_popup_clock -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
```

The 0.44.0 suite passed **825 library tests (35 existing ignored), 71 binary/demo tests, 250 integration tests and 313 doctests**. All **3 native clock example tests** passed. Formatting, all-target/all-feature check and warnings-denied Clippy passed. The manifest/lockfile diff changes only Rutter's version; no dependency resolution changes. Disposable Xvfb isolates clipboard/display state. Manual visual, real screen-reader, opt-in native/compositor, non-Linux and fork-only acceptance were not performed. System-font coverage requirements and the exhaustive-match source compatibility concern remain documented. No stored-data migration or new dependency is needed. The lockfile is the only generated metadata changed; vendor files and `.gitignore` are untouched by this task.

## [2026-10-25T18:39:31-03:00] - Fix ComboBox Glyph Fallback and Dropdown Affordance - Unreleased

**Context:** Request 62.1 reports missing-character rectangles and requests an open/closed chevron with a small square backing, matching the supplied right-hand dropdown reference.

**Challenge:** ComboBox labels and suggestion rows used a single Skia typeface without per-script fallback or Arabic shaping, while the editor already used cosmic-text. Moving the indicator from the leading edge must also change text reservation, pointer coordinates and drag exclusion, not only its painted position.

**Alternatives:** Replacing multilingual strings or forcing a single font would hide the defect and still fail for other scripts. Per-character font substitution would not provide contextual shaping. Reuse the retained Skia paragraph font collection instead of constructing font managers per row or adding another text dependency.

**Decision:** Add bounded single-line paragraph rendering with system font fallback, shaping, explicit direction/start alignment, flattened line breaks, ellipsis and clipping. Use it for ComboBox labels/errors, shared search-popup rows/no-results feedback and shared editor placeholders. Keep editable values on cosmic-text and retain existing annotation/body allocations. Do not bundle fonts or modify system font configuration.

Paint a physical-right square dropdown button with an opaque surface, subtle backing and thin border. Reuse the existing font-independent Select chevron; derive its direction from actual root popup collection so dismissal, selection, blur and clipped anchors show the closed state. Share square geometry between painting and pointer toggling, reserve trailing editor width without shifting its origin, apply the same width to disabled presentation, and exclude the button from text dragging. The square is a control dimension (32px maximum, 4px inset, reduced for shorter/narrower bodies), not a spacing-token substitution. Preserve one focus owner and existing keyboard/accessibility behavior. Physical-right placement in RTL deliberately follows the supplied reference; annotations and popup text still honor writing direction.

**Files Changed:** `src/widgets/combo_box/mod.rs`; `src/render/{mod,rich_text,field,image_cache,search_overlay}.rs` and search-overlay collector direction; `src/engine/{mod,runner}.rs` and `runner/pointer_region.rs`; ComboBox runner/raster tests, rich-text renderer tests and search-overlay render fixtures; `README.md`; this log. The earlier request 62 implementation remains uncommitted and intact.

**Validation:** Final commands actually run sequentially:

```bash
cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --example native_popup_clock -- --test-threads=2
```

The root suite passed **825 library tests (35 existing ignored), 71 binary/demo tests, 250 integration tests and 313 doctests**; the native clock example passed **3 tests**. Formatting, all-target/all-feature check and warnings-denied Clippy passed. Targeted implementation validation also passed 49 search tests, 22 spacing tests, 10 rich-text renderer tests and both ComboBox integration tests.

The fallback regression registers a primary Latin face lacking a CJK glyph, verifies that negative control, and asserts zero unresolved glyphs for mixed Japanese/Arabic paragraphs after layout. It also checks Arabic run direction, flattened controls, single-line ellipsis, explicit inline-start alignment and bounded raster ink. This intentionally exercises installed system-font fallback: the test requires Latin, CJK and Arabic coverage and reports that prerequisite rather than silently skipping. ComboBox raster checks cover closed/open arrow differences, square backing, label/error allocations, 320/800px widths, both themes, RTL and 1x/1.5x/2x scales. Runner tests check keyboard/pointer toggling, Escape/selection/blur, exact toggle hits, unchanged caret origin, text dragging and disabled text width; shared popup tests retain short-viewport, live-scroll and clipping coverage. Disposable Xvfb isolates clipboard/display resources. No manual visual review, live screen-reader acceptance, opt-in native/compositor or non-Linux execution was performed.

Compatibility: the request 62 public ComboBox API and source-index callbacks are unchanged. Its toggle moves from the leading edge to the right; shared search-popup text and input placeholders now shape/ellipsize using paragraph metrics. Font coverage still depends on installed fonts, as documented in the README. No dependencies, version, lockfile, vendor or generated-file changes. The user's `.gitignore` edit is untouched; nothing staged, committed or pushed.

## [2026-10-25T15:18:34-03:00] - Add a Controlled Editable ComboBox - Unreleased

**Context:** Request 62 adds a ComboBox using existing input, search and selection infrastructure.

**Challenge:** Reuse text editing, matching and popup behavior without inheriting SearchBar's nonempty-query requirement, truncated source or Home/End list navigation, and without confusing active hover with committed selection.

**Alternatives:** Composing a TextInput with focusable buttons in a generic Popover would duplicate editor-owned popup navigation and accessibility relationships. Reusing SearchBar unchanged would prevent empty-query browsing and consume ordinary caret navigation. A dedicated widget variant with a shared internal suggestion policy keeps existing controls compatible.

**Decision:** Add `rutter::combo_box::ComboBox` configuration and `Widget::combo_box(id, query, on_change, options, style)`. The application owns draft text and committed source index; selection reports the original source index and the application publishes the canonical label. Unmatched drafts remain valid editor content; blur, Tab and Escape never commit. Reuse controlled TextInput synchronization, input limits, SearchMatcher, search runtime/overlay collection, Select popup geometry and AccessKit list semantics. Keep all ComboBox matches while limiting only its visible row window. Opening, selection, dismissal, wheel navigation and active-descendant reveal retain editor focus. Keep modified keys and Home/End/Left/Right in the editor. Reserve label/error rows and anchor the popup to the actual body using live scroll offsets. Keep disabled presentation without input or selection actions. The 24px leading indicator inset is an adornment dimension, not group spacing; its physical placement intentionally shares existing leading-editor pointer coordinates, including in RTL layouts. Localized annotation direction still follows layout direction.

Add a responsive launcher demo with canonical selection, draft filtering, clear/reset, long/localized labels, validation and a disabled field. Use shared page/section/wrapping helpers and spacing tokens; extend the example inventory rather than weakening its geometry assertions.

**Files Changed:** `src/widgets/combo_box/mod.rs`; widget variants/identity/exports; engine input and suggestion runtime, runner keyboard/pointer/focus routing and scroll geometry; layout field insets, rendering, popup collection/layout and accessibility; `examples/widgets/combo_box_demo.rs` and launcher registration; ComboBox API/runner/accessibility/overlay regression tests and shared example inventory; `README.md`; this log.

**Validation:** Final validation commands actually executed sequentially:

```bash
cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --example native_popup_clock -- --test-threads=2
```

The complete root suite passed **821 library tests (35 existing ignored), 71 binary/demo tests, 250 integration tests and 313 doctests**; the native clock example passed **3 tests**. Formatting, all-target/all-feature check and warnings-denied Clippy passed. An initial full-suite invocation exceeded the tool's 120-second timeout during compilation; after verifying that no build/test process remained, the same command completed with a longer timeout. Disposable Xvfb isolated display/clipboard state from the inherited desktop.

Coverage includes empty-query tail-option browsing, ranked original-index selection, Enter single activation, Escape/Tab/Shift+Tab draft retention, caret/modifier routing, controlled echoes/external replacement, IME commit, wheel interception, indicator toggling, disabled interaction and accessible active-versus-committed options. Geometry/raster checks sample 320/800px widths, 120/240px popup viewports, both themes and 1x/1.5x/2x scaling, long labels/errors, focus, annotation/body hit coordinates and RTL annotations. Live scrolling moves popup anchors and suppresses fully clipped triggers without relayout. The shared demo inventory also checks short/tall documents, spacing, wrapping and theme safe areas. These are software-rendered/runner checks, not manual GUI, real screen-reader, opt-in native/compositor or non-Linux acceptance; those remain unperformed.

Compatibility: existing Select/SearchBar constructors, literals and behavior remain supported. The public `Widget::ComboBox` variant requires downstream exhaustive-match updates; no persisted-data migration is needed. Keep borrowed option order stable while assistive actions may be queued. No dependencies, version, lockfile, vendor or generated-file changes. The user's `.gitignore` modification remains untouched. Nothing staged, committed or pushed for this request.

## [2026-10-25T14:07:27-03:00] - Prepare the 0.43.0 Release Commit - 0.43.0

**Context:** The user requested a version update and a commit of the completed Color Picker and widget-design work.

**Challenge:** Synchronize package metadata without changing dependency resolution, include the new source/skill/test files, and exclude the user's unrelated `.gitignore` edit.

**Decision:** Advance the experimental pre-1.0 release from 0.42.0 to 0.43.0, following the repository's minor-release sequence for feature/API changes. Change the authoritative Cargo manifest and let Cargo refresh its generated lockfile entry. Document the release and source migrations in the README: direct TextInput literals require `model_value`, exhaustive layout-context matches require `Field`, and annotated fields require additional allocation. Preserve historical Unreleased validation entries, vendor code and global OpenCode configuration. Use an English commit with per-file descriptions and a BREAKING CHANGE footer; stage only explicit task paths, never `.gitignore`. No tag, push or package publication is requested.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `README.md`, this log; the requested commit also includes the implementation, examples, design skill/configuration and regression tests described in the preceding entries.

**Validation:** Commands actually run after the version update, sequentially:

```bash
CARGO_BUILD_JOBS=2 cargo check --offline --all-targets --all-features
git diff -- Cargo.toml Cargo.lock
cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --example native_popup_clock -- --test-threads=2
```

The versioned full root suite passed **811 library tests (35 existing ignored), 70 binary/demo tests, 248 integration tests and 312 doctests**. All three native clock example tests also passed. Formatting, all-target/all-feature check and warnings-denied Clippy passed. The manifest/lockfile diff changes only Rutter's own version to 0.43.0; no dependencies were added, upgraded or removed. The lockfile is the only generated metadata changed. Disposable Xvfb isolates display/clipboard state. Manual visual, live assistive-technology, opt-in compositor/native, non-Linux and fork-only acceptance remain unperformed as documented above; no inherited desktop was driven.

## [2026-10-24T08:57:28-03:00] - Establish Widget Design Skill and Responsive Example Layouts - Unreleased

**Context:** Request 61 establishes a permanent, reusable design workflow and applies it to all 30 launcher demos plus the native popup clock; the user explicitly included widget internals.

**Challenge:** Larger gaps alone could not fix mismatches between measured and painted text, annotations outside field allocations, compressed documents, or overlays and keyboard focus retaining document coordinates after scrolling. Preserve widget identity, callbacks, controlled text, accessibility and the earlier Color Picker work.

**Alternatives:** Example-only spacing changes would leave shared painting and interaction defects intact. The user selected the broader internal correction instead. Use a project-local skill and an explicit instruction document rather than modifying global OpenCode configuration or relying on the ignored local AGENTS file.

**Decision:** Add public logical-pixel spacing tokens (4/8/12/16/24/32/48), a framework-independent `widget-design` skill and an objective design standard loaded by `opencode.json`. Assign spacing to page/section/group owners instead of globally enlarging margins. Migrate all 31 example sources, grouping related controls, promoting semantic titles, bounding fluid widths, providing wrapped-row gaps and preserving intrinsic document height inside scroll viewports. Reserve a real header safe row for the theme action.

Share paragraph measurement/painting for padded Text/Heading. Reserve bounded label/error rows inside field allocation without adding ID-bearing nodes, share control-body geometry across paint/editor/pointer/select paths, bound long checkbox/radio/button text, and keep full validation feedback and invalid state in AccessKit. Preserve Auto/stretch and parent-relative percentage sizing rather than replacing Auto with a fixed body height. Absolute length heights/min/max remain body-relative with annotation space added. Resolve annotation direction from the layout node; use grapheme-safe ellipsis for text buttons without clipping their frames or focus rings.

Reconcile retained viewport geometry from live scroll offsets even without a layout rebuild. Popover anchors track nested scrolls; clipped/collapsed triggers suppress presentation while retaining logical open/dismissal state. Reveal focused controls inside-out through ancestor scroll viewports on Tab/Shift+Tab, isolate portaled content from document scroll ancestors, and cancel conflicting smooth scrolls when focus reveal moves a viewport. Place page overlays after document siblings for paint/hit priority and stop empty modal/dialog card space from leaking pointer interactions to underlying controls.

**Files Changed:** `.opencode/skills/widget-design/SKILL.md`, `opencode.json`, `docs/WIDGET_DESIGN.md`, `src/spacing.rs` and exports; `examples/widgets/{layout,theme_selector,mod}.rs` and all launcher demos; `examples/native_popup_clock.rs`; layout/render field modules and paragraph/button rendering; `src/accessibility/mod.rs`; `src/engine/{mod,runner,scroll_runtime}.rs`; spacing, page-overlay, example-layout and runner-scroll regression tests; existing semantic demo test lookups; `README.md`; this log.

**Validation:** All resource-intensive operations ran sequentially. Final commands actually executed:

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --lib task61_ -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --bin rutter page_overlay_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --bin rutter focused_form_error -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --lib widget_spacing -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --example native_popup_clock -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
python3 -m json.tool opencode.json
cargo fmt --all -- --check
git diff --check
git diff --exit-code -- Cargo.toml Cargo.lock ':(glob)vendor/**'
git diff --cached --exit-code
git status --short --untracked-files=all
```

Final root results: **811 library tests passed (35 existing ignored), 70 binary/demo tests, 248 integration tests and 312 doctests**; all result summaries were inspected. The native clock example's **3 tests** also passed. Targeted checks passed **22 spacing/accessibility/layout/render/engine tests, 9 runner scroll/focus/popover tests and 2 open-modal/dialog raster/pointer tests**. All-target/all-feature check, warnings-denied Clippy, formatting and Git checks passed. JSON syntax was validated and instruction paths/skill frontmatter reviewed against the OpenCode configuration guidance; actual startup discovery requires restarting OpenCode.

The example inventory checks real views at 320/800px widths and 260/700px heights, both themes, grouping/alignment/wrap/scroll reachability and title raster safe areas, including both multi-window surfaces. Additional tests cover form tabs/errors/long content, native popup Close reachability, field Auto/stretch/length/percentage/min/max, disabled and sensitive accessibility, RTL annotations, representative button raster scales 1/1.5/2x, actual runner Tab/Shift+Tab/activation/IME, wheel/page/drag/smooth scrolling, nested clips, clipped popover dismissal/restoration and overlay interaction isolation. Whole-example raster coverage is at 1x; representative internal tests do not establish every example at every scale.

Intermediate validation exposed and corrected a narrow Live HEX overflow, a native size type mismatch, strict Clippy findings, and an initial overlay test attempting to import private card geometry. The overlay test now identifies opaque pixels by transparent-backed rendering without exporting internals. After correcting overlay stacking, the full suite found a form test assuming the viewport was the final root child; it now finds the semantic ScrollView while preserving all annotation and pointer assertions. An earlier full-suite run exceeded a 120-second timeout; the final full run completed with a longer timeout.

Compatibility: `layout::RutterContext` gains a public `Field` variant, requiring downstream exhaustive-match updates. Annotated fields need additional total height in custom fixed layouts, and wrapped/padded text now follows its actual content box. These intentional layout/source changes are documented; no persisted-data migration is needed. No new dependencies, version, lockfile, vendor or generated-file changes. The preexisting `.gitignore` edit and earlier uncommitted work were preserved; nothing staged, committed or pushed. The disposable Xvfb harness isolated display/clipboard/session state. Manual GUI/visual acceptance, live assistive-technology acceptance, opt-in native/compositor suites, non-Linux execution and fork-only suites were not performed; automated tests do not establish those checks. OpenCode must be quit and restarted to discover the new skill/configuration.

## [2026-10-24T00:58:18-03:00] - Show Preview Checkerboard Only at Zero Alpha - Unreleased

**Context:** For request 60.2, the user explicitly selected a uniform color-preview background with checkerboard only at exactly zero alpha, leaving the alpha adjustment strip unchanged.

**Challenge:** Keep partial transparency meaningful against both themes without incorrectly classifying a small positive model alpha as zero after conversion to eight-bit paint values.

**Decision:** In the shared preview painter used by the picker and standalone `color_swatch`, composite positive-alpha colors over `theme.surface`; reserve checkerboard for `color.rgba()[3] == 0.0`. Test the original normalized model alpha, not an epsilon or rounded byte. Preserve the alpha strip's checkerboard/gradient, preview border, state, callbacks and public signatures. Update current API/README descriptions while preserving historical development entries.

**Files Changed:** `src/widgets/color_picker/{paint,widgets,widget_tests}.rs`; `tests/color_picker_widget_tests.rs`; `README.md`; this log.

**Validation:** All resource-intensive commands ran sequentially. Commands actually executed:

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features color_picker -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --test color_picker_widget_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
cargo fmt --all -- --check
git diff --check
git diff --exit-code -- Cargo.toml Cargo.lock ':(glob)vendor/**'
git diff --cached --exit-code
git status --short --untracked-files=all
```

Targeted runs passed **39 Color Picker library tests, 13 demo tests and 6 public integration tests**. Software raster regressions verify zero-alpha checkerboard, opaque color, partial-alpha composition against each theme surface, positive alpha `1e-6` that rounds to byte zero, and unchanged checkerboard under the alpha strip at the same gradient position. The composed picker raster test now requires a uniform partial-alpha preview at 240/360px in both themes while retaining gradient assertions for the other controls. The complete root suite passed **780 library tests (35 existing ignored), 64 binary/example tests, 248 integration tests and 312 doctests**. Warnings-denied all-target/all-feature Clippy, formatting and Git checks passed.

Manual GUI/visual acceptance, real-screen-reader acceptance, non-Linux execution and fork-only suites were not performed; validation used isolated Xvfb and software raster tests, not the inherited desktop. This intentionally changes preview appearance, not color values or public APIs; no migration or security behavior changes. No new dependencies, version, lockfile, vendor or generated-file changes. The preexisting `.gitignore` edit and other uncommitted work were preserved; nothing staged, committed or pushed.

## [2026-10-23T19:27:41-03:00] - Expand Color Picker Popover and Add SVG Copy Button - Unreleased

**Context:** Address request 60.1: stop compressing the Color Picker popup and add a hard-coded SVG copy button to the right of its color editors.

**Challenge:** Percentage popup widths resolve against the popover host, which was limited to the 160px trigger width. The demo's scroll document also inherited row cross-axis stretching, constraining its intrinsic height. Clipboard effects must report failures without changing the selected color, invalid drafts, representation or popup state.

**Decision:** Fix the example's sizing rather than changing shared popover infrastructure: cap the host and popup at 384px, keep the trigger at 160px, and allow a 360px picker inside 12px padding on wide surfaces while shrinking responsively on narrow ones. Set the scroll viewport's cross-axis alignment to `FlexStart` so the document retains intrinsic height and can scroll.

Add the opt-in `ColorPickerCallbacks::with_copy_button` builder without changing its existing constructor or eleven reserved manual IDs. Compose a 44px native Ghost button containing an original embedded overlapping-page SVG, with the accessible label `Copy color as HEX`. Keep it to the right of the editors while numeric fields wrap. The button emits an application message; the widget performs no clipboard I/O. Enable it on both demo pickers and inject clipboard writing into the application update path. Copy the last valid canonical `#RRGGBBAA`, including alpha, independent of the selected representation or incomplete drafts, and show explicit success/failure status.

**Files Changed:** `src/widgets/color_picker/{widgets,widget_tests}.rs`; `examples/widgets/color_picker_demo.rs`; `tests/color_picker_widget_tests.rs`; `tests/unit/color_picker_demo_unit_tests.rs`; `README.md`; this log.

**Validation:** Resource-intensive commands ran sequentially with two Cargo build jobs. Commands actually executed:

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --bin rutter widget_examples::color_picker_demo -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features color_picker -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --test color_picker_widget_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
cargo fmt --all -- --check
git diff --check
git diff --exit-code -- Cargo.toml Cargo.lock ':(glob)vendor/**'
git diff --cached --exit-code
git status --short --untracked-files=all
```

Targeted results: **36 Color Picker library tests, 13 demo tests and 6 public integration tests passed**. The initial full-view layout regression exposed subpixel Taffy rounding between document and last-child bounds; its bottom-bound comparison now allows one pixel, preserving the width, height, overflow and scroll assertions. Tests cover the actual complete example view at 800px and 320px in every format, 240/360px public picker layouts, button placement and message routing through a popover, disabled behavior, stable identities, SVG parsing/software rasterization, canonical copy with transparent/partial/opaque alpha, invalid drafts, clipboard failure/success and absence of clipboard effects for unrelated messages. Clipboard effects use a named fake rather than the inherited desktop.

The final complete root suite passed **777 library tests (35 existing ignored), 64 binary/example tests, 248 integration tests and 312 doctests**, including the new copy-builder example. All-target/all-feature check, warnings-denied Clippy, formatting and Git whitespace/metadata checks passed. The disposable Xvfb harness isolates display/clipboard/session state. Manual GUI/real-desktop clipboard acceptance, real-screen-reader acceptance, non-Linux execution and fork-only suites were not performed; automated tests do not claim those checks. No new dependencies, version, lockfile, vendor or generated-file changes. Preserve the user's preexisting `.gitignore` edit; nothing staged, committed or pushed.

## [2026-10-23T13:59:22-03:00] - Add Controlled Color Picker and Interactive Example - Unreleased

**Context:** Add a Color Picker with RGB, HEX and HSL, include HSV and CMYK, and provide the explicitly requested runnable widget example.

**Challenge:** Keep gestures, five editable representations and external presets synchronized without byte quantization, losing achromatic hue/component intent, overwriting incomplete drafts or resetting input focus. Existing text inputs were uncontrolled, and disabled presentation must not acquire interactive callbacks.

**Alternatives:** A monolithic custom canvas would duplicate existing text editing, selection and popup infrastructure. Composing native controls with small custom gradient leaves reuses those established paths and their keyboard/accessibility behavior.

**Decision:** Add a controlled `Widget::color_picker` family, renderer-independent `PickerColor` conversions and `ColorPickerState` reducer, typed callbacks, and eleven stable reserved manual IDs per instance. Use custom leaves only for the SV plane, hue/alpha strips and checkerboard preview; reuse Select, TextInput and ordinary Popover hosting. Keep finite unpremultiplied encoded-sRGB `f32` components, rounding only for byte/HEX export. Retain hue through gray/black, HSV saturation at black, and active HSL/CMYK components at degenerate colors, including same-RGB/alpha-only external replacements. Invalid numeric/HEX drafts retain the last valid color and expose feedback; the reducer boolean reports color changes, not all view changes. CMYK is mathematical, not ICC/profile-aware printing.

Add opt-in `controlled_text_input` and `TextInput.model_value`, preserving the uncontrolled constructor. Materialize controlled buffers during layout before focus, separate callback-free disabled presentation metadata from active input runtime registration, and share metadata child traversal without enabling disabled descendants. External replacements clear stale selection/history/scroll; equal-text echoes preserve editor state. Cache model copies in redacted zeroizing storage using the existing dependency, wipe comparison temporaries, and retire scratch-cache copies after publication. Application-owned password strings/messages remain outside this memory-cleanup guarantee. Input limits still reject replacements atomically without logging text.

Register `examples/widgets/color_picker_demo.rs` as `cargo run -- color_picker`. Its pure reducer drives inline and anchored popup pickers sharing a model but distinct IDs, a live HEX/swatch summary, external presets/reset, explicit validation status and the shared Dark/Light theme selector. Document the direct-literal source migration to `model_value: None` or `Some(value)`. No additional public Widget enum variant is introduced.

**Files Changed:** `src/widgets/color_picker/{color,state,widgets,controls,paint,mod,widget_tests}.rs`; public exports; `src/widget/mod.rs`; engine metadata/buffer synchronization; existing TextInput literals in examples, accessibility and tests; demo module/launcher/theme registration; `tests/color_picker_widget_tests.rs`, `tests/unit/{controlled_text_input_engine,color_picker_demo}_unit_tests.rs`; `README.md`; this log.

**Validation:** Resource-intensive operations ran sequentially with two Cargo build jobs. Commands actually executed:

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features color_picker -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --lib controlled_text_input -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --test color_picker_widget_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --lib controlled_text_input_tests -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
git diff --check
git diff --exit-code -- Cargo.toml Cargo.lock ':(glob)vendor/**'
git diff --cached --exit-code
```

Targeted runs passed 33 Color Picker library tests, 10 demo tests, 4 public integration tests and, after lifecycle fixes, 14 controlled-input tests. Final full root results: **774 library tests passed (35 existing ignored), 61 binary/example tests, 246 integration tests and 311 doctests**; full result summaries were inspected. Tests cover independent conversion references, deterministic round trips, nonfinite/range/syntax rejection, retained degenerate components, invalid drafts, keyboard/pointer/capture outcomes, accessibility metadata/actions, stable IDs, real layout/input lifecycle, disabled state/cache pruning, redacted model diagnostics, 240/360-pixel layout and wrapping, public hit/popover routing and software raster gradients/transparency in both themes. Initial compilation exposed custom-constructor/select signature and invariant-lifetime mistakes; those were corrected before successful all-target check and warnings-denied Clippy. Read-only review identified the same-RGB component-loss and missing initial/disabled/unfocused presentation paths; regression tests now cover those corrections.

The disposable Xvfb harness isolates display/clipboard/session state; no inherited desktop was driven. `cargo run -- color_picker` was registered and compiled, but manual GUI execution/visual acceptance, real-screen-reader acceptance, non-Linux execution and fork-only suites were not performed. Automated layout/raster/input tests do not claim those checks. No new dependencies, version, lockfile, vendor or generated-file changes. Preserve the user's preexisting `.gitignore` edit; nothing staged, committed or pushed.

## [2026-10-23T01:39:55-03:00] - Unify Integer and Floating-Point Counter APIs - Unreleased

**Context:** The user requested a single Counter instead of separate integer and floating-point widgets.

**Challenge:** Infer either numeric type through the same constructor while preserving exact `i64` arithmetic, typed callbacks, one widget identity and safe hold repetition when the published numeric mode changes.

**Alternatives:** The preceding, uncommitted implementation used separate float widgets and constructors to retain the old variant fields. Converting all values to `f64` would simplify dispatch but lose integer precision above `2^53` and change integer callbacks. A sealed generic input trait supports one constructor without either tradeoff.

**Decision:** Replace the preceding split design with one `Widget::Counter` containing `CounterConfig::{Integer, Float}` and typed `CounterParameters`. Use the same generic `Widget::counter`, `Widget::try_counter`, `validate_counter` and `CounterConfigError<N = i64>` for `i64` and `f64`; only these numeric types implement the sealed `CounterInput` trait. Keep one runtime Counter cache, layout context, rendering/input path and ID family. Preserve the numerical guards, saturating integer arithmetic, fused floating page targets and shared display/sizing representation from the earlier implementation. `CounterValue` retains the intrinsic-layout numeric representation; context equality compares float bits so signed-zero changes invalidate sizing deterministically.

Published mode changes may retain the same ID, while the private reconstruction fingerprint still detects an unstable view changing mode without publication. Refresh dirty runtime metadata before scheduled hold callbacks, including before a queued redraw. Preserve a per-ID generation only across uninterrupted same-mode publications, so both a direct mode change and a round trip between scheduler polls cancel the old hold rather than retargeting or reviving it.

Existing integer constructor calls retain their argument order and callback type. Direct `Widget::Counter` construction/destructuring must migrate the former numeric fields into `config`; direct `CounterContext` construction must use `CounterValue` (or `.into()`). These are source compatibility changes, documented in the README. There is no additional public Widget/context variant or float-specific constructor, and TimePicker remains integer-based.

**Files Changed:** `src/widget/counter.rs`, `src/widget/mod.rs`, `src/widget/id/structure.rs`, `src/lib.rs`; engine runtime metadata and Counter runner/numeric/regression modules; layout, render, sizing and accessibility integrations; TimePicker callback tests; Counter/numeric/identity integration tests; `examples/widgets/counter_demo.rs`; `README.md`; this log. The uncommitted `src/widget/counter_float.rs` was removed.

**Validation:** Resource-intensive commands ran sequentially. Commands actually executed for the unified implementation:

```bash
cargo fmt --all
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --test counter_widget_tests --test widget_numeric_validation_tests --test widget_id_integration_tests -- --test-threads=2
CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --lib counter -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
git diff --check
git diff --exit-code -- Cargo.toml Cargo.lock ':(glob)vendor/**'
git diff --cached --exit-code
```

The targeted integration command passed 30 tests. The final targeted library run passed 26 Counter-related tests. The full unified suite passed **727 library tests (35 ignored), 51 binary tests, 242 integration tests and 310 doctests**, including two compile-fail examples rejecting mixed parameter/callback types, constructor inference, TimePicker and demo regressions. Full output and result summaries were inspected. Formatting, all-target/all-feature check, Clippy with warnings denied and diff checks passed. An initial regression deliberately withholding redraw failed with an extra old-mode callback; refreshing metadata fixed it. Focused read-only review then identified the round-trip hold case; generation tracking and symmetric regressions resolved it, followed by successful targeted tests and full validation.

The disposable Xvfb wrapper supplies isolated clipboard/display state and two Cargo jobs; no inherited desktop was driven. Manual GUI/real-screen-reader acceptance, non-Linux execution and fork-only suites were not run for this Counter change; root input/raster/accessibility tests do not claim that coverage. No dependencies, version, lockfiles, vendor code or generated files changed. The preexisting `.gitignore` modification was preserved. Nothing was staged or committed. Results in the following historical entry apply only to its superseded split implementation.

## [2026-10-22T22:41:52-03:00] - Support Floating-Point Native Counters - Unreleased

**Status:** Historical, uncommitted design superseded by the single-Counter implementation recorded above; its API, ID-family and validation descriptions are not the current design.

**Context:** Allow the native Counter to represent and adjust floating-point values as well as the existing signed integers.

**Challenge:** Extend callbacks, runtime caches, keyboard/pointer/assistive input, hold repetition, layout, rendering and identity without converting large integers to an inexact representation or changing the TimePicker's integer contract. Floating-point input also needs finite-number guards, bounded overflow and termination when a step cannot change the representable value.

**Alternatives:** Converting the existing counter to `f64` would break integer callbacks and lose precision above `2^53`. A generic public constructor would require a public dispatch trait and additional numeric-inference/error-type complexity. Explicit floating-point constructors retain the current integer signatures and fields.

**Decision:** Add `Widget::CounterFloat`, `counter_f64`, `try_counter_f64`, `validate_counter_f64` and `FloatCounterConfigError`, preserving the integer API and `CounterContext`. Keep separate typed runtime maps and share input/hold scheduling through a private numeric trait. Reject nonfinite configuration, unordered bounds, out-of-range initial values and nonpositive steps in the validated constructor; guard unchecked nonfinite/range/step input before adjustment. Keep inclusive bounds, relative steps (not a minimum-anchored grid), no duplicate callbacks at boundaries and no-progress termination. Use fused `mul_add` for floating page targets: multiplying a large step by ten first can overflow even when cancellation with the current value yields a finite in-range target. Preserve integer saturating arithmetic. Use the same `to_string()` representation for preferred sizing and drawing; document ordinary IEEE-754 decimal rounding rather than promising fixed-decimal semantics or text editing. Add a distinct ID family to prevent silent reuse across incompatible callback types.

**Files Changed:** Public widget configuration/exports and ID structure; engine runtime caches and `runner/counter.rs` with its numeric and regression-test submodules; layout, shared counter rendering/hit testing and accessibility; the Counter leaf match in TableOfContents; numeric/Counter/identity integration tests; `examples/widgets/counter_demo.rs`; `README.md`; this log.

**Validation:** Resource-intensive commands ran sequentially with two Cargo build jobs. Commands actually executed:

```bash
cargo fmt --all
cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --test counter_widget_tests --test widget_numeric_validation_tests --test widget_id_integration_tests -- --test-threads=2
CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features --lib counter -- --test-threads=2
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
git diff --check
git diff --exit-code -- Cargo.toml Cargo.lock ':(glob)vendor/**'
```

The targeted integration command passed 29 tests. The final targeted Counter library command passed 22 tests, including real controlled application updates through pointer hold, focused keyboard routing and the accessibility action inbox on an in-memory window. Tests cover fractional and off-grid steps, sign changes, uneven bounds, every nonfinite argument, ordinary/page overflow and cancellation, subnormal/no-progress steps, hold timing/cache synchronization/application edits, disabled/removed controls, fractional painting and sizing, identity separation, and exact integer adjustment above `2^53`. The final full root suite passed **723 library tests (35 ignored), 51 binary tests, 241 integration tests and 311 doctests**, including TimePicker regressions and both Counter demo tests. Full command output and every result summary were inspected. Formatting, all-target/all-feature check, final Clippy and diff checks passed.

An initial Clippy run rejected the demo's three message variants sharing the `Changed` suffix; naming the new fractional message `Amount` fixed this without suppressing a lint. A focused review identified premature overflow in the initial floating page-step multiplication; fused targets and symmetric cancellation regressions were added, then the targeted Counter tests, full suite, Clippy, check and formatting checks were rerun successfully. Clipboard-dependent engine tests used the existing disposable Xvfb wrapper, which clears inherited desktop/session/DBus variables, owns and cleans its display, and sets `CARGO_BUILD_JOBS=2`; no inherited desktop was driven.

No manual GUI/real-screen-reader acceptance or non-Linux execution was performed; in-memory input routing, raster rendering, accessibility metadata/inbox tests and Linux compilation are the validation provided, not substitutes for those acceptance checks. The new public `Widget::CounterFloat` and `layout::RutterContext::CounterFloat` variants require arms in downstream exhaustive matches, and replacing an integer Counter with a float Counter requires a new manual ID. No dependencies, version, lockfiles, vendor code or generated files changed. The preexisting `.gitignore` modification was preserved. Nothing was staged or committed.

## [2026-10-22T22:00:14-03:00] - Release Native Widget Popups with the Requested Commit Amend - 0.42.0

**Context:** Include the project version increment in the last native-popup/menu-reconciliation commit using the user's explicitly requested amend.

**Challenge:** Synchronize generated package metadata without changing dependency resolution, preserve the previous commit's complete file descriptions and breaking-change notice, and avoid including the preexisting `.gitignore` edit.

**Decision:** Advance Rutter from 0.41.0 to 0.42.0 as the next pre-1.0 minor release for the new popup API. This is not a claim of full source compatibility: downstream exhaustive matches need the new `MultiWindowRunError::Popup` arm, and shutdown now notifies `surface_closed` for remaining registered surfaces. Change the authoritative root manifest and let Cargo regenerate only the root package version in the lockfile. Update current popup documentation, retain historical DEVLOG versions and independent fork versions, and prepare the authorized amend with an English per-file message and its existing `BREAKING CHANGE` footer. No registry publication, tag or push is requested.

**Files Changed:** `Cargo.toml`, Cargo-regenerated `Cargo.lock`, `docs/NATIVE_POPUPS.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and this log. The earlier implementation, tests and example remain part of the amended commit without further source edits.

**Validation:** All resource-intensive commands ran sequentially:

```bash
CARGO_BUILD_JOBS=2 cargo check --offline --all-targets --all-features
cargo fmt --all -- --check
cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --example native_popup_clock
git diff --check
git diff --exit-code -- ':(glob)vendor/**/Cargo.toml' ':(glob)vendor/**/Cargo.lock'
```

Check and Clippy passed at 0.42.0; both formatting checks passed. The full root suite passed 712 library tests (35 ignored), 50 binary tests, 235 integration tests and 308 doctests; the example's two tests passed separately. The owned Xvfb wrapper sets two Cargo build jobs, clears inherited display/session/DBus variables and supplies the isolated clipboard service needed by engine tests. Complete suite results were inspected. The manifest/lockfile diff contains only the root version increment; dependency resolution and fork manifests/lockfiles are unchanged. Source/docs diffs, Git status and staging scope were reviewed for the requested amend.

Fork suites, live compositor smoke, non-Linux builds and registry packaging were not rerun for this metadata/documentation-only increment; the previous entry records the actual implementation validation and remaining graphical/FRAYM gaps. There are no new dependencies, runtime changes or generated source edits in this release follow-up. The generated root lockfile changed only its Rutter version. The preexisting `.gitignore` edit remains outside the commit, and local ignored issue references must be synchronized to the replacement commit hash after amend. No push is performed.

## [2026-10-22T20:36:11-03:00] - Reconcile Published Menu Models and Expose Native Widget Popups - Unreleased

**Context:** Implement the two remaining local issues for stale native-menu widget-ID snapshots and arbitrary-content parented popups without replacing native menus or layer-shell panels.

**Challenge:** A popup can receive input before its parent's queued redraw reconciles a published model. Arbitrary widget surfaces also need truthful native parenting, configured geometry, input-grab authorization and child-first lifetime without leaking raw handles to applications. The live clock probe exposed a second bug: multi-window post-event scheduling replaced a live clock's wakeup with idle `Wait`.

**Decision:** Invalidate every runner at shared-model publication, reconcile widget ownership/state/layout before menu consumers, retain strict same-state reconstruction checks, and track layout revisions even when another path has consumed the dirty flag. Revoke stale hit/paint state and retire removed/changed openers instead of retargeting actions. Add validated `PopupConfig`/`WindowConfig::with_popup` requests using registered parent IDs and ordinary per-surface widget engines. Preserve `SurfaceRequest` fields and `SurfaceCommand` variants, enforce logical/physical buffer budgets and native-role checks, arbitrate one application transient, close/recreate on parent geometry changes, and discard children before parents on closure/suspension/shutdown. Extend the Winit fork with default-compatible `PopupGrab::Auto`, strict `Required` and explicit `None`: required grabs consume the exact live parent/seat press token before any native allocation; release, replacement input, callback return and focus/capability/seat loss revoke it. Legacy serial choice follows receipt order, never numeric magnitude. Aggregate live-clock and smooth-scroll redraw deadlines so post-event scheduling preserves both. Keep panel focus policy unchanged in the runtime; the example explicitly selects on-demand input because labwc 0.7.1 otherwise withheld Escape from its grabbed layer-owned popup.

**Files Changed:** `src/engine/{mod.rs,runner.rs,multi_runner.rs,test_surface.rs}`, native-menu reconciliation/presentation and tests, multi-runner popup/publication/lifecycle/metrics modules and tests, `src/multi_window/{mod.rs,window_config.rs,popup.rs}`, public exports, popup configuration tests, `examples/native_popup_clock.rs`, `tests/native/native_popup_smoke.py`, the Winit core/Wayland popup/event-loop/seat modules, `vendor/rutter-winit/RUTTER_FORK.md`, `README.md`, `docs/NATIVE_POPUPS.md`, the two local issue status reports and this log. The shared in-memory/raster test fixture lives in `engine/test_surface.rs` rather than being compiled as duplicate modules.

**Validation:** Resource-intensive operations ran sequentially, with two Cargo build jobs and reduced test debug information where shown. Graphical input targeted only owned disposable displays, not the inherited desktop. Final successful commands included:

```bash
CARGO_PROFILE_TEST_DEBUG=0 python3 /tmp/opencode/with_xvfb.py cargo test --locked --offline --all-features -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --example native_popup_clock
CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features
CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-wayland -p winit-x11
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --locked --offline --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-wayland -p winit-x11 --all-targets -- -D warnings
cargo fmt --all
cargo fmt --all -- --check
cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check
PYTHONPYCACHEPREFIX=/tmp/opencode/pycache python3 -m py_compile tests/native/native_popup_smoke.py
```

- The temporary Xvfb wrapper sets `CARGO_BUILD_JOBS=2`, clears inherited display/session/DBus variables and provides an isolated clipboard display for existing engine initialization. The complete final root output was inspected: 712 library tests passed (35 ignored), 50 binary tests, 235 integration tests and 308 doctests passed. Eight menu reconciliation regressions cover both menu types and withheld parent redraws; three publication/scheduling regressions cover cross-surface/external/wakeup paths and preservation of the live-clock deadline. Two example tests passed separately.
- The selected Linux fork tests passed 43 unit tests (16 core, 13 Wayland, 14 X11) and 18 doctests. Eleven graphical fixtures and four doctests remained default-ignored. Root all-target/all-feature check/Clippy, selected fork all-target Clippy, root/fork format checks and Python syntax compilation passed. Literal Winit workspace all-features and non-Linux builds were not rerun: the previous entry records the Apple-only dependency incompatibility on this Linux host. No equivalence to that feature/platform matrix is claimed.

```bash
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo build --locked --offline --profile test --example native_popup_clock
LD_LIBRARY_PATH=/tmp/opencode/graphics-tools/usr/lib/x86_64-linux-gnu python3 tests/native/native_popup_smoke.py --labwc /tmp/opencode/graphics-tools/usr/bin/labwc --xvfb /tmp/opencode/graphics-tools/usr/bin/Xvfb --wlr-randr /tmp/opencode/graphics-tools/usr/bin/wlr-randr --keep
git diff --check
git diff --exit-code -- ':(glob)**/Cargo.toml' ':(glob)**/Cargo.lock' Cargo.toml Cargo.lock
```

- The final smoke rerun passed 12 scenarios (top/bottom/left/right at 1x/1.25x/2x), each with three opens. Real Wayland protocol traces establish `xdg_popup`/grab/layer-parent association, configured 384x448 bounds and no additional layer roles for children. Pixel sampling verifies clock ticking, month navigation and day selection; Escape, outside-client dismissal, explicit Close and reopening passed. XTEST was sent only to the owned Xvfb host; labwc delivered Wayland seat input. Final logs: `/tmp/opencode/rutter-popup-3iwp7qkm`; the preceding successful matrix is in `/tmp/opencode/rutter-popup-4_2irr0u`. Runtime tools/libraries were extracted under `/tmp/opencode`, not added as project dependencies or installed globally.
- Intermediate failures were not counted as successes: zero-area/not-invalidated test menu fixtures caused two publication regressions to fail before fixture correction; initial smoke attempts lacked the clipboard display, exposed the clock deadline bug and the noninteractive-parent Escape limitation, and assumed only one layer role despite backend probing. An example test initially referred to a nonexistent calendar enum variant. Clippy identified duplicate fixture modules, large enum variants, a collapsible conditional and a test arithmetic lint; shared fixture placement and boxed private settings/metadata fixed them without suppressions. The last formatting check found only the example import wrap; formatting and final checks then passed.

Remaining live gaps are ordinary toplevel/X11 parents through the new API, non-grabbing mode, every corner/constraint combination, multiple-parent/menu arbitration, parent closure, suspend/shutdown and FRAYM. The example's `(0, 0)` anchor is not all corner coverage. In-memory menu ordering/lifecycle tests are not a live Quasar/FRAYM reproduction. FRAYM's previously recorded layer-shell configure stall remains uncorrected; passing labwc is not FRAYM acceptance. Non-Linux execution, physical output hotplug and real multi-monitor DPI transitions were not validated. The inherited synchronous Wayland initial-configure wait still has no added timeout.

Compatibility: popup presentation is opt-in, existing generic popovers remain in-surface, and legacy Winit grab defaults remain `Auto`. The new `MultiWindowRunError::Popup` variant requires downstream exhaustive error matches to add an arm; shutdown now notifies `surface_closed` for remaining registered surfaces. Required grabs intentionally reject deferred/release-triggered opens; callers can explicitly request non-grabbing behavior with its documented focus/dismissal limits. No Cargo dependencies, versions, lockfiles or generated source files changed; root remains 0.41.0. DEVLOG and local issue statuses were updated. The ignored `issues/` reports remain local; new fix hashes and `[DONE]` renames are deferred until actual commits exist. The preexisting `.gitignore` change was preserved. Nothing was staged, committed or pushed.

## [2026-10-12T23:11:30-03:00] - Validate Locked Linux Feature Sets Across All Three Forks - Unreleased

**Context:** Verify the current uncommitted PanelConfig/X11/EWMH worktree with online dependency access and strict fork Clippy/test checks on the Linux host.

**Challenge:** Winit's literal selected-package all-features set enables Apple-only Foundation dependencies through winit-common; the supported Linux test build also exhausted the filesystem before tests could run.

**Decision:** Preserve manifests and locked resolution. Attempt the requested all-features commands, then explicitly enable the supported Linux features without winit-common's core-foundation/foundation or Winit's foreign-platform features. Keep all Clippy warnings denied. Test AccessKit's async-io and Tokio runtime choices separately; their combined all-features set is intentionally incompatible and was not invoked. After the disk failure, inspect processes (no Cargo/compiler/test process remained), remove only the rebuildable target/debug/incremental cache (11 GiB), and rerun the same supported Winit test command successfully. All resource-intensive operations ran sequentially with CARGO_BUILD_JOBS=2 and CARGO_TARGET_DIR=target; no subagents. Test builds used CARGO_PROFILE_TEST_DEBUG=0 and two test threads.

**Files Changed:** Only this DEVLOG entry during this verification task. No production/test source fix was needed; all earlier source, documentation and .gitignore changes were preserved.

**Validation:** Executed from the repository root with rustc 1.97.0-nightly (20de910db 2026-05-02) and cargo 1.97.0-nightly (4f9b52075 2026-05-01). These exact commands were run, in the order below:

```bash
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-common -p winit-wayland -p winit-x11 -p winit -p dpi --all-targets --all-features --locked -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-common -p winit-wayland -p winit-x11 -p winit -p dpi --all-features --locked -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-common -p winit-wayland -p winit-x11 -p winit -p dpi --all-targets --features winit-core/serde,winit-common/event-handler,winit-common/positioner,winit-common/wayland,winit-common/x11,winit-common/xkb,winit-wayland/serde,winit-x11/serde,dpi/std,dpi/serde,dpi/mint,winit/serde,winit/mint,winit/x11,winit/wayland,winit/wayland-dlopen,winit/wayland-csd-adwaita,winit/wayland-csd-adwaita-cosmic-text,winit/wayland-csd-adwaita-crossfont,winit/wayland-csd-adwaita-notitle,winit/wayland-csd-adwaita-notitlebar,winit/wayland-csd-adwaita-skrifa --locked -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-common -p winit-wayland -p winit-x11 -p winit -p dpi --features winit-core/serde,winit-common/event-handler,winit-common/positioner,winit-common/wayland,winit-common/x11,winit-common/xkb,winit-wayland/serde,winit-x11/serde,dpi/std,dpi/serde,dpi/mint,winit/serde,winit/mint,winit/x11,winit/wayland,winit/wayland-dlopen,winit/wayland-csd-adwaita,winit/wayland-csd-adwaita-cosmic-text,winit/wayland-csd-adwaita-crossfont,winit/wayland-csd-adwaita-notitle,winit/wayland-csd-adwaita-notitlebar,winit/wayland-csd-adwaita-skrifa --locked -- --test-threads=2
```

- The first two commands failed in objc2 0.6.4 with its explicit Apple-platform compile error, not a panel regression. The Linux feature command excludes the unsupported common Foundation features while retaining event-handler/positioner/XKB, X11/Wayland, serde/mint and every listed Wayland CSD option. Clippy passed. The supported test command initially failed building skrifa with No space left on device; after the cache cleanup it was repeated verbatim and passed.
- Winit results: 58 unit tests passed (dpi 19, common 7, core 15, Wayland 3, X11 14), 14 integration tests passed (Send 6, serde 3, Sync 5), and 20 doctests passed (Winit 2, core 16, X11 2). Eleven graphical tests and eleven doctests were default-ignored. No ignored test was enabled.
- The initial online command successfully downloaded cosmic-text 0.19.0, mint 0.5.9, crossfont 0.9.0, freetype-rs 0.36.0, freetype-sys 0.20.1 and yeslogic-fontconfig-sys 6.0.1. These are existing locked dependencies now cached, not newly introduced dependencies or resolution changes.

```bash
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --all-targets --locked -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --locked -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --all-targets --no-default-features --features accesskit_unix,tokio,winit/x11,winit/wayland --locked -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --no-default-features --features accesskit_unix,tokio,winit/x11,winit/wayland --locked -- --test-threads=2
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-glutin-winit/Cargo.toml --all-targets --all-features --locked -- -D warnings
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-glutin-winit/Cargo.toml --all-features --locked -- --test-threads=2
```

- Both AccessKit Clippy variants passed. Each test variant passed four unit tests with zero doctests; each default-ignored its one graphical direct_handlers integration fixture. That fixture creates a real hidden X11 window and is not a pure fake-handle test; the passing proxy/bounds unit tests are independent of a production display.
- Glutin all-target/all-feature Clippy passed. Tests passed four unit tests and two doctests; one graphical display_builder integration fixture remained default-ignored. Linux all-features compilation does not validate Windows WGL or other foreign-platform execution.

```bash
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo fmt --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --all -- --check
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo fmt --manifest-path vendor/rutter-glutin-winit/Cargo.toml --all -- --check
git diff --exit-code -- ':(glob)**/Cargo.toml' ':(glob)**/Cargo.lock' Cargo.toml Cargo.lock vendor/rutter-winit/.cargo/config.toml vendor/rutter-winit/rustfmt.toml
git diff --check
```

All four formatting checks, the manifest/lockfile/config unchanged diff check and whitespace check passed. SHA-256 hashes before and after validation matched for .gitignore, the root manifest/lockfile and all three fork manifests/lockfiles, including the Git-ignored fork lockfiles. Final Git status and diff were reviewed. No root test/check/Clippy rerun was needed because this task changed no production/test source; the previous entry records the root suite's 683 library, 50 binary, 235 integration and 308 doctest passes and is not a new execution here.

No native smoke test, production desktop session, non-Linux native workspace package, cross-compilation, target installation or optional FreeBSD branch was run. The runtime-less AccessKit optional branch was not checked. This verifies the listed combined Linux compile/test feature sets, not every independent CSD/backend permutation, live compositor/AT-SPI/GL behavior, physical hotplug, fractional-DPI transitions or all platforms. Existing live-validation gaps remain. No dependencies, versions, migrations, lockfiles, configs or generated source files changed; only incremental build cache was removed. Root remains 0.41.0. DEVLOG was updated, .gitignore was preserved, and nothing was staged or committed.

## [2026-10-12T17:03:18-03:00] - Verify Final Native Panel Worktree - Unreleased

**Context:** Run the full root suite after the terminal-dispatch and neutral Wayland reservation review corrections.

**Challenge:** Earlier full-suite results preceded the final localized fixes; the first final quiet invocation exceeded its 600-second tool timeout without producing output.

**Decision:** Inspect running processes before retrying; no Cargo, compiler or test process from that invocation remained. Rerun without quiet output to obtain an explicit final test result, without changing source or claiming a cause for the timeout.

**Files Changed:** This log; the reviewed panel implementation and contracts are detailed in the entries below.

**Validation:** Sequential `CARGO_BUILD_JOBS=2 cargo test --locked --offline --all-features -- --test-threads=2` passed 683 library tests (35 ignored), 50 binary tests, 235 integration tests and 308 doctests. The preceding identical invocation with `--quiet` timed out and is not counted as success. `git diff --check` and the manifest/lockfile unchanged check passed; final Git status was inspected. Existing graphical and cross-platform gaps remain unchanged. No versions, dependencies, lockfiles, generated files, staging or commits changed; the preexisting `.gitignore` edit remains untouched.

## [2026-10-12T16:44:04-03:00] - Include Anchored Margin in Neutral Wayland Reservations - Unreleased

**Context:** Correct neutral Some(n) reservation translation so Wayland receives the promised base distance plus anchored margin.

**Challenge:** The cached layer config held only the base zone, so Some(32) with margin 8 transmitted Reserve(32) instead of Reserve(40), despite either setter order passing range validation.

**Decision:** Translate a validated clone at layer_shell_config() using the base plus the current anchored margin and LayerShellConfig's validated exclusive-zone builder. Reuse one anchored-margin selector for translation and range validation. Private validated fields guarantee a positive sum fitting i32; the justified expect asserts that invariant, without a new signed cast or unsafe code. Keep reservation() returning the base, None remaining nonreserving with margins, and explicit LayerShellConfig distances unchanged. Review and preserve X11 rounding: base and anchored gap round independently before physical addition, matching rounded thickness/gap when the base equals thickness; document and test the possible one-pixel difference from rounding their logical sum at fractional scale. Wayland receives the integer logical sum, with physical rounding controlled by its compositor.

**Files Changed:** `vendor/rutter-winit/winit-core/src/window/panel.rs`, the rounding regression in `vendor/rutter-winit/winit-x11/src/panel.rs`, `src/engine/multi_runner/layer_shell_integration.rs`, `tests/native/layer_shell_smoke.py`, `docs/NATIVE_PANELS.md`, and this log.

**Validation:** Resource-intensive operations ran sequentially with CARGO_BUILD_JOBS=2; no agents/subagents.

- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-x11 -p winit-wayland --locked --offline --quiet` passed 32 unit tests (15 core, 14 X11, 3 Wayland) and 18 doctests; eleven graphical fixtures and four doctests were default-ignored. New regressions cover all four edges, compact/stretch, both setter orders, base accessor preservation, only the anchored margin contributing, margins with None, resetting Some to None, the exact signed maximum, over-bound/zero/u32::MAX rejection, explicit layer-shell distance preservation, and independent X11 rounding at scale 1.5.
- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-x11 -p winit-wayland --all-targets --locked --offline -- -D warnings` passed.
- `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features` and `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed.
- `CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --lib neutral_panel_clone_defaults_and_conflicting_hints -- --test-threads=2` passed one root configuration regression.
- `CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 LD_LIBRARY_PATH=/tmp/opencode/rutter-layer-compositor/usr/lib/x86_64-linux-gnu python3 tests/native/layer_shell_smoke.py --labwc /tmp/opencode/rutter-layer-compositor/usr/bin/labwc --wlr-randr /tmp/opencode/rutter-layer-compositor/usr/bin/wlr-randr --remove-output --retained-renderer` passed. The changed neutral probe renders a real compact Top panel with base 32 and gap 8; its captured client trace confirms set_margin(8, 0, 0, 0), set_exclusive_zone(40), and only one allocated layer role after activation-token rejection. Weston unsupported-role/ordinary-window creation and retained OpenGL targeted-output-removal cleanup also passed. Logs: `/tmp/opencode/rutter-layer-ygnqpv2f`.
- Targeted Rust formatting ran; root/fork cargo fmt checks, final source/docs review, git diff --check, Git status and unchanged manifest/lockfile checks completed.

The new live probe verifies transmitted protocol values and rendering, not pixel-measured gap/work-area behavior on all edges or fractional-scale Wayland compositor rounding. Those remain gaps; all-edge/setter-order/boundary behavior and X11 rounding are pure regressions. Full root tests and X11 graphical smoke were not rerun for this localized translation fix; selected fork tests, targeted root configuration, root check/Clippy and the expanded Wayland smoke were run. No new dependencies, versions, lockfiles, generated files or migrations; public base reservation and explicit layer-shell semantics remain compatible. DEVLOG and contract documentation changed. Root remains 0.41.0, preexisting `.gitignore` edits were untouched, and nothing was staged or committed.

## [2026-10-12T16:33:47-03:00] - Close Remaining X11 Panel Retirement and Scale Retry Gaps - Unreleased

**Context:** Fix the three concrete P2 blockers from the second panel source review.

**Challenge:** Suppressed FocusOut leaves stale active keyboard routing; later ancestor destruction can repeat close callbacks for retained terminal descendants; successful retries can overwrite monitor scale before publishing its transition.

**Decision:** Clear active_window, repeat/composition and filtered-modifier state when terminal tree focus is revoked, before withdrawal or callbacks. Guard active-based core-key and modifier dispatch against terminal targets while still advancing global XKB/modifier state. Treat tombstoned DestroyNotify as route/IME cleanup only, independently of weak-owner upgrade, and exclude terminal descendants from ordinary dismissal both during collection and before callbacks. Route normal, mapping and retry outcomes through one scale notifier with a per-panel last-published scale distinct from last_monitor; publish only successful committed snapshots, once per transition, with the SurfaceSizeWriter alive during synchronous dispatch. Store the validated scale/size pair after checked native writes and flush, avoiding a fresh geometry read racing redirected WM configures. Immutable validated panel geometry still wins over writer resize requests.

**Files Changed:** `vendor/rutter-winit/winit-x11/src/{event_processor.rs,event_loop.rs,panel.rs,window.rs}`, the root X11 graphical fixture, `tests/native/x11_panel_smoke.py`, `docs/NATIVE_PANELS.md`, and this log. Root production code did not change.

**Validation:** All resource-intensive commands ran sequentially with two Cargo build jobs; no agents/subagents. The owned-display driver cleared inherited display/session/DBus addresses.

- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-x11 -p winit-wayland --locked --offline --quiet` passed 29 unit tests and 18 doctests, with eleven graphical fixtures and four doctests default-ignored. The new pure regression injects an initial refresh failure, commits scale/geometry on retry, verifies the callback snapshot and live writer, and verifies exactly one transition despite subsequent successful refreshes.
- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-x11 -p winit-wayland --all-targets --locked --offline -- -D warnings` passed.
- `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features` and `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed, including the expanded root graphical fixture.
- `CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 LD_LIBRARY_PATH=/tmp/opencode/x11-panel-tools/usr/lib/x86_64-linux-gnu python3 tests/native/x11_panel_smoke.py --openbox /tmp/opencode/x11-panel-tools/usr/bin/openbox` passed two root graphical fixtures, the ordinary fork popup keyboard-focus fixture, and the new fork terminal-routing fixture. The latter uses controlled native event dispatch on an owned live X connection: it verifies active/repeat/composition clearing, forces a stale terminal active route, processes XKB state/map and a core key addressed to a live nonterminal window, verifies global Shift state still updates without terminal callbacks, then drops an ancestor while retaining its descendant and verifies late DestroyNotify emits no events. The OpenGL probe additionally retains a retired sibling descendant while physically dropping its popup ancestor and draining server DestroyNotify, with no callbacks after Destroyed and successful retained-renderer cleanup. Existing managed geometry/reservation, visibility, focus and retirement smoke assertions still passed.
- Targeted Rust formatting ran. `cargo fmt --all -- --check` and `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check` passed. Final source/docs review, `git diff --check`, Git status and unchanged manifest/lockfile checks completed.

An initial test compile lacked the required can_create_surfaces callback. The first new native-routing fixture run crashed because its fabricated XEvent omitted the live Display pointer required by XFilterEvent; initializing that test input fixed it. A subsequent count assertion included an unrelated ordinary-window IME event; restricting the terminal event count to the retired tree fixed the fixture. The complete driver then passed. These were fixture construction failures, not claimed production failures or successful validations.

Live DPI/native-read failure-and-recovery was not exercised: the scale regression is a pure controlled production-notifier seam, not equivalent live coverage. Other physical hotplug/multi-monitor/platform/feature-matrix gaps from the previous entries remain. The full root suite and Wayland smoke were not rerun for this follow-up: root production and Wayland code did not change; root all-target/all-feature check/Clippy and the changed graphical fixture were validated. No new dependencies, API/migration/version changes, lockfile changes or generated files. DEVLOG and native-panel documentation changed. Root remains 0.41.0; `.gitignore` retains its preexisting 7 additions/1 deletion untouched. Nothing was staged or committed.

## [2026-10-12T16:19:35-03:00] - Correct Nine Native Panel Review Defects - Unreleased

**Context:** Address the independent nine-defect review of the backend-neutral panel implementation, including focus-restoration coverage.

**Challenge:** RandR clone identity can change without a CRTC event, topology reads can race, delayed WM map notifications can reverse newer requests, and terminal callbacks can reenter creation or drop renderer/window owners while queued input still exists.

**Decision:** Select OUTPUT_CHANGE independently. Read output/CRTC replies and root geometry from fresh topology, checking status, resource/config timestamps, output/CRTC lists and root dimensions; retry changing snapshots up to three times. Distinguish confirmed terminal loss from transient native errors, log context and retry on later event-loop iterations with a 50ms maximum wait. Reconcile live mapping against the latest requested visibility. Collect and revoke the complete panel tree before withdrawal or callbacks, reject children under retained revoked parents, clear retry state, and retain terminal XID tombstones across owner drop/DestroyNotify. Gate core keys before IME filtering, XI2 target events, queued IME requests/events, redraw and activation callbacks. Use half-open output rectangles for pointer selection while preserving inclusive struts. Reject neutral Wayland activation tokens before allocation; reject compact perpendicular margins on every edge. Require an EWMH supporting window distinct from and immediately under the requested root, with correctly typed/formatted properties. Panel-owned popups restore actual prior external focus under a short server grab using CurrentTime, including immediate close before FocusIn drains; ordinary popup restoration remains unchanged.

**Files Changed:** `vendor/rutter-winit/winit-core/src/window/panel.rs`, X11 `panel.rs`, `monitor.rs`, `util/randr.rs`, `window.rs`, `event_processor.rs`, `event_loop.rs`, Wayland `event_loop/mod.rs`, root X11/Wayland native fixtures, `tests/native/x11_panel_smoke.py`, `docs/NATIVE_PANELS.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and this log.

**Validation:** Resource-intensive commands ran sequentially; native drivers used owned disposable displays, with inherited display/session/DBus addresses cleared. No subagents were used.

- `CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features -- --test-threads=2` passed 683 library tests (35 ignored), 50 binary tests, 235 integration tests and 308 doctests.
- `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features` and `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed.
- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-x11 -p winit-wayland --locked --offline --quiet` passed 28 unit tests and 18 doctests; ten graphical fixtures and four doctests were default-ignored. Added pure regressions cover half-open adjacent boundaries, named clone reassignment/removal, topology generation/status/root consistency, bounded changing-snapshot retries, and compact perpendicular margins on all edges.
- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-x11 -p winit-wayland --all-targets --locked --offline -- -D warnings` passed.
- `CARGO_PROFILE_TEST_DEBUG=0 LD_LIBRARY_PATH=/tmp/opencode/x11-panel-tools/usr/lib/x86_64-linux-gnu python3 tests/native/x11_panel_smoke.py --openbox /tmp/opencode/x11-panel-tools/usr/bin/openbox` passed. It ran two root graphical fixtures and the existing fork ordinary-popup keyboard-focus fixture. Coverage includes managed DOCK geometry/struts/workarea, both rapid visibility-toggle orders, malformed root/self/nested/type EWMH properties, separate-process external focus and immediate-close restoration, first-callback whole-tree revocation and reentrant child rejection, active nested popup renderer drop, queued terminal core-key suppression, impossible-geometry retirement and retained OpenGL cleanup.
- `CARGO_PROFILE_TEST_DEBUG=0 LD_LIBRARY_PATH=/tmp/opencode/rutter-layer-compositor/usr/lib/x86_64-linux-gnu python3 tests/native/layer_shell_smoke.py --labwc /tmp/opencode/rutter-layer-compositor/usr/bin/labwc --wlr-randr /tmp/opencode/rutter-layer-compositor/usr/bin/wlr-randr --remove-output --retained-renderer` passed neutral token rejection followed by real neutral panel rendering, targeted output-removal retained-renderer cleanup, and Weston unsupported-role rejection with ordinary creation preserved.
- Root/fork `cargo fmt --all -- --check` (fork with `--manifest-path vendor/rutter-winit/Cargo.toml`) passed. Final source/docs review, `git diff --check`, unchanged manifest/lockfile verification and Git status inspection completed.

Intermediate X11 smoke failures exposed delayed WM unmaps and a retained retry flag that could remap a retired panel; live-state reconciliation and clearing/guarding terminal retries fixed them. A fixture initially rejected ordinary popup Focused(false) after ordinary Destroyed; its assertion was narrowed to the terminal panel tree to preserve ordinary semantics. One transient xwininfo failure prompted captured command diagnostics and explicit retirement-stage synchronization. Final repeated smoke runs passed; temporary debugging output was removed.

Remaining gaps: physical named-clone unplug, live multi-monitor CRTC reassignment/WM behavior, live topology/native-read fault injection, real fractional-DPI changes in this correction run, forced live layer-shell version combinations, and non-Linux cross-compilation were not exercised. Pure topology simulations and existing negotiated-version tests are not equivalent live coverage. Fork all-features offline coverage remains blocked by the previously recorded uncached `cosmic-text 0.19.0`; the successful selected-package checks do not claim that feature matrix. External server-side X drawable destruction remains distinct from safe retained-drawable retirement. No new Cargo dependencies, version/lockfile changes, generated files or migration were introduced; X11 panels require runtime libXrandr. Root remains 0.41.0. DEVLOG and contract documentation changed. The preexisting `.gitignore` edit remains untouched; nothing was staged or committed.

## [2026-10-12T15:42:18-03:00] - Add Backend-Neutral Native Panels and Managed X11 Docks - Unreleased

**Context:** Add opt-in `PanelConfig` / `WindowConfig::with_panel()` with real X11/EWMH and Wayland panel roles while preserving the explicit Wayland-only layer API and native menus.

**Challenge:** EWMH reservations use inclusive physical root-border coordinates; XRandR output identity, native focus restoration and retained EGL drawable lifetime must remain truthful through geometry changes and terminal retirement.

**Decision:** Validate immutable neutral edge/length/thickness/margin/output/reservation/focus requests before allocation. Translate Wayland requests into the existing Top layer-shell construction, preserving negotiated versions and retirement. Create managed X11 DOCK windows only after fresh EWMH root/self support checks and exact XRandR selection; pin the selected output, use full output geometry rather than workarea, and reject reservations on internal root borders. Initialize and retain libXrandr through existing x11-dl so Xlib decodes events selected through x11rb. Release struts on hide/drop, recompute on RandR/scale changes, and retire impossible layouts child-first with sticky handle revocation while retaining drawable storage for renderer cleanup. Panel-owned active menus restore the previous viewable application only when still owning focus. Box the private optional panel settings in root WindowConfig to avoid enlarging SurfaceCommand past Clippy's threshold without changing its public variants or suppressing the lint.

**Files Changed:** `src/multi_window/{mod.rs,window_config.rs}`, `src/lib.rs`, multi-runner metrics and native integration fixtures, `vendor/rutter-winit/winit-core/src/window{.rs,/panel.rs}`, X11 panel/window/event modules, Wayland role translation/reporting, unsupported-backend creation boundaries, `tests/native/{x11_panel_smoke.py,layer_shell_smoke.py}`, `docs/NATIVE_PANELS.md`, `docs/WAYLAND_LAYER_SHELL.md`, `README.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and this log.

**Validation:** Resource-intensive commands ran sequentially with `CARGO_BUILD_JOBS=2`; no subagents. Native drivers used owned disposable displays and cleared inherited display/session/DBus addresses.

- Final `CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --all-features -- --test-threads=2` passed 683 library tests (35 ignored), 50 binary tests, 235 integration tests and 308 doctests, including the final private-storage adjustment.
- Final `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features` and `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed. The first final Clippy attempt flagged large_enum_variant; boxing the private optional configuration resolved it without changing SurfaceCommand's API.
- Final `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-x11 -p winit-wayland --locked --offline` passed 23 unit tests and 18 doctests; ten graphical fixtures and four doctests were default-ignored. Geometry tests cover all four edges, stretch/compact layouts, scales 1/1.5/2, margins, inclusive ranges, root bounds and internal-edge restrictions.
- Final `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-x11 -p winit-wayland -p winit --locked --offline --all-targets -- -D warnings` passed.
- `LD_LIBRARY_PATH=/tmp/opencode/x11-panel-tools/usr/lib/x86_64-linux-gnu python3 tests/native/x11_panel_smoke.py --openbox /tmp/opencode/x11-panel-tools/usr/bin/openbox` passed missing-WM rejection, managed DOCK geometry/hints, partial struts, workarea/maximized Settings, active/inactive popup focus, hide/show/close reservation release, root-resize recompute and child-first impossible-geometry retirement with retained OpenGL frame/present/resize rejection and cleanup.
- `LD_LIBRARY_PATH=/tmp/opencode/rutter-layer-compositor/usr/lib/x86_64-linux-gnu python3 tests/native/layer_shell_smoke.py --labwc /tmp/opencode/rutter-layer-compositor/usr/bin/labwc --wlr-randr /tmp/opencode/rutter-layer-compositor/usr/bin/wlr-randr --remove-output --retained-renderer` passed the neutral Wayland OpenGL role probe, existing retained-renderer targeted-output retirement and Weston missing-layer-shell rejection.
- Affected Rust formatting ran; final `cargo fmt --all -- --check`, `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check`, and `git diff --check` passed. Source/docs diffs and Git status were reviewed; `git diff --exit-code -- Cargo.toml Cargo.lock vendor/rutter-winit/Cargo.toml vendor/rutter-winit/Cargo.lock` confirmed unchanged versions/lockfiles.

Earlier full-suite linking failed with no disk space. `cargo clean --locked --offline -p rutter` exceeded its tool timeout but freed rebuildable artifacts; process inspection confirmed no compiler remained. Reduced test debug info allowed the successful full-suite runs; an initial reduced-debug attempt also exceeded its build timeout before the successful retry. An external XDestroyWindow renderer probe failed with BadDrawable; the successful retained-renderer probe instead exercises safe impossible-geometry retirement, and the contract explicitly distinguishes server-side drawable destruction.

Remaining gaps: physical X11 output unplug, live multi-monitor WM behavior, real fractional DPI changes, non-Linux cross-compilation and fork all-features combinations are not claimed validated. Fork all-features offline coverage remains blocked by the previously recorded uncached cosmic-text 0.19.0 dependency. Unsupported platforms are source-updated only. Panels require runtime libXrandr on X11; no new Cargo dependencies, generated files, migration or version/lockfile changes were introduced. Root remains 0.41.0. The preexisting `.gitignore` edit was left untouched; nothing was staged or committed.

## [2026-10-12T12:07:37-03:00] - Release Native Menu Overflow and Wayland Panels - 0.41.0

**Context:** Prepare one combined commit of both issue corrections, terminal layer retirement and fork lint fixes, with the requested Rutter version increment.

**Challenge:** Synchronize release metadata without changing dependency resolution, preserve the existing worktree, and distinguish exercised Linux behavior from unvalidated compositor/platform scenarios.

**Decision:** Release 0.41.0 as a minor increment for opt-in layer-shell settings, configured surface metrics and defaulted failure hooks. Preserve historical validation entries. Fix core-test Clippy diagnostics without suppressions: keep nested-reference downcast coverage via an explicitly typed binding and use a byte literal for IME test input. Leave the preexisting `.gitignore` edit outside staging under the standing repository restriction. Layer retirement remains terminal, while ordinary toplevel close requests remain vetoable; direct fork consumers must release renderer resources before retained windows. Local path dependencies still prevent registry publication as-is.

**Files Changed:** `Cargo.toml`, Cargo-regenerated `Cargo.lock`, native menu geometry/render/input/accessibility and GPU modules, multi-window configuration/metrics/lifecycle, their regression tests, the local Winit fork, `README.md`, `docs/WAYLAND_LAYER_SHELL.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and this log. Independent fork versions are unchanged.

**Validation:** All resource-intensive commands ran sequentially with `CARGO_BUILD_JOBS=2`.

- `cargo check --offline --all-targets` passed and regenerated only the root package version in `Cargo.lock`; the manifest/lockfile diff was inspected.
- `cargo test --locked --offline --quiet -- --test-threads=2` passed again at 0.41.0: 682 library tests (32 ignored), 50 binary tests, 235 integration tests and 308 doctests.
- `cargo clippy --locked --offline --all-targets --all-features -- -D warnings`, `cargo fmt --all -- --check` and `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check` passed at 0.41.0.
- The preceding lint correction run passed `CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-common -p winit-wayland -p winit-x11 -p winit -p dpi --all-targets --locked --offline -- -D warnings`. Fork tests with `-p winit-core -p winit-wayland -p winit-x11` passed 20 unit tests and 18 doctests; ten graphical fixtures and four doctests were ignored by default. All three forks' formatting checks passed.
- AccessKit fork all-target Clippy passed separately for defaults and `--no-default-features --features accesskit_unix,tokio,winit/x11,winit/wayland`; its all-features attempt combines incompatible async-io/tokio runtimes and fails by design. Glutin fork all-target/all-feature Clippy passed. Both used their respective `--manifest-path`, `CARGO_TARGET_DIR=target`, locked/offline resolution and `-- -D warnings`.
- Winit fork all-features Clippy could not run offline because cosmic-text 0.19.0 was not cached; an additional serde/mint attempt was blocked by uncached mint 0.5.9. Default-feature lint success does not imply these feature combinations or non-Linux targets passed.

Earlier isolated graphical results and their limitations remain recorded below; no graphical checks were rerun solely for this version increment. FRAYM acceptance remains blocked by the documented compositor stall. No new dependencies or generated source files were added; dependency resolution and independent fork lockfiles/versions are unchanged.

## [2026-10-12T10:13:22-03:00] - Make Layer-Shell Native Retirement Non-Vetoable - Unreleased

**Context:** Complete the remaining lifetime defect in the existing two-issue worktree: a direct fork consumer could ignore layer/output closure and retain its strong WindowState owner.

**Challenge:** Removing native maps alone cannot retire a strongly retained role; destroying SCTK's owner immediately also destroys wl_surface while EGL may still cache its pointer. Popup descendants must retire first, and ordinary toplevel close requests must remain vetoable.

**Alternatives:** Map removal/CloseRequested alone leaves live roles behind. Dropping the entire SCTK role owner at terminal dispatch invalidates renderer cleanup pointers. Keeping a cleanup-only SCTK owner while explicitly destroying its protocol roles releases reservations promptly without that pointer-lifetime hazard.

**Decision:** Complete the prior session's terminal flag, child-first retirement and frontend guards. Compositor layer `closed`, invalid configure and targeted-output removal revoke the layer/popup tree immediately; event-loop retirement destroys popup/xdg roles before the layer role, removes routes and pending events, and delivers child-first CloseRequested/Destroyed regardless of retained frontends/metadata. Keep a retired-state tombstone owning the backing wl_surface until renderer/window/state release; SCTK's repeated role destructors are rejected locally for dead ObjectIds. Retain popup state strongly for the same raw-handle cleanup guarantee and explicitly retire its role on existing popup removal paths. Ordinary xdg-toplevel requests remain vetoable. Reject Rutter CPU/OpenGL/Vulkan begin/present/resize when the native handle is unavailable. Document that direct fork consumers must stop rendering on terminal closure and destroy renderer resources before their retained windows; cached proxies and the low-level surface accessor are cleanup-only after retirement.

**Files Changed:** `vendor/rutter-winit/winit-wayland/src/{layer_shell.rs,state.rs,popup.rs,event_loop/mod.rs,event_loop/sink.rs,window/mod.rs,window/state.rs,window/handles.rs,window/lifetime.rs,window/retirement.rs,window/retirement_tests.rs}`, `vendor/rutter-winit/winit-core/src/window.rs`, `src/engine/gpu{.rs,/cpu.rs,/gl.rs,/vk.rs}`, `src/engine/multi_runner/layer_shell_integration.rs`, `tests/native/layer_shell_smoke.py`, `docs/WAYLAND_LAYER_SHELL.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and this log. Earlier native-menu/layer-shell changes and the preexisting `.gitignore` edit were preserved.

**Validation:** Builds, tests and analysis ran sequentially with `CARGO_BUILD_JOBS=2`, locked/offline Cargo resolution, and no subagents. Graphical commands used private Weston/Xwayland/labwc sessions and disposable sockets, never `:0` or `wayland-0`; the driver terminated owned processes after each run.

- Affected root/fork `rustfmt --edition 2024` ran (fork uses `--config-path vendor/rutter-winit/rustfmt.toml`). `cargo fmt --all -- --check`, `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check`, and `git diff --check` passed. Source/docs diffs and final Git status were reviewed. `git diff --exit-code -- Cargo.toml Cargo.lock vendor/rutter-winit/Cargo.toml vendor/rutter-winit/Cargo.lock` passed.
- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-wayland --locked --offline` passed three unit tests; two new compositor fixtures were default-ignored. The broader fork command with `-p winit-core -p winit-wayland -p winit-x11` passed 20 unit tests and 18 doctests, with ten graphical fixtures and four core doctests default-ignored.
- `CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib --no-run` passed after correcting the new fixture's event-loop ownership and trait import. Final `CARGO_BUILD_JOBS=2 cargo test --locked --offline --quiet -- --test-threads=2` passed 682 library tests (32 ignored), 50 binary tests, 235 integration tests and 308 doctests. The first full-suite attempt exceeded the tool's 240-second timeout during build; process inspection confirmed no build/test remained before rerunning with a 600-second limit.
- `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features` and `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed. `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-wayland --all-targets --locked --offline -- -D warnings` passed after correcting fixture-only collapsible-match and disallowed println diagnostics. The previously documented unrelated core all-target test lint failures were not rerun or claimed resolved.
- Final retained closure command: `LD_LIBRARY_PATH=/tmp/opencode/rutter-layer-compositor/usr/lib/x86_64-linux-gnu python3 tests/native/layer_shell_smoke.py --labwc /tmp/opencode/rutter-layer-compositor/usr/bin/labwc --retained-layer --keep` passed. It creates a mapped layer, two nested popups and an independent ordinary toplevel, retains all Window/state/surface owners, deliberately ignores CloseRequested, and invokes the production SCTK closed callback. It verifies immediate new-handle/mutation revocation, child-first Destroyed, dead native roles with cleanup backing surfaces retained, final backing destruction, and the still-live ordinary toplevel. Logs: `/tmp/opencode/rutter-layer-oqctl9gy`. An initial fixture attempt deadlocked because it held the WindowState mutex while invoking the callback; releasing the lock before callback fixed the fixture.
- The same command with `--wlr-randr /tmp/opencode/rutter-layer-compositor/usr/bin/wlr-randr --remove-output --retained-layer --keep` passed actual targeted wl_output removal while a second output remained enabled. The retained layer/nested children retire without veto or migration. Logs: `/tmp/opencode/rutter-layer-k769csq4`.
- The same two-output command with `--retained-renderer` instead of `--retained-layer` passed actual retained OpenGL layer/popup frame presentation before removal, rejection of subsequent begin-frame/present/resize, and EGL/Skia destruction after retirement. Logs: `/tmp/opencode/rutter-layer-sjegyi17`. The initial new root fixture needed the existing with_any_thread Wayland builder pattern; that test-only failure was corrected before successful runs.
- The existing runner two-output smoke command (same labwc/wlr-randr paths, `--remove-output --keep`, no retained flag) passed four rendered panel pixel probes, targeted route retirement and preserved Settings. Logs: `/tmp/opencode/rutter-layer-15y72f9q`. Each layer-driver run also passed the unsupported Weston/ordinary-window fixture.
- `env -u DISPLAY -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DBUS_SESSION_BUS_ADDRESS -u DBUS_STARTER_ADDRESS python3 /tmp/opencode/rutter_overflow_displays.py wayland 1` passed all ten first-issue Wayland overflow/nested/dropdown/CPU-fallback/multi-window routing fixtures. Weston emitted its existing teardown diagnostics; all fixtures completed successfully.

Remaining gaps: the closed test explicitly invokes the production callback rather than eliciting an unsolicited compositor closed event; live terminal CPU/Vulkan renderer teardown, physical hotplug/recreation, FRAYM's previously recorded compositor blocker and other earlier live acceptance gaps remain unvalidated. OpenGL validation does not claim those cases. The native layer lifetime contract is intentionally terminal; ordinary toplevel request semantics remain compatible. DEVLOG and contract documentation changed; no dependencies, versions, lockfiles or generated files changed. Nothing was staged or committed.

## [2026-10-12T00:54:12-03:00] - Integrate Native Wayland Layer-Shell Panels - Unreleased

**Context:** Implement the second issue, `issues/RUTTER_WAYLAND_LAYER_SHELL_PANEL_SURFACES.md`, while preserving the completed native-menu overflow tree and preexisting `.gitignore` edits.

**Challenge:** A layer panel must acquire a real role before mapping, share Winit/Rutter's current queue and SurfaceId owner, negotiate support honestly, retain configured logical geometry through fractional scaling, and associate xdg popups without an xdg parent. Publishing new metrics must also preserve queued source-local native-menu application updates.

**Decision:** Reuse the existing SCTK 0.21 layer-shell API and its configure acknowledgement/destruction ownership, without new Cargo dependencies. Add immutable, validated connection-independent role settings and a truthful `WindowType::LayerShell` tag in the fork; create the layer role on an unassigned surface before its initial empty commit. Resolve exact output names on the same connection, reject absent/ambiguous targets and unsupported requests, and keep compositor output selection explicit. Target removal closes logical panels without migration or automatic recreation. Keep ordinary Settings windows independent. Add a defaulted configured-metrics hook, reset its cache for new native lifetimes, and synchronize native-menu messages/commands before it publishes shared state. Create null-parent xdg popups and associate them with the layer before grab/commit; remove provisional state on initial configure/creation failure. Document immutable size hints, compact lengths, exclusive-distance/margin policy, full rectangular input regions and transparent presentation requirements.

**Files Changed:** `src/multi_window/{mod.rs,window_config.rs}`, `src/lib.rs`, `src/engine/{multi_runner.rs,runner.rs}`, `src/engine/multi_runner/{startup.rs,surface_metrics.rs,layer_shell_integration.rs}`, `vendor/rutter-winit/winit-core/src/{window.rs,window/layer_shell.rs,event_loop/mod.rs}`, `vendor/rutter-winit/winit-wayland/src/{layer_shell.rs,lib.rs,state.rs,popup.rs,event_loop/mod.rs,window/mod.rs,window/state.rs}`, non-Wayland fork event-loop creation boundaries, `tests/native/layer_shell_smoke.py`, `README.md`, `docs/WAYLAND_LAYER_SHELL.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and this DEVLOG. Existing first-issue geometry/render/accessibility implementation and `.gitignore` edits were retained.

**Validation:** Compilation, tests and analysis were sequential with `CARGO_BUILD_JOBS=2`; owned graphical sessions were stopped after each driver invocation.

- Affected root/fork `rustfmt --edition 2024` ran. `cargo fmt --all -- --check`, `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check` and `git diff --check` passed during validation; final checks/status/diffs were inspected. Lock/version manifests were checked with `git diff --exit-code -- Cargo.toml Cargo.lock vendor/rutter-winit/Cargo.toml vendor/rutter-winit/Cargo.lock`.
- `CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib layer_shell -- --test-threads=2` passed two root configuration/default-role tests, with two graphical fixtures ignored by default. Fork tests add four geometry/identity/coordinate/keyboard-version cases, including every anchor combination and non-reserving policies.
- `CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib native_ -- --test-threads=2` passed 32 tests, with 30 graphical fixtures ignored by default. The existing two-surface CPU failure-routing fixture initially exposed metrics publication overwriting a queued native-menu update. The runner ordering was corrected, without weakening that first-issue fixture.
- Final `CARGO_BUILD_JOBS=2 cargo test --locked --offline --quiet -- --test-threads=2` passed 682 library tests, 50 binary tests, 235 integration tests and 308 doctests. The 31 default-ignored library tests include graphical fixtures and the existing CPU diagnostic. An earlier attempt hit the tool's 120-second timeout during build; no build process remained before rerunning with a longer timeout. Full tests passed again after the ordering and role-tag changes.
- Final `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features` and `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed.
- Final `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-wayland -p winit-x11 --locked --offline` passed 20 unit tests and 18 doctests; eight fork graphical fixtures and four core doctests remained ignored by default. The new root live fixtures exercise the affected native boundary.
- Fork all-target Clippy with the same manifest/jobs/target/locked/offline settings and `-p winit-core -p winit-wayland -p winit-x11 --all-targets -- -D warnings` reproduced the existing unrelated `needless_borrow` core casting test and `char_lit_as_u8` core window test failures. New exhaustive-enum warnings were corrected with forward-compatible non-exhaustive settings enums. Final scoped Clippy with `-p winit-core --lib` and separately `-p winit-wayland -p winit-x11 --all-targets` passed. This does not claim all-target core-test lint success.
- `python3 /tmp/opencode/rutter_overflow_displays.py wayland 1` passed all ten existing first-issue Wayland fixtures after the publication-order correction: both thin orientations, context/dropdown/nested menus, usable/unusable CPU fallback and two-surface selection/failure routing. The initial run stopped at the failure-routing regression; the complete rerun passed. Weston teardown diagnostics did not fail the completed checks.
- `python3 tests/native/layer_shell_smoke.py --fraym /home/p_daniel/Labs/Isolated_Environment/rustLang@Projects/fraym_compositor/target/debug/fraym --keep` successfully exercised the unsupported Weston fixture, then established the FRAYM blocker: its advertised v4 layer global receives get_layer_surface, but no configure or subsequent display-sync reply arrives. Inspection of FRAYM's `new_layer_surface` shows a layer-map guard retained across a match success arm that locks the map again. The suspected compositor deadlock was documented; that checkout was not modified and FRAYM acceptance is not claimed.
- Labwc 0.7.1, wlroots 0.17.1 and wlr-randr were downloaded/extracted only under `/tmp/opencode/rutter-layer-compositor` for the alternate live checks, along with missing shared libraries; they are test tools, not repository/Cargo dependencies. Final command `LD_LIBRARY_PATH=/tmp/opencode/rutter-layer-compositor/usr/lib/x86_64-linux-gnu python3 tests/native/layer_shell_smoke.py --labwc /tmp/opencode/rutter-layer-compositor/usr/bin/labwc --wlr-randr /tmp/opencode/rutter-layer-compositor/usr/bin/wlr-randr --keep` passed. Pixel probes establish four edge anchors and compact lengths; OpenGL renders all panels and Settings. Settings is configured at 1100x760 with a 40-pixel reservation, then 1100x800 with restored pixels after closure. Real XTEST on the owned X11 host becomes compositor-delivered Wayland presses selecting a layer-owned popup below the unchanged 40-pixel parent; Settings focus survives. Client trace checks initial empty commit, configure acknowledgement before buffers, null xdg parent, get_popup association and role destruction. Output resize and scale 2/1.5 changes reach source-local configured-metrics hooks. Missing output and conflicting popup-role requests also fail explicitly. Final logs: `/tmp/opencode/rutter-layer-hb0j_o4h`.
- The same final labwc command with `--remove-output --keep` passed a separate two-output run. Disabling X11-1 actually removes its wl_output global; all four targeted panels close, their routes are retired, Settings remains, and no panels are created on X11-2. This is a live protocol-removal test, not physical hotplug or output recreation. A preliminary XDestroyWindow probe did not remove the output, and attempts to re-enable the only disabled X11 output were rejected by this compositor. The final probe keeps a second output enabled. Final logs: `/tmp/opencode/rutter-layer-o4bql0we`.

**Harness isolation correction:** Early diagnostic setup paths used inherited display/Wayland addresses for read-only queries. An early labwc launch also retained the inherited D-Bus address, which labwc uses to update DISPLAY/WAYLAND_DISPLAY/XDG_CURRENT_DESKTOP activation variables. Both `dbus-update-activation-environment DISPLAY WAYLAND_DISPLAY XDG_CURRENT_DESKTOP` and `systemctl --user import-environment DISPLAY WAYLAND_DISPLAY XDG_CURRENT_DESKTOP` were executed successfully to restore these keys from the original process environment. No test input or output-control requests were sent to inherited desktop displays. The final driver removes inherited display/session addresses, explicitly addresses owned X servers, uses a private runtime/config directory and empty session autostart/environment files, and avoids automatic wayland-0 naming. The successful final graphical runs used that corrected isolation.

Remaining acceptance gaps: FRAYM's stalled layer callback, physical hotplug/same-name output recreation, live protocol versions 1–3, fractional-scale menu input, layer-parent nested dropdown chains, native Vulkan, non-Linux runtime and live assistive technology. Deterministic version/geometry coverage and ordinary-parent first-issue regressions do not imply those live cases passed. Existing application defaults are backward compatible; no SurfaceEvent variant was added. No dependencies, versions, lockfiles or generated files changed. No files were staged or committed.

## [2026-10-11T22:23:03-03:00] - Complete Interrupted Native Overflow Review Validation - Unreleased

**Context:** Resume the first issue's interrupted review against the existing working tree, including its newer allocation, readiness, configure/input and submenu-chain corrections.

**Challenge:** The previous successful full-suite entry predates the review edits; their safeguards and graphical regressions needed fresh validation without touching the regular desktop or starting the separate layer-shell issue.

**Decision:** Retain the existing review implementation after inspecting its code, tests and diffs and validating its observable boundaries. No additional runtime defect was found in this continuation. Confirm the physical allocation ceiling before requested/configured drawable allocation and resize (including Vulkan's selected extent), successful-frame readiness, configure reconciliation/presentation before pointer input, parent-logical versus popup-buffer coordinates, and constrained chain reflow from actual revealed parent rows. Keep the focused native-menu geometry/presentation/test split. Complete README test-filter documentation and the fork's snapshot/readiness/allocation contract.

**Files Changed:** This continuation updates `README.md`, `vendor/rutter-winit/RUTTER_FORK.md` and this DEVLOG. Reviewed/validated preexisting implementation includes `src/engine/gpu/{popup_limits.rs,cpu.rs,gl.rs,vk.rs}`, `src/engine/runner/native_menu.rs`, `src/engine/runner/native_menu/{geometry.rs,presentation.rs,tests.rs}`, `src/engine/runner/native_menu_review_integration.rs`, `src/widgets/dropdown_menu/geometry.rs`, native integration/raster/geometry/accessibility/hover tests, and the Winit core/Wayland popup boundary.

**Validation:** All compilation, test and analysis operations ran sequentially with `CARGO_BUILD_JOBS=2`. No validation operation from the interrupted run remained active before starting. All graphical runs used owned disposable Weston/private Xwayland sessions; no input was sent to `:0` or `wayland-0`.

- `cargo fmt --all -- --check`, `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check` and `git diff --check` passed. Affected review-source `rustfmt --edition 2024` ran and both formatting checks passed again. Final diffs and Git status were inspected.
- `CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib native_ -- --test-threads=2` passed 31 tests; 28 graphical fixtures were ignored by default. This includes allocation extremes, distinct parent/popup scale conversion, configure serial acknowledgement, constrained unequal-width LTR/RTL chains, actual parent-scroll child alignment, unusable-chain rejection, fractional raster/input conversion, transparency, hover and accessibility.
- `CARGO_BUILD_JOBS=2 cargo test --locked --offline --quiet -- --test-threads=2` passed 680 library tests, 50 binary tests, 235 integration tests and 307 doctests. The 29 default-ignored library tests comprise 28 graphical fixtures and the unrelated CPU diagnostic.
- `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features` and `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed.
- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-wayland -p winit-x11 --locked --offline` passed 16 unit tests and 18 doctests, including the two new core/Wayland geometry-snapshot tests. Eight fork graphical fixtures and four core doctests were ignored by default; the root graphical checks exercise the affected popup boundary.
- Fork all-target Clippy with `-p winit-core -p winit-wayland -p winit-x11 --all-targets --locked --offline -- -D warnings` reproduced the existing unrelated core-test failures: `needless_borrow` at `winit-core/src/casting.rs:56` and `char_lit_as_u8` at `winit-core/src/window.rs:2459`. Scoped fork Clippy with `-p winit-core --lib` and separately `-p winit-wayland -p winit-x11 --all-targets` passed, using the same jobs/target/manifest/locked/offline settings. This does not claim all-target core-test lint success.
- `python3 /tmp/opencode/rutter_overflow_displays.py review 1` passed all four review fixtures: first presentation failure leaves readiness false and reports/dismisses the unusable fallback; oversized configure is rejected before backend resize; a pointer delivered before queued resize/redraw reconciles and presents the new scrolled layout before selection; oversized initial GL popup configuration is rejected before graphics-surface allocation.
- The same temporary driver ran `wayland 1` (10 passed), `x11 1` (11 passed), `wayland 2` (six passed) and `constrained 1` (one passed) sequentially. These cover ContextMenu/DropdownMenu outside both thin orientations, nested menus, XTEST selection/dismissal/focus, usable/unusable CPU fallback, opening reconciliation, multi-window selection/failure routing, and explicitly requested smaller configure with wheel scrolling and End-key reveal. Scale-2 coverage is context/fallback/multi-window/nested context, not dropdown fixtures.
- `python3 /tmp/opencode/rutter_overflow_displays.py live 1` passed the separate compositor-delivered Wayland input fixture. The owned nested Weston's scene graph showed an ARGB `xdg_popup` at (303,662)–(471,706) beyond the unchanged parent at (283,642)–(1083,672); external XTEST on its owned X11 host became actual Wayland parent/popup presses and selected Settings. In total the driver ran 33 successful separate-process graphical invocations covering 27 distinct fixtures. Owned processes were terminated and temporary runtime directories cleaned up. Weston emitted its layer/view teardown diagnostics; no Rutter fixture failed.

Core first-issue behavior is validated for the exercised scenarios; exhaustive live acceptance is not claimed. Spontaneous output-boundary flip/slide/resize, fractional-output pointer input, compositor pixel comparisons of submenu alpha, compositor-delivered nested/multi-window Wayland input, native Vulkan presentation, live assistive technology and non-Linux runtime remain unvalidated. The available checks establish deterministic adjusted/negative/fractional geometry and raster behavior, explicit smaller configure delivery, and real Wayland single-row overflow input. No additional environment for those remaining live scenarios was established in this continuation. The layer-shell issue was not started. No dependencies, versions, lockfiles or generated files changed; nothing was staged or committed, and the preexisting `.gitignore` changes were preserved.

## [2026-10-05T01:20:43-03:00] - Allow Native Menus Outside Thin Parent Viewports - Unreleased

**Context:** Implement only `issues/RUTTER_NATIVE_MENU_OUTSIDE_PARENT_VIEWPORT.md`, including independent native sizing, configured geometry, input and observable fallback.

**Challenge:** Removing parent containment alone leaves menus measured, painted and selected against a thin parent viewport. Wayland also requires a parent-inside anchor, can configure a different position/size/scale, and does not expose an authoritative shell work area.

**Decision:** Measure native ContextMenu/DropdownMenu chains within a finite local 1024×768 logical policy area, with a 320-pixel per-panel height cap and existing scrolling/reveal metrics; preserve the overlay geometry functions. Request a valid 1×1 logical parent anchor plus the union's offset and permit every slide/flip/resize constraint. Resolve the requested panels into the actual popup rectangle and retain that list in the parent engine for painting, hit-testing, hover, wheel targets, lower-layer coverage and dropdown accessibility. Paint/convert input at the actual popup scale and reproject the shared pointer for parent frames. Accept overflow, negative origins, displacement and usable resized surfaces. Add a defaulted Winit `request_popup_layout` transaction; Wayland applies size and position together and emits a configure acknowledgement even for unchanged-size repositioning. Preserve parent-owned state/messages, alpha union gaps, opening callbacks, focus and dismissal. Graphics/configuration failures retain only usable overlays; otherwise dismiss the menu and notify defaulted single/multi-window `native_menu_unavailable` hooks via an ordinary parent-owned message. Capability failure lasts until parent release/resume; repeated unusable opening attempts remain observable. No exhaustive SurfaceEvent variant was added.

**Files Changed:** `src/engine/runner/{native_menu.rs,dropdown_pointer.rs,native_integration.rs,native_overflow_integration.rs}`, `src/engine/{mod.rs,runner.rs,multi_runner.rs}`, `src/engine/multi_runner/{app_adapter.rs,native_menu_integration.rs}`, `src/widgets/dropdown_menu/{geometry.rs,mod.rs}`, `src/render/{mod.rs,dropdown_menu_overlay.rs,overlay_hover.rs}`, `src/accessibility/{mod.rs,dropdown_menu.rs}`, `src/{app.rs,lib.rs,multi_window/mod.rs}`, `tests/unit/{native_menu_render_unit_tests.rs,dropdown_menu_accessibility_unit_tests.rs,overlay_hover_unit_tests.rs}`, `vendor/rutter-winit/winit-core/src/window.rs`, `vendor/rutter-winit/winit-wayland/src/{popup.rs,window/state.rs}`, `README.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and this DEVLOG.

**Validation:** All builds, tests and analysis ran sequentially with `CARGO_BUILD_JOBS=2`; disposable display processes were owned and cleaned up. No input was sent to the user's `:0` or `wayland-0`.

- Affected-file root `rustfmt --edition 2024` and fork `rustfmt --edition 2024 --config-path vendor/rutter-winit/rustfmt.toml` ran. `cargo fmt --all -- --check`, `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check`, and `git diff --check` passed. Final source/docs diffs and Git status were inspected.
- `CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib native_ -- --test-threads=2` passed 25 tests, with 24 graphical fixtures ignored by default. Deterministic/raster coverage includes thin parents, valid outside/negative placement anchors, adjusted/resized scrolling and row selection, differing parent/popup scale conversion, fractional scale 1.5, native union transparency and collapse cleanup, configured accessibility bounds, hover gaps and surface-local failure routing. The new hover assertion was corrected to the existing parent-layer self-masking semantics before this passing run.
- `CARGO_BUILD_JOBS=2 cargo test --locked --offline --quiet -- --test-threads=2` passed 674 library tests, 50 binary tests, all 235 integration tests and 307 doctests; 25 library tests were ignored by default (24 graphical fixtures and the unrelated CPU diagnostic).
- `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features` and `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings` passed. Initial localized Clippy warnings were corrected.
- `CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-wayland -p winit-x11 --locked --offline` passed 14 unit tests and 18 doctests; eight fork graphical fixtures and four core doctests remained ignored. Root menu graphical fixtures below exercise the changed backend boundary.
- Fork all-target Clippy including core (`CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-wayland -p winit-x11 --all-targets --locked --offline -- -D warnings`) failed on unchanged core tests: intentional repeated references at `winit-core/src/casting.rs:56` trigger `needless_borrow`, and the existing character-to-byte test literal at `winit-core/src/window.rs:2403` triggers `char_lit_as_u8`. Those unrelated tests were preserved. The scoped commands with `-p winit-core --lib` and with `-p winit-wayland -p winit-x11 --all-targets` both passed; these do not claim core-test lint coverage.
- A temporary driver `/tmp/opencode/rutter_overflow_displays.py` ran each graphical filter in a separate sequential `cargo test --locked --offline --lib <filter> -- --ignored --nocapture` process, with software GL, a private runtime directory, owned Weston headless/pixman and rootful `Xwayland :98 -shm`. `python3 /tmp/opencode/rutter_overflow_displays.py x11 1` passed 11 fixtures (both menu kinds outside both thin parents, nested menus, selections, outside dismissal, opening reconciliation and keyboard-focus restoration). `python3 /tmp/opencode/rutter_overflow_displays.py wayland 1` passed 10 fixtures (both menu kinds/thin orientations, nested menus, usable/unusable CPU overlays and two-parent selection/failure routing). `python3 /tmp/opencode/rutter_overflow_displays.py wayland 2` passed six context/fallback/multi-window/nested fixtures at integer output scale 2. Old parent-containment assertions were replaced with actual popup/resolved-panel agreement, and fixtures now wait for configured submenu lists before using them.
- `python3 /tmp/opencode/rutter_overflow_displays.py constrained 1` passed `native_wayland_configured_resize_scrolls_and_selects_outside_parent` on a 1100×180 output: an explicitly requested 120×72 popup configure preserves wheel scrolling, End-key reveal and selection. An earlier short-output probe did **not** cause Weston to shrink the 320-pixel request; spontaneous output-boundary resize is not claimed.
- `python3 /tmp/opencode/rutter_overflow_displays.py live 1` passed `native_wayland_compositor_pointer_selects_outside_thin_parent`. It ran a nested Weston's X11 backend on the owned Xwayland server; an external XTEST driver right-clicked the parent and left-clicked Settings via the nested host. Weston delivered actual Wayland seat events, with one parent and one popup press and no synthetic runner input. Its scene graph showed an ARGB `xdg_popup` at (303,662)–(471,706), extending beyond the unchanged 800×30 parent at (283,642)–(1083,672). All owned processes were terminated afterwards.

Initial automatic Weston Xwayland startup crashed in Mesa EGL and could not initialize Arboard's default X11 clipboard; explicitly launching the owned rootful Xwayland with `-shm` provided the isolated clipboard/input display. The successful setup required no application dependency or real desktop connection. Native creation/presentation and usable/unusable fallback are validated with OpenGL/softbuffer; no live Vulkan claim is made.

Remaining live acceptance gaps are explicit: spontaneous compositor output-boundary flip/slide/resize, fractional-output pointer input, screenshot comparisons of submenu-union alpha, compositor-delivered nested/multi-window Wayland input, live assistive technology and non-Linux runtime were not established. Adjusted/negative geometry, fractional raster/input conversion and alpha gaps have deterministic coverage; smaller configure delivery has live synthetic-input coverage. The separate layer-shell issue was neither edited nor begun. No new dependencies, version changes, lockfile changes, generated-file changes, staging or commits occurred. The preexisting unstaged `.gitignore` modification was preserved.

## [2026-10-02T23:07:38-03:00] - Restore X11 Keyboard Focus After Native Menus Close - Unreleased

**Context:** Continue the pending ContextMenu X11 interaction validation and correct the keyboard-focus loss exposed by the live demo.

**Challenge:** Override-redirect popups are children of the screen root, so X11's `RevertToParent` does not restore their `WM_TRANSIENT_FOR` application parent. Existing tests checked retained widget focus but not the server's input focus or subsequent native key delivery. Restoration must preserve a preceding active popup without stealing focus from another window or targeting hidden/dropped windows.

**Decision:** Keep a weak parent reference and the popup's active policy in the X11 backend. Before hiding or destroying a popup, restore keyboard focus only if that popup still owns it, choosing the preceding visible active popup or a live, server-viewable parent. Use the latest event timestamp so the server can reject restoration after a newer focus change. Reacquire focus when showing an active popup, retain inactive behavior, and restore focus on pointer-grab creation failure. Keep this in the platform backend instead of relying on WM activation requests from Rutter. Add a disposable-display regression covering popup stacks, hide/show/drop, lower-popup removal, inactive popups, hidden parents, external focus preservation, and an XTEST key delivered to the restored parent. Require actual parent input focus after selection in all three existing Rutter ContextMenu graphical fixtures.

**Files Changed:** `vendor/rutter-winit/winit-x11/src/window.rs`, `vendor/rutter-winit/winit-x11/tests/popup_keyboard_focus.rs`, `src/engine/runner/native_integration.rs`, `vendor/rutter-winit/RUTTER_FORK.md`, and `decisions/DEVLOG.md`.

**Validation:** Resource-intensive operations ran sequentially with `CARGO_BUILD_JOBS=2`.

- The new `popup_keyboard_focus` graphical regression failed before the fix because hiding the topmost popup left input focus on the root, then passed after the fix. All eight fork graphical binaries (`popup_keyboard_focus`, `popup`, `popup_movement`, `popup_dismissal`, `popup_parent_destroy`, `popup_grab_stack`, `popup_multi_pointer`, `popup_selection`) passed in separate sequential processes on disposable Xephyr `:98`, using `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --test <binary> --locked --offline -- --ignored --nocapture`.
- All seven Rutter X11 graphical fixtures passed separately with software GL and `cargo test --locked --offline --lib engine::runner::native_integration::<test> -- --ignored --exact --nocapture`, including the new server-focus assertions after ContextMenu selection. An initial invocation with unqualified exact filters matched no tests; the qualified invocations each ran one test.
- `cargo build --locked --offline --bin rutter` passed. A temporary Python/ctypes XTEST harness outside the repository exercised the rebuilt `context_menu` demo on disposable Xephyr. Screenshots and status-region comparisons confirmed Copy, nested pointer and native-keyboard Projects selection, Escape/Tab/outside-click dismissal without action changes, CTRL+O/CTRL+C/F2/Delete actions, disabled CTRL+V, and disabled Paste clicks. Parent input focus was checked after each dismissal; no manual refocusing was used between menu closure and shortcuts. The harness was corrected to select the viewable OpenGL window rather than a disappearing or unmapped Vulkan bootstrap window. Its final run passed and cleaned up the demo/display processes.
- The first full-suite invocation was interrupted before results were returned. After verifying that no validation processes remained, `cargo test --locked --offline --no-run` completed, and `cargo test --locked --offline --quiet -- --test-threads=2` passed 670 library tests, 50 binary tests, all 235 integration tests, and 307 doctests; 10 library tests were ignored by default (nine graphical fixtures and the diagnostic CPU profile).
- `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --locked --offline` passed six unit tests and two doctests; its eight graphical tests were also run explicitly above. Rutter `cargo check --locked --offline --all-targets --all-features`, Rutter `cargo clippy --locked --offline --all-targets --all-features -- -D warnings`, fork `CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --all-targets --locked --offline -- -D warnings`, affected-file `rustfmt --edition 2024`, both workspace `cargo fmt ... --all -- --check` commands, and `git diff --check` passed. Final changes and Git status were reviewed.

Bare Xephyr has no alpha compositor: screenshots show black transparent gaps between submenu panels and do not establish correct compositor presentation. No compositor-backed X11 pixel comparison, other WM policy, live multirunner focus behavior, non-Linux runtime, or assistive-technology client was tested in this continuation. Wayland display fixtures and the CPU timing diagnostic were not rerun because this correction is confined to X11 focus handling. No dependencies, public APIs, versions, lockfiles, configuration formats, or generated source files changed for this fix; preexisting changes, including the user's `.gitignore`, were preserved.

## [2026-10-01T23:10:53-03:00] - Add SVG Icons and Shortcut Labels to ContextMenu - Unreleased

**Context:** Support context-menu rows such as an SVG copy icon followed by Copy and an inline-end CTRL+C label, and demonstrate the feature in the existing widget example.

**Challenge:** Presentation metadata must preserve borrowed lifetimes, disabled behavior, recursive paths, typeahead and runtime topology. Icon and shortcut columns must fit both overlay and transparent native menus without overlapping labels, submenu arrows or scrollbars at fractional scales and in RTL.

**Alternatives:** Adding fields directly to Item/Submenu would simplify storage but break existing direct variant construction and field-exhaustive patterns. A presentation wrapper retains those field shapes and constructors, although exhaustive enum matches still need an additional branch.

**Decision:** Add `ContextMenuEntry::Decorated` with borrowed SVG bytes and shortcut text, merged by `with_svg_icon` and `with_shortcut_label`. Semantic accessors transparently unwrap presentation, and owned navigation caches omit it. Share measured per-panel command/shortcut columns through a focused `menu_row` renderer; shortcuts align to inline end, icons occupy a 16×16 logical gutter and disabled icons use reduced opacity. Reuse the existing bounded SVG validation/rasterization and persistent engine image cache in both overlay and native paths. Preserve SVG source colors and existing invalid-image fallback. Shortcuts remain display metadata; the example explicitly binds CTRL+C/CTRL+O/F2/Delete through the existing surface-local hook to status-only actions, leaves disabled Paste unbound, and performs no clipboard or filesystem operation. Existing Item/Submenu field shapes and constructor signatures are unchanged; downstream exhaustive ContextMenuEntry matches must handle Decorated or use semantic accessors.

**Files Changed:** `src/widget/mod.rs`, `src/widgets/dropdown_menu/runtime.rs`, `src/render/{menu_row.rs,dropdown_menu_overlay.rs,mod.rs,hit_test.rs}`, `src/engine/mod.rs`, `src/engine/runner/native_integration.rs`, `examples/widgets/context_menu_demo.rs`, ContextMenu entry/decoration raster/demo/engine/overlay tests, DropdownMenu mark regressions, native-menu raster fixtures, `README.md`, and `decisions/DEVLOG.md`.

**Validation:** All resource-intensive commands ran sequentially with `CARGO_BUILD_JOBS=2`. Targeted ContextMenu tests passed (51 passed, 3 graphical fixtures ignored), DropdownMenu/native-menu tests passed, and the demo passed all 7 tests covering equivalent click/shortcut actions, modifier/repeat behavior and disabled Paste. Added raster coverage checks both themes, LTR/RTL, scales 1/1.5/2, preserved SVG colors, disabled attenuation, repeated cache reuse, independent columns at each level, trailing alignment of short shortcuts, narrow-panel suppression, transparent gaps, cleared buffers and rejected SVG/raster limits. A shared-painter regression verifies checked/unchecked and selected/unselected DropdownMenu marks. The initial demo compile exposed a by-reference ShortcutEvent signature mismatch; it was corrected to the existing by-value hook before successful validation. The first full-suite invocation hit the 300-second tool timeout without reporting suite results; `cargo test --locked --offline --no-run` completed compilation and subsequent `cargo test --locked --offline --quiet -- --test-threads=2` runs passed 662 library tests, 50 binary tests, all integration suites and 307 doctests (9 graphical tests ignored by default). All 7 X11 graphical fixtures passed separately on disposable Xephyr :98 with software GL, including decorated context entries and nested selection. Both existing Wayland DropdownMenu fixtures passed separately on disposable Weston headless/pixman, covering OpenGL placement and CPU overlay fallback. `cargo check --locked --offline --all-targets --all-features`, `cargo clippy --locked --offline --all-targets --all-features -- -D warnings`, `cargo build --locked --offline --bin rutter`, `cargo fmt --all -- --check` and `git diff --check` passed. The rebuilt context_menu demo mapped an 800×600 window and remained running during a five-second isolated Xephyr startup smoke check, using the expected OpenGL fallback when Vulkan presentation was unavailable. Final diff and Git status were reviewed. Compositor screenshot comparison, dedicated decorated ContextMenu input/presentation on Wayland, graphical multirunner, Windows/macOS and live assistive-technology validation were not performed; the previously recorded native focus/configuration concerns remain outside this change. No dependencies, version/lockfile changes or generated-file edits were made; prior changes, including .gitignore, were preserved. Nothing was staged or committed.

## [2026-10-01T12:46:59-03:00] - Add Cascading ContextMenu Widget Example - Unreleased

**Context:** Add a ContextMenu demonstration alongside Dialog and Counter, with a right-click area, two submenu levels, disabled entries, separators and visible feedback for the last action.

**Challenge:** ContextMenu previously supported only flat items and separators. A genuine submenu example required framework support across retained state, geometry, painting, hit testing, keyboard/pointer input and the existing transparent native popup path. Opening callbacks can change menu topology, and retained menus must stop receiving input when their owners become hidden or disabled.

**Alternatives:** A flat-only example would omit the requested interaction. Simulating cascading menus with DropdownMenu triggers would demonstrate the wrong widget. The user explicitly approved extending ContextMenu after the missing capability and exhaustive-match compatibility concern were explained.

**Decision:** Add recursively owned `ContextMenuEntry::Submenu` entries with borrowed labels and enabled/disabled constructors while retaining the existing borrowed-slice widget constructor. Reuse DropdownMenu's entry-access contract, retained navigation, recursive geometry, painter and input transitions, with ContextMenu-specific pointer anchoring, row dimensions and theme-aware widths for every level. Native popup bounds now cover the union of all open context panels, preserving transparent clears and overlay fallback. Keep the invoking widget's focus while navigating. Reconcile runtime after the opening callback and track currently interactable owners separately to close stale menus. Forward native popup modifier changes into retained keyboard state. The example keeps its entry slice in state, starts Dark with the shared theme toggle, and only updates status text for actions; it performs no filesystem or clipboard operations.

**Files Changed:** `examples/widgets/context_menu_demo.rs`, `examples/widgets/mod.rs`, `src/main.rs`, `src/widget/mod.rs`, `src/widgets/dropdown_menu/{mod.rs,runtime.rs,geometry.rs}`, `src/engine/{mod.rs,widget_state.rs,dropdown_menu_runtime.rs,runner.rs}`, runner modules `dropdown_keyboard.rs`, `dropdown_pointer.rs`, `secondary_pointer.rs`, `native_menu.rs` and `native_integration.rs`, rendering modules `mod.rs`, `context_menu_overlay.rs`, `dropdown_menu_overlay.rs`, `hit_test.rs`, `overlay_hover.rs` and `select_overlay/collector.rs`, ContextMenu demo/engine/navigation/overlay unit tests, native-menu raster regressions, the shared example-theme test, and `README.md`. Authorized source-compatibility changes: exhaustive matches on `ContextMenuEntry` and `ContextMenuOverlayHit` must handle `Submenu`; explicit `ContextMenuState` literals must initialize the new `navigation` field or use its default. No configuration or stored-data migration is required.

**Validation:** Resource-intensive operations ran sequentially with `CARGO_BUILD_JOBS=2`. Targeted framework checks passed: `cargo test --locked --offline --lib context_menu` (41 passed, 3 graphical fixtures ignored), `--lib dropdown_menu` (67 passed), `--lib native_menu` (9 passed), and the ContextMenu doctest filters. `cargo test --locked --offline --bin rutter context_menu_demo -- --test-threads=2` passed all 4 demo tests, and the foundational theme-selector test passed. An initial full-suite invocation hit the 240-second tool timeout before producing output; `cargo test --locked --offline --no-run` then completed compilation, and `cargo test --locked --offline --quiet -- --test-threads=2` passed 651 library tests, 47 binary tests, all integration suites and 305 doctests (9 graphical tests ignored by default). All 7 X11 graphical fixtures, including nested context selection and opening-time topology changes, passed in separate Cargo processes on disposable Xephyr `:98` with `DISPLAY=:98 LIBGL_ALWAYS_SOFTWARE=1 cargo test --locked --offline --lib <test-name> -- --ignored --nocapture`. Both existing Wayland DropdownMenu fixtures passed separately on disposable Weston headless/pixman: OpenGL native placement/selection and CPU overlay fallback. `cargo check --locked --offline --all-targets --all-features`, `cargo clippy --locked --offline --all-targets --all-features -- -D warnings`, `cargo fmt --all -- --check` and `git diff --check` passed. `cargo build --locked --offline --bin rutter` passed; the built `context_menu` demo stayed running and mapped an 800×600 Rutter window on disposable Xephyr during a five-second startup smoke check, using OpenGL after the expected Vulkan presentation fallback. Final diff and Git status were reviewed. No compositor screenshot comparison, live ContextMenu submenu check on Wayland, live graphical multirunner check, Windows/macOS check or live assistive-technology check was performed. The preexisting native multirunner parent/popup focus-loss grouping concern and unverified asynchronous left-extending popup shrink behavior remain outside this feature's validation. No new dependencies, version/lockfile changes or generated-file edits were made for this task; prior changes, including `.gitignore`, were preserved. Nothing was staged or committed.

## [2026-10-01T01:44:56-03:00] - Finish Native Menu Artifact Correction and Validation - Unreleased

**Context:** Complete the correction and pending validation of the borderless region covering the main layout when dropdown submenus open.

**Challenge:** One native popup holds the rectangular union of all submenu panels. Its opaque window attributes and parent-themed clear filled the gaps between panels, obscuring underlying content even though the native renderer did not paint the parent widget tree. Validation also encountered a missing `target/debug/deps/librutter.rlib` during rustdoc execution and timed out before reporting complete doctest results.

**Decision:** Request transparent native menu surfaces and make `draw_native_menu` own the transparent clear for every popup frame. Remove the parent-themed clear from native-menu painting. Preserve existing alpha-capability checks and fall back to the in-window overlay for RGB-only CPU presentation instead of drawing an opaque popup. Add raster regressions for transparent gaps in both themes, LTR/RTL and fractional scale, and removal of collapsed-submenu pixels. Exercise the Wayland native path with OpenGL and the CPU fallback separately. Rebuild the library through Cargo and rerun doctests without changing examples or disabling tests; missing build-artifact errors no longer reproduce in the completed runs.

**Files Changed:** `src/engine/runner/{native_menu.rs,native_integration.rs}`, `src/engine/mod.rs`, `src/render/mod.rs`, `tests/unit/native_menu_render_unit_tests.rs`, `README.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and `decisions/DEVLOG.md`. Focus-ring changes from the intervening task were preserved.

**Validation:** All resource-intensive commands ran sequentially. The two raster regressions failed before the correction and passed afterward. The final run of `CARGO_BUILD_JOBS=2 cargo test --locked --offline --quiet -- --test-threads=2` passed 631 library tests, 43 binary tests, all integration suites and all 302 doctests (7 display-dependent tests ignored by default). `CARGO_BUILD_JOBS=2 cargo test --locked --offline --doc --quiet -- --test-threads=1` separately passed all 302 doctests. The initial filtered doctest attempt reproduced missing-rlib compilation errors and hit a 180-second tool timeout; `cargo test --locked --offline --doc -v -- --list` rebuilt the library and listed all 302 tests before the successful complete reruns. Targeted `cargo test --locked --offline --lib native_menu_render_tests -- --test-threads=2` passed 2 tests, and `cargo test --locked --offline --lib engine::runner::native_menu::tests -- --test-threads=2` passed 4 tests. All five Rutter X11 graphical tests passed separately on disposable Xephyr `:98` with `DISPLAY=:98 LIBGL_ALWAYS_SOFTWARE=1 CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib <test-name> -- --ignored --nocapture`. The native Wayland OpenGL test and CPU fallback/selection test passed in separate Cargo processes on disposable Weston headless/pixman at 800×600. `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --all-features`, `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets --all-features -- -D warnings`, `cargo fmt --all -- --check`, and `git diff --check` passed. Final diff and Git status were reviewed. Compositor screenshot comparisons, real Wayland input/grabs, Wayland Vulkan, graphical multirunner popups, Windows/macOS and live assistive-technology clients remain outside this validation. No new dependencies, version changes, lockfile edits or generated-file edits were made for this correction; preexisting changes and the user's `.gitignore` were preserved.

## [2026-10-01T01:29:16-03:00] - Slim Shared Focus Rings - Unreleased

**Context:** Reduce the visual weight of focus rings without removing keyboard-focus feedback.

**Challenge:** The shared outline combined a 4-pixel contrast stroke with a 2-pixel accent stroke and extended 3.5 logical pixels beyond the component.

**Decision:** Halve the contrast and accent strokes to 2 and 1 logical pixels, and halve the outer offset to 0.75 pixels. Preserve existing theme-dependent colors, antialiasing, focus routing and layout dimensions. Add raster coverage for a compact but visible ring in both themes at scales 1, 1.5 and 2.

**Files Changed:** `src/render/mod.rs`, `tests/unit/focus_ring_render_unit_tests.rs`, and `decisions/DEVLOG.md`.

**Validation:** `cargo fmt --all`; `CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib focus_ring_render_tests -- --test-threads=2` (1 passed); `CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib --quiet -- --test-threads=2` (631 passed, 7 display-dependent tests ignored); `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets -- -D warnings`; `cargo fmt --all -- --check`; `git diff --check`. No graphical screenshot comparison or full doctest rerun was performed during this styling change. The earlier doctest failure/timeout was subsequently investigated and the full suite passed, as recorded in the newer native-menu artifact validation entry. No dependencies, versions, lockfiles or generated files changed for this adjustment.

## [2026-09-30T23:36:01-03:00] - Correct Native Menu Placement on X11 and Wayland - Unreleased

**Context:** Fix native dropdowns appearing shifted left or clipped on both Linux window systems while preserving submenu selection and overlay fallback.

**Challenge:** X11 reported desktop-space popup coordinates where the runner needed parent-content coordinates, and configure notifications could restore an outdated positioner. Wayland's implicit center gravity shifted the popup; anchor-size variable shadowing also replaced the requested surface size with 1×1. Submenu resizing configures asynchronously and must not hide the menu or trigger premature fallback.

**Decision:** Report parent-content popup coordinates, synchronize X11 repositioning with its positioner, and give implicit Wayland positions top-left anchoring while preserving explicit positioners. Keep anchor and surface sizes separate. Rutter uses an explicit positioner and one requested origin for painting/input, validates configured bounds, and keeps the overlay until popup readiness with a two-second configuration deadline in both runners. Regression coverage includes an independently created Wayland popup's initial size/position, right-edge clamping, decorated/displaced X11 parents, and Wayland submenu expansion and selection.

**Files Changed:** `vendor/rutter-winit/winit-{core/src/window.rs,x11/src/window.rs,x11/tests/popup_movement.rs,wayland/src/popup.rs}`, `src/engine/runner/{native_menu.rs,native_integration.rs}`, `src/engine/{runner.rs,multi_runner.rs}`, `README.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and `decisions/DEVLOG.md`.

**Validation:** Sequentially ran `cargo fmt --all`, affected-fork `rustfmt --edition 2024`, both workspace `cargo fmt ... -- --check` commands, and `git diff --check`; targeted native-menu tests (3 passed); `CARGO_TARGET_DIR=target CARGO_BUILD_JOBS=2 cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-wayland -p winit-x11 --offline` (2 Wayland unit tests, 6 X11 unit tests and 2 X11 doctests passed; graphical tests ignored by default). `CARGO_BUILD_JOBS=2 cargo test --locked --offline -- --test-threads=2` passed 627 library tests, 43 binary tests and all integration tests, then hit the tool's 240-second timeout at doctest startup; `CARGO_BUILD_JOBS=2 cargo test --locked --offline --doc -- --test-threads=2` separately passed all 302 doctests. `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --features image-rs-decoder` and Rutter `cargo clippy --locked --offline --all-targets -- -D warnings` passed. Fork `cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-wayland -p winit-x11 --all-targets --offline -- -D warnings` passed after moving the test module to the end of the file. On disposable Weston headless/pixman, `WAYLAND_DISPLAY=<test-socket> CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib native_wayland_dropdown_stays_at_parent_anchor_during_submenu_expansion -- --ignored --nocapture` passed. On disposable Xephyr `:98`, all seven fork popup integration binaries and all five Rutter X11 graphical tests passed in separate, sequential Cargo processes (software GL for Rutter). Wayland input is synthetic at the runner boundary; screenshot pixels, compositor-delivered Wayland input/grabs, Wayland GPU backends, graphical multirunner popups, Windows/macOS, and real assistive-technology clients remain unverified. No dependency, version, lockfile, generated-file, or user `.gitignore` changes were made for this correction.

## [2026-09-29T23:58:58-03:00] - Render Built-In Menus in Native Popups - Unreleased

**Context:** Connect Rutter's built-in dropdown and context-menu widgets to parented popup windows from the local Winit fork.

**Challenge:** Menus previously painted and hit-tested using the parent canvas and logical viewport. A popup has a separate graphics surface, physical coordinates, a different native window ID and an independent lifetime; dropdown submenus can expand the painted area while a pointer grab is active. Multisurface application focus-loss handling must not mistake a menu popup for a separate application surface.

**Alternatives:** Creating another `SurfaceRunner` for each menu would duplicate widget trees, focus, menu state and message routing. Keeping the existing state in the parent engine and rendering only its menu into a child popup preserves observable widget semantics and allows a fallback where native popups cannot be created or positioned.

**Decision:** Use a single `WindowType::Popup` per open dropdown/submenu chain or context menu, created with the parent's live raw window handle and the parent's graphics backend type. Reuse the existing menu geometry, paint it with a parent-to-popup canvas translation, route popup-local mouse, wheel and keyboard events back to the parent's widget state, and suppress that menu's in-window drawing. Reposition/resize the popup as menu geometry changes, release it before the parent on suspension or destruction, and fall back to the existing overlay if native creation or reported positioning fails. Route popup IDs through the multirunner without reporting a second application surface or closing the parent due solely to popup activation. Other overlay widgets remain in-window; X11 outside presses are consumed and are not replayed to the underlying window. Accessibility continues to publish menu nodes through the parent adapter; behavior with an assistive-technology client on the separate popup remains unverified.

**Files Changed:** `src/engine/runner/native_menu.rs`, `src/engine/runner/native_integration.rs`, `src/engine/{runner.rs,mod.rs,multi_runner.rs,multi_runner/surface_events.rs}`, `src/render/{mod.rs,dropdown_menu_overlay.rs}`, `README.md`, `vendor/rutter-winit/RUTTER_FORK.md`, and `decisions/DEVLOG.md`.

**Validation:** `cargo fmt --all` and `cargo fmt --all -- --check`; `CARGO_BUILD_JOBS=2 cargo test --locked --offline -- --test-threads=2` (625 library tests passed, 5 display tests ignored, 43 binary tests, integration tests and 302 doctests passed); `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets --features image-rs-decoder`; `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets -- -D warnings`; `git diff --check`. On disposable Xephyr `:98`, five separate `DISPLAY=:98 CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib <test name> -- --ignored` processes passed: the original GL/button/AccessKit test, native dropdown selection, native submenu selection, outside-click dismissal without selection and native context-menu selection. Running multiple ignored display tests in the same test process cannot recreate the Winit event loop; the tests were rerun separately. Windows/macOS/Wayland behavior, live assistive-technology clients, and a graphical multirunner popup were not tested.

## [2026-09-29T23:16:38-03:00] - Integrate Local Winit and Native Adapters in Rutter - Unreleased

**Context:** Connect the local Winit 0.31 beta, AccessKit adapter and Glutin bridge forks to Rutter and preserve its existing rendering and widget behavior.

**Challenge:** The beta replaces concrete window types, user events, surface lifecycle callbacks and mouse input with trait windows, wake-only proxies, render-surface callbacks and positioned pointer events. The new AccessKit adapter requires `accesskit 0.25.1`. The event loop now owns its `'static` application handler, so typed runtime failures cannot be read directly afterward.

**Alternatives:** Keep the registry bridges in parallel with the local Winit (would create incompatible Winit types and fail to integrate graphics/accessibility), or migrate all three dependencies together. For typed error reporting, passing a borrowed runtime to `run_app` no longer satisfies its `'static` bound; a shared completion slot populated when the owned handler drops retains the public `try_run` error contracts on blocking platforms.

**Decision:** Point Rutter at the three local path dependencies and align `accesskit` to 0.25.1 while leaving core `glutin 0.32.3` unchanged. Adapt render backends to `Rc<dyn Window>` and `surface_size()`, create/accessibility-adapt windows only in `can_create_surfaces` and release them in `destroy_surfaces`, and use positioned mouse-source pointer events without treating touch/tablet events as mouse gestures. Preserve `WindowConfig`'s public inner-size names and normalize Space shortcuts and Meta modifiers. Use the wake-only proxy for accessibility and bounded worker ingress, explicitly close ingress when its owner drops, and preserve typed runtime errors through a shared completion slot. Keep Rutter menus as in-window overlays; merely linking the X11 popup-capable fork does not turn them into native popups.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `src/app/shortcut.rs`, `src/accessibility/mod.rs`, `src/engine/{mod.rs,gpu.rs,gpu/,runner.rs,runner/,multi_runner.rs,multi_runner/}`, `src/multi_window/{ingress.rs,window_config.rs}`, `tests/unit/{multi_runner_unit_tests.rs,multi_window_unit_tests.rs}`, `README.md`, and the three fork READMEs. The user's preexisting `.gitignore` change was not modified.

**Validation:** `cargo fmt --all` and `cargo fmt --all -- --check`; `CARGO_BUILD_JOBS=2 cargo check --locked --offline --all-targets`; `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets -- -D warnings`; `CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib -- --test-threads=2` (622 passed before the final tests were added); `CARGO_BUILD_JOBS=2 cargo test --locked --offline -- --test-threads=2` (623 library tests, 43 binary tests, all integration tests and 302 doctests passed; native X11 test ignored by default); `DISPLAY=:98 LIBGL_ALWAYS_SOFTWARE=1 CARGO_BUILD_JOBS=2 cargo test --locked --offline --lib native_mouse_selects_a_rendered_rutter_widget_with_accessibility_adapter -- --ignored --nocapture` passed on disposable Xephyr with an actual Rutter button, GL rendering, XTEST click, AccessKit adapter and native-surface recreation; `cargo tree --locked --offline -i winit` reported one Winit instance shared by Rutter and both adapters; `git diff --check`. Non-Linux runtimes, live AT-SPI clients, and native Rutter popup widgets were not tested.

## [2026-09-29T01:41:55-03:00] - Adapt Glutin Winit Bridge to Local Winit Beta - Unreleased

**Context:** Prepare Rutter's OpenGL bootstrap for `rutter-winit 0.31.0-beta.3` without integrating the Winit migration into Rutter.

**Challenge:** Published `glutin-winit 0.5.0` uses Winit 0.30 concrete windows and deprecated event-loop window creation. Winit 0.31 requires an active event loop, returns boxed trait windows and distinguishes surface size from outer window size; GLX still needs its matching X11 visual.

**Alternatives:** Vendor `glutin 0.32.3` itself (would duplicate the GL implementation even though it has no Winit dependency) or fork just `glutin-winit 0.5.0` while pinning the existing glutin release. The narrower bridge fork avoids unrelated GL changes and new registry dependencies.

**Decision:** Fork the MIT-licensed `glutin-winit` bridge under `vendor/rutter-glutin-winit`, targeting the local Winit fork and unmodified `glutin 0.32.3`. Accept `&dyn ActiveEventLoop`, return `Box<dyn Window>`, create/resize GL surfaces with `surface_size`, and preserve existing X11 platform attributes when installing the selected GLX visual. Reject incompatible platform attributes with a contextual Winit `RequestError`; retain EGL/GLX/WGL/CGL selection and nontransparent-config handling. Rutter continues using its published Winit 0.30 bridge until its GL backend and other adapters are migrated together.

**Files Changed:** `vendor/rutter-glutin-winit/` (manifest, source, MIT license, integration tests and README), `vendor/rutter-winit/RUTTER_FORK.md`, `README.md`, `decisions/DEVLOG.md`; corrected local-publication wording in `vendor/rutter-accesskit-winit/README.md`.

**Validation:** `cargo fmt --manifest-path vendor/rutter-glutin-winit/Cargo.toml --all -- --check`; `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-glutin-winit/Cargo.toml --offline` (4 unit tests, 2 doctests passed; display test ignored by default); `DISPLAY=:98 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-glutin-winit/Cargo.toml --test display_builder --offline -- --ignored` passed on disposable Xephyr with a real GL config, window, surface and current context; `CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-glutin-winit/Cargo.toml --all-targets --offline -- -D warnings`; `CARGO_TARGET_DIR=target cargo check --manifest-path vendor/rutter-glutin-winit/Cargo.toml --lib --offline --no-default-features --features egl,x11`, `--features glx` and `--features egl,wayland`; `CARGO_TARGET_DIR=target cargo check --manifest-path vendor/rutter-glutin-winit/Cargo.toml --target x86_64-unknown-freebsd --lib --no-default-features --features egl,glx --offline`; `cargo check --locked --offline --all-targets` (Rutter); `diff -u` verified upstream MIT license; `git diff --check`. No Rutter GL frame or non-Linux graphics runtime was tested.

## [2026-09-29T01:08:26-03:00] - Fork AccessKit Winit Adapter for Local Winit Beta - Unreleased

**Context:** Prepare AccessKit's `accesskit_winit 0.34.1` adapter for the standalone `rutter-winit 0.31.0-beta.3` fork without migrating Rutter yet.

**Challenge:** Winit 0.31 replaces concrete windows/event loops with trait objects, renames inner geometry to surface geometry, removes raw-window-handle 0.5 and changes event-loop proxies from typed event delivery to wake-only signals. AccessKit 0.34.1 also requires `accesskit 0.25.1`, whereas Rutter still uses 0.24.0.

**Alternatives:** Keep only direct handlers and remove proxy constructors (smaller fork, but loses upstream event-dispatch mode); retain them using an application-owned channel plus a wake-only Winit proxy (explicit dispatch, supports mixed handlers). The latter preserves those modes without pretending Winit can transport payloads.

**Decision:** Vendor the 0.34.1 adapter with native platform modules and upstream Apache-2.0 license. Use `&dyn ActiveEventLoop`/`&dyn Window`, compute Unix surface bounds from the window origin plus `surface_position`, and send proxy-based events through `std::sync::mpsc::Sender<Event>` before calling `EventLoopProxy::wake_up`. Retain direct handler, event processing and conditional updates; use raw-window-handle 0.6 only. Do not change Rutter's current dependencies or glutin bridge.

**Files Changed:** `vendor/rutter-accesskit-winit/` (manifest, source, tests, license and documentation), `vendor/rutter-winit/RUTTER_FORK.md`, `README.md`, `decisions/DEVLOG.md`.

**Validation:** `cargo fmt --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --all -- --check`; `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --offline` (4 unit tests passed; display test ignored by default); `DISPLAY=:98 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --test direct_handlers --offline -- --ignored` passed on disposable Xephyr; `CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --all-targets --offline -- -D warnings`; `CARGO_TARGET_DIR=target cargo check --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --lib --no-default-features --features winit/x11 --offline`; `CARGO_TARGET_DIR=target cargo check --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --target x86_64-unknown-freebsd --lib --no-default-features --features accesskit_unix,async-io,winit/x11 --offline`; `CARGO_TARGET_DIR=target cargo check --manifest-path vendor/rutter-accesskit-winit/Cargo.toml --lib --no-default-features --features accesskit_unix,tokio,winit/x11`; `cargo check --locked --offline --all-targets` for Rutter; `diff -u LICENSE_APACHE_2.0 vendor/rutter-accesskit-winit/LICENSE-APACHE`; `git diff --check`. Full default-feature FreeBSD cross-check could not complete because `wayland-sys` needs a FreeBSD pkg-config sysroot. No AT-SPI client or other native platform behavior was exercised.

## [2026-09-29T00:34:31-03:00] - Verify Selecting an X11 Popup Option - Unreleased

**Context:** Confirm that pointer capture does not prevent selecting an option inside an X11 popup before integrating the fork with Rutter.

**Challenge:** Previous X11 integration tests covered popup creation and outside-click dismissal but did not observe an inside press/release reaching an application callback.

**Decision:** Add a standalone integration test with two menu-option hit regions in its application handler. On an isolated X11 display, inject a left click through XTEST at the second region and require its press, release, selection, no `CloseRequested`, and a still-active pointer grab. This tests the X11 event path without misrepresenting it as a Rutter widget test.

**Files Changed:** `vendor/rutter-winit/winit-x11/tests/popup_selection.rs`, `vendor/rutter-winit/RUTTER_FORK.md`, `decisions/DEVLOG.md`.

**Validation:** `rustfmt --edition 2024 vendor/rutter-winit/winit-x11/tests/popup_selection.rs`; `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check`; `DISPLAY=:98 CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --test popup_selection --offline -- --ignored` passed on disposable Xephyr `:98`; `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --offline` (6 unit tests and 2 doctests passed; integration tests compiled and ignored by default); `CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --all-targets --offline -- -D warnings`; `git diff --check`. No actual Rutter popup widget or physical mouse was tested.

## [2026-09-29T00:16:47-03:00] - Track X11 Popup Parents and Master Pointers - Unreleased

**Context:** Address the remaining safe X11 popup lifecycle and multipointer limitations without integrating the fork into Rutter.

**Challenge:** XInput2 active asynchronous grabs cannot replay an outside press and do not affect XI2.2 touch sequences; managing multiple master pointers and nested popup grabs requires per-event-loop ownership, rollback, and device-hierarchy handling.

**Alternatives:** Global passive synchronous pointer and touch grabs could replay presses and manage touch ownership but risk conflicting with other clients' grabs, shortcuts, and touch processing. Synthetic XTEST or `SendEvent` input cannot faithfully replay the original click. The user selected retaining isolated input behavior instead of global interception.

**Decision:** Grab every enabled master pointer for the visible popup, refresh grabs when the XI2 hierarchy changes, and restore the previous visible popup when the topmost popup releases its grabs. When a parent is destroyed, hide its descendant popups, release captures, and deliver `CloseRequested` before the parent's `Destroyed` event. Explicitly document the remaining protocol and policy limits on outside-click delivery and touch capture.

**Files Changed:** `vendor/rutter-winit/winit-x11/src/{window,event_loop,event_processor}.rs`, `vendor/rutter-winit/winit-x11/tests/{popup_parent_destroy,popup_grab_stack,popup_multi_pointer}.rs`, `vendor/rutter-winit/RUTTER_FORK.md`, `decisions/DEVLOG.md`.

**Validation:** `rustfmt --edition 2024` on changed Rust files; `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check`; `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --offline` (6 unit tests, 2 doctests, integration tests compiled); six `--offline -- --ignored` X11 integration test binaries (`popup`, `popup_movement`, `popup_dismissal`, `popup_parent_destroy`, `popup_grab_stack`, `popup_multi_pointer`) passed sequentially on disposable Xephyr `:98`; `CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --all-targets --offline -- -D warnings`; `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-common -p winit-x11 -p winit --lib --offline`; `cargo check --locked --offline --all-targets` (Rutter); `git diff --check`. No real touch hardware, other window managers, or cross-process click replay was tested.

## [2026-09-28T23:31:57-03:00] - Complete X11 Popup Pointer and Parent Tracking - Unreleased

**Context:** Add pointer capture, outside-click dismissal, and automatic parent tracking to the local X11 popup prototype before adapting the glutin bridge.

**Challenge:** Root-level override-redirect windows do not inherit parent movement or receive outside clicks; XInput2 input and X11 pointer grabs must be coordinated across popup creation, hiding, and destruction.

**Alternatives:** A core X11 pointer grab would not feed the existing XInput2 button path. Using an XInput2 master-pointer grab with events redirected to the popup keeps input handling in one place, at the cost of consuming outside presses rather than replaying them.

**Decision:** Track the current popup grab per X11 event loop, grab the XInput2 virtual core pointer for visible popups, release it on outside press, hiding, and dropping, and emit `CloseRequested` so the application controls popup lifetime. Reposition children on parent `ConfigureNotify`, including real notifications on root-parented windows. Keep independent pointers, nested-popup grab restoration, and parent-destruction cleanup outside this prototype's scope.

**Files Changed:** `vendor/rutter-winit/winit-x11/src/{event_loop,event_processor,window,popup}.rs`, `vendor/rutter-winit/winit-x11/tests/{popup,popup_movement,popup_dismissal}.rs`, `vendor/rutter-winit/winit-x11/Cargo.toml`, `vendor/rutter-winit/RUTTER_FORK.md`, `decisions/DEVLOG.md`.

**Validation:** `rustfmt --edition 2024` on affected Rust files; `cargo fmt --manifest-path vendor/rutter-winit/Cargo.toml --all -- --check`; `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --offline` (6 unit tests, 2 doctests, integration tests compiled); three isolated X11 integration tests using Xephyr `:98` (`--test popup`, `--test popup_movement`, `--test popup_dismissal`, each with `--offline -- --ignored`) passed, including reruns after the final X11 code edit; `CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --all-targets --offline -- -D warnings`; `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-common -p winit-x11 -p winit --lib --offline`; `cargo check --locked --offline --all-targets` (Rutter); `git diff --check`. No end-to-end Rutter migration or glutin fork was performed.

## [2026-09-25T13:48:05-03:00] - Prototype X11 Popups in Local rutter-winit Fork - Unreleased

**Context:** Fork winit `0.31.0-beta.3` locally to experiment with native X11 popups for menus outside a parent window.

**Challenge:** X11 has no `xdg_popup`, and the existing Rutter bridges `glutin-winit 0.5.0` and `accesskit_winit 0.32.2` depend on winit `0.30`, so switching Rutter to the beta would introduce incompatible Winit instances.

**Alternatives:** Keep using the X11-specific window attributes in winit `0.30` (no cross-backend popup API), or migrate Rutter and both bridges in the same change (substantially broader compatibility work). Keep the beta fork standalone while exercising its popup API first.

**Decision:** Vendor the upstream beta as `vendor/rutter-winit`, retaining the crate names, and create X11 popups as root-level override-redirect transient windows. Reuse winit's shared positioner for initial placement and explicit repositioning; leave outside-click dismissal, automatic parent tracking, and the Rutter bridge migration to follow-up work rather than claiming Wayland-equivalent grabs.

**Files Changed:** `vendor/rutter-winit/winit-x11/`, `vendor/rutter-winit/winit-core/src/window.rs`, `vendor/rutter-winit/RUTTER_FORK.md`, `README.md`, `decisions/DEVLOG.md`.

**Validation:** `rustfmt --edition 2024` and `rustfmt --check --edition 2024` on changed Rust files; `cargo fmt --all -- --check`; `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11` (5 unit tests and 2 doctests passed); `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --test popup -- --ignored` (1 integration test passed on X11); `CARGO_TARGET_DIR=target cargo test --manifest-path vendor/rutter-winit/Cargo.toml -p winit-core -p winit-common -p winit-x11 -p winit --lib` (all library tests passed); `CARGO_TARGET_DIR=target cargo clippy --manifest-path vendor/rutter-winit/Cargo.toml -p winit-x11 --all-targets -- -D warnings`; `cargo check --locked --all-targets` (Rutter); `git diff --check -- README.md`. The X11 experiment does not implement an outside-click grab or an end-to-end Rutter menu.

## [2026-09-24T11:33:10-03:00] - Release Selected-Text Drag and Gesture Fixes - 0.40.0

**Context:** Release the opt-in selected-text drag feature together with its word-selection and click-to-caret fixes.

**Challenge:** Synchronize the package version and generated lockfile without changing dependency resolution or including unrelated local Git changes.

**Decision:** Bump the minor version from 0.39.0 to 0.40.0 because the release adds a backward-compatible public API; keep the existing default behavior for applications that do not opt in. Regenerate the root package's lockfile version through Cargo and leave `.gitignore` outside the commit.

**Files Changed:** `Cargo.toml`, `Cargo.lock`, `decisions/DEVLOG.md`.

**Validation:** `cargo check --offline --all-targets` (updated only the root package version in `Cargo.lock`); `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo test --locked --quiet -- --test-threads=2` (621 library tests, 43 binary tests, integration suites and 302 doctests passed); `cargo clippy --locked --all-targets -- -D warnings`; `cargo check --locked --all-targets --features image-rs-decoder`; `git diff --check`. No interactive native-window gesture test was run.

## [2026-09-24T11:20:44-03:00] - Correct Word Selection and Click-to-Caret Drag Gesture - Unreleased

**Context:** Fix partial double-click selection of mixed-case words and allow a single click inside selected text to position the caret rather than start drag/drop.

**Challenge:** The editor's Unicode word selection splits `chatGPT` at its case boundary, while the selected-text drag previously published application messages on mouse press before a click could be distinguished from movement.

**Alternatives:** Starting drag on press and cancelling it on release would still expose spurious drag events and a badge. Waiting until movement to read the selection could lose the original text if application state changed. Capture the selection at press but defer side effects until movement exceeds the click tolerance instead.

**Decision:** Expand the editor's double-click word selection over contiguous Unicode letters, numbers and underscores without crossing punctuation. Arm a selected-text snapshot on press, initiate the existing drag/drop lifecycle after five logical pixels of movement, and otherwise collapse the selection at the original press position on release. Treat the click immediately after a double-click as a single click; discard an armed gesture on focus or cursor loss.

**Files Changed:** `src/input/state/mod.rs`, `src/engine/runner.rs`, `src/engine/runner/pointer_region.rs`, `src/app.rs`, `README.md`, `decisions/DEVLOG.md`.

**Validation:** `cargo test --locked --lib double_click_in_middle_selects_entire_word -- --test-threads=2` (first reproduced failure, then passed); `cargo test --locked --lib selected_text -- --test-threads=2` (4 passed); `cargo test --locked --lib -- --test-threads=2` (620 passed); `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked --quiet -- --test-threads=2` (621 library tests, 43 binary tests, integration suites and 302 doctests passed); `cargo check --locked --all-targets --features image-rs-decoder`; `git diff --check`. No interactive native-window gesture test was run.

## [2026-09-24T01:58:32-03:00] - Drag Highlighted Text Directly From Input - Unreleased

**Context:** Replace the drag/drop demo's Select text button and separate handle with a drag that begins from a highlighted word in the editable text field.

**Challenge:** Pointer regions take hits before their children, so wrapping the input would break cursor placement and double-click selection; the highlighted substring lives in engine-owned editor state rather than in application messages.

**Alternatives:** Keeping a dedicated drag handle would retain the extra step the user wants removed. Wrapping the input in a normal pointer region would intercept editing. An opt-in application hook leaves ordinary editor hits untouched and reuses existing drag capture and target routing only when a press lands inside a valid selection.

**Decision:** Add defaulted `selected_text_drag` hooks for single- and multi-window apps. On a press inside a selected range, check the editor's shaped hit position, UTF-8 boundaries and the 64-byte badge limit; never expose password selections. Send the owned substring to the application before starting drag capture, paint a text badge, and retain existing drop, cancellation and accessibility behavior. In the demo, drag the substring from the input itself and use the current validated draft for keyboard Place Text.

**Files Changed:** `src/pointer.rs`, `src/app.rs`, `src/multi_window/mod.rs`, `src/engine/multi_runner/app_adapter.rs`, `src/input/state/mod.rs`, `src/engine/runner.rs`, `src/engine/runner/pointer_region.rs`, `src/lib.rs`, `examples/widgets/drag_drop_demo.rs`, `README.md`, `decisions/DEVLOG.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo test --locked --lib selected_text -- --test-threads=2` (4 passed); `cargo test --locked --lib selected_drag -- --test-threads=2` (1 passed); `cargo test --locked --bin rutter drag_drop_demo -- --test-threads=2` (10 passed); `cargo test --locked -- --test-threads=2` (616 library tests, 43 binary tests, integration suites and 302 doctests passed); `cargo clippy --locked --all-targets -- -D warnings`; `cargo check --locked --all-targets --features image-rs-decoder`; `git diff --check`. No interactive visual drag was run.

## [2026-09-24T00:48:40-03:00] - Bounded Multi-Window Worker Ingress - 0.39.0

**Context:** Let application-owned platform watchers deliver typed, surface-targeted updates without polling or exposing Winit/graphics resources to workers.

**Challenge:** Enforce a bounded nonblocking queue and coalesced native wakeups while preserving FIFO delivery, event-loop-only application callbacks, deterministic shutdown, and existing non-`Send` multi-window callers.

**Alternatives:** A periodic application deadline would delay platform event delivery and cannot wake the loop when a worker finishes. A public Winit proxy or unbounded channel would leak event-loop details or permit uncontrolled queue growth. An opt-in, preallocated, count-bounded queue keeps these concerns inside Rutter, while applications remain responsible for bounding payload sizes.

**Decision:** Create an opt-in `try_run_with_state_and_message_ingress` startup path after constructing the private Winit proxy. Sender clones use a nonblocking queue-lock attempt, return `Busy`/`Full`/`Closed`, and emit one native event per queued burst. The runner drains at most a configured budget per event, invokes the existing surface adapter update/command route after releasing the queue lock, discards retired-surface messages, and closes/discards ingress before destroying UI state. The ordinary startup path has no queue or additional `Send` bound.

**Files Changed:** `src/multi_window/ingress.rs`, `src/multi_window/mod.rs`, `src/engine/multi_runner.rs`, `src/engine/multi_runner/startup.rs`, `src/engine/runner.rs`, `src/lib.rs`, `tests/unit/multi_runner_unit_tests.rs`, `README.md`, `Cargo.toml`, `Cargo.lock`, `decisions/DEVLOG.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --offline --all-targets` (synchronized `Cargo.lock` to 0.39.0); `cargo test --locked --lib ingress -- --test-threads=2` (9 passed); `cargo test --locked --lib external_delivery -- --test-threads=2` (1 passed); `cargo test --locked --lib ordinary_multi_window_startup -- --test-threads=2` (1 passed); `cargo test --locked --lib invalid_ingress_configuration -- --test-threads=2` (1 passed); `cargo test --locked -- --test-threads=2` (609 library tests, 43 binary tests, integration suites, 302 doctests passed; repeated at 0.39.0); `cargo clippy --locked --all-targets -- -D warnings`; `cargo check --locked --all-targets --features image-rs-decoder`; `git diff --check`. No interactive native-window/worker integration run was performed.

## [2026-09-23T19:12:08-03:00] - Disabled Interactive Widgets - 0.38.0

**Context:** Let applications declare unavailable built-in controls without no-op messages, while retaining accessible labels and default enabled behavior.

**Challenge:** Public widget variants support struct literals, and input, overlay, focus, keyed virtual items, pointer capture, and AccessKit have separate interaction paths.

**Alternatives:** Adding a required `enabled` field to each enum variant would break existing literals. A wrapper preserves existing declarations and ID/layout structure, at the cost of explicit disabled-subtree checks across render and runtime traversals.

**Decision:** Add `Widget::enabled(bool)` as a transparent wrapper. Skip disabled subtrees in hit testing, runtime callback collection, overlay discovery and focus order, mark their AccessKit descendants disabled without actions, and draw them with the theme's composited disabled alpha. Close inactive select overlays, clear defunct slider drag and input focus on layout refresh, and suppress both direct and collection-fallback activation for individually disabled keyed virtual items. Rebuild only the addressed keyed item on keyboard selection to preserve lazy collection behavior.

**Files Changed:** `src/widget/mod.rs`, `src/widget/virtual_items.rs`, `src/widget/id/`, `src/layout.rs`, `src/engine/mod.rs`, `src/engine/runner.rs`, `src/render/`, `src/accessibility/mod.rs`, `src/theme.rs`, `src/widgets/table_of_contents.rs`, `Cargo.toml`, `Cargo.lock`, `README.md`, `decisions/DEVLOG.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --offline --all-targets` (regenerated the package version in `Cargo.lock`); `cargo check --locked --all-targets`; `cargo check --locked --all-targets --features image-rs-decoder`; `cargo test --locked --lib disabled_ -- --test-threads=2` (10 passed); `cargo test --locked -- --test-threads=2` (598 library tests, 43 binary tests, integration suites, 301 doctests passed); `cargo clippy --locked --all-targets -- -D warnings`; `git diff --check`. An earlier full test attempt failed at link time while the disk was full; after space was freed, the complete suite passed.

## [2026-09-23T13:12:28-03:00] - Fixed Placement Actions and Selectable Text Drag - Unreleased

**Context:** Keep Place/Clear actions outside the grid scroll and replace the violet card with an editable, draggable text example.

**Challenge:** Pointer regions claim primary hits before children, so wrapping a `TextInput` would prevent editing and selecting text; the input's highlighted range is runtime-owned and not available to `AppLogic` callbacks.

**Alternatives:** Exposing the input's highlighted range as a new public API would expand runtime/input semantics beyond this demo. A separate validated Select text action and drag handle preserves ordinary TextInput behavior and makes the snapshot explicit.

**Decision:** Move keyboard placement buttons above the scroll viewport, keep the typed text input independent of the pointer drag handle, and arm the latter only after explicit selection of a nonempty printable value of up to 64 UTF-8 bytes. Retain an immutable drag snapshot across input edits and source-before-target drop callbacks; use the same text value for keyboard placement, preview and retained drop. Keep the compact layout usable at narrow widths.

**Files Changed:** `examples/widgets/drag_drop_demo.rs`, `README.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo test --locked --bin rutter drag_drop_demo` (10 passed); `cargo test --locked --features image-rs-decoder --bin rutter drag_drop_demo` (10 passed); `cargo check --locked --all-targets`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked -- --test-threads=2` (593 library tests, 43 binary tests, integration suites, and 300 doctests); `git diff --check`. An earlier `cargo test --locked --quiet` exceeded its 300-second timeout without a result; the complete suite was rerun with two test threads and passed.

## [2026-09-23T12:43:35-03:00] - Responsive Drag Grid and Yosemite Image - Unreleased

**Context:** Arrange drag sources in a responsive grid with reliable per-card pointer areas and a draggable landscape image that also appears in the drop zone.

**Challenge:** ScrollView painted children at a translated offset but hit-tested them at their original position; a wrapping row needs intrinsic content height and enough space for accessible controls on narrow windows.

**Alternatives:** Replacing the scroll view with a virtual grid would change the demo's small, stable set of pointer regions and could require separate keyed interaction plumbing. A wrapping row inside an intrinsic-height column preserves the existing IDs and lets Taffy select one or multiple columns.

**Decision:** Apply the ScrollView offset in primary hit testing, keep each tile a whole-card pointer region, and put a flex-wrapped grid and the keyboard buttons inside scrollable intrinsic-height content below the fixed drop zone. Display an NPS public-domain Yosemite Falls photo through `Widget::Image` in the source and matching drop preview; retain a separately resized 128×99 JPEG for the existing bounded badge decoder. Remove the superseded flower icon asset.

**Files Changed:** `src/render/hit_test.rs`, `examples/widgets/drag_drop_demo.rs`, `examples/widgets/yosemite_falls.jpg`, `examples/widgets/yosemite_falls_badge.jpg`, `examples/widgets/local_florist.png` (removed), `README.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo test --locked scroll_view_hits_the_visible_region_at_the_painted_offset --lib` (1 passed); `cargo test --locked --bin rutter drag_drop_demo` (8 passed); `cargo test --locked --features image-rs-decoder --bin rutter drag_drop_demo` (8 passed); `cargo check --locked --all-targets`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked --quiet` (593 library tests, 41 binary tests, integration suites, and 300 doctests); `git diff --check`.

## [2026-09-23T11:48:42-03:00] - Readable Drag Badge Text and Licensed Flower Image - Unreleased

**Context:** Make drag badge text legible and replace the demo's featureless embedded raster with a recognizable, permissively licensed image.

**Challenge:** Widen only text badges without obscuring their drop indicator or painting beyond narrow surfaces, while preserving the existing image decoder's strict size limits.

**Alternatives:** Enlarging every badge would needlessly change status and icon feedback. Keeping the fixed circle would still truncate readable labels to roughly one character. A text-only pill preserves the existing circular badge geometry for other content.

**Decision:** Measure text into a bounded, viewport-aware pill, reserve space for the acceptance mark, and truncate by grapheme at the available painted width. Replace the coral demo's PNG bytes with Google's pinned 48×48 Material Icons `local_florist` PNG under Apache-2.0, retain the existing 20×20 raster decoding path, and document its provenance and license.

**Files Changed:** `src/render/drag_badge.rs`, `examples/widgets/drag_drop_demo.rs`, `examples/widgets/local_florist.png`, `README.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo test --locked drag_badge --lib` (8 passed); `cargo test --locked --bin rutter drag_drop_demo` (7 passed); `cargo test --locked --features image-rs-decoder --bin rutter drag_drop_demo` (7 passed); `cargo check --locked --all-targets`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked --quiet` (592 library tests, 40 binary tests, integration suites, and 300 doctests); `git hash-object examples/widgets/local_florist.png` (upstream blob SHA verified); and `git diff --check`.

## [2026-09-23T03:14:09-03:00] - Expanded Drag Badge Examples - Unreleased

**Context:** Add hardcoded drag/drop cards that exercise each badge content option in the interactive demo.

**Challenge:** Keep the drop target and keyboard alternatives usable when adding enough colored sources to exceed the window height.

**Decision:** Define five stable-ID card presets for default status, move icon, truncated text, low-resolution embedded raster image, and copy icon badges. Decode the image once during app initialization; keep the drop zone and accessible actions above a bounded scrollable source list so long cards do not displace the target. Use the same palette for each source, badge, preview, and retained drop.

**Files Changed:** `examples/widgets/drag_drop_demo.rs`, `README.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked --bin rutter drag_drop_demo` (6 passed); `cargo test --locked --quiet` (590 library tests, 39 binary tests, integration suites, and 300 doctests); `cargo test --locked --features image-rs-decoder --bin rutter drag_drop_demo` (6 passed); and `git diff --check`.

## [2026-09-23T02:57:05-03:00] - Configurable Drag Badge and Color-Matched Drop Zone - Unreleased

**Context:** Move drag feedback from the standalone example into an optional pointer-region API; show amber and blue cards with matching drop-zone colors, and accept icon, text, or image badge content.

**Challenge:** Draw feedback over overlays without changing hit testing, AccessKit, native cursors, or the existing unconfigured drag behavior; bound badge text and image memory independently of user-supplied assets.

**Alternatives:** Keeping a visual-only custom widget in each application would duplicate state, IDs, and layout updates. Native cursors would be platform-specific and cannot consistently depict target matching. Keeping original full-size images in active badges would retain unnecessary memory.

**Decision:** Add `DragBadge` to `PointerRegionConfig` via `.with_drag_badge`, keep it inactive without a drag source, and paint per-surface feedback after widgets and overlays from the runner's capture state. Limit text to 64 bytes and truncate by grapheme/painted width; decode raster images with a strict budget and retain only a 20×20 copy. Built-in geometric icons avoid external decoding. Update the demo to use the new source configuration and color the zone with the hovered or selected card's palette while preserving keyboard controls.

**Files Changed:** `src/pointer.rs`, `src/engine/mod.rs`, `src/engine/runner/pointer_region.rs`, `src/render/drag_badge.rs`, `src/render/mod.rs`, `src/lib.rs`, `examples/widgets/drag_drop_demo.rs`, `README.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked pointer_region --lib`; `cargo test --locked drag_badge --lib`; `cargo test --locked --quiet` (590 library tests, 39 binary tests, integration suites, and 300 doctests); `cargo test --locked --features image-rs-decoder pointer::tests::badge_keeps_only_a_small_decoded_copy_of_an_embedded_image --lib` (1 passed); and `git diff --check`.

## [2026-09-23T02:27:25-03:00] - Non-Interactive Drag Pointer Badge - Unreleased

**Context:** Show a small drag feedback icon beside the pointer while using the drag/drop widget example.

**Challenge:** Keep the indicator above the demo's cards without allowing it to intercept hits on the drop zone or add a decorative accessibility node.

**Alternatives:** A regular text/Container badge would add a transient accessibility node. A native OS cursor change cannot express the same in-surface hover feedback without platform-specific behavior. A visual-only custom widget reuses the existing clipped drawing boundary and stays outside pointer routing.

**Decision:** Append a small absolute-positioned visual-only custom badge to the demo during active drags. Track its position from typed logical pointer events, offset it from the native hotspot, display a dot in transit and a plus over the matching target, and remove it on drop or cancellation. Keep the keyboard-accessible placement controls unchanged.

**Superseded:** The configurable, per-surface badge described above replaces the example-local custom widget while retaining its non-interactive behavior.

**Files Changed:** `examples/widgets/drag_drop_demo.rs`, `README.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked --bin rutter drag_drop_demo` (7 passed); `cargo test --locked --quiet` (581 library tests, 40 binary tests, integration suites, and 300 doctests); and `git diff --check`.

## [2026-09-23T02:11:05-03:00] - Drag and Drop Widget Example - Unreleased

**Context:** Demonstrate how to build an in-surface drag/drop interface using typed pointer regions and application-owned opaque payloads.

**Challenge:** Show source, target, cancellation, and hover feedback without allowing a pointer-only operation or changing the existing demo launch convention.

**Decision:** Add a standalone `drag_drop` demo with two stable-ID source regions, one kind-matched target region, state-driven visual and status feedback, and accessible buttons that place the same cards. Resolve payload IDs only against known application cards before changing selection; register the demo through the standard launcher and theme tests.

**Files Changed:** `examples/widgets/drag_drop_demo.rs`, `examples/widgets/mod.rs`, `src/main.rs`, `tests/unit/all_examples_theme_unit_tests.rs`, and `README.md`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked --bin rutter drag_drop_demo` (4 passed); `cargo test --locked --quiet` (581 library tests, 37 binary tests, integration suites, and 300 doctests); and `git diff --check`.

## [2026-09-23T01:52:15-03:00] - Typed Pointer Regions and In-Surface Drag - Unreleased

**Context:** Add opt-in primary-pointer events, capture, and application-owned drag/drop without changing the interaction contract of existing widgets.

**Challenge:** Carry source and matching target identity through layout changes, cancellation, overlay precedence, surface lifecycle, and per-surface runtime caches while keeping native drag handles and untrusted external payloads out of the API.

**Alternatives:** Exposing native drag/drop would permit cross-process data and require platform-specific security and ownership rules. Reusing custom widget callbacks would couple drag sources to the custom paint extension. A transparent, explicitly keyed wrapper keeps the boundary opt-in and uses ordinary application messages.

**Decision:** Introduce `Widget::pointer_region` with a required manual ID, typed logical pointer events and optional capture, plus opaque application-owned payload identifiers and kind-matched drop targets. Hit testing gives the wrapper primary-pointer ownership; the surface runner tracks capture and target enter/exit/drop phases, cancels on removal, focus loss, cursor exit, blocking overlays, and surface closure, and preserves the normal `AppLogic::update` path. AccessKit remains transparent; keyboard equivalents remain the application's responsibility.

**Files Changed:** `src/pointer.rs`, widget ID/layout/render/hit-test traversals, engine runtime caches, `src/engine/runner/pointer_region.rs`, surface shutdown routing, tests, and README.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked pointer_region --lib`; `cargo test --locked --doc` (300 passed); `cargo test --locked --quiet` (581 library tests, 33 binary tests, integration suites, and 300 doctests); and `git diff --check`.

## [2026-09-20T11:50:02-03:00] - Keyed Interactive Virtual Collections - 0.37.0

**Context:** Let virtual lists, grids, and carousels opt into stable-keyed interactive child widgets without weakening the existing visual-only default.

**Challenge:** Materialize child layout, hit testing, runtime callbacks, focus identities, retained state, and AccessKit nodes only for visible and overscanned items while ensuring an item key—not its changing index—owns descendant identity.

**Alternatives:** Adding fields to visual-only variants would change their security and performance contract. Building every item to validate or retain descendants would defeat virtualization. Separate keyed constructors backed by a validated key slice preserve the old behavior and allow only the currently visible item set to participate in the runtime.

**Decision:** Add `VirtualItemKey` and `KeyedVirtualItems::try_new`, which rejects duplicate keys with both indices. New interactive list, grid, and carousel constructors scope descendant IDs by the collection path and key; reuse ephemeral layouts for child-first hit testing, painting, and accessibility; register only visible-plus-overscan callbacks; and retire scoped maps when keys leave the current view. The collection remains the row/cell fallback target outside a child control.

**Files Changed:** Keyed source API, widget identity, layout/render/hit-test paths, runtime metadata and focus collection, AccessKit generation, public exports, focused tests, documentation, and package version metadata.

**Validation:** `cargo fmt --all -- --check`; `cargo check --offline --all-targets`; `cargo check --locked --all-targets`; focused keyed interaction, runtime-bounds, identity, duplicate-key, accessibility, and Tab-order tests; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked` (572 library tests, 33 binary tests, integration suites, and 298 doctests); and `git diff --check`.

## [2026-09-20T01:51:09-03:00] - Bounded Multi-Window Application Wakeups - 0.36.0

**Context:** Add an event-loop-owned deadline hook so multi-window applications can make low-frequency state transitions without worker threads or raw Winit access.

**Challenge:** Merge app deadlines with existing surface schedules, propagate shared model changes without forcing redraws on unaffected surfaces, avoid past-deadline busy loops, and retain the normal validated command-routing path.

**Alternatives:** A public `EventLoopProxy` would allow unrestricted cross-thread ingress and need separate capacity and ownership semantics. Continuous redraws waste CPU and GPU work. A callback that recursively consumes every overdue interval would replay work after suspension. A single due callback per event cycle keeps the boundary bounded and lets applications select the next future deadline.

**Decision:** Add default `MultiWindowAppLogic::next_wakeup` and `wakeup` methods using `Instant`. The multi-window runner polls the canonical model on its event-loop thread, waits with the earliest future deadline, invokes one due callback per event cycle, applies returned `SurfaceCommand`s through the existing router, and synchronizes model clones without an implicit redraw. Past replacement deadlines disable waiting until a subsequent event instead of spinning.

**Files Changed:** `src/multi_window/mod.rs`, multi-window runner scheduling, deterministic wakeup tests, README documentation, and package version metadata.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; `cargo test --locked wakeup --lib` (7 passed); `cargo test --locked` (564 library tests, 33 binary tests, integration suites, and 288 doctests); and `cargo clippy --locked --all-targets -- -D warnings`.

## [2026-09-20T01:18:43-03:00] - Versioned Custom Widget Boundary - 0.35.0

**Context:** Add a supported v1 extension boundary for custom Rutter leaf widgets with constrained rendering, input, local runtime state, and accessibility semantics.

**Challenge:** Extend layout, rendering, hit testing, keyboard focus, pointer capture, state reconciliation, and AccessKit without leaking the native canvas, renderer, event loop, or application state across the public API.

**Alternatives:** Exposing the window canvas directly would simplify custom painting but let callback code escape Rutter's clip and rendering lifecycle. Allowing arbitrary nested custom subtrees would add reconciliation, focus, and accessibility ownership complexity. Recording into a private picture and keeping v1 as a styled leaf preserves controlled rendering and a small compatible contract.

**Decision:** Add `Widget::Custom` with mandatory manual IDs and a versioned `CustomWidgetV1` trait. Record painting into a private Skia picture before replaying it through node clipping; retain at most 64 KiB of private runtime bytes per live ID; route typed pointer, keyboard, and approved AccessKit actions through `AppLogic::update`; and reject visual-only widgets that advertise accessibility actions.

**Files Changed:** `src/widget/custom.rs`, widget identity/validation, Taffy layout, custom rendering, hit testing, engine state and runner routing, AccessKit emission/actions, public exports, README documentation, and package version metadata.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; `cargo test --locked` (556 library tests, 33 binary tests, integration suites, and 286 doctests); and `cargo clippy --locked --all-targets -- -D warnings`.

## [2026-09-19T20:54:24-03:00] - Surface-Local Application Shortcuts - 0.34.0

**Context:** Add typed, layout-aware keyboard shortcut hooks for single- and multi-window applications without exposing Winit input types.

**Challenge:** Preserve IME and text composition, focus traversal, editing commands, widget navigation, and accessibility actions while allowing matched named keys and modifier chords to reach application state through the existing Elm update path.

**Alternatives:** Returning `Option<Message>` keeps the hook minimal but forces applications to invent no-op messages to suppress key repeats. A three-state `ShortcutOutcome` keeps unmatched input transparent, dispatches typed messages normally, and permits explicit repeat consumption without a fabricated state transition.

**Decision:** Normalize Winit logical keys into framework-owned character, named, dead, and unidentified variants plus modifier and repeat state. Route only pressed events for the focused surface; reserve printable unmodified input and IME commits for text composition, then offer named and modified events to the application before existing toolkit handling. Forward the multi-window hook through the surface adapter so `SurfaceId`, revision tracking, and `SurfaceCommand` collection remain intact.

**Files Changed:** `src/app/shortcut.rs`, `src/app.rs`, `src/engine/runner/shortcut.rs`, runner event routing, the multi-window trait and adapter, root exports, focused tests, README documentation, and package version metadata.

**Validation:** `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; focused shortcut tests; `cargo test --locked` (544 library tests, 33 binary tests, integration suites, and 281 doctests); `cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-09-09T02:23:28-03:00] - Semantic Text Table - 0.33.0

**Context:** Add a keyed textual table with sticky headers, controlled interaction, bidirectional scrolling, RTL layout, and assistive-technology semantics.

**Challenge:** Rendering only visible rows while preserving stable row and column identity required layout, hit testing, runtime focus, selection anchors, scrollbar geometry, and AccessKit nodes to share one keyed coordinate model.

**Alternatives:** Embedding arbitrary widgets in cells would enable rich content but turn the table into a nested layout tree and substantially expand virtualization and focus complexity. Editable cells were also considered, but require an IME-capable overlay editor, controlled commit/cancel behavior, and additional accessibility semantics, so both remain outside the 0.33.0 textual-table scope.

**Decision:** Keep `Table` as a focused leaf widget with validated textual cells, fixed or weighted-flex columns, controlled single/multiple selection and sorting, one composite keyboard focus target, and stable derived accessibility IDs. Use an axis-aware scrollbar path shared with existing vertical scrolling while mirroring horizontal geometry in RTL.

**Files Changed:** `src/widgets/table/`, `src/widget/`, `src/layout.rs`, `src/render/table.rs`, `src/render/hit_test.rs`, `src/engine/table_runtime.rs`, `src/engine/runner/table.rs`, `src/accessibility/table.rs`, public exports, tests, the standalone table demo, documentation, and package version metadata.

**Validation:** `cargo fmt --all -- --check`; `cargo check --locked --all-targets`; `cargo test --locked --quiet` (534 library tests, 33 binary tests, integration suites, and 275 doctests); `cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-09-03T01:17:59-03:00] - Context Menu Pre-Open Selection - 0.29.0

**Context:** Let applications select a right-clicked context-menu target before its in-surface menu overlay opens.

**Challenge:** Context-menu routing claims a secondary press before the unclaimed pointer callback, while overlay priority and multi-window state synchronization must remain unchanged.

**Alternatives:** Mutating application state from a new lifecycle hook would bypass `AppLogic::update`. Returning an optional message preserves the existing Elm-style update boundary and allows the menu to open after selection state changes.

**Decision:** Add `ContextMenuTarget` plus `context_menu_opening` hooks on single- and multi-window application traits. The runner dispatches a returned selection message through `update` before opening the target menu.

**Files Changed:** `src/app.rs`, `src/engine/runner/secondary_pointer.rs`, `src/multi_window/mod.rs`, `src/engine/multi_runner/app_adapter.rs`, public exports, documentation, and package version metadata.

**Validation:** `cargo fmt --all -- --check`; `CARGO_TARGET_DIR=/home/p_daniel/Labs/Isolated_Environment/rustLang@Projects/rutter/target CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo check --locked --all-targets`; the same environment with `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-08-29T20:53:15-03:00] - Responsive Widget Examples - Unreleased

**Context:** Make every standalone widget example adapt to narrow surfaces while retaining useful desktop dimensions.

**Challenge:** Fixed control widths, horizontal action rows, and popup anchors could overflow narrow windows even when their root columns already filled the surface.

**Alternatives:** Keeping fixed widths would preserve the old desktop geometry but retain narrow-window overflow. Per-demo ad hoc percentage styles would work but duplicate the same width-cap policy across every example.

**Decision:** Add an internal responsive-width style helper, use it for bounded controls and collections, wrap multi-action rows, and make the multi-window example resizable with smaller minimum dimensions. Preserve fixed dimensions only for intrinsic affordances such as icons, switches, and spinners.

**Files Changed:** `examples/widgets/layout.rs`, the affected `examples/widgets/*.rs` demos, `tests/unit/controls_demo_layout_unit_tests.rs`, and `tests/unit/multi_window_demo_unit_tests.rs`.

**Validation:** `cargo fmt --all`; `CARGO_TARGET_DIR=/home/p_daniel/Labs/Isolated_Environment/rustLang@Projects/rutter/target CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo check --locked --all-targets`; the same environment with `cargo test --locked --bin rutter`, `cargo test --locked`, and `cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-08-28T00:36:37-03:00] - Descriptive Source Module Organization - Unreleased

**Context:** Reduce root-level source clutter by grouping related input, widget identity, accessibility, and multi-window modules into descriptive directories.

**Challenge:** The physical migration must retain established public paths such as `rutter::input_limits`, `rutter::input_state`, and root widget-ID exports, while preserving source-relative unit-test paths.

**Alternatives:** Replacing existing public paths with only new directory-derived paths would break downstream users and doctests. Grouping singleton cross-cutting modules under a vague umbrella would add indirection without improving cohesion.

**Decision:** Place input limits and editable-state concerns under `input/`, place core widget identity support under `widget/id/`, and use `mod.rs` roots for the existing accessibility and multi-window domains. Retain public input aliases and root widget-ID re-exports; leave cohesive singleton modules and the already-organized `widgets/` families in place.

**Files Changed:** `src/input/`, `src/widget/`, `src/accessibility/mod.rs`, `src/multi_window/mod.rs`, `src/lib.rs`, dependent engine/accessibility imports, and `README.md`.

**Validation:** `cargo fmt --all -- --check`; targeted input-state and widget-ID integration tests; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo check --locked --all-targets --all-features`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked` (450 library tests, 28 binary tests, integration suites, and 194 doctests); `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --all-targets --all-features -- -D warnings`; and `git diff --check`.

## [2026-08-27T23:39:52-03:00] - Canonical Text Control Rendering - 0.28.3

**Context:** Render text controls without missing-glyph boxes while retaining intentional multiline content in plain and rich text.

**Challenge:** Input, Skia drawing, Cosmic Text shaping, cache keys, and styled RichText spans previously interpreted controls independently; CRLF can also cross span or input-fragment boundaries.

**Alternatives:** Per-renderer sanitization would drift between direct drawing and shaping. Flattening every line ending would break TextArea and multiline layout. A shared stateful policy keeps canonicalization consistent while allowing line-oriented controls to flatten text.

**Decision:** Add a shared normalizer that canonicalizes line separators, tabs, and controls; preserve line breaks for multiline text and flatten them for single-line controls. Apply it at programmatic input boundaries, runner text ingestion, RichText ownership, shaping/cache keys, layout measurement, and direct Skia drawing. Measure shaped layout runs so explicit line breaks reserve their actual height.

**Files Changed:** `src/text_controls.rs`, `src/input_state_text_controls.rs`, `src/input_state_edit.rs`, `src/engine/runner.rs`, `src/layout.rs`, `src/render/text.rs`, `src/render/text_cache.rs`, `src/render/mod.rs`, `src/widgets/rich_text/owned.rs`, related one-line renderers, regression tests, `Cargo.toml`, and `Cargo.lock`.

**Validation:** `cargo fmt --all`; focused text-rendering tests (3 passed); `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo check --locked --all-targets`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked` (450 library tests, 28 binary tests, integration suites, and 194 doctests); `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-08-26T11:21:56-03:00] - Accordion Child Layout Offset - 0.28.1

**Context:** Restore fully visible Accordion body content and responsive demo sizing.

**Challenge:** The layout reserved the Accordion header through Taffy padding while rendering, hit testing, and overlay collection applied the same vertical offset again.

**Alternatives:** Changing layout padding would disrupt the established collapsed-header geometry. Keeping the duplicate translation would retain clipped or overlapping body content. Reusing the child node's Taffy location preserves one authoritative coordinate system.

**Decision:** Remove duplicate header offsets from body rendering and interaction traversal, retain the layout-owned header reservation, and let Accordion demos fill available width up to their desktop maximum while expanded content uses automatic height.

**Files Changed:** `src/render/mod.rs`, `src/render/hit_test.rs`, `src/render/select_overlay/collector.rs`, Accordion demos, `tests/unit/select_overlay_unit_tests.rs`, `Cargo.toml`, and `Cargo.lock`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked expanded_accordion --lib` (3 passed); `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo check --locked --all-targets`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked` (434 library tests, 28 binary tests, integration suites, and 193 doctests); `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-08-26T10:51:58-03:00] - Accelerated Counter Hold - 0.28.0

**Context:** Make held Counter decrement and increment controls change a bounded value progressively faster.

**Challenge:** Repeat changes without a busy event loop, stop reliably on pointer release or boundary, and preserve controlled-widget callbacks when a render cache briefly lags application state.

**Alternatives:** Repeating at a fixed interval is simpler but makes large bounded ranges slow. Increasing the numeric step would skip intermediate values and make controlled callbacks less predictable. Accelerating the repeat cadence retains each configured step and standard spin-button behavior.

**Decision:** Apply the first pointer adjustment immediately, wait 400 ms, then repeat at 180 ms, 100 ms, and 50 ms tiers through the existing `WaitUntil` scheduler. Cancel pending repeats on left-button release, cursor exit, focus loss, surface release, or a range boundary; accept `+` and `-` as focused Counter keyboard actions.

**Files Changed:** `src/engine/runner/counter.rs`, `src/engine/runner.rs`, `examples/widgets/counter_demo.rs`, `README.md`, `Cargo.toml`, and `Cargo.lock`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo check --locked --all-targets`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked` (431 library tests, 28 binary tests, integration suites, and 193 doctests); `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-08-26T00:11:24-03:00] - Font-Independent Control Icons - 0.27.0

**Context:** Replace font-dependent SearchBar, Select, and accordion symbols that could render as missing or inconsistent glyphs.

**Challenge:** Preserve open/closed direction, RTL placement, anti-aliased appearance, and aligned SearchBar pointer coordinates while reserving readable gaps around icons without relying on installed font coverage.

**Alternatives:** Hardcoded SVG would be deterministic but add parsing and SVG rendering work for primitive shapes. A bundled icon font would retain glyph shaping and introduce an asset-loading dependency. Direct Skia geometry keeps the icons lightweight and independent of font availability.

**Decision:** Centralize stroked magnifier and directional-chevron primitives in a focused renderer module, use them for every symbolic glyph found in control rendering, reserve a SearchBar text inset in both rendering and pointer mapping, and clip long Select or accordion text before the icon gap.

**Files Changed:** `src/render/control_icons.rs`, `src/render/mod.rs`, `src/render/dropdown_menu_overlay.rs`, `src/widgets/search/mod.rs`, `src/engine/mod.rs`, `src/engine/runner.rs`, `tests/unit/control_icons_unit_tests.rs`, and `tests/unit/dropdown_menu_overlay_unit_tests.rs`.

**Validation:** `cargo fmt --all`; targeted control-icon, dropdown-label, input-width, and pointer-mapping tests; source scan for remaining symbolic control glyphs; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo check --locked --all-targets`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked` (428 library tests, 28 binary tests, integration suites, and 193 doctests); `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-08-25T23:35:08-03:00] - Integrated Search Suggestions - 0.27.0

**Context:** Extend SearchBar with ranked fuzzy or application-defined suggestions and complete pointer, keyboard, wheel, and assistive-technology interaction.

**Challenge:** Overlay rendering and hit testing must preserve original source indices while text edits, application callbacks, focus correction, clipping, dismissal, and accessibility actions continually rebuild runtime metadata.

**Alternatives:** A separate autocomplete widget would duplicate SearchBar input behavior and break API cohesion. A fuzzy-matching dependency would add transitive cost for a small deterministic scorer. Borrowing suggestion slices inside the runtime cache would tie engine metadata to each temporary view tree, so the runtime instead owns strings while the render collector uses the live borrowed slice.

**Decision:** Add validated `SearchSuggestions` to the existing SearchBar, rank accent-insensitive subsequences or custom scores without new dependencies, render a viewport-safe overlay with original-index activation, and expose an AccessKit editable combobox/listbox with stable derived IDs and guarded actions. Refresh layout before post-edit keyboard routing so callbacks cannot leave stale suggestion metadata active.

**Files Changed:** `src/widgets/search/`, `src/widget.rs`, `src/widget_id.rs`, `src/widget_id/search.rs`, `src/engine/mod.rs`, `src/engine/runner.rs`, `src/engine/runner/search.rs`, `src/render/search_overlay.rs`, `src/render/select_overlay/collector/`, `src/accessibility.rs`, `src/accessibility/search.rs`, SearchBar examples and tests, `README.md`, `Cargo.toml`, and `Cargo.lock`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; targeted SearchBar, accessibility, secondary-pointer, and widget-ID tests; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo check --locked --all-targets`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked` (423 library tests, 28 binary tests, integration suites, and 193 doctests); `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings`; and `git diff --check`.

## [2026-08-23T18:47:11-03:00] - Timezone-aware Clock and Time Picker - 0.26.0

**Context:** Add a live, timezone-aware clock and a controlled picker for wall-clock time and IANA timezone choices.

**Challenge:** The renderer must refresh at wall-clock second boundaries without creating a redraw loop, and wall-clock scheduling must preserve DST gaps and overlaps instead of silently resolving them.

**Alternatives:** Polling every frame would redraw unnecessarily and consume idle CPU. A new engine-owned picker state would duplicate the existing Popover, Counter, and Select state paths.

**Decision:** Add a native Clock leaf with IANA/fixed-offset formatting, schedule only the next boundary through the runner, and compose TimePicker from existing controlled widgets. Represent DST resolution explicitly as Single, Ambiguous, or Nonexistent.

**Files Changed:** `src/widgets/time/`, `src/widget.rs`, `src/layout.rs`, `src/render/clock.rs`, `src/engine/mod.rs`, `src/engine/runner.rs`, plus repository-wide strict-Clippy cleanups in the engine, renderers, examples, and tests, `README.md`, `Cargo.toml`, and `Cargo.lock`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 nice -n 10 cargo check --locked --all-targets`; targeted time tests; `cargo test --doc --locked`; `cargo test --bin rutter --locked`; `cargo test --locked`; `cargo clippy --locked --all-targets -- -D warnings` now passes after cleaning every pre-existing warning; and `git diff --check`. The cleanup introduced let-chains (stabilized in Rust 1.88), so `rust-version = "1.88"` is declared in `Cargo.toml` instead of silently raising the toolchain floor.

## [2026-08-23T02:42:11-03:00] - Scrollbar Track Positioning - 0.25.1

**Context:** Make clicks anywhere on a vertical scrollbar track move the visible viewport to that location.

**Challenge:** Track geometry must match rendering for scroll views and virtual collections while preserving the existing thumb-drag coordinate system.

**Alternatives:** Page-sized track steps would retain the existing hit boundary but would not take the viewport to the requested position. Direct mapping from the pointer to the thumb center satisfies the requested placement and keeps the press continuous for dragging.

**Decision:** Treat the full rendered scrollbar track as a drag hit, compute a clamped offset from the centered thumb position, apply it before starting the existing drag, and share the state write path with cursor-driven dragging.

**Files Changed:** `src/render/hit_test.rs`, `src/engine/runner.rs`, `Cargo.toml`, and `Cargo.lock`.

**Validation:** `cargo fmt --all`; `cargo fmt --all -- --check`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo test --locked scrollbar`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo check --locked --all-targets`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo test --locked`; and `git diff --check`. Strict `cargo clippy --locked --all-targets -- -D warnings` remains blocked by 103 pre-existing lint errors outside this change.

## [2026-08-23T02:06:36-03:00] - Typed Virtual Collection Multiselection - 0.25.0

**Context:** Add controlled multiselection to virtual lists and grids without breaking their single-selection APIs.

**Challenge:** The controlled selection callback must remain synchronized with virtual viewport state so pointer hits, focus rings, keyboard navigation, scrolling, and drag selection all use the same active item.

**Alternatives:** A boolean flag cannot express the distinct single-index and full-selection callback contracts. Separate duplicate collection implementations would risk drift from existing scrolling and focus behavior.

**Decision:** Use `VirtualSelection` as a typed configuration, retain legacy constructors, synchronize configured collection viewports into existing runtime state, and implement pointer range/rectangle selection in the engine.

**Files Changed:** `src/widget.rs`, `src/engine/mod.rs`, `src/engine/virtual_selection.rs`, `src/engine/runner.rs`, `src/engine/runner/virtual_selection.rs`, `src/render/mod.rs`, `src/render/hit_test.rs`, `src/accessibility.rs`, `examples/widgets/vlist_demo.rs`, `examples/widgets/vgrid_demo.rs`, `README.md`, and multiselection tests.

**Validation:** `cargo fmt --all`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo check --locked --all-targets`; focused virtual-selection tests; `CARGO_BUILD_JOBS=2 nice -n 10 cargo test --test virtual_selection_widget_tests`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo test --bin rutter`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo test --doc`; and `CARGO_BUILD_JOBS=2 nice -n 10 cargo test --locked`. Strict Clippy remains blocked by 101 pre-existing warnings outside this change.

## [2026-08-15T00:51:02-03:00] - Secondary Pointer Routing and Desktop Context - 0.24.1

**Context:** Correct secondary-button routing and provide coordinates suitable for native popup placement.

**Challenge:** Existing overlays must consume or dismiss right-clicks before application callbacks, while absolute client origins are unavailable on platforms such as Wayland.

**Alternatives:** Exposing raw Winit events would leak backend details; replacing the original callback would break 0.24.0 implementations. A compatibility bridge retains the logical callback while adding a framework-owned context.

**Decision:** Classify overlay ownership before context-menu targets, preserve physical cursor precision, and resolve optional physical desktop coordinates from the native client origin plus the pointer offset. Wayland, Android, iOS, and Web receive logical coordinates and scale with no desktop position.

**Files Changed:** `src/app.rs`, `src/multi_window.rs`, `src/engine/runner.rs`, `src/engine/runner/secondary_pointer.rs`, `src/engine/runner/dropdown_pointer.rs`, `src/engine/multi_runner/app_adapter.rs`, `src/lib.rs`, `README.md`, `Cargo.toml`, and `Cargo.lock`.

**Validation:** `cargo fmt --all -- --check`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo check --locked --all-targets`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo check --release --all-targets`; `CARGO_BUILD_JOBS=2 nice -n 10 cargo test --locked`; and `git diff --check`. Strict `cargo clippy --all-targets -- -D warnings` remains blocked by pre-existing warnings outside this change, including unchanged dropdown hover logic.

## [2026-08-13T23:56:52-03:00] - Source-aware secondary pointer events - 0.24.0

**Context:** Applications need to open native popup surfaces without clipping them to a thin source window.

**Challenge:** Widget context menus are intentionally rendered inside their source surface, while multi-window applications need the originating surface and pointer coordinates to position an independent popup.

**Alternatives:** Extending the context-menu renderer would still clip at the native surface boundary; exposing raw Winit events would leak backend details and bypass Rutter's application contract.

**Decision:** Add a logical secondary-pointer callback to `AppLogic` and a source-aware command-producing callback to `MultiWindowAppLogic`, preserving the existing in-surface context-menu priority.

**Files Changed:** `src/app.rs`, `src/multi_window.rs`, `src/engine/runner.rs`, `src/engine/multi_runner/app_adapter.rs`, `src/lib.rs`, `Cargo.toml`, and `Cargo.lock`.

**Validation:** `cargo fmt --all -- --check`; `cargo check --locked`; targeted secondary-pointer unit test; `cargo test --doc --locked`; full tests and Clippy completed before commit.
