# Feature 66.1: keyed virtual-grid resources and focus responsiveness

## Follow-up: section explorer → original grid

After the initial resource fix below, the reported focus sequence exposed a
second **library/runtime** cost. A released pointer motion still reconciled
viewport/keyed-child geometry for hover even when there were no hover
subscribers. The native-menu wait path repeated that work without a dirty
publication or live menu. In the actual demo, 120 motions plus wait boundaries
performed **240 geometry passes and 1,200 item-local layouts**. This was not
evidence of a stuck capture after an ordinary completed click, nor a dominant
section-header calculation cost.

The runtime now skips those consumers only for a clean publication with no
relevant hover/menu work. Dirty publications still discover new regions and
menus; active subscribers, popups, anchors and input geometry retain their live
reconciliation. Decorative Text/RichText roots need no interactive geometry
layout. A captured drag continuing in the same cell is a no-op, and focus loss
or pointer departure cancels mouse-selection/scroll capture when a release
cannot arrive. No accessibility or example functionality was removed, and no
production global cache or machine-dependent timing threshold was added.

### Actual-demo regression and profile

`src/engine/runner/vgrid_demo_tests.rs` embeds the real example and its page/theme
helpers. The regression scrolls the outer page using live offsets, presses and
releases a sectioned card (ID 71), then returns to the original grid (ID 70),
both by hover alone and by another complete click. It checks no stuck capture,
unexpected selection message, layout invalidation/revision, focus reveal or
renderer construction across subsequent released motions and wait boundaries.
The matrix covers 320×360 and 800×720 logical pixels, both themes and
1x/1.5x/2x scaling. A separate test verifies the two grids' selection models
remain independent.

Run the opt-in profile sequentially with other validation:

```sh
python3 /tmp/opencode/with_xvfb.py env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --lib actual_vgrid_focus_motion_profile -- --ignored --nocapture --test-threads=1
```

The Xvfb wrapper is a disposable local harness, not a repository tool; these
runner fixtures need an isolated clipboard/display. The profile is checked in
and can also run with a suitable test display. It uses the actual 800×720 dark
demo, retained layout/resources, CPU raster backend, one warm redraw and three
trials. Each trial selects ID 71 then ID 70 after outer-page scrolling, measures
120 released motions plus `about_to_wait`, and separately times eight redraws.
The logical card points in this fixture are `(160,452)` and `(160,200)`.

| Stage | Before follow-up | Final follow-up samples |
| --- | --- | --- |
| 120 motions + waits, total ms | 233.523 / 233.028 / 229.245 | 0.175 / 0.154 / 0.150 |
| Geometry passes per 120 motions | 240 each trial | 0 each trial |
| Item-local layouts per 120 motions | 1,200 each trial | 0 each trial |
| Eight redraws, total ms | No frame-cost reduction established | 373.963 / 370.330 / 378.174 |

The event-intake median changed from **233.028ms to 0.154ms per 120 motions** in
this local unoptimized Linux fixture. The deterministic regression asserts the
zero-work budget, not these timings. **This does not establish a redraw-cost
improvement**: the final median is 373.963ms per eight forced redraws. These
numbers are not release FPS, native presentation latency or proof that every desktop hang is
resolved. Remaining O(visible-items) layout, accessibility and paint work still
needs separate optimization if frame cost is the next concern.

### Sectioned multiselection and input boundaries

The explorer now uses controlled `VirtualSelection::multiple` through
`KeyedVirtualItems::with_selection`; `with_selection_with` independently borrows
a selected-index slice and stored captured callback so it works in a returned
`AppLogic::view`. The source remains `Copy`, without requiring `Msg: Copy`.
Selection is index-based: applications must remap it after source reorder.

Mouse, rectangular drag, Shift source-order range, Ctrl/Command toggle/add,
active-only movement, Space, Select All, navigation and reveal share section
geometry. Headers and missing ragged cells are excluded. Disabled item roots
are filtered on gestures without silently rewriting controlled state during
reconciliation or active-only movement. Embedded controls win new presses;
once captured, a cell gesture can continue across their painted area without
activating the child. Foreground modals, rounded clips and open
Select/ComboBox/Search surfaces still block the underlying gesture, including
informational/no-results popups. Scrollbar dragging uses the same thumb extent
as painting, including viewports shorter than the minimum thumb.

Regression modules cover captured callbacks, disabled/sparse items, nested
list/grid/carousel sources with 10,000 outer items and visible-only ancestor
lookup, popup capture, scrollbar blockers and short viewports. Accessibility
publishes multiselectable grids, selected/disabled cells and the visible active
descendant; cell/descendant bounds follow live ancestor scroll and clip while
portaled popup bounds stay in window space. Existing geometry/raster matrices
for long/localized text, annotations, focus, disabled states and open overlays
remain enabled. The page owns independent-block spacing; the explorer heading
does not add another margin on top of its 24px gap.

### Final native probe and validation

After rebuilding `target/debug/rutter`, the disposable XTEST probe described
below was updated for the actual focus sequence and rerun on an owned Xvfb
display. Both OpenGL software and softbuffer passed **two section→original
focus cycles**, Select All pixel changes on each grid, 120 released motions per
cycle, `_NET_WM_PING` replies and normal `WM_DELETE_WINDOW` exit. Observed ping
waits were 51.436 / 50.181 / 50.141ms for OpenGL and
50.270 / 50.175 / 51.369ms for softbuffer; the 50ms poll interval makes these
coarse liveness observations, **not measured input latency**. Close waits were
32.188ms / 31.509ms including teardown. This is a post-fix smoke test, not a
before/after native benchmark; exact widget IDs/state are asserted in the
checked-in runner regression rather than inferred from native pixels.

Final sequential all-target/all-feature tests passed **1,561 tests, 44 ignored**
(1,110 library plus 451 binary/integration/example). The additional ignore is
the opt-in actual-demo profile, executed explicitly; no correctness test was
newly ignored. All **333 doctests** passed, as did all-target/all-feature Clippy
with warnings denied and the native binary build. See the newest DEVLOG entry
for exact commands. Manual visual, real-screen-reader, hardware-GPU, Wayland
and non-Linux acceptance remain unverified. The original user's force-close
prompt was not reproduced; testing on that compositor/GPU remains necessary.

### Release validation: 0.50.0

The combined feature/fix set is packaged as 0.50.0. After the version bump,
all-target/all-feature tests again passed **1,561 tests with 44 ignored**;
all **333 doctests** passed (331 main-group plus two compile-fail tests).
The earlier aggregate of 336 was a reporting error and is corrected here and in
the follow-up DEVLOG entry. Clippy with warnings denied and the native binary
build also passed under 0.50.0. The updated focus-sequence XTEST probe passed
again in OpenGL-software and softbuffer; these checks retain the limitations
above and do not replace native validation on the user's compositor/GPU.

Only the package version changed in the Cargo-generated lockfile, with no
dependency upgrades. The previous profiles and samples below remain historical
measurements; they were not rerun merely to change the version label. Exact
release-validation commands and native observations are in the newest DEVLOG
entry.

The sections below retain the initial investigation and its earlier native
probe as historical measurements, not replacements for this follow-up.

## Finding and scope

The section explorer added to `vgrid_demo` exercises keyed widget items. The
previous demo at `5500bec` used only the string grid. Keyed accessibility and
pointer-hit paths already created both a cosmic `FontSystem` and a Skia
`RichTextRenderer` for each reconstructed item. Search-popup discovery also
created a renderer for each visited keyed collection, including three painting
passes when there was no focused search input. Those constructors rediscover
system fonts; the layout compatibility wrappers did not actually need the cosmic
font system.

The before measurements below show seconds of CPU work in **flat keyed grids
as well as sectioned grids**. Small section geometry is not the dominant cost.
The new demo therefore exposes a pre-existing expensive path. This does not
establish that every source of native-window lag has been eliminated, or
reproduce the user's OS “not responding” / force-close dialog.

The fix keeps accessibility active and preserves the demo, headers, IDs and
callbacks. Item-local accessibility and hits use the existing font-independent
layout functions. Engine accessibility, hits (including popovers), and search
discovery borrow the surface's retained paragraph renderer. Standalone public
hit helpers lazily create at most one renderer per operation, shared through
nested items. No production global or thread-local cache is introduced.

Search discovery returns before reconstructing widgets when there is no focused
ID, no corresponding input, no corresponding SearchState, or it is dismissed.
Empty queries are **not** rejected here: ComboBox browsing, informational
suggestions and no-result feedback remain supported. Possible popups still
traverse the complete ownership tree, including later blockers, live ancestor
offsets and clipping. Visible-item layout, state/focus/liveness work and normal
painting are retained; there is no new retained-layout invalidation scheme.

## Reproduction

Both ignored profiles are in `src/engine/virtual_grid_profile.rs`. Run commands
sequentially from the repository root:

```sh
env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --lib virtual_grid_stage_profile -- --ignored --nocapture --test-threads=1
env CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable test --locked --offline --lib virtual_grid_retained_stage_profile -- --ignored --nocapture --test-threads=1
```

The first command was run before the production fix and again afterward. It
uses standalone accessibility/hit entry points, including their fallback
resources. The second additionally measures the injected, retained-renderer
entry points used by the engine. It is an after-only supplemental measurement,
not an additional historical baseline.

Each case has 120 source items, a 720×240 logical-pixel viewport, three columns,
72px row pitch, dark theme and 1x CPU raster painting. Keyed cases share the same
13px text-card builder and 8px padding; the sectioned case uses the demo's two
headers and ragged boundary at index 5. Scroll positions repeat 0/24/48/72px,
with the same pointer point. Headers occupy real space, so **sectioned and flat
cases do not have equal visible-card counts**. Compare each case before/after;
the sectioned/flat ratio is not an isolated header-cost benchmark. The legacy
case is a string-path control with the same source size and viewport, not a
pixel-identical widget-card scene.

Every case uses its own retained `ImageRenderCache` and unchanged root layout.
One eight-frame warm-up precedes three measured runs of eight frames each.
Stages measure cached software paint, active accessibility tree generation
(called unconditionally), ordinary hit plus portal discovery, and the actual
scroll-runtime geometry pass. Times include stage-local temporary destruction.
There are no timing assertions. Constructors, initial root layout and native
presentation are outside these measurements. These are local Linux,
**unoptimized test-profile** CPU measurements on 2026-11-16, not release FPS,
hardware-GPU, manual visual, native-event-loop or screen-reader acceptance.

## Actual samples

All values are **total milliseconds per eight frames**, in run order 1 / 2 / 3.

### Before the production fix

| Fixture | Paint | Active accessibility | Hit + portal | Geometry |
| --- | --- | --- | --- | --- |
| Strings | 153.857 / 141.239 / 140.313 | 0.247 / 0.157 / 0.167 | 0.057 / 0.040 / 0.042 | 0.027 / 0.019 / 0.018 |
| Keyed flat | 2885.862 / 3014.726 / 2903.441 | 18793.419 / 19092.555 / 19201.530 | 1833.458 / 1884.797 / 1889.623 | 24.986 / 26.570 / 25.882 |
| Keyed sections | 2817.230 / 2913.283 / 3025.154 | 9551.842 / 9633.093 / 10140.783 | 1830.422 / 1834.645 / 1936.224 | 15.424 / 15.637 / 14.008 |

### After: identical standalone command and fixture

| Fixture | Paint | Active accessibility | Hit + portal | Geometry |
| --- | --- | --- | --- | --- |
| Strings | 150.655 / 154.329 / 154.166 | 0.283 / 0.293 / 0.294 | 0.069 / 0.071 / 0.094 | 0.048 / 0.035 / 0.038 |
| Keyed flat | 201.797 / 202.299 / 198.785 | 862.943 / 867.069 / 862.336 | 631.155 / 628.097 / 631.438 | 25.886 / 27.368 / 24.482 |
| Keyed sections | 124.981 / 125.868 / 125.550 | 849.639 / 851.354 / 856.209 | 637.846 / 632.595 / 636.006 | 15.215 / 14.781 / 15.984 |

### After: retained-surface entry points

| Fixture | Paint | Active accessibility | Hit + portal | Geometry |
| --- | --- | --- | --- | --- |
| Strings | 180.069 / 175.508 / 153.239 | 0.382 / 0.317 / 0.365 | 0.078 / 0.073 / 0.075 | 0.048 / 0.038 / 0.035 |
| Keyed flat | 202.365 / 206.197 / 205.265 | 24.167 / 23.757 / 24.746 | 1.181 / 1.176 / 1.281 | 22.187 / 22.452 / 22.025 |
| Keyed sections | 127.156 / 128.299 / 125.975 | 11.901 / 12.097 / 12.404 | 1.180 / 1.270 / 1.304 | 10.860 / 11.183 / 11.182 |

The retained keyed-flat accessibility median is 24.167ms/8 frames (3.021ms per
frame), versus 19092.555ms/8 before; sectioned is 12.097ms/8 (1.512ms per frame),
versus 9633.093ms/8 before. Standalone fallback discovery is still visible in
the first after table; callers needing repeated hits should use the engine's
retained surface path. Remaining paint and O(visible-items) layout costs are
measured, not claimed to be absent. At this initial stage, the complete demo
page, including its outer scroll viewport and offscreen explorer, was not
separately stage-profiled; the follow-up above adds actual-demo event/redraw
measurements, not a complete per-stage native-frame profile.

## Initial post-fix full-demo event-loop probe

After the production fix, the real `target/debug/rutter vgrid` binary was also
run on an owned Xvfb display, isolated from the inherited desktop and session
bus. A disposable local Python/XTEST probe at
`/tmp/opencode/vgrid_responsiveness_probe.py` exercised an 800×720 window. This
probe is not a checked-in benchmark or a before/after native comparison.

Commands actually run, sequentially:

```sh
env CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 cargo +stable build --locked --offline --bin rutter
python3 /tmp/opencode/with_xvfb.py python3 /tmp/opencode/vgrid_responsiveness_probe.py
python3 /tmp/opencode/with_xvfb.py env LIBGL_ALWAYS_INDIRECT=1 python3 /tmp/opencode/vgrid_responsiveness_probe.py
```

The first probe selected OpenGL software rendering; the indirect-GL environment
in the second made backend selection fall back to softbuffer. Both passed:

- Pixel samples changed after wheel input over the original grid, the outer
  page and the section-grid area, with the pointer positioned before sampling.
- After 100 pointer motions, a click and Tab/Home/End/Page Up/Page Down input,
  `_NET_WM_PING` replies were received. The five polled reply waits were about
  50/50/50/50/150ms in both runs; polling every 50ms means these are **not precise
  input or frame latency measurements**.
- `WM_DELETE_WINDOW` exited normally with status zero: observed waits were
  33.916ms for OpenGL and 63.735ms for softbuffer, including process teardown.

This is automated X11/software-backend evidence only. It neither reproduces the
original desktop force-close prompt nor establishes manual visual, Wayland,
hardware-GPU, real-screen-reader or non-Linux acceptance. Early probe attempts
selected clipboard/backend-probe windows before the final demo window existed;
the driver was corrected to reacquire the mapped `Rutter` window. No production
startup or visibility policy was changed to make the probe pass.

## Regression evidence

`RichTextRenderer` has a **test-only** thread-local construction counter. New
tests assert structural budgets rather than machine-dependent latency limits:

- Impossible popups build zero keyed cards and zero renderers, including missing
  focus/input/search state, dismissed state and focus on the collection.
- Nested keyed list/grid accessibility and public hits use only one standalone
  fallback, while retained accessibility/hits/cached paint construct zero
  renderers. Accessibility nodes/child IDs/bounds match the fallback path, and
  button hits resolve those exact IDs. Cached and uncached wrapped rich-text
  pixels agree at 320/800px, LTR/RTL, both themes and 1x/1.5x/2x.
- Warm engine runtime publication, active SearchBar/ComboBox portal collection,
  popup hits, actual accessible popup nodes and all painting discovery passes
  construct zero renderers across list/grid/carousel and legacy/captured
  callbacks. Cosmic fonts remain mutably borrowed during discovery and
  accessibility. Empty-query ComboBox results remain exposed.
- Existing render, accessibility, section and virtual-search suites cover long
  localized/RTL text, validation errors, focus/disabled states, short viewports,
  clips, scrolling, current captures and full-tree blockers. Geometry/raster
  matrices were kept intact.

See the newest `decisions/DEVLOG.md` entry for the commands actually run and
their results. No dependencies, version, lockfiles or generated files changed.
