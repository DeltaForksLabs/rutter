# Rutter

Rutter is an experimental Rust GUI framework built around immediate, strongly typed application logic, Taffy layout, Skia rendering, and native window integration through winit.

The project is focused on building a pragmatic foundation for desktop interfaces: predictable layout, rich widgets, keyboard navigation, GPU rendering paths, and a CPU fallback for restricted environments.

> Official documentation is currently under construction. This README is the primary project overview for now.

## Table of Contents

- [Overview](#overview)
- [Features](#features)
- [Project Status](#project-status)
- [Demo](#demo)
- [Widget Design and Layout](#widget-design-and-layout)
- [Quick Start](#quick-start)
- [Custom Widgets](#custom-widgets)
- [Pointer Regions and In-Surface Drag](#pointer-regions-and-in-surface-drag)
- [Application Wakeups](#application-wakeups)
- [Activities and Optional Unix IPC](#activities-and-optional-unix-ipc)
- [Architecture](#architecture)
- [Widgets](#widgets)
- [Rendering Backends](#rendering-backends)
- [Performance Notes](#performance-notes)
- [Repository Layout](#repository-layout)
- [Contributing / Feedback](#contributing--feedback)
- [License](#license)
- [Credits](#credits)

## Overview

Rutter is designed as a native GUI framework for Rust applications. It uses an `AppLogic` trait to keep state, messages, update logic, view construction, and theme configuration explicit.

The current implementation combines:

- `winit` for native window and event-loop integration.
- `taffy` for flexbox-style layout.
- `skia-safe` for drawing primitives, text, images, shadows, rounded rectangles, and GPU surfaces.
- `cosmic-text` for text shaping and editable text buffers.
- `fluent-rs` for locale-aware message formatting and RTL layout direction.
- `ash`, `glutin`, and `softbuffer` for Vulkan, OpenGL, and CPU fallback rendering paths.

The framework is still evolving, but it already includes a broad set of widgets, demos, input handling, layout synchronization, text editing, virtualized views, and overlay components.

## Features

### Core

- Typed application model based on state, messages, update, and view functions.
- Declarative widget tree with manual or automatic widget IDs.
- Taffy-backed layout tree with synchronization instead of full rebuilds on every layout update.
- State-aware Light/Dark theme support through a central `Theme` type.
- Locale and Project Fluent catalog helpers for i18n and RTL layout direction.
- Keyboard focus traversal for interactive widgets.
- Versioned custom leaf widgets with confined Skia painting, typed input, bounded runtime state, and AccessKit semantics.
- Audited multi-window runtime with stable surface IDs and per-window event routing.
- Native Wayland layer-shell panels with validated output/edge anchoring, work-area reservations and layer-owned menus.
- Backend-neutral native panels through `PanelConfig` / `WindowConfig::with_panel`: Wayland layer-shell and managed X11/EWMH docks. See [native panel geometry, focus and lifecycle](docs/NATIVE_PANELS.md).
- Opt-in arbitrary-content native popups through `WindowConfig::with_popup`, with registered parents, logical placement and ordinary multi-window widget routing. See [native popup support and input-grab rules](docs/NATIVE_POPUPS.md); run `cargo run --example native_popup_clock -- top` for a live calendar and editable world clocks.
- Clipboard paste sanitization for text inputs.
- Safe image decoding limits to reduce malicious allocation risk.

### Accessibility

- AccessKit-backed accessibility tree integrated with `winit`.
- Semantic roles for buttons, text inputs, toggles, sliders, progress indicators, lists, grids, menus, dialogs, and status messages.
- Accessible labels, values, toggle state, numeric ranges, and focus propagation from the Rutter widget tree.
- Window events are forwarded only to the matching window's AccessKit adapter so platform assistive technologies observe the correct UI.
- On platforms with native visibility control, the window is kept hidden until the accessibility adapter is initialized, avoiding an initial inaccessible window snapshot.

### Widgets

- Text, rich text spans, image, spacer, divider, container, row, and column primitives.
- Text and rich-content button variants, checkbox, switch, radio, slider, counter, select, progress bar, and spinner.
- Text input, search bar, and multiline text area.
- Scroll view, virtual list, virtual grid, and horizontally virtualized carousel for large item sets.
- Semantic textual tables with sticky headers, controlled selection and sorting, two-axis scrolling, and automatic table of contents for documents.
- Calendar, date picker, dropdown menu, accordion, tab bar, modal, dialog, toast, context menu, and generic popover.
- Composed [Dynamic Island](docs/DYNAMIC_ISLAND.md) with fixed passive/interactive modes, two-axis hover expansion, temporary expanded keyboard capture with click-focus fallback, directional text slides (entry-only when interactive) and explicit Wayland surface input regions. Run `cargo run -- dynamic_island` for an ordinary-window showcase with a passive sliding clock above the interactive capsule. Basic native hosting and expanded focus are user-confirmed on FRAYM; optimized animation pacing remains pending.
- Renderer-independent [activity snapshots](docs/ACTIVITIES.md) for transfers and media, with owned registration, selection, replacement and semantic action routing. Optional `activity-ipc` adds same-UID Unix-domain socket producers and a Dynamic Island host with ordinary-window and opt-in native Wayland overlay modes.

### Overlays

- Dialogs with floating positions: top, center, and bottom.
- Context menus triggered from right-click interactions, with recursive submenus, keyboard navigation and per-panel scrolling.
- Generic popovers anchored to a widget and capable of rendering arbitrary widget content.
- Accessible dropdown menus with viewport-aware submenus and independent scrolling surfaces.
- Toast notifications with independent placement and timers.

### Rendering

- Vulkan backend attempted first.
- OpenGL backend used as GPU fallback.
- OpenGL contexts are rebound before every frame and resize operation, allowing independent surfaces to render alternately.
- CPU softbuffer backend used as final fallback.
- Skia canvas abstraction shared across rendering backends.
- Image decoding uses Skia by default through Rutter-owned decode limits.
- The `image-rs-decoder` Cargo feature switches raster decoding to the `image` crate.
- Cached text shaping buffers for repeated text rendering paths.

### Internationalization

- Fluent FTL resources can be loaded through `FluentCatalog`.
- `Locale` infers `LayoutDirection::Rtl` for Arabic, Hebrew, Persian, Urdu, and other RTL scripts.
- `AppLogic::locale()` drives the root Taffy layout direction without changing state/update/view flow.

Use `Widget::direction_provider(direction, child)` or
`child.with_direction(direction)` to override layout and text direction for a
subtree. For example, in an RTL window a code or reference panel can retain LTR
while its surrounding controls continue to follow the locale:

```rust
use rutter::{LayoutDirection, Widget};

fn reference_panel<'a, Msg>(panel: Widget<'a, Msg>) -> Widget<'a, Msg> {
    panel.with_direction(LayoutDirection::Ltr)
}
```

The nearest provider wins. It does not change the locale, translations, widget
IDs, or layout depth. Horizontal controls and menus use the direction of the
owning widget, including when a menu opens outside that widget's bounds.
Explicit physical edges, such as `DrawerSide::Left` and `DrawerSide::Right`,
do not swap. `Widget::enabled(false)` remains independent of direction: disabled
controls keep their accessible labels and values but cannot be activated.

**Source compatibility:** Exhaustive matches on `Widget` must handle the new
`Widget::DirectionProvider { direction, child }` variant. There are no new
dependencies or data migrations.

## Project Status

Rutter is under active development. APIs may change while the framework settles.

**Current version: 0.61.0.** The calendar now highlights today, and the
[native clock example](docs/NATIVE_POPUPS.md#clockcalendar-example-and-validation-boundary)
adds searchable offline world clocks in a popup that grows and shrinks in place.
The ComboBox toggle uses rounded corners.
Visible Wayland panels can prewarm fonts for native popups without blocking an open.

**Version 0.60.2** expanded the [native minimization regression](tests/native/MINIMIZED_SURFACE.md)
for Wayland client requests and independent input. OpenGL and Softbuffer passed
on nested FRAYM; production presentation policy is unchanged.

**Version 0.60.1** sized modal and dialog cards to their content.
In short windows, dialog text scrolls without moving the action buttons.
Existing constructors are unchanged.

**Version 0.60.0** let [context menus](#contextmenu-widget-example)
set a maximum height for the root panel and its submenus, in both overlay and
native presentation. The default remains 320 logical pixels. Exhaustive
matches on `Widget` must handle `Widget::ContextMenuWith`.

**Version 0.59.1** fixed overlapping HiDPI text in inputs and
misplaced wrapped messages in dialogs. The renderer preserves logical glyph
sizes and positions at fractional and high display scales.

**Version 0.59.0** lets virtual lists and grids opt into a separate
activation callback for double-click, Enter, and AccessKit. Try `cargo run -- vlist`.
Exhaustive matches on `VirtualSelectionWith` must handle `MultipleWithActivation`.
On Linux and FreeBSD, the [Wayland clipboard](docs/WAYLAND_LAYER_SHELL.md)
can use the compositor's data-control protocol without Xwayland.

**Version 0.58.1** changed the Drawer demo to use an explicit `f32` for
its fill percentage to avoid a compiler warning without changing layout.

**Version 0.58.0** added the [file tree](#file-tree), an app-controlled
hierarchy with stable keys, single selection, keyboard navigation, RTL, and
disabled items or branches. Try `cargo run -- file_tree`. Exhaustive matches
on `Widget` must handle `Widget::FileTree`. No new dependencies or data
migration are required.

**Version 0.57.0** extended [toast notifications](#toast-notifications) to
support custom SVG icons, actions, and in-place task updates with `toast::promise`.
The original toast constructor and fields are unchanged and now render a compact
card with a built-in status icon and a close button. Exhaustive matches on
`Widget` must handle `Widget::ToastWith`. No new dependencies or data migration
are required. Try `cargo run -- modal_toast`.

**Version 0.56.0** added [tabs](#tabs) with wheel scrolling,
vertical orientation, a `Pill` style, per-item disabled states, decorative SVG
icons, and RTL navigation. Existing tab constructors are unchanged; exhaustive
matches on `Widget` must handle `Widget::TabBarConfigured`. No new dependencies
or data migration are required.

**Version 0.55.1** fixed [shortcut tooltips](#keyboard-keycaps-kbd) that stayed
visible after clicking away from a focused control. The tooltip closes without
clearing focus, and Tab still reveals it.

**Version 0.55.0** added [Kbd](#keyboard-keycaps-kbd)
for passive shortcut hints, including inside text fields, buttons, and tooltips.
Try `cargo run -- kbd` or `cargo run -- kbd_rtl`.

**Version 0.54.0** added
[`DirectionProvider`](#internationalization) for mixed LTR and RTL layouts and
improves how widgets stop active interactions when disabled. Seven widget demos
now expose interactive disabled states. Exhaustive matches on `Widget` must
handle `Widget::DirectionProvider`. No new dependencies or stored-data
migration are required.

**Version 0.53.0** added [Drawer](#drawer), a controlled
overlay that can open from any physical edge, dock flush, or float with rounded
corners. It supports nesting, modal and non-modal interaction, and mouse and
touch swipes with vertical snap points. Run `cargo run -- drawer` or
`cargo run -- drawer_rtl` to try it. See the Drawer section for source
compatibility notes. No new dependencies or stored-data migration are required.

**Version 0.52.0** added [Avatar and Avatar Group](#avatar-and-avatar-group),
[Badge](#badge) and [Menubar](#menubar). Avatars support image fallbacks, named
sizes, status and notification indicators, and an optional user-action dropdown.
Run `cargo run -- avatar` or `cargo run -- avatar_rtl` to try it.

See each widget's source compatibility notes for new public enum variants.
No new dependencies or stored-data migration are required.

**Version 0.51.0** added the built-in [Breadcrumb](#breadcrumb) with
custom separators, grouped ancestors, responsive middle collapse based on its
allocated width, and RTL. Painting, keyboard focus, pointer targets, scroll
reveal, shared dropdown popups and AccessKit semantics use the same path geometry,
including inside keyed virtual lists, grids and carousels. Run
`cargo run -- breadcrumb` or `cargo run -- breadcrumb_rtl` for the examples.

**Source compatibility:** Exhaustive matches must handle the new public
`Widget::Breadcrumb` and `RutterContext::Breadcrumb` variants. No new dependencies
or stored-data migration are required.

**Version 0.50.0** added labeled sections to keyed interactive grids
through `GridSection`, `GridSections` and `KeyedVirtualItems::with_grid_sections`,
plus controlled multiselection through `with_selection` and captured
`with_selection_with`. Section-aware painting, hits, navigation, scrolling and
accessibility share the same geometry. The `vgrid` demo keeps its original grid
and adds an independent multiselect file explorer.

Shared runtime fixes reuse text resources for keyed collection accessibility,
hits and popup discovery, avoid unnecessary hover/menu geometry work on clean
publications, and cancel pending mouse-selection/scroll captures on focus loss
or pointer departure. These changes add no `Widget` variants, dependencies or
stored-data migration and preserve default single selection. Controlled
selection remains source-index based; applications remap it after reorder or
filtering. See [feature 66.1 measurements and validation](docs/FEATURE66_1_PERFORMANCE.md)
for the measured scope and remaining native/frame-cost limitations.

**Version 0.49.0** extended captured callbacks to native Checkbox, Switch, Radio,
TabBar, SearchBar and ComboBox. Use `checkbox_with`, `switch_with`, `radio_with`,
`tab_bar_with`, `search_bar_with`, `search_bar_with_suggestions_with` and
`combo_box_with`. `SearchSuggestionsWith` and `combo_box::ComboBoxWith` own
selection callbacks independently of draft-edit callbacks; legacy configurations
can be converted without changing their original APIs or traits. Exhaustive
`Widget` matches must additionally handle `CheckboxWith`, `SwitchWith`,
`RadioWith`, `TabBarWith`, `SearchBarWith` and `ComboBoxWith`.

The same work exposes individual accessible tabs, refreshes runtime metadata
between queued accessibility actions, preserves input state under PointerRegion,
and collects SearchBar/ComboBox popups from visible keyed virtual items into the
window viewport. Clipped or blocked suggestion popups cannot commit hidden
selections.

Captured selection also covers virtual lists, grids and carousels, including
controlled multiple selection through `VirtualSelectionWith` and keyed
interactive content. Their additive `*_with` constructors preserve legacy
selection APIs; exhaustive `Widget` matches must handle the eight additional
collection variants listed below. Active carousels support navigation
without a focused widget, using the same current callback as focused navigation.
Tables accept `TableSelectionWith` and `TableSortingWith` through
`TableOptions::selection_with` and `sorting_with`, without new widget variants.
Legacy selection/sorting policies retain their Copy and const contracts.
Captured callbacks also cover the final composed controls: `calendar_with`,
`calendar_with_config_with`, `date_picker_with`, `date_picker_with_config_with`,
`time_picker_with` with `TimePickerConfigWith`, and `color_picker_with` with
`ColorPickerCallbacksWith`. `activity::view::details_with` accepts a captured
two-argument action callback. These APIs reuse existing composition and add no
`Widget` variants. Legacy constructors, `CalendarConfig`'s Copy/const shape,
`ColorPickerCallbacks::new`'s const contract, timezone validation, and all eleven
color-picker IDs remain supported.

Pointer and drag callbacks now have additive `DragSourceWith`, `DropTargetWith`,
`SelectedTextDragWith` and `PointerRegionConfigWith` configurations, plus
`Widget::pointer_region_with`. Both application traits expose
`selected_text_drag_with`; a captured declaration takes precedence over the
legacy hook. Legacy function-pointer fields, public literals and const
constructors remain supported, including Copy drag sources and targets.
Exhaustive `Widget` matches must additionally handle `PointerRegionWith`.

Each gesture fixes its source ID and payload. Continuation callbacks refresh
from the latest published view, including between phases that update the view;
removing or disabling a source, revoking its drag declaration, or replacing its
payload cancels the gesture. Replacing only its callback refreshes the context.
Drop targets are
revalidated before dispatch. Retired callbacks may receive terminal cancellation
or exit, but cannot receive a new drop. Selected-text drags retain the arm-time
string while refreshing callbacks; password/sensitive inputs cannot continue
the drag. Retained callback clones still own their original capture, so validate
application identity/generation in update.

Calendar/date-picker and activity-details callbacks eagerly build button messages
while composing the view (including closed date pickers); activation emits those
snapshot messages. Time/color controls retain callbacks and invoke the current
view's context during interaction. All captures are owned `Send + Sync + 'static`
and need not be Clone; applications must validate identity/generation in update.
`ColorPickerCallbacksWith::new` accepts independent closures for SV, hue, alpha,
format and HEX, plus `[ChangeCallback<String, Msg>; 5]` for heterogeneous channel
captures. Its optional `with_copy_button` remains an ordinary message action.

**Version 0.49.0 source compatibility:** Exhaustive `Widget` matches need the
15 additional variants listed above and in the collection notes below.
`TableOptions` no longer automatically satisfies `UnwindSafe` or `RefUnwindSafe`,
including legacy-only configurations, because it can own captured callbacks.
Existing function-pointer APIs, literals, Copy selection/drag policies and const
constructors remain supported. No new dependencies or stored-data migration are
required.

**Version 0.48.0** added owned, per-instance callbacks to
native Counter, Select, TextInput, TextArea and Slider controls through
`counter_with`, `try_counter_with`, `select_with`, `try_select_with`,
`text_input_with`, `controlled_text_input_with`, `text_area_with`, `slider_with`
and `try_slider_with`. Captured callbacks share ownership through
`ChangeCallback` and use the existing native interaction, rendering and
accessibility paths. Existing function-pointer constructors and fields remain
supported.

**Version 0.48.0 source compatibility:** Exhaustive `Widget` matches must handle
`SelectWith`, `TextInputWith`, `TextAreaWith` and `SliderWith`; exhaustive
`CounterConfig` matches must handle `IntegerWith` and
`FloatWith`. `CounterConfig` no longer automatically satisfies `UnwindSafe` or
`RefUnwindSafe` bounds. Captures must be owned and `Send + Sync + 'static`.
Use the capture-preserving `render::hit_test::{find_select_callback_with,
find_input_callbacks_with, find_input_props_with, find_slider_callback_with}`
lookups when needed; the original function-pointer-only lookups return `None`
for captured variants.
Callbacks retain identity/generation snapshots, not automatic freshness or
authorization: applications must validate context at their update boundary.
No new dependencies or stored-data migrations are required.

Version 0.47.2 fixed shared-runtime stalls when an
OpenGL Wayland surface is minimized. Wayland OpenGL now uses interval-zero swaps
and per-surface frame callbacks instead of blocking swap-interval pacing;
initialization fails explicitly if interval zero cannot be configured. Other
window systems retain their previous best-effort swap policy. A bounded native
regression verifies sibling input/rendering and draft-preserving restoration in
software EGL; Quasar and hardware-session acceptance remain pending. See the
[native regression guide](tests/native/MINIMIZED_SURFACE.md). Public APIs and
stored-data formats are unchanged.

Version 0.47.1 removed redundant font-system
initialization from each surface render cache and from the uncached drawing
convenience path. Public layout signatures, independent renderer resources and
native popup behavior remain unchanged. Constructor profiles show reduced setup
overhead; request-to-first-presented-content latency remains unmeasured.

Version 0.47.0 added owned transfer/media activity
snapshots, explicit lifecycle/selection and semantic action routing, reusable
summary/details views, and optional same-UID Unix IPC. The activity host defaults
to an ordinary window and offers an opt-in native Wayland overlay with rounded
input, scrollable controls and bounded expansion focus. External producer examples
simulate downloads, uploads and media; they perform no network transfers or audio
playback. See [activities and optional Unix IPC](docs/ACTIVITIES.md).

The activity APIs are additive and IPC remains off by default. Native overlay mode
requires Wayland/layer-shell v4 and alpha rendering; unsupported backends fail
explicitly. No stored-data migration is required.

Version 0.46.0 added the composed Dynamic Island widget,
explicit-time animation primitives, clipped text slides, two-axis interactive
expansion and a dual-mode clock/playback showcase. Native Wayland hosting supports
explicit input regions and runtime layer keyboard policy. Example applications
now own their directories under `examples/apps`, while widget demos keep their
implementation and tests together in a flat `examples/widgets` directory.

**Version 0.46.0 source compatibility:** Update exhaustive `SurfaceCommand` and
`MultiWindowRunError` matches for the new variants. Direct `PointerRegionConfig`
struct literals must supply `on_hover`; `PointerRegionConfig::new` defaults to
`None`. Example source paths and test filters changed, but launcher and Cargo
example names remain unchanged. No stored-data migration is required.

Version 0.45.1 restored ScrollView document sizing,
focus-scoped keyboard scrolling and nested scrollbar track jumps/dragging.
Pixel input respects display scale, and the scroll demo reserves a gutter between
its cards and scrollbar. See [ScrollView navigation](#scrollview-navigation).

Version 0.45.0 added Ctrl+Left/Right word-start
navigation, Ctrl+Shift word selection and viewport-aware Page Up/Down navigation
for multiline editors, including Shift selection. See
[text editing keyboard navigation](#text-editing-keyboard-navigation) for Unicode,
direction, shortcut precedence and paging behavior. Existing public APIs remain
supported; no stored-data migration is required.

Version 0.44.5 expanded the table-of-contents demo with
an attributed Solar System article, clearer navigation/document spacing and a
reading viewport that fills the available height. A reserved scrollbar gutter
keeps text clear of the track; short windows retain reachable overflow.

Version 0.44.4 contained checkbox/radio outlines and
Select borders/focus inside their painted bodies, and gave Controls demo sections
internal clearance for compact-control focus rings. Hit areas, callbacks and
popup anchors remain unchanged.

Version 0.44.3 kept visible uncontained carousel cards
in place when selected and made keyboard navigation follow the current viewport
in both uncontained and weighted layouts after the previous selection scrolls out
of view. The uncontained demo now uses free scrolling; configurable snapping
remains supported, and scrolling does not select cards or emit selection callbacks.

Version 0.44.2 restored complete calendar day, weekday
and month/year labels, allowed narrow calendar headings to wrap safely, and preserved
variant contrast for composed button content. Version 0.44.1 removed the redundant
focus outline from the selected tab while preserving its underline and focus indication on inactive
tabs. Version 0.44.0 introduced the controlled editable
[ComboBox](#editable-combobox), with empty-query browsing, original-source-index
selection, keyboard navigation and accessible popup semantics. Its right-hand
square button reflects the visible popup state, and multilingual annotations and
suggestions use shaped text with system font fallback. Exhaustive `Widget`
matches must handle the new `ComboBox` variant; existing Select and SearchBar
constructors remain supported. No stored-data migration is required.

For upgrades from versions before 0.43.0, direct
`Widget::TextInput` literals must specify `model_value`, exhaustive
`layout::RutterContext` matches must handle `Field`, and fixed layouts must allow
for field annotation rows. See [controlled inputs](#controlled-text-inputs),
[Color Picker](#color-picker) and [layout compatibility](#widget-design-and-layout)
for migration details. Existing constructor-based uncontrolled inputs remain
supported; no stored-data migration is required.

Rutter now uses the local [rutter-winit](vendor/rutter-winit/RUTTER_FORK.md) fork at `0.31.0-beta.3`, [AccessKit Winit adapter](vendor/rutter-accesskit-winit/README.md) at `0.34.1` (with `accesskit 0.25.1`), and [glutin-winit bridge](vendor/rutter-glutin-winit/README.md) at `0.5.0`. The core `glutin 0.32.3` remains unchanged. These path dependencies require the `vendor/` directories when building from source and are not suitable for publishing Rutter as-is.

The integration handles the new event-loop surface lifecycle, boxed windows, native pointer events, and wake-only proxies. `WindowConfig::with_inner_size` remains a public compatibility name for the drawable surface dimensions. Built-in `DropdownMenu` and `ContextMenu` use parented `WindowType::Popup` surfaces when the native backend can create, locate and present transparent menus. Native menus can extend beyond every parent edge, including negative parent-relative origins, without enlarging the parent's window or input region. The parent retains widget state, layout, keyboard focus and message handling; both kinds of menu share a single native surface across their submenu chain. `Select`, search suggestions and generic popovers (including date/time pickers) remain in-window overlays.

On a **disposable** X11 display with XTEST and an EGL/GLX driver (for example, Xephyr `:98`), run the native integration test with `DISPLAY=:98 cargo test --locked --offline --lib native_mouse_selects_a_rendered_rutter_widget_with_accessibility_adapter -- --ignored`. It moves the server's pointer and must not run on a user's regular desktop display.

Run each menu test in its **own Cargo test process** on the same disposable display (Winit does not support recreating an X11 event loop in one process): `native_dropdown_selects_a_rutter_entry_on_its_popup_window`, `native_dropdown_submenu_selects_a_rutter_entry`, `native_dropdown_dismisses_on_outside_click_without_selection`, and `native_context_menu_selects_a_rutter_entry_on_its_popup_window`. For example, use `CARGO_BUILD_JOBS=2 DISPLAY=:98 cargo test --locked --offline --lib native_dropdown_submenu_selects_a_rutter_entry -- --ignored`. X11 popup grabs consume outside presses rather than replaying them to underlying windows. Popups share their parent's backend type.

Two additional X11 checks use the same isolated setup and separate-process rule: `native_context_menu_submenus_hover_select_and_restore_keyboard_focus` exercises two submenu levels, nested selection, dismissal, focus retention and popup modifier routing; `native_context_menu_opening_reconciles_changed_disabled_status_and_submenu_structure` verifies that an opening callback can update the menu before it is shown. Context fixtures include SVG icons and shortcut labels in their native popup frames.

**Native sizing and Wayland available-area contract:** Native content is measured independently of the parent, within a finite 1024×768 logical-pixel policy area local to the opening point; each panel is at most 320 logical pixels tall and scrolls independently. This budget is not an assertion about the output's usable desktop area. Core Wayland/Winit does not expose an authoritative work area accounting for shell reservations, nor an absolute top-level origin. Rutter therefore supplies a parent-inside 1×1 logical anchor plus an offset and permits compositor slide, flip and resize constraints. The configured popup rectangle is the authoritative drawable area. Resized panels retain logical row heights, clamp scrolling and reveal keyboard-focused rows. The resolved panel list is shared by drawing, pointer selection, hover, wheel targets, lower-layer hover coverage and dropdown accessibility; popup drawing and pointer conversion use the popup's actual scale. The overlay continues to use the parent's original viewport bounds.

During an asynchronous reposition, the parent retains its overlay until configuration is acknowledged, with a two-second deadline. Overflow or displacement alone does not trigger fallback. Creation, location, configuration or presentation failure disables native menus for that parent session and emits a diagnostic. `AppLogic::native_menu_unavailable(state, NativeMenuFailure)` and `MultiWindowAppLogic::native_menu_unavailable(state, source, failure)` are defaulted hooks returning an optional ordinary application message. `NativeMenuFailure` includes `menu_id`, `reason` and `overlay_usable`. A usable in-window overlay remains open; an overlay too small for a row (including 800×30 or 30×600 parents) is dismissed with focus retained/restored, and `overlay_usable` is false. Subsequent unusable opening attempts also notify the hook. Applications can offer another application-owned UI through the returned message; the default emits no message. A dismissed/clipped thin-parent overlay is never reported as ready native presentation. Resuming the parent starts a new capability session.

Requested and configured native drawables are limited to 4096 physical pixels per axis and 4,194,304 physical pixels per buffer (16 MiB for RGBA8, excluding backend overhead and additional buffers). The runner and graphics backends enforce this budget before allocation/resizing, including Vulkan's selected swapchain extent. Scaling cannot bypass the physical budget. A configure alone never marks a popup ready: the parent overlay is suppressed only after a successful frame presentation for the current drawable/layout. Pointer and wheel input reconcile the latest configure and present changed geometry before using it. Resolved children follow their parent's revealed invoking row; chains that cannot retain usable columns are reported through the failure hook.

Native menu frames clear to transparent and paint only their menu panels, not the parent layout. This keeps the rectangular union's gaps and rounded corners from obscuring the parent and removes residual pixels after a submenu collapses. Alpha-capable presentation and compositor transparency are required. The CPU/softbuffer backend presents RGB only and therefore keeps usable menus as in-window overlays, or reports/dismisses unusable overlays, instead of creating opaque native popups. Raster regression tests check transparent gaps in both themes, LTR/RTL placement, fractional scale, and cleanup of collapsed submenu pixels.

On a **disposable** Wayland compositor with an alpha-capable EGL driver, run `CARGO_BUILD_JOBS=2 WAYLAND_DISPLAY=<test-socket> LIBGL_ALWAYS_SOFTWARE=1 cargo test --locked --offline --lib native_wayland_dropdown_stays_at_parent_anchor_during_submenu_expansion -- --ignored`. It also verifies that initial popup size is independent of the 1×1 anchor rectangle. In a **separate process**, run `wayland_cpu_dropdown_falls_back_to_overlay_and_selects_submenu` to exercise the usable CPU overlay. Arboard's default Linux backend also needs `DISPLAY` pointing to an isolated X server, even for these Wayland fixtures.

Additional separate-process graphical filters:

| Scenario | Test filters |
| --- | --- |
| Complete ContextMenu row outside horizontal/vertical parents | `native_wayland_context_overflows_horizontal_parent`, `native_wayland_context_overflows_vertical_parent`; XTEST equivalents `native_x11_context_selects_outside_horizontal_parent`, `native_x11_context_selects_outside_vertical_parent` |
| Dropdown submenu outside horizontal/vertical parents | `native_wayland_dropdown_submenu_selects_outside_horizontal_parent`, `native_wayland_dropdown_submenu_selects_outside_vertical_parent`; equivalents starting `native_x11_dropdown_submenu_selects_outside_` |
| Two ContextMenu submenu levels outside a thin parent | `native_wayland_nested_context_overflows_thin_parent`, `native_x11_nested_context_overflows_thin_parent` |
| Smaller configure, wheel scrolling, End-key reveal and selection | `native_wayland_configured_resize_scrolls_and_selects_outside_parent` (explicitly requests a smaller native size) |
| Unusable CPU overlay and failure hook | `wayland_cpu_thin_parent_reports_unusable_overlay_and_dismisses` |
| Two parent surfaces, source-local selection/failure messages | `native_multi_window_thin_parents_route_selection_to_invoking_surface`, `native_multi_window_failures_route_to_invoking_surface` |
| Presentation readiness and allocation limits | `native_first_frame_failure_keeps_overlay_pending_and_reports_failure`, `native_oversized_configure_is_reported_before_backend_resize`, `native_backend_rejects_oversized_initial_popup_before_gl_surface` |
| Configure reconciled before queued resize/redraw delivery | `native_configure_before_redraw_pointer_selects_the_new_scrolled_row` (synthetic pointer input) |

These fixtures passed on disposable Weston headless/pixman with software GL and a private rootful Xwayland `-shm` server. Thin ContextMenu, nested ContextMenu and multi-window fixtures also passed at integer output scale 2; deterministic geometry, pointer and raster tests cover fractional scale 1.5. Headless Wayland fixtures use synthetic runner input. The separate `native_wayland_compositor_pointer_selects_outside_thin_parent` fixture requires an external right-click at (20,20) in its titled parent, then a left-click in the Settings popup row within 20 seconds. It injects no runner input itself and asserts compositor-delivered parent/popup presses and selection outside the parent. It passed with XTEST delivered to a nested Weston's X11 host on the private Xwayland display, then routed by Weston as Wayland seat events; the scene graph confirmed an ARGB `xdg_popup` beyond the unchanged 800×30 parent.

**Remaining live acceptance gaps:** Spontaneous output-boundary flip/slide/resize was not established on Weston (the short-output probe did not reduce the requested height); adjusted/negative geometry is covered deterministically, and a smaller compositor-delivered configure is tested explicitly. Fractional-output pointer input, compositor screenshot comparisons of union gaps, compositor-delivered nested/multi-window Wayland input, Wayland Vulkan, live assistive technology and non-Linux runtime remain unvalidated.

### Wayland layer-shell panels

`WindowConfig::with_layer_shell` creates a real `zwlr_layer_surface_v1` role before
mapping, in the existing `MultiWindowRunner` and `SurfaceId` owner. Settings windows
use ordinary `WindowConfig` values in the same runner. No extra event loop or
compositor positioning IPC is required.

```rust
use rutter::{LayerAnchors, LayerExclusiveZone, LayerOutput, LayerShellConfig,
    SurfaceId, SurfaceRequest, WindowConfig};

fn panel_request() -> Result<SurfaceRequest, rutter::LayerShellConfigError> {
    let panel = LayerShellConfig::new("quasar-panel", LayerAnchors::TOP, 640, 32)?
        .with_output(LayerOutput::Compositor)?
        .with_exclusive_zone(LayerExclusiveZone::Reserve(32))?;
    Ok(SurfaceRequest::new(SurfaceId::new(1),
        WindowConfig::default().with_layer_shell(panel)))
}
```

Defaults are top layer, zero margins, no reservation and no keyboard focus.
`LayerOutput::Name` resolves an exact compositor output name on Rutter's own
connection; missing/ambiguous names fail. `Compositor` explicitly delegates output
choice. Unsupported protocols/platforms fail rather than creating an ordinary
toplevel. `MultiWindowAppLogic::surface_metrics_changed` is a defaulted hook for
initial configured dimensions, scale, output name and negotiated role version;
existing `surface_closed` observes removal. Native ContextMenu/DropdownMenu popups
associate with layer parents through `get_popup`, retaining independent overflow.

See [the layer-shell contract and live test guide](docs/WAYLAND_LAYER_SHELL.md)
for valid anchors, compact lengths, margins/reservations, input regions and output
removal. Live labwc checks establish edge pixels, reservation cleanup, actual
Wayland menu input, resize/fractional scale and targeted output removal. The
available FRAYM binary stalls on its first layer request; **FRAYM acceptance is
still pending**, with the observed blocker described in that guide.

Current focus areas include:

- Stabilizing widget APIs.
- Expanding demos and integration coverage.
- Improving GPU rendering reliability across platforms.
- Refining accessibility and keyboard workflows.
- Building official documentation.

The official documentation site is not available yet. It is planned and currently under construction.

## Demo

Run the integrated demo:

```bash
cargo run
```

Run a specific demo:

```bash
cargo run -- text_input
cargo run -- text_area
cargo run -- search_bar
cargo run -- controls
cargo run -- slider
cargo run -- counter
cargo run -- drag_drop
cargo run -- progress
cargo run -- scroll
cargo run -- tabs
cargo run -- tabs_rtl
cargo run -- accordion
cargo run -- dialog
cargo run -- modal_toast
cargo run -- vlist
cargo run -- vgrid
cargo run -- popover
cargo run -- context_menu
cargo run -- dropdown_menu
cargo run -- menubar
cargo run -- menubar_rtl
cargo run -- calendar
cargo run -- time
cargo run -- color_picker
cargo run -- carousel
cargo run -- multi_window
cargo run -- rich_text
cargo run -- advanced
cargo run -- table
cargo run -- table_of_contents
```

Every widget example starts in Dark mode and exposes an accessible SVG sun/moon toggle in the upper-right corner. Applications can preserve the static `theme()` API or implement `theme_for(state)` when the active palette depends on application state; opaque windows are cleared with the resolved `theme.surface` color.

The `popover`, `scroll`, `table_of_contents`, `table`, `carousel`, `vlist`, and
`vgrid` demos also have **Disable …** checkboxes. Uncheck them to restore
interaction without clearing selections. In `vgrid`, **Disable first folder**
keeps that folder visible but excludes it from new selections in the file explorer.

The widget demos live in `examples/widgets` and exercise isolated widgets and interaction patterns. This directory is flat: each demo keeps its implementation and tests in the same file, with shared layout/theme modules and image assets alongside it. Complete applications and native integration fixtures each have their own directory under `examples/apps`, with a `main.rs` entry point and any companion modules/tests beside it; their Cargo example target names remain unchanged.

### ContextMenu widget example

`cargo run -- context_menu` opens an isolated widget demonstration, not a complete example application. Right-click the highlighted area, then try **Copy — CTRL+C** or **Organize → Move to → Projects**. The menu includes SVG icons, an aligned shortcut column, ordinary actions, a separator, a disabled item and a disabled submenu. Selecting an action updates the last-action text only: no files are opened, moved, renamed or deleted, and Copy does not modify the clipboard. The example includes the shared Dark/Light toggle.

Once the menu is open, Up/Down and Home/End navigate the current panel, Enter/Space activates an entry, and the inline arrow opens or closes a submenu (Right/Left in LTR; reversed in RTL). Escape, Tab or an outside click dismisses the menu. Navigation retains the invoking widget's focus. Each overflowing panel scrolls independently. Opening callbacks may replace entries before the menu is displayed; hiding, disabling or removing the owner closes its menu.

Build nested entries with `ContextMenuEntry::submenu(label, Vec<ContextMenuEntry>)` or `disabled_submenu`. The existing `Widget::context_menu(child, &entries, style)` constructor still borrows its entry slice, so retain entries in application state as the example does.

The default maximum is 320 logical pixels per panel. For a longer menu,
use `Widget::context_menu_with(child, &entries, ContextMenuOptions { max_height: 480.0 }, style)`
as the example does. The limit applies to the root and every submenu in both
overlay and native presentation, independently of the wrapped child's style.
The menu can move to fit; viewport and native popup constraints can reduce its
height further. Overflowing panels scroll independently.

The example builds its Copy row with presentation-only builders:

```rust
ContextMenuEntry::item("Copy", Msg::Action("Copy"))
    .with_svg_icon(COPY_ICON_SVG)
    .with_shortcut_label("CTRL+C")
```

`with_svg_icon` borrows SVG bytes, and `with_shortcut_label` borrows display text. They work on enabled/disabled items and submenus; separators ignore them. Icons preserve their source colors in a 16×16 logical-pixel gutter, with reduced opacity for disabled entries. Shortcut labels align to the panel's inline end; icon and text columns mirror in RTL. Long labels are clipped into separate columns, and very narrow panels suppress decorations rather than overlapping content. Native popups and overlays share the bounded SVG validator/cache; invalid or resource-limit-rejected SVGs leave an empty gutter without disabling the command.

Shortcut labels **do not register or parse bindings**. Applications define bindings through `AppLogic::shortcut`. The example maps CTRL+C, CTRL+O, F2 and Delete to the same status-only messages as Copy, Open, Rename and Delete. CTRL+V remains unbound because Paste is disabled. These are surface-local shortcuts, not desktop-wide hotkeys. SVG/shortcut metadata does not affect typeahead, submenu paths or command identity.

**Source compatibility:** `ContextMenuEntry` includes `Submenu` and `Decorated`, `ContextMenuOverlayHit` includes `Submenu`, and `Widget` includes `ContextMenuWith`; downstream exhaustive matches must handle these variants. Existing constructors and original variant field shapes remain unchanged. Use `label()`, `action_message()`, `submenu_entries()` and `is_disabled()` to inspect decorated entries semantically instead of matching only `Item`/`Submenu`. `ContextMenuState` gains `navigation`; use `..Default::default()` or initialize it when constructing the state explicitly. No configuration or stored-data migration is required.

## Widget Design and Layout

The reusable [Widget Design skill](.opencode/skills/widget-design/SKILL.md) and
[design standard](docs/WIDGET_DESIGN.md) guide spacing, alignment, grouping,
hierarchy and responsive behavior. Project-local `opencode.json` loads the
standard as permanent instructions; no global configuration is changed.
**Quit and restart OpenCode** after adding or changing these files: configuration
and skill discovery are not hot-reloaded. The skill guides development; it is
not a runtime layout engine or automatic visual acceptance.

`rutter::spacing` exports logical-pixel constants `XS`, `SM`, `MD`, `LG`, `XL`,
`TWO_XL`, `THREE_XL` (4, 8, 12, 16, 24, 32, 48). Use parent gaps for siblings
and container padding for edges, with closer spacing within a group than between
independent sections. These are relationship-based references, not a requirement
to round control dimensions, typography or optical corrections to the same scale.

All 32 launcher demos and `examples/apps/native_popup_clock/main.rs` use these tokens.
Launcher pages share bounded fluid content, semantic titles, wrapping action
groups, an explicit safe row for the theme action, and an intrinsic-height
scrolling document. Modal/dialog overlays remain above the document for painting
and pointer routing, including inert card space. Generic popover anchors follow
live ancestor scroll offsets; a clipped-out trigger suppresses popup presentation
without losing its logical open state, so scrolling it back restores it and
Escape/outside-click dismissal still works. Tab/Shift+Tab reveals focused
controls through ancestor scroll viewports, including nested viewports.

**Modal and dialog sizing:** `Widget::modal` lays out its child at the bounded
card width and uses that content's natural height. Keep padding on the form
itself; excess height scrolls inside the modal, including when Tab reveals an
off-screen control. `Widget::dialog` sizes its card to the wrapped title and
message. On short windows the text scrolls independently of the confirm and
cancel row; with an action focused, use the arrow or page keys, Home, or End to
read the rest. Dialog action labels can ellipsize in narrow cards; AccessKit
retains their full labels and the full message. Existing constructors and
backdrop callbacks are unchanged. Try `cargo run -- modal_toast` and
`cargo run -- dialog`.

**Layout compatibility:** `Text` and `Heading` now measure and paint the same
wrapped, direction-aware paragraph inside their padded content box. Narrow text
buttons ellipsize within their padded bounds; full button semantics remain
available. `TextInput`, `TextArea` and `Select` reserve a 20px row for a nonempty
label; text inputs/areas reserve another 20px row for a nonempty error. Absolute
length heights and bounds continue to describe the control body, with annotation
space added outside it. Auto heights retain intrinsic/stretch behavior;
percentage heights remain parent-relative total allocations. Custom layouts may
need more total height when fields have annotations. Compact annotations
ellipsize, while accessibility retains the full label/error and invalid state,
including on disabled controls. Paint, editor viewport, pointer coordinates and
select anchors share the resulting body geometry. No extra widget IDs are added.
`layout::RutterContext` gains a `Field` variant; downstream exhaustive matches
must handle it. No configuration or persisted-data migration is needed.

The design standard specifies geometry, raster and interaction checks at narrow,
desktop and short sizes, both themes, localized text and representative scales.
Automated checks do not establish manual visual, real assistive-technology or
non-Linux acceptance; record actual coverage and remaining gaps separately.

## Activities and Optional Unix IPC

`rutter::activity::ActivityRegistry` is available without a Cargo feature. Register
an owner, start validated `Transfer` or `Media` snapshots, replace their full
content, and explicitly select which activity to present. `route_action` validates
a semantic request against the current snapshot; the producer owns the resulting
state change. Nothing downloads files or plays audio automatically.

`activity::view::summary` supplies plain text for passive islands and selectors;
`activity::view::details` supplies wrapped details and typed action buttons for
`DynamicIsland::interactive_view`. See the [activity API and version-1 protocol
guide](docs/ACTIVITIES.md) for complete Rust snippets, limits and host cleanup.

On Unix, the opt-in host takes an **existing private directory** and the client
takes its **socket path**. For example, in the host terminal:

```sh
activity_dir=$(mktemp -d /tmp/rutter-activity.XXXXXX)
chmod 700 "$activity_dir"
cargo run --locked --offline --features activity-ipc --example dynamic_island_host -- "$activity_dir"
# After closing the host and stopping clients:
rmdir "$activity_dir"
```

In another terminal, use the absolute socket path printed by the host:

```sh
cargo run --locked --offline --features activity-ipc --example dynamic_island_client -- /tmp/rutter-activity.XXXXXX/activity.sock download
```

Replace `XXXXXX` with the actual directory suffix. Client modes are `download`,
`upload` and `media`; `--unknown-total` is accepted only after a transfer mode.
These are simulated producers with no network transfer or audio playback. The
host defaults to an ordinary window. For a transparent top-centered native
overlay, append `--overlay` **after the private directory**:

```sh
cargo run --locked --offline --features activity-ipc --example dynamic_island_host -- "$activity_dir" --overlay
```

Overlay mode requires Wayland with layer-shell v4 or newer and an alpha-capable
rendering backend; incompatible backends fail explicitly, without window fallback.
It starts collapsed, accepts input only inside the rounded capsule, and provides
activity selection, theme switching and Close host in scrollable expanded details.
User expansion requests temporary exclusive keyboard focus, bounded by a 750ms
grant deadline; Escape collapses it. Producers never trigger a focus request.
See the [overlay policy and limitations](docs/ACTIVITIES.md#optional-native-overlay).

The endpoint uses a mode-0700 effective-UID-owned directory and a mode-0600 socket,
with same-UID trust and no TCP transport. `activity::ipc` exists only with both
Unix and `activity-ipc`; enabling the feature on non-Unix does not expose that
module, and the example entry points return a Unix-required error.

## Quick Start

Add Rutter as a dependency once the crate or repository dependency is available for your application.

A minimal application follows the framework shape:

```rust
use arboard::Clipboard;
use cosmic_text::FontSystem;
use rutter::{AppLogic, RutterRunner, Theme, Widget};
use taffy::prelude::Style;

#[derive(Clone, Default)]
struct State {
    count: usize,
}

#[derive(Debug, Clone)]
enum Msg {
    Increment,
}

struct App;

impl AppLogic for App {
    type State = State;
    type Message = Msg;

    fn new(_: &mut FontSystem) -> Self::State {
        State::default()
    }

    fn view<'a>(state: &'a mut State) -> Widget<'a, Msg> {
        Widget::Button {
            text: "Increment",
            on_press: Msg::Increment,
            style: Style::default(),
            color: None,
            variant: rutter::ButtonVariant::Primary,
        }
    }

    fn update(state: &mut State, msg: Msg, _: &mut Clipboard) {
        match msg {
            Msg::Increment => state.count += 1,
        }
    }

    fn theme() -> Theme {
        Theme::dark()
    }
}

fn main() {
    RutterRunner::<App>::run();
}
```

### Disabled controls

All built-in interactive widgets can be declared with `.enabled(available)` after construction (and after `.with_id(...)`, when applicable). They remain enabled by default, so existing widget declarations need no changes. For example:

```rust
let launch = Widget::Button {
    text: "Launch",
    on_press: Msg::Launch,
    style: Style::default(),
    color: None,
    variant: rutter::ButtonVariant::Primary,
}.enabled(state.metadata_loaded && state.compositor_supported);
```

Disabled controls remain visible with a reduced-opacity theme treatment and retain their label and value in AccessKit, but expose no actions, take no pointer hits, and do not participate in Tab focus order. Wrap a composite (such as a select, dropdown, tab bar, or virtual collection) to disable its engine-owned interactions and descendants together. `.enabled(false)` is transparent to layout and widget IDs, including when a control changes state between views. Application-level shortcuts are independent of widget state and should check their own availability.

### Surface-local keyboard shortcuts

`AppLogic::shortcut` receives normalized logical keys without exposing Winit types. Return `ShortcutOutcome::Message` to dispatch through the normal `update` path, `ShortcutOutcome::Consumed` to intentionally suppress an event such as a key repeat, or `ShortcutOutcome::Ignored` to keep Rutter's existing text editing, focus traversal, and focused-widget behavior.

```rust
use rutter::{ShortcutEvent, ShortcutKey, ShortcutNamedKey, ShortcutOutcome};

impl AppLogic for App {
    // `State`, `Message`, `new`, `view`, and `update` are unchanged.

    fn shortcut(_: &State, event: ShortcutEvent) -> ShortcutOutcome<Msg> {
        match (&event.key, event.control, event.repeat) {
            (ShortcutKey::Character(key), true, false) if key.eq_ignore_ascii_case("p") => {
                ShortcutOutcome::Message(Msg::OpenLauncher)
            }
            (ShortcutKey::Named(ShortcutNamedKey::Escape), _, false) => {
                ShortcutOutcome::Message(Msg::DismissLauncher)
            }
            (_, _, true) => ShortcutOutcome::Consumed,
            _ => ShortcutOutcome::Ignored,
        }
    }
}
```

`ShortcutKey::Character` contains layout-aware logical text rather than a physical key position, while `ShortcutKey::Named` represents portable non-text keys. `ShortcutEvent` exposes Control, Alt, Shift, Super/Meta/Command, and repeat state. A focused Rutter input retains unmodified printable input, including Shift variants, before the hook; IME commits also bypass it. Named keys and modified chords reach the hook before Rutter's built-in routing, so only an explicitly matched `Message` or `Consumed` outcome overrides Tab traversal, Escape dismissal, editing commands, or widget navigation. AccessKit actions keep their separate existing path.

`MultiWindowAppLogic::shortcut` receives the source `SurfaceId` in addition to the same event, allowing a panel or popup to implement its own local commands. This API does not register global desktop hotkeys or bypass compositor, portal, or X11 policy; platform adapters remain responsible for that capability.

### Custom widgets

`CustomWidgetV1` is Rutter's supported extension boundary for specialized leaf behavior such as a resource graph, audio visualizer, or segmented progress display. It is versioned by `CUSTOM_WIDGET_API_VERSION`; future incompatible contracts will use a new trait rather than expose engine internals as an ABI. Construct a custom node with a mandatory stable `WidgetId`:

```rust
use rutter::{
    CustomAccessibility, CustomAccessibilityActions, CustomAccessibilityNode,
    CustomAccessibilityRole, CustomAccessibilityState, CustomEventOutcome, CustomInteraction,
    CustomPaintContext, CustomPointerEvent, CustomWidgetState, CustomWidgetV1, Widget, WidgetId,
};
use taffy::prelude::Style;

enum Msg { OpenGraph }

struct ResourceGraph;

impl CustomWidgetV1<Msg> for ResourceGraph {
    fn paint(&self, context: CustomPaintContext<'_>) {
        let mut paint = rutter::skia_safe::Paint::default();
        paint.set_color(context.theme.primary);
        context.canvas.draw_line(
            (0.0, context.layout.measured_size.height),
            (context.layout.measured_size.width, 0.0),
            &paint,
        );
    }

    fn interaction(&self) -> CustomInteraction {
        CustomInteraction::PointerAndKeyboard
    }

    fn pointer_event(
        &self,
        event: CustomPointerEvent,
        _: &mut CustomWidgetState,
    ) -> CustomEventOutcome<Msg> {
        match event {
            CustomPointerEvent::Press { .. } => CustomEventOutcome::Message(Msg::OpenGraph),
            _ => CustomEventOutcome::Ignored,
        }
    }

    fn accessibility(&self) -> CustomAccessibility {
        CustomAccessibility::Node(CustomAccessibilityNode {
            role: CustomAccessibilityRole::Button,
            name: String::from("Open resource graph"),
            value: None,
            state: CustomAccessibilityState::Default,
            actions: CustomAccessibilityActions { click: true, ..Default::default() },
        })
    }
}

let graph: Widget<'_, Msg> = Widget::custom(
    WidgetId::manual(900).unwrap(),
    ResourceGraph,
    Style::default(),
);
```

The `Style` is the node's declared Taffy constraint, while `CustomPaintContext::layout.measured_size` is its final logical size after parent layout, direction, and scale handling. Rutter records custom Skia commands into a private picture and replays it through the node's normal clip and transforms; the callback never receives a window canvas, renderer, graphics backend, event-loop proxy, or application state reference.

Declare `VisualOnly` explicitly (the default) for a painted node that cannot receive clicks or keyboard focus. Pointer-capable nodes receive primary press events and can request `CapturePointer`; captured move and release events use local coordinates. Keyboard-capable nodes participate in normal Tab focus order and receive normalized `ShortcutEvent` values after application shortcuts and before the remaining built-in focused-widget routing. `CustomAccessibility::Node` emits one Rutter-owned AccessKit node with approved roles, state, value, and Click/Increment/Decrement actions; visual-only nodes cannot declare those actions.

`CustomWidgetState` is event-loop-owned, keyed by the manual ID, limited to `MAX_CUSTOM_WIDGET_STATE_BYTES` (64 KiB), preserved when that ID moves in the tree, and retired when it is removed. Version 1 intentionally has no intrinsic custom measurement, custom child tree, overlay/popover creation, arbitrary AccessKit subtree, raw native handle, worker-thread canvas, or global-hotkey API. Keep application model state in `AppLogic` and use this bounded state only for local runtime interaction that must not outlive the node.

### Pointer regions and in-surface drag

`Widget::pointer_region` opts a region into typed primary-pointer events without changing the behavior of ordinary widgets. It requires a stable manual `WidgetId`, a child for painting and layout, a `PointerRegionConfig`, and a Taffy `Style`. The region claims primary hits within its bounds **before** its child, so do not wrap an existing interactive control unless you intend to replace its pointer behavior. Callbacks return normal application messages handled by `AppLogic::update`.

```rust
use rutter::{DragBadge, DragPayload, DragPayloadKind, DragSource, DropTarget, PointerRegionConfig, Widget, WidgetId};
use rutter::skia_safe::Color;

let kind = DragPayloadKind::new(1);
let source = Widget::pointer_region(
    WidgetId::manual(100).unwrap(),
    Widget::Spacer { style: Default::default() },
    PointerRegionConfig::new(Msg::Pointer)
        .with_drag_source(DragSource {
            payload: DragPayload::new(kind, 42),
            on_drag: Msg::Drag,
        })
        .with_drag_badge(DragBadge::new(Color::from_rgb(255, 191, 0), Color::BLACK)),
    source_style,
);
let target = Widget::pointer_region(
    WidgetId::manual(101).unwrap(),
    Widget::Spacer { style: Default::default() },
    PointerRegionConfig::new(Msg::Pointer).with_drop_target(DropTarget {
        accepted_kind: kind,
        on_drag: Msg::Drag,
    }),
    target_style,
);
```

`PointerEvent` carries a logical surface-local position, modifier snapshot, and `Pressed`, `Moved`, `Released`, or `Cancelled` phase. Use `.with_pointer_capture()` to receive movement and release after the initial press even when the pointer leaves the region; declaring a drag source also captures automatically. Matching drop targets receive `Entered`, `Moved`, `Exited`, and `Dropped` drag events; source events include the matching target ID when available. Capture is cancelled on cursor exit, focus loss, a blocking overlay, source removal, or surface closure. Drag matching uses only the application-owned `DragPayloadKind` and opaque `u64` value: no OS clipboard, native drag, files, URLs, cross-surface transfer, or untrusted native handles are involved. A release without an eligible target reports `Dropped` with no target ID to the source only.

Target routing republishes and re-hits live geometry after update-producing phases,
including target `Exited`/`Entered`, source/target `Moved`, and pointer `Released`.
Each reconciliation permits at most 16 transition notifications plus a balancing
`Exited`; an oscillating target is then omitted for that reconciliation. Source
`Dropped` is terminal and its `target_id` identifies the eligible candidate before
that callback's update, not an atomic commit promise. If the update retires either
owner or moves the target away, the target does not receive `Dropped` and the
source does not receive another terminal event.

Hover membership and callbacks also refresh after every hover update, so a parent
can bring a child under a stationary pointer and the child enters in the same
refresh. To bound callback-driven oscillation, each refresh allows at most two
notifications per region and 64 overall. Deferred differences reconcile on the
next pointer movement, even at the same position. Both pointer-region families
preserve descendant wheel scrolling, context-menu targeting and popover hits;
their primary-hit behavior is still governed by the region configuration.

Pointer regions are transparent to AccessKit and do not acquire keyboard focus or accessibility actions by themselves. Supply a separate accessible keyboard path for every operation users can perform through the region. Open modal, dialog, context-menu, popover, select, dropdown, and search overlays block underlying region hits and cancel captures; pointer regions inside those overlays are not active while the overlay is open.

The optional `.with_drag_badge(...)` belongs to the source region's `PointerRegionConfig`; existing regions show no badge. `DragBadge::new(background, foreground)` draws a dot in transit and a plus over a matching target. Use `.with_icon(DragBadgeIcon::Move)` or `.with_icon(DragBadgeIcon::Copy)` for built-in shapes, `.with_text("Card")?` for a label, or `.with_image(&encoded_png)?` for an embedded raster image. Text is limited to 64 UTF-8 bytes, rejects controls, and is shown in a bounded pill (up to 120 logical pixels wide); longer labels are truncated with an ellipsis without splitting graphemes, including when the viewport is narrow. Encoded images are limited to 128 KiB and 128×128 pixels, then reduced to a retained 20×20 raster copy; invalid inputs return `DragBadgeError` with the original image error as its cause. Prepare decoded images outside `view` to avoid repeated decoding. Icon, text, and image badges retain a small plus indicator over matching targets. All badges are clipped, stay within the surface near edges, never participate in hit testing or AccessKit, and do not replace the native cursor.

Run `cargo run -- drag_drop` for four hardcoded cards and a text-entry tile in a responsive wrapping grid beneath a fixed drop zone: amber uses the default dot/plus badge, blue a move icon, emerald the readable `EmeraldLeaf` text badge, and coral a Yosemite Falls photograph. Each card has its own pointer region across the entire tile, including the `Widget::Image` photo. In the fifth tile, type text, double-click a word to highlight it, release, then press *inside the highlighted word* and drag directly onto the drop zone. No Select button or separate drag handle is required. The source snapshots exactly the highlighted substring (1–64 printable UTF-8 bytes), including UTF-8 characters; changing the draft later cannot change an active drag. `AppLogic::selected_text_drag` is opt-in by resolved input ID (the multi-window equivalent also receives `SurfaceId`): ordinary input clicks and selection stay unchanged, and passwords cannot be dragged. The image badge keeps only a 20×20 raster copy, while the visible photo retains a higher-resolution local asset. The grid wraps to one column on narrower windows and scrolls vertically when needed. The accessible **Place Amber/Blue/Emerald/Coral/Text** and **Clear** buttons stay fixed *outside* the scrollable grid; Place Text validates and uses the current trimmed draft for keyboard-only users. The drop zone remains above both, previews the dragged card's color, photo, or text on hover, and retains it after a valid drop or keyboard placement. Logical-pointer coordinates, cancellation status, and application-owned payload checks remain available. ScrollView pointer hits account for the painted scroll offset so each tile still receives its own hits after scrolling.

A single click inside a highlighted word clears the selection and places the caret at the original press position; the text drag begins only after the pointer moves at least five logical pixels. Double-click selects the full contiguous word, including mixed-case words such as `chatGPT`.

The bundled [`yosemite_falls.jpg`](examples/widgets/yosemite_falls.jpg) and [`yosemite_falls_badge.jpg`](examples/widgets/yosemite_falls_badge.jpg) are resized and JPEG-reencoded copies of the [Yosemite Falls and Merced River spring photo](https://www.nps.gov/common/uploads/structured_data/05383E91-AA28-2DDC-AB517507594F9FA6.jpg) credited **NPS Photo** on the [Yosemite National Park page](https://www.nps.gov/yose/index.htm). The original U.S. Government work is [public domain under the NPS ownership notice](https://www.nps.gov/aboutus/disclaimer.htm#ownership); no protection is claimed in original U.S. Government works. No image network request is needed at runtime.

### ScrollView navigation

Run `cargo run -- scroll` for 60 independently selectable buttons in a 300-logical-pixel viewport. Their intrinsic document height includes the real item gaps; no estimated or fixed content height is needed. A vertical `ScrollView` prevents its document from being stretched to the viewport height by row alignment or compressed by column flex shrinking. Explicit document heights and non-stretch alignment remain available.

Mouse-wheel input scrolls the viewport under the pointer. Pixel-wheel movement and scrollbar dragging are converted from physical to logical coordinates once; line-wheel input keeps its 40-logical-pixel step. Clicking an unoccupied scrollbar track centers the thumb on the requested destination, clamped to the document bounds, and can continue directly into a drag. Nested ScrollViews, virtual lists and virtual grids use live ancestor offsets and viewport clipping for track hits; a viewport's own scrollbar remains above its document.

After clicking or tabbing to a button inside a ScrollView, unconsumed **Up/Down** scroll by 40 logical pixels, **PageUp/PageDown** by 90% of the viewport, and **Home/End** reach the document boundaries. These keys belong to the nearest scroll ancestor of the focused control, even when the pointer is over another viewport. Application shortcuts, editors, menus and virtual-collection navigation retain priority. Portaled popup focus does not scroll the underlying page, and Tab/Shift+Tab still reveals controls through their own scroll ancestors. With no focused control, navigation uses the pointer-selected scroll viewport, including its empty gaps.

### Multi-window applications

`MultiWindowRunner` owns every native window, backend, AccessKit adapter, and input runtime. Applications use stable `SurfaceId` values and emit `SurfaceCommand` operations instead of creating Winit windows directly. Unknown events from failed backend probes are discarded before accessibility or rendering side effects. After the first surface commits, later windows reuse its backend type instead of repeating failed Vulkan/OpenGL probes on Wayland.

Run `cargo run -- multi_window` to open a centered **Open Second Window** button. The requested temporary inspector demonstrates position and size constraints, topmost level, deferred visibility, explicit redraw, focus events, and automatic closure after it gains and then loses focus.

```rust
use rutter::{
    CloseBehavior, MultiWindowAppLogic, MultiWindowRunner, SecondaryPointerContext,
    SurfaceCommand, SurfaceEvent, SurfaceId, SurfaceRequest, Widget, WindowConfig, WindowLevel,
};

const PANEL: SurfaceId = SurfaceId::new(1);
const POPUP: SurfaceId = SurfaceId::new(2);

// State is cloned into isolated per-window UI sessions after each update.
// Rc-backed fields can keep large shared models inexpensive to synchronize.
// State also stores `popup_open: bool` for the optional pointer popup below.
impl MultiWindowAppLogic for App {
    type State = State;
    type Message = Msg;

    fn new(_: &mut cosmic_text::FontSystem) -> State { State::default() }

    fn initial_surfaces() -> Vec<SurfaceRequest> {
        let panel = WindowConfig::default()
            .with_title("Panel")
            .with_position(160, 140)
            .with_min_inner_size(320, 200).expect("positive minimum size")
            .with_max_inner_size(900, 700).expect("maximum must exceed minimum")
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_close_on_focus_loss(true)
            .with_close_behavior(CloseBehavior::ExitApplication);
        vec![SurfaceRequest::new(PANEL, panel)]
    }

    fn view<'a>(state: &'a mut State, surface: SurfaceId) -> Widget<'a, Msg> {
        let _ = (state, surface);
        Widget::Spacer { style: Default::default() }
    }

    fn update(
        state: &mut State,
        source: SurfaceId,
        msg: Msg,
        _clipboard: &mut arboard::Clipboard,
    ) -> Vec<SurfaceCommand> {
        let _ = (state, source, msg);
        Vec::new()
    }

    fn surface_event(
        state: &mut State,
        surface: SurfaceId,
        event: SurfaceEvent,
    ) -> Vec<SurfaceCommand> {
        state.record_focus(surface, event);
        Vec::new()
    }

    fn surface_created(state: &mut State, surface: SurfaceId) {
        if surface == POPUP {
            state.popup_open = true;
        }
    }

    fn surface_closed(state: &mut State, surface: SurfaceId) {
        if surface == POPUP {
            state.popup_open = false;
        }
    }

    fn secondary_pointer_pressed_with_context(
        state: &mut State,
        source: SurfaceId,
        context: SecondaryPointerContext,
    ) -> Vec<SurfaceCommand> {
        if source != PANEL || state.popup_open {
            return Vec::new();
        }
        let Some(position) = context.desktop_position() else {
            return Vec::new(); // Use an in-surface overlay when absolute positioning is unavailable.
        };
        let popup = WindowConfig::default()
            .with_title("Pointer popup")
            .with_position(position.x(), position.y())
            .with_decorations(false)
            .with_inner_size(320, 240).expect("positive popup size")
            .with_close_on_focus_loss(true);
        vec![SurfaceCommand::Open(SurfaceRequest::new(POPUP, popup))]
    }
}

MultiWindowRunner::<App>::run();
```

Applications that load configuration or dependencies before entering the event loop can inject both state and a dynamically constructed surface registry. The fallible factory runs once before native event-loop creation and receives the same `FontSystem` later shared by every surface engine, so font-aware initialization does not create a detached text environment.

```rust
let initial_state = State::from_loaded_config(config);
let panel_surfaces = active_panels
    .into_iter()
    .map(|panel| SurfaceRequest::new(panel.id, panel.window))
    .collect();

MultiWindowRunner::<App>::run_with(
    move |font_system| {
        State::load_fonts(font_system)?;
        Ok::<_, ConfigError>(initial_state)
    },
    panel_surfaces,
);
```

If state construction is already complete and does not need the shared font database, use `MultiWindowRunner::<App>::run_with_state(initial_state, panel_surfaces)`.

Each committed surface has independent title, initial position, inner/minimum/maximum size, window level, visibility, decorations, resizability, transparency, close behavior, widget state, layout, graphics presentation, and accessibility routing. Sizes and positions use physical pixels; negative coordinates are valid for multi-monitor desktops. Position, visibility, and window level are platform hints and may be ignored, notably by Wayland compositors.

`SurfaceEvent::FocusChanged` reaches application logic after the matching native event is forwarded to AccessKit and the surface engine. `SurfaceCommand::SetVisible` changes native visibility and persists the desired value across suspension/resume. `SurfaceCommand::RequestRedraw` asks the compositor for an asynchronous frame without invalidating layout; redraw requests can be coalesced. Both commands reject unknown logical surface IDs, while redraw is a safe no-op for a registered surface during suspension.

### Application wakeups

`MultiWindowAppLogic::next_wakeup` and `MultiWindowAppLogic::wakeup` provide a bounded, event-loop-owned timer boundary for low-frequency model changes. Return a monotonic `Instant` for the next required update, and return ordinary commands from `wakeup` to redraw only the affected surfaces:

```rust
use std::time::Instant;
use rutter::{MultiWindowAppLogic, SurfaceCommand, SurfaceId};

impl MultiWindowAppLogic for PanelApp {
    // Existing State, Message, new, view, and update implementations remain unchanged.

    fn next_wakeup(state: &PanelState, _: Instant) -> Option<Instant> {
        state.next_clock_deadline
    }

    fn wakeup(state: &mut PanelState, now: Instant) -> Vec<SurfaceCommand> {
        state.refresh_clock(now);
        state.next_clock_deadline = state.next_minute_deadline(now);
        vec![SurfaceCommand::RequestRedraw(SurfaceId::PRIMARY)]
    }
}
```

The default `next_wakeup` returns `None`, so existing applications receive no timer, polling, or redraw behavior. Rutter evaluates the deadline after startup, native events, application updates, and each wakeup; it combines the earliest application deadline with existing framework schedules through Winit `ControlFlow::WaitUntil`. `wakeup` runs only on Rutter's owning event-loop thread and does not expose a Winit handle, `EventLoopProxy`, renderer, or graphics context.

Use an application-owned wall-clock or timezone source to calculate a desired boundary, then translate its duration into a monotonic deadline. If a deadline elapsed while suspended, Rutter runs one callback after resumption rather than replaying missed intervals. A callback that leaves a past deadline is not immediately re-run, preventing busy loops; return a future deadline or `None` instead. Commands emitted by `wakeup` use the same open, close, visibility, redraw, and surface-route validation as messages and surface events.

### Worker message ingress (multi-window)

For applications with platform watchers, use `MultiWindowRunner::try_run_with_state_and_message_ingress(state, surfaces, config, install)`. This opt-in startup path creates a private event-loop waker and a bounded, cloneable `MultiWindowMessageSender<A::Message>` before calling `install`, where the application can start its workers. Only this path requires `A::Message: Send + 'static`; existing multi-window startup and message types are unchanged. For example, a taskbar watcher can send an owned application-catalog snapshot or active-window snapshot to a panel's `SurfaceId`, then `MultiWindowAppLogic::update` can return `SurfaceCommand::RequestRedraw(surface)`.

Create limits with `MessageIngressConfig::try_new(capacity, maximum_messages_per_wakeup)`; both must be nonzero and at most `MAX_MESSAGE_INGRESS_CAPACITY` (4096). Capacity bounds the **number** of queued messages; applications must bound the size of their own payloads. `sender.try_send(surface, message)` never waits for queue space or a contended lock: it returns `Full { capacity }`, `Busy`, or `Closed` on failure, consuming the message. Workers should explicitly retry, coalesce replaceable snapshots, or reconcile on a later application wakeup. Messages are delivered FIFO on the owning event-loop thread with a per-wakeup budget; bursts coalesce native wakeups. Each delivered message takes the existing `update` + surface-command path, without calling application code under the queue lock. Messages for closed or unknown surfaces are discarded rather than delivered to retired UI state. An installation failure is returned as `MultiWindowRunError::Startup`, and outstanding sender clones return `Closed` when the runtime closes its ingress on drop. The Winit wake-only proxy cannot detect a closed event loop before its handler is dropped. Worker cancellation and joining remain the application's responsibility.

An in-surface context-menu target first reaches `AppLogic::context_menu_opening` (or `MultiWindowAppLogic::context_menu_opening`), which can return a typed selection message for `update` before the overlay opens. `ContextMenuTarget::id()` is the resolved menu ID; assign stable manual IDs when mapping a target to application-owned items. When a menu wraps a virtual list or grid, `ContextMenuTarget::virtual_item()` exposes `ContextMenuVirtualItem::List` or `ContextMenuVirtualItem::Grid` with the resolved collection ID and pressed index, including the collection's current scroll offset. Unclaimed right-button presses reach `secondary_pointer_pressed_with_context` only after open select, dropdown, context-menu, and popover overlays have had dismissal priority; visible modals and dialogs consume the press. `SecondaryPointerContext` contains logical client coordinates, the source scale factor, and optional physical desktop coordinates. Absolute coordinates are unavailable on Wayland, Android, iOS, and Web, where `desktop_position()` returns `None` and applications should retain an in-surface overlay fallback. The original `secondary_pointer_pressed` callback remains supported through the default compatibility bridge. Track a fixed popup surface's lifecycle—as in the example—to avoid opening a duplicate `SurfaceId`.

Temporary panels can use `WindowConfig::with_close_on_focus_loss(true)`. The runtime waits until that window has gained focus at least once before closing it on focus loss, which avoids treating an initial unfocused notification as dismissal. Closing a normal secondary surface removes only that surface; the event loop exits when no surfaces remain or when an `ExitApplication` close policy/`SurfaceCommand::Exit` requests it.

## Architecture

### Application Model

Applications implement `AppLogic`. The framework owns the native event loop and calls into application code through:

- `new` to initialize state.
- `view` to build the widget tree.
- `update` to process messages.
- `context_menu_opening` to emit a selection message for a right-clicked context-menu target, including virtual collection item metadata, before its overlay opens.
- `theme` for a static palette or `theme_for` for state-selected colors, spacing, typography, and shape values.

### Password input security

`Widget::TextInput` password mode masks rendering, blocks clipboard copy, omits values from accessibility, and zeroizes framework-managed temporary buffers where possible. It is not a secret-storage boundary: password callbacks still transfer a `String` to application code. Applications must avoid logging, cloning, or retaining those messages, use a dedicated zeroizing secret type after receipt, and disable core dumps where their deployment requires stronger memory-disclosure protection.

### Transparent top-level surfaces

Applications can opt into compositor transparency by returning `SurfaceConfig::transparent()` from `AppLogic::surface_config`. Opaque white presentation remains the default. Transparent mode requires premultiplied-alpha support from Vulkan or confirmed alpha support from OpenGL; the CPU/Softbuffer backend is rejected rather than silently presenting an opaque surface. Rounded `Widget::Container` values clip their normal child subtree, allowing a full-window rounded panel to retain transparent corner pixels. Window input regions remain rectangular.

### Layout System

Rutter uses Taffy as its layout engine. Widget trees are converted into a synchronized layout blueprint so keyed nodes can be reused where possible. This reduces avoidable layout-tree churn and keeps layout state tied to widget identity.

### Runtime State

Interactive widgets store runtime state in engine-managed maps keyed by resolved widget IDs. This includes text editor state, scroll offsets, slider drag state, select state, modal/dialog state, toast timers, context-menu state, popover geometry, and virtualized selection state.

### Input And Events

The runner translates winit events into framework actions:

- Mouse clicks, drag tracking, wheel scrolling, and right-click context menus.
- Keyboard focus traversal and activation.
- Text input, cursor movement, deletion, selection, paste, copy, cut, and submit behavior.
- Overlay dismissal for dialogs, modals, context menus, and popovers.

### Rendering Pipeline

Rendering is performed through a Skia `Canvas`. The engine selects the best available backend at startup, prepares a frame, draws the widget tree and overlays, then presents through the backend.

## Widgets

### Layout Widgets

- `Column`
- `Row`
- `Container`
- `Spacer`
- `Divider`
- `ScrollView`
- `Heading`
- `Table`
- `TableOfContents`

`Widget::table(model, style)` renders a semantic textual table with a sticky header and virtualized uniform-height rows. `TableModel` validates a non-empty accessible name, unique stable row and column keys, one cell per column, and at most one row-header column. Columns accept fixed widths or weighted flex widths plus logical start, center, and end alignment; overflowing content scrolls horizontally and vertically, including mirrored behavior for RTL locales.

Use `Widget::table_with_options` with `TableOptions` for a custom empty label and row metrics, controlled single or multiple row selection, and controlled sorting. Pointer and keyboard interaction supports keyed selection, Ctrl/Command toggles, Shift ranges, sortable headers, two-dimensional navigation, Home/End, Page Up/Page Down, Space, and Enter. AccessKit clients receive table/grid, row, header, cell, row-header, selection, sort-direction, active-descendant, and scroll metadata.

```rust
use rutter::{
    TableCell, TableColumn, TableColumnKey, TableColumnWidth, TableModel,
    TableOptions, TableRow, TableRowKey, TableSelection, Widget,
};
use taffy::prelude::Style;

let columns = vec![TableColumn::new(
    TableColumnKey::new(1),
    "Name",
    TableColumnWidth::flex(120.0, 1).unwrap(),
).with_row_header(true)];
let rows = vec![TableRow::new(
    TableRowKey::new(10),
    [TableCell::new("Ada")],
)];
let model = TableModel::new("People", columns, rows).unwrap();
let selected = [TableRowKey::new(10)];
let options = TableOptions::default().with_selection(TableSelection::multiple(
    &selected,
    std::convert::identity,
));
let table = Widget::table_with_options(model, options, Style::default());
```

Migration note for `0.33.0`: `Widget` now includes the `Table` variant. Because `Widget` is an exhaustive public enum, direct matches must add a `Table` arm.

Captured table callbacks use `TableSelectionWith::{none, single, multiple}` and
`TableSortingWith::new(current, on_sort)`, installed with
`TableOptions::selection_with(impl Into<TableSelectionWith<'a, Msg>>)` and
`sorting_with(impl Into<TableSortingWith<Msg>>)`. These policies share owned
`Send + Sync + 'static` captures through `ChangeCallback`; captures and messages
need not implement `Clone`. The selection policy also exposes `selected_rows`,
`message_for_plain_click`, `message_for_toggle` and `message_for_range`; sorting
exposes `current`, `next_sort` and `message_for_activation`. Selection follows the
supplied display-row order and stable keys; sorting remains application controlled.

The last builder call for each policy wins: `with_selection`/`with_sorting` drop
captured callbacks, and `selection_with`/`sorting_with` clear legacy policies.
Read either family through `effective_selection()`/`effective_sorting()`; the
original `selection()`/`sorting()` accessors report only the legacy policy
(`TableSelection::None`/`None` while captured). Legacy `TableSelection` and
`TableSorting` retain their public shapes, `Copy` and const constructors. This
table extension adds no `Widget` variants. Retained callback clones keep their
old context; application updates should validate captured identity/generation.
Because `TableOptions` can now own callback trait objects, it no longer
automatically satisfies `UnwindSafe` or `RefUnwindSafe`, even when configured
with legacy policies. Code crossing an unwind boundary must account for that
source-compatibility change rather than assuming captured application state is
unwind-safe.

`Widget::heading(level, content, style)` adds a semantic document heading. Wrap a document in `Widget::table_of_contents(title, child, style)` to generate a single-column inline navigation list from its visible headings. Heading indentation follows the discovered outline rather than absolute `H1`–`H6` values, so a document that starts at `H3` does not begin nested; deeper descendants share one readable visual child indent. Selecting a navigation link, pressing Enter or Space on its keyboard focus target, or activating its accessibility link scrolls the document smoothly to the matching heading.

Use `TableOfContentsOptions` with `Widget::table_of_contents_with_options` for multiple vertical columns or an optional controlled accordion. `with_accordion` starts expanded by default; `with_accordion_state` accepts the current controlled state. Navigation never receives a scrollbar. An absolute style height reserves the document viewport below the intrinsic navigation; percentage and flex sizing establish the table's minimum allocation while preserving a usable document viewport. If the resulting table exceeds its surface, place it in a scrollable parent.

```rust
use rutter::{HeadingLevel, TableOfContentsOptions, Widget};
use taffy::prelude::Style;

let document: Widget<'_, ()> = Widget::Column {
    children: vec![Widget::heading(HeadingLevel::H1, "Overview", Style::default())],
    style: Style::default(),
};
let options = TableOfContentsOptions::new(2).unwrap().with_accordion(());
let contents = Widget::table_of_contents_with_options(
    "On this page",
    document,
    Style::default(),
    options,
);
```

Migration note for `0.32.0`: `Widget::TableOfContents` now carries `options`; prefer the constructors instead of direct enum literals. `Widget` remains an exhaustive public enum, so direct matches must continue to handle `Heading` and `TableOfContents`.

### Input Widgets

- `TextInput`
- `TextArea`
- `SearchBar` (with optional integrated fuzzy/custom suggestions)
- `Checkbox`
- `Button`
- `ButtonContent`
- `Switch`
- `Radio`
- `Slider`
- `Counter`
- `Select`

An open `Select` keeps its trigger in normal layout and renders its options in a dedicated overlay pass. The popup therefore covers later content without moving siblings, opens on the side with more usable space, and constrains long option lists to a viewport-safe window that follows keyboard and mouse-wheel selection.

`Counter` is a controlled spin button rendered as `- value +`, with integer (`i64`) and floating-point (`f64`) configurations. It sends `on_change` only when decrement or increment produces a different bounded value. Holding an on-screen action starts repeating after a short delay and progressively accelerates until release, a range boundary, or a step that cannot change the representable value. With an automatic width, it measures its central value from its character count, including decimal points and signs, so the action buttons stay close as the number grows. Keyboard users can adjust it with `+`, `-`, Arrow keys, Home, End, Page Up, and Page Down; assistive technologies receive a `SpinButton` with increment, decrement, and numeric-range metadata.

Use the same `Widget::counter(value, min, max, step, on_change, style, label)` constructor for both numeric types, or `Widget::try_counter` for validated construction. The value, bounds, step, and callback must share one type:

- `i64`: callbacks remain `fn(i64) -> Msg`, with exact integer arithmetic even above `2^53`.
- `f64`: callbacks are `fn(f64) -> Msg`, without converting or truncating fractions.

All arguments must be finite, `min <= value <= max`, and `step > 0`. Bounds are inclusive, and the value need not align to a grid anchored at `min`. The same `validate_counter` function accepts either type and returns `CounterConfigError<N>` (`N` defaults to `i64` for existing integer error annotations).

```rust
use rutter::Widget;
use taffy::prelude::Style;

enum Msg { QuantityChanged(i64), AmountChanged(f64) }
let quantity = Widget::counter(
    1, 0, 10, 1, Msg::QuantityChanged, Style::default(), "Quantity",
);
let amount = Widget::try_counter(
    0.5, -10.0, 10.0, 0.125, Msg::AmountChanged, Style::default(), "Amount",
).expect("finite value and positive step within ordered bounds");
```

Floating-point mode uses standard IEEE-754 arithmetic and `f64::to_string()` for both drawing and intrinsic sizing. Decimal steps such as `0.1` can accumulate rounding error; this is not a fixed-decimal/money input, and it does not add text editing or localized decimal parsing. See `cargo run -- counter` for integer and fractional controls side by side.

There is only one public `Widget::Counter`, one `RutterContext::Counter`, and one Counter ID family. Published numeric-mode changes can keep the same ID; an active pointer hold is cancelled instead of being transferred to the other numeric mode. Migration for direct enum construction or field patterns: numeric fields and the typed callback now live in `config: CounterConfig::Integer(parameters)` or `CounterConfig::Float(parameters)`, where `parameters` is `CounterParameters<N, Msg>`. Prefer the shared constructors. `layout::CounterContext.value` now holds `CounterValue` (use `value.into()` for direct context construction). No additional widget/context variant or float-specific constructor is needed.

`Select` chooses one value. `DropdownMenu` instead exposes commands and optional checkbox/radio state; it does not represent a selected form value.

For per-instance identity or generation context, use `Widget::counter_with` /
`try_counter_with` (integer or float), `Widget::select_with` /
`try_select_with`, `Widget::text_input_with` / `controlled_text_input_with`,
`Widget::text_area_with`, or `Widget::slider_with` / `try_slider_with`.
Their closures accept the same changed value as the legacy
function pointers, but can own non-`Copy`, non-`Clone` captures satisfying
`Send + Sync + 'static`. Runtime-cache cloning shares the callback instead of
copying its capture. Native dispatch invokes it on the UI thread. Counter holds
re-read the current published callback after a view rebuild; disable, removal or
numeric-mode changes retire the active hold. Retained callback clones and
already-produced messages keep their original context, so validate source
identity, draft epoch and lifecycle generation in application updates. Text edits,
clipboard/history operations and IME commits use the current published input
callback. Slider drags refresh callbacks and live geometry after view changes,
including keyed virtual items, and retire on disable, removal, focus loss,
pointer exit or surface teardown. Controlled input echo preserves native editing
state; password suppression, field annotations and accessibility semantics are
shared with the legacy controls. Avoid
ownership cycles in captured services. `ChangeCallback::call` can also be invoked
directly; it does not enforce thread affinity. Legacy constructors and literals
continue to use allocation-free function-pointer callback storage.

The 0.49.0 extension applies the same ownership rules to
`Widget::checkbox_with(checked, on_change, label, style)`,
`switch_with(checked, on_change, style)`,
`radio_with(selected, on_select, label, style)` and
`tab_bar_with(tabs, active, on_change, style)`. Radio closures take no argument;
the other callbacks receive the new boolean or source tab index. Existing
function-pointer literals and `tab_bar` remain supported with the same native
identity, focus and layout.

For searchable controls, `Widget::search_bar_with` captures draft changes;
`search_bar_with_suggestions_with` additionally accepts a
`SearchSuggestionsWith` (or an existing `SearchSuggestions` through `Into`).
`SearchSuggestionsWith::new(items, matcher, max_results, on_select)` takes
`Option<ChangeCallback<usize, Msg>>`; `None` retains informational rows.
`combo_box::ComboBoxWith::new(items, on_select)` accepts an owned selection
closure and the same presentation builders as the legacy config. Pass it, or a
legacy `ComboBox` config, to `Widget::combo_box_with(id, query, on_change,
options, style)`. Selection callbacks receive the original source index, not the
ranked row. Items and query remain borrowed; only captured context must be owned.
The existing `SearchSuggestions` keeps its `Copy` and const-construction contracts;
the new captured configuration is cloneable, not `Copy`. Buttons, dismissal
actions and other APIs already taking a `Msg` can carry per-instance context
directly and do not need callback variants for that purpose.

Captured selection is also available through `Widget::virtual_list_with`,
`virtual_list_content_with`, `virtual_grid_with` and `virtual_grid_content_with`.
Their `*_with_selection_with` counterparts accept `VirtualSelectionWith` for
single or controlled multiple selection. Use `VirtualSelectionWith::single`
or `::multiple` to own the callback; the selected-index slice remains borrowed.
The original `VirtualSelection` remains `Copy` and const-constructible and can
be converted into the captured policy. Keyed interactive content uses
`interactive_virtual_list_content_with`, `interactive_virtual_grid_content_with`
and `interactive_carousel_view_with`; noninteractive carousel content uses
`carousel_view_with`. Selection callbacks receive source indices, and multiple
selection callbacks receive the proposed index vector. Published rebuilds refresh
pointer, keyboard and active drag callbacks; retained callback clones still
represent their original context.

For an explorer-style list or grid, pass
`VirtualSelectionWith::multiple_with_activation(selected, on_change, on_activate)`
to a `*_with_selection_with` constructor. `on_change` still receives the proposed
set; `on_activate` receives the current source index on a completed, unmodified
left double-click, Enter on the active item, or the collection's AccessKit
**Activate current item** action. Dragging, missing rows, and disabled content
do not activate. The application decides what activation does (open a file,
enter a folder, show details, etc.). Change the collection's widget ID when
replacing its dataset so a click cannot carry over to the next view.

Existing constructors, `VirtualSelection`, and `VirtualSelectionWith::Multiple`
keep their previous behavior. Exhaustive matches on `VirtualSelectionWith`
must add a `MultipleWithActivation` arm. The new policy applies to the
index-based list and grid constructors, not to keyed interactive collections.
Try `cargo run -- vlist` to see selection and activation reported separately.

**Version 0.49.0 collection source compatibility:** Exhaustive `Widget` matches must
handle `VirtualListWith`, `VirtualListContentWith`, `VirtualGridWith`,
`VirtualGridContentWith`, `InteractiveVirtualListContentWith`,
`InteractiveVirtualGridContentWith`, `CarouselViewWith` and
`InteractiveCarouselViewWith`. Legacy constructor signatures, enum literal fields
and `CarouselConfig` remain unchanged.

### Text editing keyboard navigation

`TextInput`, `TextArea`, `SearchBar` and `ComboBox` share these editor bindings:

| Keys | Behavior |
| --- | --- |
| Left / Right | Move by character using the editor's text direction. |
| Ctrl+Left / Ctrl+Right | Jump to the **start** of the previous / next Unicode word, rather than the end of the current word. |
| Ctrl+Shift+Left / Ctrl+Shift+Right | Make the same word jumps while keeping the initial selection anchor, including when reversing or crossing it. |
| Page Up / Page Down (`TextArea`) | Move by one editable viewport of complete wrapped visual rows (at least one row), scroll that viewport, and keep the caret visible. |
| Shift+Page Up / Shift+Page Down (`TextArea`) | Make the same page moves while retaining the selection anchor. |

Word navigation skips punctuation, repeated spaces and empty lines, keeps UTF-8
and combining sequences intact, and uses Unicode word segmentation (including
CJK). In RTL paragraphs, Left advances and Right goes backward in logical word
order, matching the editor's directional arrows. When no further word exists,
the caret stops at the document boundary. Password fields use the same navigation
without exposing text through clipboard or drag operations.

Page size comes from the current control body minus text padding, excluding label
and error rows; resizing and wrapping change the number of rows traversed. The
document remains unbounded and scrollable. Paging retains Cosmic-text's preferred
vertical glyph column across short lines (not a new pixel-exact horizontal-position
algorithm), clamps at the first/last row, and reaches the document boundary on a
further page press. Closed single-line editors consume page keys without moving
the caret/selection or scrolling the parent. Open suggestion popups retain their
existing page-navigation priority.

Navigation alone does not call `on_change` or add undo history. Disabled fields
do not receive editing keys. Application shortcuts retain priority: return
`ShortcutOutcome::Ignored` to allow these bindings. Existing Home/End,
Ctrl+Home/End, Up/Down and Ctrl+Up/Down bindings and platform modifier handling
remain in place; these new word bindings explicitly use **Ctrl**, including on
macOS, and do not reinterpret Command. IME committed-text handling is unchanged;
Rutter does not retain a separate preedit composition.

### Controlled Text Inputs

`Widget::controlled_text_input(value, on_change, on_submit, style, label, placeholder, state, error_msg, is_password)` presents application-owned text. Feed `on_change` messages back into the model. Initial values are visible before focus, and external replacements synchronize even while disabled. Equal-text echoes preserve caret, selection and undo/redo history; a different accepted model value clears selection and stale history and resets the viewport without sending another callback. The engine retains committed IME text, not a separate preedit composition.

Application `input_limits` still apply. Rejected model values leave the last accepted editor text intact and report only the widget ID and limit error to stderr, never the value. Framework-owned model copies are zeroized on drop and redacted from runtime diagnostics; application-owned strings and callback messages remain the application's responsibility, including in password mode.

`Widget::text_input` keeps its existing uncontrolled behavior and signature. **Source migration:** direct `Widget::TextInput` literals must now specify `model_value: None`, or `Some(value)` to opt into controlled text. Prefer constructors when possible.

### Color Picker

`Widget::color_picker` composes a saturation/value plane, hue and alpha strips, color preview, format selector and controlled channel editors. The preview composites over the uniform theme surface when alpha is greater than zero and shows a checkerboard only at exactly zero alpha. The alpha adjustment strip keeps its checkerboard throughout the gradient. It supports **RGB, HEX, HSL, HSV and CMYK**, inline or inside an ordinary `Widget::popover`. `Widget::color_swatch` also exposes the preview separately. Run **`cargo run -- color_picker`** or see [`examples/widgets/color_picker_demo.rs`](examples/widgets/color_picker_demo.rs) for a complete application with inline/popup pickers, synchronized presets, live HEX and a theme selector.

Enable the embedded SVG copy button through `callbacks.with_copy_button(Msg::CopyColor)`. It sits to the right of the color editors, has a keyboard-accessible “Copy color as HEX” label, and leaves numeric fields free to wrap. Handle the message in application `update` by calling `clipboard.set_text(state.picker.color().to_hex())` and reporting its result. Copy the canonical last valid `#RRGGBBAA`, including alpha, rather than an incomplete draft; copying does not change drafts, format or popup state. The example enables this on both pickers and reports success/failure. Existing callback constructors and the eleven-ID range remain unchanged; without the builder, the original editor layout is retained.

For responsive popover hosting, percentage popup widths resolve against the popover host, not the viewport. Reserve the intended popup width in the host even when the anchor button is smaller: the example caps the host/popup at 384px, keeps the trigger at 160px, and provides a 360px picker inside 12px padding. Its scroll document retains intrinsic height rather than being stretched into the viewport.

Store a `ColorPickerState` and translate the typed callbacks into `ColorPickerEvent` messages. Always publish state changes, including when `update` returns `Ok(false)` or `Err`: the boolean reports **color changes only**, while representation, retained hue, drafts and validation feedback can change independently. Invalid/incomplete drafts remain editable without replacing the last valid color.

```rust
use rutter::{ColorPickerCallbacks, ColorPickerEvent, ColorPickerIds, ColorPickerState, PickerColor, Widget};
use taffy::prelude::{Dimension, Size, Style};

let mut state = ColorPickerState::new(PickerColor::from_rgb8(103, 80, 164));
// In application update: match state.update(event) and display any ColorError.
state.update(ColorPickerEvent::Alpha(0.5)).expect("normalized alpha");
let callbacks = ColorPickerCallbacks::new(
    |(saturation, value)| ColorPickerEvent::SaturationValue { saturation, value },
    ColorPickerEvent::Hue,
    ColorPickerEvent::Alpha,
    ColorPickerEvent::Format,
    ColorPickerEvent::Hex,
    [
        |text| ColorPickerEvent::Channel { index: 0, text },
        |text| ColorPickerEvent::Channel { index: 1, text },
        |text| ColorPickerEvent::Channel { index: 2, text },
        |text| ColorPickerEvent::Channel { index: 3, text },
        |text| ColorPickerEvent::Channel { index: 4, text },
    ],
);
let picker = Widget::color_picker(
    &state,
    ColorPickerIds::new(100).expect("reserve 100..=110; use a different range per instance"),
    callbacks,
    Style { size: Size { width: Dimension::length(360.0), height: Dimension::auto() }, ..Style::default() },
);
```

- RGB editors use `0..=255`; hue uses `0..=360` degrees; saturation, lightness, value, CMYK and alpha editors use percentages. Plane/alpha callback values and conversion API components are normalized `0..=1`. Nonfinite and out-of-range values are rejected.
- HEX accepts optional `#` and 3/4/6/8 ASCII digits, with **alpha last**. `PickerColor::from_hex` defaults missing alpha to opaque; editing RGB-only HEX in the picker preserves existing alpha. `to_hex()` exports uppercase `#RRGGBBAA`.
- The canonical color is unpremultiplied encoded sRGB in `f32`; gestures/conversions do not quantize through bytes. Floating conversions are approximate (typically compare unit components within `1e-6`, allowing more for hue); byte/HEX export rounds to eight bits. Hue survives gray/black, HSV saturation survives black, and active HSL/CMYK components retain degenerate-color intent. Switching representations derives the new representation from the color, not rounded draft text.
- CMYK is a mathematical encoded-sRGB conversion, **not** ICC/profile-aware printing, ink-limit handling or a soft proof. No eyedropper, palette persistence or desktop color sampling is provided.
- Keep the eleven reserved manual IDs stable across edits/formats. Numeric editors wrap at narrower widths. Arrow keys adjust S/V on the plane and hue/alpha on strips; Shift uses larger steps, Page Up/Down adjust by ten percent, and Home/End select endpoints (S on the plane). AccessKit nodes describe values and expose increment/decrement; the plane's assistive actions adjust V, with text channels available for other components. `.enabled(false)` blocks interaction while maintaining the controlled display.

### Editable ComboBox

`Widget::combo_box(id, query, on_change, options, style)` is a controlled editable
picker. Configure it with `rutter::combo_box::ComboBox`; the borrowed source is
`&[&str]`, and the selection callback receives the **original source index**.

```rust
use rutter::Widget;
use rutter::taffy::Style;
use rutter::combo_box::ComboBox;

#[derive(Clone)]
enum Msg { Draft(String), Pick(usize) }
let places = ["Lisboa", "São Paulo", "東京"];
let options = ComboBox::new(&places, Msg::Pick)
    .with_label("Destination")
    .with_placeholder("Type or browse")
    .with_selected_index(Some(1))
    .with_visible_rows(6).expect("positive row count");
let field: Widget<'_, Msg> = Widget::combo_box(
    62, "São Paulo", Msg::Draft, options, Style::default(),
);
```

Echo draft changes into `query`. To commit, store the callback index and replace
the query with the canonical source label; pass the stored index through
`with_selected_index`. Unmatched drafts are allowed. Blur, Tab and Shift+Tab
never commit; Escape dismisses while retaining draft and editor focus. The
right-hand square dropdown button toggles browsing, and an empty query exposes the
whole source. Closed Up/Down opens at the last/first match; Enter commits only
the active option. Home/End/Left/Right and modified shortcuts remain editor
operations. Typing filters with the shared search matcher. `with_visible_rows`
caps only the popup window: arrows, page keys and the popup wheel can reach
every match, including tail options.

Use `with_state(InputState::Error)` and `with_error(...)` for validation, and
`.enabled(false)` on the widget for disabled behavior. Labels/errors reserve
annotation rows and preserve full accessible text. AccessKit exposes an editable
ComboBox controlling a ListBox; its active descendant and application-owned
committed selection are independent. Source order should remain stable while
assistive-technology actions may be queued.

The button stays physically right in both LTR and RTL layouts and shares the
editor's focus (no extra Tab stop). Its centered square is 32 logical pixels in
a 44px body, inset 4px; shorter bodies reduce the square to fit. Text painting,
scrolling and pointer coordinates reserve that button without shifting the
editor origin. The chevron points up only while the collected popup is exposed,
and down after dismissal, selection, blur or a clipped-out anchor.

Labels, errors, placeholders and popup rows use retained Skia paragraph shaping,
system font fallback and bounded single-line ellipsis. Install system fonts
covering your content (for example CJK and Arabic); Rutter does not bundle fonts
or guarantee coverage for every script. Editable values retain the cosmic-text
editor pipeline.

Run **`cargo run -- combo_box`** or see
[`examples/widgets/combo_box_demo.rs`](examples/widgets/combo_box_demo.rs) for
filtering, canonical selection, clear/reset, disabled and localized fields.

Existing `Select` and `SearchBar` constructors and behaviors are unchanged.
Downstream exhaustive matches on `Widget` must handle the new `ComboBox` variant.

### Search Suggestions

`SearchBar` gains an integrated suggestions popup when built through `Widget::search_bar_with_suggestions`. The popup opens while the field is focused and its text is non-empty, ranks a borrowed `&[&str]` item slice every frame, and closes on Escape until the text changes again. Keyboard users navigate with Arrow keys, Home, End, Page Up, and Page Down; Enter selects the highlighted row (falling back to the normal submit when nothing is highlighted), mouse clicks route to the original item index, and the wheel scrolls the row window. An empty result set renders an explicit no-matches label that consumes pointer input without activating a row or leaking clicks to covered widgets. Assistive technologies receive an editable combobox, list autocomplete metadata, a controlled listbox, active-option selection, and Focus/Expand/Collapse/Click actions.

Two matching modes share one ranked contract — `None` for a non-match, otherwise a deterministic score:

- `SearchMatcher::Fuzzy`: case- and accent-insensitive subsequence ranking (Portuguese diacritics fold onto their ASCII base) with bonuses for exact substrings, item starts, word boundaries, and consecutive runs.
- `SearchMatcher::Custom(fn(&str, &str) -> Option<u32>)`: fully pluggable scoring owned by the application.

The engine also exports the matcher standalone so lists outside the widget can reuse it: `SearchMatcher::score`, `filter_ranked(items, query, matcher, max_results)` returns `SearchMatch { index, score }` values ordered best-first, and `SearchSuggestions::new` validates `max_results >= 1` up front. Source positions are callback indices and accessibility identities; keep their order stable while a visible popup may have queued assistive-technology actions.

```rust
use rutter::{SearchMatcher, Widget};
use rutter::search::SearchSuggestions;

enum Msg { Query(String), Picked(usize) }

let movies = ["Matrix", "O Senhor dos Anéis"];
let suggestions = SearchSuggestions::new(
    &movies,
    SearchMatcher::Fuzzy,
    6,
    Some(Msg::Picked),
)
.unwrap();
let bar: Widget<'_, Msg> = Widget::search_bar_with_suggestions(
    Msg::Query,
    None,
    None,
    None,
    "Buscar...",
    suggestions,
    taffy::prelude::Style::default(),
);
```

See `examples/widgets/search_bar_demo.rs` or run `cargo run -- search_bar` for side-by-side fuzzy and custom-mode fields with Portuguese labels.

Migration note for `0.27.0`: `Widget::search_bar(...)` keeps its existing signature. Code that constructs the public `Widget::SearchBar` variant directly must add `suggestions: None` or provide a validated suggestion configuration.

### Display Widgets

- `Text`
- `RichText`
- `Badge`
- `Avatar`
- `AvatarGroup`
- `Image`
- `ProgressBar`
- `Spinner`
- `Clock`

`RichText` replaces `StrongText` with one accessible text leaf containing inherited span styles for weight, italic slant, underline, size, and color. Skia Paragraph provides matching shaping, wrapping, RTL layout, measurement, and painting.
See [`docs/RICH_TEXT_MIGRATION.md`](docs/RICH_TEXT_MIGRATION.md) for the 0.19 migration from `StrongText` and exhaustive `Widget`/`RutterContext` matches.

```rust
let content = RichText::from_spans([
    RichTextSpan::new("Rutter ").bold(),
    RichTextSpan::new("rich text").italic().underline(),
]);
let widget: Widget<'_, ()> = Widget::rich_text(content, Style::default());
```

### Badge

`Widget::badge(Badge, Style)` is a native, intrinsically measured leaf for compact
labels, categories and status. `Badge::new` requires a nonblank visible label
(after the renderer's text-control normalization); icon-only badges are not
supported. It is passive by default. `on_press(message)` makes it a button;
`on_follow(message)` makes it a link whose navigation is handled by the application.

```rust
use rutter::{Badge, BadgeAdornment, BadgeVariant, Widget, WidgetId};
use rutter::skia_safe::Color;
use taffy::prelude::Style;

let status: Widget<'_, ()> = Widget::badge(
    Badge::new("Synchronizing")?
        .with_variant(BadgeVariant::Primary)
        .with_end(BadgeAdornment::Spinner),
    Style::default(),
);
let action = Widget::badge(
    Badge::new("Release details")?
        .with_colors(Color::from_rgb(255, 235, 180), Color::from_rgb(65, 40, 0))
        .with_border(Color::from_rgb(140, 90, 0), 1.0)?
        .with_radius(12.0)?
        .with_accessible_label("Open release details")?
        .on_follow(7_u8),
    Style::default(),
).with_widget_id(WidgetId::manual(42)?)?.enabled(true);
# Ok::<(), Box<dyn std::error::Error>>(())
```

- **Appearance:** `Primary`, `Secondary` (default), `Success`, `Danger` and
  `Outline` resolve against the current theme at paint time. Success/danger use
  semantic tinted backgrounds with the theme's surface foreground. This set
  matches existing theme tokens; a warning palette can be supplied with
  `with_colors(background, foreground)`. Both colors are customized together.
  Optional borders and radii are independently configurable; widths/radii must
  be finite and in `0..=1024`, then are clamped to the allocation when painted.
  No theme fields or font-weight configuration are added.
- **Adornments and RTL:** `with_start` / `with_end` accept `BadgeAdornment::None`,
  `Svg(&[u8])` or `Spinner`, independently. Logical slots swap in RTL; artwork
  is not reflected. SVGs retain their original colors and use the existing
  bounded SVG validator/raster cache. Malformed or excessive SVGs paint nothing
  while keeping the slot. Spinner strokes use the badge foreground, with one
   retained animation phase for both slots; removing the slots/widget retires
   the animation state. Visible keyed items initialize animation on their first
   publication, including passive badges inside `ButtonContent`. Disabled
   collection ancestors suppress interaction without resetting spinner phases.
   Font resources are retained per surface, not per badge.
- **Text and geometry:** the same 12px shaped single-line paragraph helpers
  measure and paint with locale/Taffy direction and fallback fonts. Newlines
  are flattened; bounded text ellipsizes/clips inside the content box. Default
  Taffy padding is `spacing::SM` horizontally and `spacing::XS` vertically;
  a supplied nonzero padding replaces that inset rather than adding to it.
  An all-zero padding selects the compact default. Slot/text gaps are
  `spacing::XS`; 12px artwork and typography are dimensions, not spacing tokens.
  Interactive badges default to a **painted 32×32px minimum allocation**, not
  invisible hit slop. Application `Style` constraints/minima can override it.
- **Interaction and identity:** passive badges have no focus or action. Buttons
  accept Enter/Space; links accept Enter only. Both support pointer and accessible
  Click, use current published messages, and participate in scroll-to-focus and
  scoped keyed interactive collections. `.enabled(false)` uses theme disabled
  alpha and removes actions/focus. `with_id`, `try_with_id` and `with_widget_id`
  assign actual native leaf IDs, including for passive badges.
- **Accessibility and composition:** exactly one Label, Button or Link node,
  with the full label or `with_accessible_label` override even when ellipsized.
  Decorations do not become nodes. A spinner sets busy on this node, creates no
  implicit live region, and does **not** automatically disable the action.
  There are no arbitrary interactive children. Compose passive badges inside
  `ButtonContent` or other containers; the enclosing button owns activation and
  its accessible name.

Run `cargo run -- badge` or `cargo run -- badge_rtl` for the responsive, scrollable
demo in `examples/widgets/badge_demo.rs`: theme variants, paired custom colors,
all adornment combinations, actionable/link state updates, disabled controls,
constrained mixed-script labels and a passive badge inside a button.

**Source compatibility:** the new public `Widget::Badge` and
`RutterContext::Badge` variants require downstream exhaustive matches to add an
arm. Existing identity tags are unchanged; Badge appends a new tag. No new
`WidgetState` variant, dependencies, lockfile changes or data migration are needed.

### Tabs

`Widget::tab_bar` and `Widget::tab_bar_with` render horizontal line tabs.
Use `Widget::tab_bar_configured` to add decorative SVG icons, disable specific
items, choose a vertical strip, or use the rounded `Pill` selection style.
Selection is controlled by the app, which also owns the panel content.

```rust
use rutter::{TabBarOptions, TabItem, TabOrientation, TabVariant, Widget};
use taffy::prelude::*;

let items = [TabItem::new("Overview"), TabItem::new("Billing").disabled(true)];
let tabs: Widget<'_, usize> = Widget::tab_bar_configured(
    &items,
    0,
    |index| index,
    TabBarOptions { orientation: TabOrientation::Vertical, variant: TabVariant::Pill },
    Style { size: Size::from_lengths(176.0, 120.0), ..Style::default() },
);
```

- Wheel over an overflowing strip to reveal more tabs without changing
  selection. Horizontal strips also accept horizontal trackpad input. At a
  scroll boundary, the containing scroll view can take over.
- Tab moves focus without changing selection. Arrow keys move and select,
  skipping disabled items; use Left/Right in a horizontal strip, Up/Down in
  a vertical strip, and Home/End to reach the first/last enabled item.
- In RTL, horizontal tabs, Left/Right navigation and icon placement are
  mirrored, while vertical tabs remain top-to-bottom. Callbacks and
  accessibility IDs still use the original indices. Long labels may
  ellipsize visually but keep their full accessible names.

Run `cargo run -- tabs` or `cargo run -- tabs_rtl` to try both directions.
Existing tab constructors are unchanged. Exhaustive matches on `Widget`
must account for the new `Widget::TabBarConfigured` variant.

### File tree

`Widget::file_tree` renders an app-owned hierarchy; it never reads the
filesystem. Give it a bounded height, stable nonzero `FileTreeKey`s, and a
`FileTreeModel::try_new(items)` snapshot. Each child names its parent by key;
input order sets the order among siblings. Cache the snapshot and clone it into
`view`; rebuild it when hierarchy, order, expansion or availability changes.
Pass the app's selection with `FileTreeOptions::with_selected`.

The callback emits `Select`, `SetExpanded`, or `Open`. The app decides which
requests to honor and passes back the resulting state. Tab enters or leaves
the tree as one stop. Up/Down and Home/End move row focus without changing
selection; Space selects. Right expands or enters a folder, and Left collapses
or moves to its parent (mirrored in RTL). Enter or double-click opens a file
or toggles a folder. Scroll with the wheel or drag the vertical scrollbar.
Long names can be truncated visually; AccessKit keeps their full names.

`DisabledItem` blocks only that row, including its disclosure, while already
visible enabled children remain reachable. `DisabledSubtree` also blocks
descendants. Call `.enabled(false)` to disable the whole widget. None of these
rewrites the app's selection or expansion.

Try the in-memory demo with `cargo run -- file_tree` or
`cargo run -- file_tree_rtl`. This first stage supports single selection and
navigation; editing, multi-selection and transfers are planned separately.
Exhaustive matches on `Widget` must handle `Widget::FileTree`. Consumers that
match on the low-level `WidgetState` or `HitResult` enums must also handle their
new file-tree variants.

### Toast notifications

`Widget::toast_with` adds an optional description, decorative SVG icon, and
button to a notification. Pass the button's label, message, and disabled state
through `ToastContent::action_props` (`ToastActionProps`):

```rust
use rutter::{ToastActionProps, ToastContent, ToastOptions, Widget};
use rutter::widget::ToastKind;

let event_created = Widget::toast_with(
    true,
    ToastContent {
        title: "Event created",
        description: Some("Sunday, December 3 at 9:00 AM"),
        icon: None, // Optional: Some(include_bytes!("calendar.svg"))
        action_props: Some(ToastActionProps::new("Undo", "undo-event")),
    },
    ToastKind::Success,
    ToastOptions::default(),
    None,
);
```

For asynchronous operations, start `toast::promise(future)?` in the app's update
handler, store the returned `ToastPromise`, then render
`Widget::toast_promise(&task, messages, options, on_dismiss)` at a stable ID.
`ToastPromiseContent` provides distinct loading, success, and error content.
Loading is persistent; the timeout starts after an `Ok` or `Err`. Closing the
toast does not cancel the task, and completion does not reopen a closed toast.
`toast::promise` runs a runtime-independent future on a native worker thread.
For a future that requires an existing executor, use `toast::track(future)` and
drive the returned future there; it preserves the original result.

The action sends its own message and closes the toast. The separate
`on_dismiss` message is for the close button and timeout. The controls mirror
in RTL while `ToastOptions::position` still names a physical corner. Toasts
with controls are hidden while a modal or another focus-trapping overlay is
open; their tasks and timers keep running. Compact text may ellipsize visually
but remains available in full to assistive technology. Try
`cargo run -- modal_toast` for Undo and both promise outcomes.

`Widget::toast` and the original `Widget::Toast` fields are unchanged. Both now
render a compact card with a built-in status icon selected by `ToastKind` and a
close button. Manual closure sends `on_dismiss` if provided and keeps the toast
closed until the app sets `visible` to `false` or removes the widget. While a
focus-trapping overlay is open, the compact card remains visible without its
close button. Use `Widget::toast_with` for a custom SVG. Exhaustive matches on
`Widget` need to handle the separate `Widget::ToastWith` variant.

### Keyboard Keycaps (Kbd)

Use `Widget::kbd(label, style)` for one keycap and `Widget::kbd_group(labels,
style)` for a chord. Pass labels in logical order; the widget does not parse
strings into individual keys, detect the keyboard layout or register a shortcut.
Use [`AppLogic::shortcut`](#surface-local-keyboard-shortcuts) to bind an
application action.

```rust
use rutter::{Kbd, Widget};
use taffy::prelude::Style;

let escape: Widget<'_, ()> = Widget::kbd("Esc", Style::default());
let save: Widget<'_, ()> = Widget::kbd_group(&["Ctrl", "S"], Style::default());
let help: Widget<'_, ()> = Widget::tooltip_with_kbd(
    Widget::Button {
        text: "Help",
        on_press: (),
        style: Style::default(),
        color: None,
        variant: Default::default(),
    },
    "Show keyboard help",
    Kbd::Key("F1"),
    Style::default(),
);
```

- **Layout and accessibility:** keycaps wrap between labels and ellipsize
  individually if needed. Each wrapped row follows the local layout direction,
  including `DirectionProvider` overrides. The accessible label retains the full
  logical order (`Ctrl + S`), with no focus stop or action of its own.
- **Buttons:** put a key or chord beside the visible label in
  `Widget::button_content`. The outer button retains its name, focus and action;
  the keycaps contribute to its accessible description.
- **Inside a text field:** use `Widget::TextInputWithKbd` with the same fields
  as `Widget::TextInput` plus `keys: Kbd::Group(&["Ctrl", "Enter"])`. The
  hint sits at the logical end inside the field border and has no separate
  focus stop. When there is too little room, the visual hint is hidden to
  preserve the editor; the field's accessible description still includes it.
  For a separate sibling instead, use `Widget::input_group_addon` in a
  `Widget::Row`. The sibling does not automatically describe the field.
- **Tooltips:** `Widget::tooltip_with_kbd` accepts `Kbd::Key` or `Kbd::Group`.
  It opens on hover, Tab navigation, or an accessibility focus action on the
  enabled child. Clicking away dismisses the hint without changing how the
  child retains focus. The hint adds to the child's accessible description
  without changing its name. The popup takes no input, stays inside the active
  clip and is hidden if it cannot fit above or below its anchor. Use a directly
  focusable control as the anchor for keyboard discovery. Existing
  `Widget::Tooltip` behavior is unchanged.

Run `cargo run -- kbd` or `cargo run -- kbd_rtl` to try the visual hints and
the demo's Ctrl+S, Ctrl+Enter and F1 bindings.

**Source compatibility:** downstream exhaustive matches on `Widget` or
`RutterContext` must handle `Widget::Kbd`, `Widget::TooltipWithKbd`,
`Widget::TextInputWithKbd` and `RutterContext::Kbd` as applicable. No
dependencies or data migrations are required.

### Avatar and Avatar Group

Use `Avatar::with_size(AvatarSize)` to change the portrait diameter. The presets
are `Small` (24), `Medium` (32), `Large` (48, default), `ExtraLarge` (64), and
`Hero` (96), in logical pixels. For a custom size, use `with_diameter` with a
finite value from 24 through 512. Taffy's `Style::size` sets the box, not the
portrait diameter: the circle remains centered and can shrink to fit the box.

```rust
use rutter::{Avatar, AvatarSize, DropdownMenuEntry as Entry, Widget};
use taffy::Style;

let size = AvatarSize::Medium; // Keep this in app state to resize at runtime.
let profile = Avatar::new("Ana Silva")?.with_initials("AS")?.with_size(size);
let portrait: Widget<'_, u8> = Widget::avatar(profile.clone(), Style::default());
let user_menu = Widget::avatar_menu(
    profile,
    vec![Entry::item("View profile", 1_u8)],
    Style::default(),
).with_id(42);
# Ok::<(), rutter::AvatarError>(())
```

- **Images and fallback:** `with_image` and `with_alternate_image` take borrowed
  encoded raster bytes supplied by the application; there is no file or network
  access. Images use a circular center-cover crop. PNG, JPEG, and WebP are
  supported; SVG is not. Each source is subject to the shared raster limits
  (32 MiB encoded, 8192 px per axis, and a 64 MiB decoded pixel budget). A missing
  or invalid source advances from primary to alternate, then to explicit initials
  (one or two nonblank graphemes, shaped with host fonts), then to a silhouette.
- **Metadata:** `with_status(color, label)` adds a dot at logical bottom-end;
  `with_notifications(count, label)` adds a badge at logical top-end. Zero
  hides the badge; values above 99 paint `99+` but retain the full count in the
  accessible label. The caller supplies the name and localized status and
  notification labels.
- **Groups:** `Widget::avatar_group` takes an `AvatarGroup::new(label, members)`
  with nonzero, unique `AvatarMember` keys. The group's `with_size` or
  `with_diameter` sets a common size for portraits and the optional counter.
  Members wrap in logical order, with `spacing::SM` between them. Only
  `with_visible_limit` omits members; `with_counter(false)` hides the `+N`
  without changing that limit. `N` counts omitted supplied members, not a
  separate total. Visible members have stable accessibility IDs based on their
  keys, and the group label retains the omitted names.
- **Interaction:** `Widget::avatar` and groups are passive, with no Tab stops.
  `Widget::avatar_menu` is one dropdown trigger; Enter, Space, or ArrowDown
  opens it, and it follows the regular dropdown popup policy, including native
  surfaces where eligible. Its pointer area and popup anchor follow the
  portrait bounds. Keep the same ID when changing size. Group members do not
  expose individual actions.

Run `cargo run -- avatar` or `cargo run -- avatar_rtl` and use **Avatar size**
under **User actions** to resize the trigger without changing its menu entries.

**Source compatibility:** exhaustive matches on `Widget` and `RutterContext`
need arms for the new `Widget::Avatar`, `Widget::AvatarGroup` and
`RutterContext::Avatar` variants. No new `WidgetState` variant is required.

### Composite Widgets

- `Accordion`
- `TabBar`
- `Modal`
- `Dialog`
- `Drawer`
- `Toast`
- `ContextMenu`
- `DropdownMenu`
- `Popover`
- `Calendar`
- `DatePicker`
- `TimePicker`
- `ColorPicker` (composed; no additional `Widget` enum variant)
- `CarouselView`
- `VirtualList`
- `VirtualListContent`
- `VirtualGrid`
- `VirtualGridContent`

`VirtualListContent` and `VirtualGridContent` keep row and cell virtualization while allowing each visible item to render arbitrary widget content, including images, icons, and composed layouts.

`interactive_virtual_list_content`, `interactive_virtual_grid_content`, and `interactive_carousel_view` opt into child interaction. Build their item source with `KeyedVirtualItems::try_new`: every `VirtualItemKey` is non-zero and the constructor returns `KeyedVirtualItemsError::DuplicateKey` with both indices when a collection reuses a key. Keys scope automatic and manual descendant IDs, so focus, input state, callbacks, and AccessKit node IDs stay with the item through reordering. Only visible items plus the existing overscan register runtime state and accessibility descendants; scrolling an item out of that range retires its retained state and focus.

```rust
use rutter::{ButtonVariant, KeyedVirtualItems, VirtualItemKey, Widget};
use taffy::prelude::Style;

let keys = [VirtualItemKey::new(41)?, VirtualItemKey::new(84)?];
let rows = |index| Some(Widget::Button {
    text: if index == 0 { "Launch" } else { "Favorite" },
    on_press: Msg::ItemAction(index),
    style: Style::default(),
    color: None,
    variant: ButtonVariant::Primary,
});
let items = KeyedVirtualItems::try_new(&keys, &rows)?;
let list = Widget::interactive_virtual_list_content(40.0, items, Msg::SelectRow, list_style);
```

Interactive descendants win a pointer hit inside their bounds. A press on unused row or cell space still calls the collection `on_select`. Tab reaches the collection and then currently visible descendants without trapping traversal; standard Tab movement leaves the collection after the final visible descendant. Accessibility exposes those descendants with their scoped stable IDs and routes Click, Focus, Increment, and Decrement through the same runner cache used by pointer and keyboard input.

#### Grid section headers

```rust
use rutter::{GridSection, GridSections, KeyedVirtualItems, VirtualItemKey, Widget};
use taffy::prelude::{Size, Style};

let keys: Vec<_> = (1..=8).map(|n| VirtualItemKey::new(n).unwrap()).collect();
let sections = [
    GridSection { key: keys[0], first_index: 0, label: "Folders" },
    GridSection { key: keys[1], first_index: 3, label: "Files" },
];
let build = |index| Some(Widget::Text {
    content: format!("Entry {index}"), size: 14.0, color: None, style: Style::default(),
});
let metadata = GridSections::try_new(&sections, keys.len(), Default::default()).unwrap();
let items = KeyedVirtualItems::try_new(&keys, &build).unwrap()
    .with_grid_sections(metadata).unwrap();
let grid = Widget::interactive_virtual_grid_content(3, 72.0, items, |index| index,
    Style { size: Size::from_lengths(320.0, 180.0), ..Style::default() }).with_id(70);
```

Keyed interactive grids support optional labeled sections through
`KeyedVirtualItems::with_grid_sections`. Each nonempty section starts a new row,
even when the preceding section's final row is incomplete. Headers occupy real
scrolling space across the grid's content width, excluding the scrollbar.

The same metadata works with `interactive_virtual_grid_content_with` for owned,
capturing callbacks. Section keys are unique nonzero `VirtualItemKey`s in a
separate header-ID namespace; they may equal item keys. Boundaries must start at
zero, strictly increase, and remain below the source length. Omit groups with no
items when filtering and rebuild the metadata for the new length. An empty
section slice gives the exact flat layout. Item/descendant IDs do not depend on
section membership; callbacks and context-menu metadata retain source indices.

`GridSectionMetrics::default()` uses a 32px header, 8px header/content gap and
24px between sections. Heights must be finite and at least 24px; gaps must be
finite and nonnegative. With nonempty sections, `item_height` is clamped to a
minimum **20px row pitch** (12px usable body plus the native 8px grid gutter);
smaller requested heights therefore also use 20px for scrolling and hit testing.
Empty section metadata preserves the flat grid's original row pitch.
Labels ellipsize to one line and expose their full text as AccessKit level-2
headings. Accessible heading bounds follow the visible portion inside the grid,
window and containing scroll/virtual-item viewports; fully clipped headings are
omitted. Headers and gutters never select files.
Up/Down traverse section rows at the current column (clamped for ragged rows),
Page Up/Down includes header distances, and Home/End reveals the first/last file.
Scroll offsets and stale selection are clamped after filtering or reflow.

Keyed grids keep single selection by default. Opt into controlled multiselection
on the item source, including when section metadata is empty or omitted:

```rust
let items = KeyedVirtualItems::try_new(&keys, &build).unwrap()
    .with_grid_sections(metadata).unwrap()
    .with_selection(VirtualSelection::multiple(&state.selected_files, Msg::FilesSelected));
```

Import `VirtualSelection` from `rutter`. The policy replaces the widget's
`on_select` callback, so each selection change dispatches only once. The selected
indices are source indices, not keys: remap them in application state when
reordering or filtering. Shift-click/keyboard selection follows source order;
pointer dragging follows visual rows/columns across ragged section boundaries,
skipping headers, gaps and nonexistent cells. Ctrl/Command adds/toggles,
Ctrl/Command+Arrow moves only the active cell, Space selects it,
Ctrl/Command+Space toggles it, and Ctrl/Command+A selects every item.
Up/Down, Page Up/Down, Home/End and reveal use the same section geometry as paint
and hit testing. Embedded controls retain their own pointer and keyboard actions;
click the surrounding cell body to select the item. Accessible multiselect grids
expose selected visible cells and the visible active descendant separately from
nonselectable section headings. New cell bounds and their in-card descendants
follow live ancestor scroll offsets and clips without requiring layout to be
recomputed. Fully clipped cells are omitted; floating popup content retains its
window-space geometry. Disabled cell wrappers match their descendants and are
not exposed as the active descendant.

For captured multiple-selection callbacks,
`with_selection_with(&state.selected_files, &state.on_files_changed)` borrows the
controlled slice and a stored `ChangeCallback<Vec<usize>, Msg>` independently,
so a widget returned from `AppLogic::view` does not borrow a local policy.
Runtime callbacks retain its owned captures, while `KeyedVirtualItems` remains
`Copy`. Captured single selection uses the existing grid `_with` constructor.
Top-level `Widget::Disabled` items are skipped by navigation and excluded from
selection gestures, including ranges, rectangles and Select All. Configured
disabled selections remain visible until a selection gesture emits a corrected
set; reconciliation and active-only movement do not silently rewrite them.
Eligibility checks inspect only navigation/proposed-selection candidates, with
a complete source traversal permitted for Select All. Lists and carousels
ignore these grid-only selection and section descriptors.
Headers are non-sticky, non-collapsible and have
no custom interaction. Run `cargo run -- vgrid` to see the file-explorer example
(ID 71) alongside the original multiselection grid (ID 70).

`VirtualSelection` configures either single selection or controlled multiselection for virtual collections through `virtual_list_with_selection`, `virtual_list_content_with_selection`, `virtual_grid_with_selection`, and `virtual_grid_content_with_selection`. Use `VirtualSelection::multiple(&state.selected, Msg::SelectionChanged)` for file-manager-style selection: a plain click replaces the set, Shift selects a range, and Ctrl (or Command on macOS) toggles an item. Dragging selects a contiguous list range or a rectangular grid region; Ctrl/Command-drag adds that region to the selection. The multiselection callback receives a sorted, unique `Vec<usize>`; store it in application state and supply it again on the next view. Arrow keys replace or extend the selection with Shift, Ctrl/Command+Arrow moves the active item without changing selection, Ctrl/Command+Space toggles the active item, and Ctrl/Command+A selects all items.

```rust
use rutter::{VirtualSelection, Widget};
use taffy::prelude::Style;

enum Msg {
    SelectionChanged(Vec<usize>),
}

let selected = [0, 2];
let names = |index| Some(format!("File {index}"));
let files = Widget::virtual_list_with_selection(
    32.0,
    100,
    &names,
    VirtualSelection::multiple(&selected, Msg::SelectionChanged),
    Style::default(),
);
```

### Breadcrumb

`Widget::breadcrumb` is a built-in, responsive navigation landmark. A
`BreadcrumbModel` validates nonzero unique level keys and exactly one terminal
current page. Ancestors dispatch application messages; intermediate groups reuse
the full `DropdownMenuEntry` command/submenu API and native popup routing.

```rust
use rutter::{BreadcrumbItem as Item, BreadcrumbModel, BreadcrumbOptions,
    BreadcrumbSeparator, DropdownMenuEntry, Widget};
use taffy::prelude::Style;

let path = BreadcrumbModel::new(vec![
    Item::link(1, "Home", 1_u8),
    Item::group(2, "Projects", vec![
        DropdownMenuEntry::item("Design system", 2),
        DropdownMenuEntry::item("Documentation", 3),
    ]),
    Item::current(3, "Breadcrumb"),
]).unwrap();
let options = BreadcrumbOptions::default()
    .with_separator(BreadcrumbSeparator::Text { text: "/", rtl_text: None })
    .with_labels("Location", "More ancestors");
let breadcrumb = Widget::breadcrumb(path, options, Style::default()).with_id(930);
```

The default separator is a chevron. RTL follows `AppLogic::locale()`, mirrors the
path and default chevron, and shapes labels with the same paragraph metrics used
for layout. Text separators can supply separate RTL text. `with_font_size`
validates an explicit logical-pixel size (14 by default), independent of theme
font changes. Separators are decorative and omitted from accessibility.

Collapse uses the **actual allocated content-box width**, including constraints
from a narrow parent inside a wider window. The root and current page remain
visible, nearby ancestors are retained first, and a keyed overflow trigger opens
the hidden contiguous range. Hidden groups remain submenus. Long endpoint labels
ellipsize while preserving their full accessible names. When even the minimum
remaining targets cannot fit horizontally, they stack and report their full
intrinsic height; allow automatic height or place the document in a scroll view.
Explicitly bounded heights constrain painting as with other controls. Targets
fully clipped by that local allocation are omitted from focus, activation and
accessibility; ancestor scrolling can still reveal offscreen targets.

Tab/Shift+Tab traverses only visible enabled ancestors and triggers in logical
path order. Enter activates links; dropdown triggers also accept Space. Menu
arrows, Home/End, typeahead and Escape use
the shared dropdown behavior, including RTL submenu direction and scroll reveal.
AccessKit exposes `Navigation`, ancestor `Link` nodes, a non-interactive current
page with `aria-current=page`, and menu buttons with expanded/controls metadata.
Disabled paths preserve their names and reject input. Rebuild the model after a
navigation message to publish the new path; keys identify levels, not positions.
Changing collapsed membership closes stale open menus, while message-only updates
use the latest application message. Responsive focus stays within the same path,
moving to its overflow or a nearby visible ancestor when necessary. Keyed virtual
lists, grids and carousels use their live item allocations and window-space popup
anchors rather than the outer window width.

Run `cargo run -- breadcrumb` or `cargo run -- breadcrumb_rtl` for controlled,
custom-separator, grouped, locally constrained and disabled demonstrations.

**Source compatibility:** `Widget::Breadcrumb` and `RutterContext::Breadcrumb`
are new public enum variants; downstream exhaustive matches must include them.

### Menubar

`Widget::menubar` creates one horizontal application-menu system, with a single
roving Tab stop. `MenubarModel::new` requires at least one top-level menu, validates
unique nonzero top-level keys and nonblank labels, and recursively validates
explicit entry keys. Individual menus may be empty.
`MenubarMenu::enabled(false)` keeps an unavailable trigger visible and skips it
during horizontal keyboard navigation.

```rust
use rutter::{DropdownMenuEntry as Entry, MenubarMenu, MenubarModel,
    MenubarOptions, MenubarRadioGroup, MenubarRadioItem, Widget};

let checked = true; // Read these controlled values from application state.
let density = 1;
let mut view_entries = vec![Entry::checkbox("Show grid", checked, 10_u8)];
view_entries.extend(MenubarRadioGroup::new(7, "Density", density, vec![
    MenubarRadioItem::new(1, "Comfortable", 11),
    MenubarRadioItem::new(2, "Compact", 12),
    MenubarRadioItem::disabled(3, "Touch"),
]).unwrap().into_entries());
let model = MenubarModel::new(vec![
    MenubarMenu::new(1, "File", vec![
        Entry::item("Save", 1).with_shortcut("Ctrl+S"),
        Entry::submenu("Export", vec![Entry::submenu("Image", vec![
            Entry::item("PNG", 2), Entry::item("SVG", 3),
        ])]),
    ]),
    MenubarMenu::new(2, "View", view_entries),
]).unwrap();
let bar = Widget::menubar(model,
    MenubarOptions::default().with_label("Editor commands"),
    Default::default()).with_id(940);
```

- **Controlled items:** the checkbox-item equivalent (`MenubarCheckboxItem`) is
  `DropdownMenuEntry::checkbox`; update application state when its message arrives
  and rebuild the model. `MenubarRadioGroup` accepts one selected member key and
  `MenubarRadioItem`s, enforcing exactly one selection, including disabled selected
  members. `into_entries()` preserves the group's identity and accessible label.
  Keep its returned entries contiguous: inserting a command, separator or another
  group between members is rejected with `MenubarError::InvalidRadioGroup`.
  Separate groups in the same level need distinct group keys; nested levels may
  reuse a group key independently. Entirely clipped groups are omitted from the
  accessible popup and restore the same identity when scrolled into view. Changing a message
  uses the latest publication; paint-only portal copies never retain actions.
- **Nested composition:** `DropdownMenuEntry::submenu(label, entries)` combines
  the `MenubarSub`, `MenubarSubTrigger` and `MenubarSubContent` roles in one owned,
  recursive Rust value. Submenus may nest to multiple levels. Commands, separators,
  disabled items and the existing checkbox/radio constructors are shared with
  DropdownMenu. Repeated identical commands should have distinct `.with_key(...)`
  identities.
- **Icons:** `.with_svg_icon(svg_bytes)` adds a decorative 16px SVG using the
  existing image cache. Selection marks have a separate column; icons, labels,
  shortcut hints and submenu arrows mirror in RTL. `.with_shortcut(...)` is a
  display hint; applications register the actual shortcut. Existing entry struct
  literals remain valid.
- **Text:** popup labels and shortcut hints use shaped paragraphs with font fallback
  and mixed-script bidi handling. Commands align inline-start and shortcut hints
  inline-end without changing text direction. Narrow columns ellipsize within
  their bounds, retaining full accessible labels. As with rich text, the system
  must provide fonts covering the requested scripts; Rutter does not bundle fonts.
- **Keyboard:** Tab/Shift+Tab enters or exits the entire bar. Left/Right moves
  visually, mirrored by the application locale; Home/End selects the logical
  first/last enabled trigger. Enter, Space or Down opens at the first item; Up
  opens at the last. An open submenu consumes its inline-forward arrow before
  switching top-level menus; inline-backward collapses a nested level. Remaining
  horizontal arrows switch top-level menus. Escape collapses one submenu, then
  closes the root and restores its trigger. Disabled popup entries retain the
  shared menu's focusable-but-inactive policy.
- **Pointer:** clicking toggles the active trigger or switches to its sibling.
  Hover switches siblings only while a menu is open. Outside dismissal consumes
  the click. Overflow adds visible previous/next inline scroll buttons. Clicking
  them moves one trigger-viewport width without changing the active menu or opening
  a popup. Scrolling an open trigger completely out of view dismisses its popup,
  restoring its roving trigger focus without undoing the scroll. Popup bodies
  retain pointer priority; scroll-button clicks consume the event, including at
  disabled endpoints. Passive popup-row hover preserves the pointer-selected
  horizontal offset; explicit keyboard/accessibility navigation still reveals
  the trigger. Popup row scrolling and nested navigation use the shared engine.
- **Responsive layout:** measured natural-width triggers stay in one bounded
  horizontal viewport. Only overflowing bars reserve two compact 24px inline
  controls (mirrored in RTL), leaving a 32px trigger viewport even at 80px.
  The retained offset is bounded; all menus remain pointer-reachable, including
  labels longer than the viewport. Keyboard focus reveals its selected trigger,
  and model reorder/removal/disable reconciles selection and reveal in the same
  publication. Scroll buttons expose accessible button click actions without
  extra document Tab stops; trigger paint, hit regions and anchors exclude their
  safe areas. Closed bars do not intercept wheel scrolling from their container.
  Triggers are not wrapped or squeezed into tiny targets.
  Text beyond that viewport is deliberately clipped, with complete accessible
  names. Each bar uses its own content-box width and padding. Fixed zero-size
  allocations remove invisible targets; ancestor scrolling remains revealable.
- **Accessibility and virtualization:** AccessKit exposes a horizontal `MenuBar`,
  `MenuItem` triggers with expanded/controls metadata, check/radio item states and
  labeled radio groups. Keyed list, grid and carousel cells use scoped stable IDs,
  item-local geometry and shared renderer resources. Popup anchors follow live
  ancestor offsets; removed or disabled items reject stale accessibility actions.
  Scrolling the whole bar out of view closes its popup and clears popup-row focus,
  even without relayout; restoring visibility does not reopen it. Overflow actions
  respect the same foreground modal/dialog/popover scope as menu triggers, so
  stale background control IDs cannot scroll a covered bar.
  `rutter::menubar::menu_id(owner, key)` resolves a top-level trigger ID.

**Popup design:** Menubar menus intentionally use the shared **in-surface
overlay** portal, bounded by their containing window. They do not request native
popup surfaces: sibling switching belongs to one parent input/focus session.
This is an explicit widget policy, independent of native-popup availability.
Standalone DropdownMenu and Breadcrumb menus keep their existing native routing.

Run `cargo run -- menubar` or `cargo run -- menubar_rtl` for controlled checkbox
and density choices, SVG icons, two nested submenu levels, disabled states,
theme switching and a locally constrained bar. Source:
`examples/widgets/menubar_demo.rs`.

**Source compatibility:** exhaustive matches must account for the new
`Widget::Menubar`, `RutterContext::Menubar`, `WidgetState::Menubar` and
`DropdownMenuEntry::Decorated` variants, plus `HitResult::MenubarScroll` for
consumers matching public hit-test results. Decoration delegates semantic kind,
identity, activation and submenu paths to its enclosed entry; it adds no menu
navigation level. No dependency, stored-data migration or version change is
required by this unreleased feature.

### Drawer

`Widget::drawer(label, open, options, child, on_event)` adds a panel over an
existing view without taking up space in normal layout. Place it after the
other children of a sized `Row` or `Column`, outside the main page's
`ScrollView`. Give it a stable ID across open and closed views. Configure the
panel's extent as a fraction of that host; place overflowing panel content in
its own `ScrollView`.

```rust
use rutter::{DrawerEvent, DrawerOptions, DrawerSide, DrawerSnapPoints, Widget};

fn panel<'a>(open: bool, snap: usize, content: Widget<'a, DrawerEvent>)
    -> Widget<'a, DrawerEvent>
{
    Widget::drawer(
        "Filters",
        open,
        DrawerOptions {
            side: DrawerSide::Bottom,
            floating: true,
            snap_points: Some(DrawerSnapPoints::new(&[0.35, 0.65, 0.9], snap).unwrap()),
            ..DrawerOptions::default()
        },
        content,
        |event| event,
    ).with_id(960)
}
```

| Mode | Backdrop input and scrolling | Keyboard focus |
| --- | --- | --- |
| `modal: true` (default) | Backdrop is dimmed and blocked within the host | Trapped inside |
| `modal: false, trap_focus: false` | Background stays interactive | Not trapped |
| `modal: false, trap_focus: true` | Background stays interactive | Trapped inside |

- **Edges and nesting:** `Top`, `Right`, `Bottom` and `Left` are physical edges,
  even in RTL. Widget content follows the app's direction. A nested drawer can
  be placed after the controls inside the parent's panel; it is bounded by its
  own immediate host. Escape gives open menus priority and then requests
  dismissal of the frontmost drawer.
- **Floating panel:** Set `floating: true` for rounded corners and a responsive
  gap around the panel. The gap is 2.5% of the host dimension on each axis.
  The opening-axis extent (including a vertical snap height) is still a
  fraction of the full host and is capped at 95% to leave room for both gaps.
  The gap behaves like the rest of the backdrop: modal drawers block it, and
  outside dismissal still follows `dismiss_on_pointer`.
- **Dismissal:** Set `dismiss_on_pointer: false` to prevent outside-press
  dismissal without disabling Escape or swipe. On a non-modal drawer, a mouse
  press outside the panel can activate the background control before requesting
  dismissal. The application handles `DrawerEvent::Dismiss(reason)` by updating
  `open`; the widget never changes application state itself.
- **Swipe and snap points:** The handle follows mouse and touch drags along
  the opening axis. An outward drag can dismiss the panel. Top and bottom
  drawers accept strictly increasing height fractions in `(0, 1]`; handle
  gestures request `DrawerEvent::SnapTo(index)` on release. Update the active
  index in app state. Programmatic open/close and snap settlement are not
  animated. Provide explicit close and resize controls for users who do not
  use swipe gestures.

Run `cargo run -- drawer` or `cargo run -- drawer_rtl` to try all three modes,
four edges, and a nested drawer. The main side panels occupy 30% of the host
width. Use **Floating panel** to compare inset and edge-aligned placement, and
**Smaller** and **Larger** to change the vertical snap point without a gesture.

**Source compatibility:** Downstream exhaustive matches on `Widget` and
`render::hit_test::HitResult` must handle the new Drawer variants.

### DropdownMenu

`Widget::dropdown_menu` creates an engine-owned menu button. Entries are recursively owned and support commands, disabled commands, separators, checkboxes, radio items, and nested submenus. Root menus prefer the block-end side of the trigger, submenus prefer inline-end, and both flip or clamp against the viewport. Long menu levels scroll independently with the mouse wheel.

```rust
use rutter::{DropdownMenuEntry, Widget};

let menu = Widget::dropdown_menu(
    "Project actions",
    vec![
        DropdownMenuEntry::item("Open", Msg::Open),
        DropdownMenuEntry::checkbox("Show grid", state.show_grid, Msg::ToggleGrid),
        DropdownMenuEntry::separator(),
        DropdownMenuEntry::submenu(
            "Export",
            vec![
                DropdownMenuEntry::item("JSON", Msg::ExportJson),
                DropdownMenuEntry::disabled_item("PDF (not installed)"),
            ],
        ),
    ],
    trigger_style,
);
```

Sibling entries with the same kind, label, and enabled state must use distinct stable keys, such as `DropdownMenuEntry::item("Open", message).with_key(7)`. This lets the runtime reject stale actions safely when otherwise identical commands reorder.

Enter, Space, Arrow Down, and Arrow Up open the menu. Arrow keys, Home, End, and typeahead move focus; the locale-aware inline arrow opens submenus and the opposite arrow returns to the parent. Escape and item activation close the menu and restore trigger focus, while Tab closes it and continues normal traversal. Disabled entries remain focusable for announcement but cannot activate.

AccessKit exposes the trigger as a button with `HasPopup::Menu`, each surface as `Menu`, and command/check/radio descendants through the matching menu-item roles. Focus, click, expand, and collapse requests from assistive technology are routed through the same runtime transitions used by pointer and keyboard input. See `examples/widgets/dropdown_menu_demo.rs` or run `cargo run -- dropdown_menu`.

### CarouselView

`Widget::carousel_view` presents a finite, horizontally scrollable collection whose item builder runs only for the visible range plus one overscan item. `CarouselConfig::uncontained` gives every item a fixed extent, clamped to the viewport width for oversized cards. `CarouselConfig::weighted` accepts positive relative weights such as `[1, 6, 1]`; while scrolling, adjacent items interpolate between those extents so each item can occupy the largest slot.

Wheel input is routed to a main-tree scrollable under the cursor, including native horizontal trackpad deltas and carousels inside vertically scrolled content. Clicking an item focuses and selects it; Left/Right follow the locale's layout direction, while Home and End select the collection boundaries. Optional item snapping advances by one logical item boundary per scroll input.

```rust
let config = CarouselConfig::weighted([1, 6, 1])?
    .with_item_snapping(true)
    .with_accessibility_label("Featured projects");
let carousel = Widget::carousel_view(
    2_000,
    |index| Some(project_card(index)),
    Msg::SelectProject,
    config,
    carousel_style,
);
```

`Widget::carousel_view` preserves the visual-only security contract: nested controls render but selection belongs to the carousel. Use `Widget::interactive_carousel_view` with `KeyedVirtualItems` when cards need nested controls. The current release is horizontal and finite, and intentionally defers touch dragging, infinite looping, vertical layouts, public controllers, overlay-aware wheel routing, parent-scroll bubbling, and custom scroll physics.

AccessKit exposes the carousel as a labeled horizontal collection with its total item count and orientation. Keyed interactive cards additionally expose their visible descendants, while visual-only carousel items remain inaccessible leaves. See `examples/widgets/carousel_demo.rs` or run `cargo run -- carousel` for weighted and uncontained layouts.

### Calendar and Date Picker

`Widget::calendar` provides a six-week monthly grid with single-date selection and separate month/year navigation. `Widget::date_picker` reuses the same calendar inside an anchored `Popover`. Both are controlled widgets: the application stores the selected `CalendarDate`, visible `CalendarMonth`, and date-picker open state.

Dates use Rutter's validated proleptic Gregorian values, independent of a time zone. English labels are used by default; `CalendarConfig`, `CalendarLabels`, and `WeekStart` provide explicit localization and first-weekday configuration. Adjacent-month cells remain selectable, so applications should update the visible month from `date.calendar_month()` after selection.

Only `CalendarDate::today()` gets a persistent outline and a tinted fill. Selection is independent: it fills other dates and uses a bold number when today itself is selected. Keyboard focus retains its own outline. The local date is evaluated when the calendar is composed.

Choose a popup size that fits the application's minimum supported viewport. Popover placement is clamped to the window, but oversized popup content is clipped rather than reflowed.

The date picker's `accessibility_label` should include its controlled value, as demonstrated by the example; its anchor also exposes expanded/collapsed state. The composed calendar exposes its month heading, navigation controls, and individual day buttons to AccessKit. Grid-specific arrow navigation and a semantic selected-state announcement remain future accessibility work; keyboard users traverse the controls through the existing focus order.

```rust
let config = CalendarConfig::new(CalendarLabels::PORTUGUESE, WeekStart::Monday);
let calendar = Widget::calendar_with_config(
    state.visible_month,
    state.selected_date,
    Msg::SelectDate,
    Msg::NavigateMonth,
    config,
    calendar_style,
);
```

See `examples/widgets/calendar_demo.rs` or run `cargo run -- calendar` for standalone and popover usage.

### Clock and Time Picker

`Widget::clock` renders the current instant in a `TimeZone` and redraws at each second boundary. `TimeZone::iana` accepts a named IANA zone with daylight-saving rules, while `TimeZone::fixed_offset` creates a fixed offset east of UTC. `ClockFormat` selects 12- or 24-hour notation and whether seconds or the zone name are visible. The clock is exposed as dynamic text to AccessKit.

For a world clock, `ClockFormat::with_local_date` appends a localized weekday and local date, and `with_utc_offset(true)` appends the offset at that instant (for example, `UTC+05:45`). The native popup example searches a bundled IANA city and country catalog and formats the world-clock rows once per minute, separately from its ticking UTC header.

`Widget::time_picker` composes an anchored `Popover`, bounded `Counter` fields, and a `Select` for IANA timezone choices. It is controlled: keep `open`, `TimeOfDay`, and the selected zone index in application state. Hour, minute, and second callbacks remain separate so an application can choose its own carry and wrapping behavior. `TimePickerConfig::new` validates every zone name and returns a descriptive error instead of accepting an invalid identifier.

```rust
use rutter::{ClockConfig, ClockFormat, TimeOfDay, TimePickerConfig, TimeZone, Widget};
use taffy::prelude::Style;

#[derive(Clone)]
enum Msg { Toggle, Close, Hour(i64), Minute(i64), Second(i64), Zone(usize) }

const ZONES: &[&str] = &["UTC", "America/Sao_Paulo"];
let selected_time = TimeOfDay::new(9, 30, 0)?;
let picker_config = TimePickerConfig::new(
    ZONES, 0, Msg::Toggle, Msg::Close, Msg::Hour, Msg::Minute,
    Msg::Second, Msg::Zone, "Event time",
)?;
let clock: Widget<'_, Msg> = Widget::clock_with_config(
    TimeZone::UTC,
    ClockConfig::new(ClockFormat::twelve_hour(), 28.0)?,
    Style::default(),
    "Current UTC time",
);
let picker = Widget::time_picker(
    false, selected_time, picker_config, Style::default(), Style::default(),
);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Resolve a scheduled wall-clock value with `TimeOfDay::resolve(CalendarDate, TimeZone)` and handle `LocalTimeResolution::{Single, Ambiguous, Nonexistent}` explicitly. This prevents daylight-saving gaps and repeated local times from being silently converted to a different instant. See `examples/widgets/time_demo.rs` or run `cargo run -- time` for a live clock and Portuguese picker labels.

## Rendering Backends

Rutter tries to initialize rendering backends in this order:

1. Vulkan through `ash` and `ash-window`.
2. OpenGL through `glutin` and `glutin-winit`.
3. CPU rendering through `softbuffer`.

This keeps the application usable in environments where a high-performance GPU backend is not available.

## Performance Notes

Rutter includes several optimizations intended for responsive desktop UIs:

- Layout tree synchronization instead of unconditional full rebuilds.
- Runtime callback caches for common input paths.
- Text shaping cache for repeated text rendering.
- Virtualized list and grid widgets for large item counts.
- Fixed and weighted carousel layouts that materialize the visible range plus one overscan item.
- GPU-first rendering with CPU fallback.

Further performance work is expected as the framework matures.

## Repository Layout

```text
src/
  accessibility/          AccessKit tree construction and action routing
  widgets/calendar/       Gregorian date types and composed calendar widgets
  widgets/carousel/       Carousel configuration, geometry, and runtime state
  widgets/time/           Timezone-aware clock values and time-picker controls
  widgets/search/         Search suggestion matching engine and popup config
  app.rs                  AppLogic trait and application contract
  engine/                 Runtime engine, runner, GPU backends, widget state
  input/                  Limits, editable state, history, and normalization
  layout.rs               Taffy layout tree construction and synchronization
  multi_window/           Multi-surface lifecycle and window configuration
  render/                 Skia rendering, hit testing, text pipeline
  theme.rs                Theme values and visual defaults
  widget/                 Core widget definitions, IDs, and tree validation
examples/
  apps/                   Complete applications and native integration fixtures
    dynamic_island/       Native island host, focus policy, and tests
    dynamic_island_probe/ Native integration probe
    native_popup_clock/   Native clock/calendar application and layout tests
  widgets/                Widget-focused demo modules used by the demo runner
tests/                    Integration tests and future black-box test suites
```

## Documentation

Official documentation is under construction.

Until the documentation site is available, use:

- This README for project orientation.
- `examples/widgets` for practical widget examples.
- The public exports in `src/lib.rs` for the current API surface.
- Tests as behavior references for layout, input, rendering, and widget state.

## Contributing / Feedback

Feedback, issue reports, experiments, and focused pull requests are welcome.

Good contributions should:

- Keep changes scoped and explain the technical impact.
- Preserve existing demos and tests.
- Add or update tests when behavior changes.
- Avoid unrelated formatting or refactors.
- Mention platform-specific rendering behavior when relevant.

The project is still moving quickly, so larger API changes should be discussed before implementation.

## Roadmap

Near-term priorities:

- Improve official documentation and examples.
- Stabilize the public widget API.
- Expand accessibility behavior.
- Expand locale-aware examples and text rendering coverage.
- Harden Vulkan/OpenGL backend behavior across more systems.
- Improve test coverage for overlays, keyboard navigation, and complex layouts.

## License

Rutter is licensed under either of:

- MIT License, see `LICENSE_MIT`.
- Apache License 2.0, see `LICENSE_APACHE_2.0`.

You may choose either license when using, modifying, or distributing the project.

### Table-of-contents example source

The static English article in `examples/widgets/table_of_contents_demo.rs` is
an original, shortened factual summary informed by Wikipedia contributors,
[“Solar System”](https://en.wikipedia.org/wiki/Solar_System). It was reorganized
and summarized for the scrolling demonstration; no Wikipedia prose or media is
reproduced. The example displays this attribution in its document footer and
requires no network access. Wikipedia's source text is available under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), as verified in the
article footer. This source notice does not change Rutter's code license; the
new summary uses original wording under the project's existing license.

## Credits

Built by https://github.com/DeltaForksLabs.
