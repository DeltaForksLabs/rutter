# 70.1 — Full File Tree Implementation Plan

Status: the initial model, viewport, navigation, and disabled states are
included in 0.58.0 and validated on Linux. The editing, batch commands,
and transfers below remain planned.

## Scope and ownership

The planned `FileTree` is a file explorer, not a filesystem service. Rutter owns
rendering, focus, gestures, editing, and accessible actions. The app supplies
the hierarchy and controlled selection/expansion state, receives typed operation
requests, and publishes results. A provider can read from memory, disk, or a remote
source. Load folders on demand and support refreshes after external changes;
filesystem watching, cross-application drag-and-drop, and system file clipboard
integration are not requirements of the widget itself.

Use stable application-owned keys independent of names, paths, and row positions.
Preserve keys on rename and move, and assign new keys on copy. Validate duplicate
keys, invalid parents, and cycles at the model boundary. A folder's children can
be unloaded, loading, loaded, or failed; after a failure the app can offer retry.

## Commands and editing

| Command | Intended behavior |
| --- | --- |
| Select and open | Single and multiple selection, modifier-based toggle and visible-range selection. Open a file with Enter or double-click. Keep the focused row separate from the selected set. |
| Create and rename | Create a file or folder within an allowed destination. Reuse the existing text-input behavior for inline rename: F2, Enter to submit, Esc to cancel. Keep the draft on validation failure and reserve visible space for the error. |
| Delete | Show a confirmation dialog before dispatching, including the affected items and whether deletion is recursive or permanent. Prefer a provider's trash operation when supported; never fall back silently to permanent deletion. |
| Copy, cut, paste, and move | Use an application-controlled transfer buffer of node keys. Support internal drag-and-drop with a visible destination and edge autoscroll. Provide equivalent commands without dragging through the context menu and keyboard. |
| Refresh | Ask the provider for an updated snapshot, preserving selection, expansion, and focus by key where possible. Keep loading and errors visible without blocking the UI thread. |

Reuse the context menu, dialog, and typed pointer-region drag infrastructure
where they fit. Menu commands and shortcuts route through the same eligibility
checks. Never silently apply a batch to only part of the selection: show which
items are blocked and require a new explicit choice before dispatching. Reduce
recursive operations on a selected ancestor and its descendants to one request
for that subtree; normalization must not let a parent operation mutate disabled
or protected descendants indirectly.

Check names and destinations in the widget for immediate feedback, then validate
again in the provider. The provider applies its own filesystem naming rules and
authorization, rejects operations outside its allowed roots and prevents moves
into the source or its descendants. Report collisions without silently replacing
existing items. Correlate asynchronous results with request and node identities
so an obsolete response cannot edit a replacement row. Once handed to the
provider, cancellation only stops the operation if the provider confirms it.

## Disabled nodes, subtrees, and commands

| Scope | Intended behavior |
| --- | --- |
| Entire tree | Honor the existing `Widget::enabled(false)` wrapper: no tree interaction while disabled. |
| One item | Preserve its name, existing selection, and already expanded state, but skip it during keyboard traversal. Reject selection changes, opening, expansion, menu activation, and drag/drop from every input path. Already visible enabled descendants can still be reached. |
| Subtree | The same restriction applies to the folder and all descendants, including children loaded later. An enabled child cannot override an inherited subtree restriction. |
| Individual command | Disable only the unavailable operation. A read-only file can still open or copy. An immutable child must not be indirectly renamed, moved, or deleted by operating on its parent; the provider rechecks restrictions on unloaded descendants. |

Use a single effective-state policy for paint, hit testing, shortcuts, menus,
drag/drop, and AccessKit. Disabled rows stay visible and discoverable as disabled
`TreeItem`s, with labels but without actionable targets; pointer presses must not
fall through. If a model update disables the active row or an active interaction,
close the affected menu, cancel the unsubmitted edit or drag, and move focus to
the nearest enabled visible ancestor or row. If there is no eligible row, clear
the active item and keep Tab navigation out of the tree available. Do not
silently rewrite the app's controlled selection. Pending commands disable
conflicting actions rather than making the entire tree unusable.

## Delivery sequence and acceptance

1. **Model and viewport:** flatten expanded branches once per model change. Reuse
   the Table viewport pattern to paint only onscreen rows. Share row geometry
   across painting, pointer hit testing, focus reveal, and AccessKit. Preserve
   a single Tab stop; support arrows, Home/End, and Left/Right with RTL mirroring.
   Expose tree levels, sibling positions, selection, and expansion. Bubble
   wheel motion to the parent at the tree's scroll boundary. The scrollbar
   shares its track and thumb with pointer hit testing; it stays on the physical
   right edge to match `ScrollView`, while row contents mirror in RTL.
2. **Commands and restrictions:** implement and test command eligibility before
   binding menus, shortcuts, and accessible actions. Cover create/rename errors,
   confirmation and cancellation, read-only destinations, mixed-permission
   batches, subtree mutations, and targets disabled or removed during input.
3. **Transfers and asynchronous updates:** verify invalid/cyclic destinations,
   autoscroll, drag cancellation when an item becomes disabled, copy identities,
   permission failures, stale results, and stable focus after refresh. Use a
   deterministic in-memory provider for the demo and interaction regressions.
4. **Demo and validation:** plan a `file_tree` demo showing editable files, a
   read-only file, one disabled file, and a disabled branch alongside enabled
   siblings. Use project spacing and demo helpers; reserve room for inline
   errors and keep controls usable at deep indentation. Check 320px and 800px
   layouts, short viewports, light/dark, LTR/RTL, and 1×/1.5×/2×. Test input
   and accessibility parity, and measure rendering and accessibility publishing
   separately on a large expanded tree. Run formatter, targeted tests, Clippy,
   broader tests and doctests sequentially during implementation.

The plan does not require a new dependency. Exhaustive downstream matches on
`Widget` must handle the new `Widget::FileTree` variant.
