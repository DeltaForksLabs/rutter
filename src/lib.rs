// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

// ============================================================
// Rutter Framework — lib.rs
// Ponto de entrada público. Declare módulos e re-exporte o
// que o usuário do framework precisa importar.
// ============================================================

pub(crate) mod accessibility;
pub mod activity;
pub mod animation;
pub mod app;
pub mod engine;
pub mod i18n;
mod input;
pub mod layout;
pub mod multi_window;
pub mod pointer;
pub mod render;
pub mod spacing;
pub(crate) mod text_controls;
pub mod theme;
pub mod widget;
mod widgets;

// Keep established public paths while the implementation stays grouped by input domain.
pub use input::{limits as input_limits, state as input_state};

// ── Re-exports ergonômicos ───────────────────────────────────
pub use app::{
    AppLogic, ContextMenuTarget, ContextMenuVirtualItem, LogicalPointerPosition, NativeMenuFailure,
    PhysicalDesktopPosition, SecondaryPointerContext, ShortcutEvent, ShortcutKey, ShortcutNamedKey,
    ShortcutOutcome, SurfaceConfig,
};
pub use calendar::{
    CalendarConfig, CalendarDate, CalendarError, CalendarLabels, CalendarMonth, WeekStart,
};
pub use carousel::{CarouselConfig, CarouselConfigError};
pub use dropdown_menu::{DropdownMenuEntry, DropdownMenuEntryKind};
pub use dynamic_island::{
    DynamicIsland, DynamicIslandError, DynamicIslandMode, DynamicIslandMotion, DynamicIslandSlide,
};
pub use engine::multi_runner::MultiWindowRunner;
pub use engine::run_error::RutterRunError;
pub use engine::runner::RutterRunner;
pub use i18n::{FluentCatalog, I18nError, LayoutDirection, Locale};
pub use input_limits::{InputKind, InputLimitError, InputLimits};
pub use multi_window::{
    CloseBehavior, Layer, LayerAnchors, LayerExclusiveZone, LayerKeyboardInteractivity,
    LayerMargins, LayerOutput, LayerShellConfig, LayerShellConfigError,
    MAX_MESSAGE_INGRESS_CAPACITY, MAX_SURFACE_INPUT_RECTANGLES, MessageIngressConfig,
    MessageIngressConfigError, MessageIngressError, MultiWindowAppLogic, MultiWindowMessageSender,
    MultiWindowRunError, PanelConfig, PanelConfigError, PanelEdge, PanelFocus, PanelMargins,
    PanelOutput, PopupAnchor, PopupConfig, PopupConfigError, PopupConstraints, PopupDirection,
    SurfaceCommand, SurfaceEvent, SurfaceId, SurfaceInputRect, SurfaceInputRectangles,
    SurfaceInputRegion, SurfaceInputRegionError, SurfaceMetrics, SurfaceRequest, WindowConfig,
    WindowConfigError, WindowLevel, WindowPosition, WindowSize,
};
pub use pointer::{
    DragBadge, DragBadgeError, DragBadgeIcon, DragCancelReason, DragEvent, DragPayload,
    DragPayloadKind, DragPhase, DragSource, DragSourceWith, DropTarget, DropTargetWith,
    PointerEvent, PointerModifiers, PointerPhase, PointerRegionConfig, PointerRegionConfigWith,
    SelectedTextDrag, SelectedTextDragWith,
};
pub use render::text::TextShapeCacheLimits;
pub use rich_text::{
    RichText, RichTextColor, RichTextError, RichTextSize, RichTextSlant, RichTextSpan,
    RichTextSpanStyle, RichTextStyle, RichTextWeight,
};
pub use search::{
    SearchConfigError, SearchLabels, SearchMatch, SearchMatcher, SearchScoreFn, SearchSuggestions,
    SearchSuggestionsWith, filter_ranked,
};
pub use table::{
    TableAlignment, TableCell, TableColumn, TableColumnKey, TableColumnWidth, TableConfigError,
    TableMetrics, TableModel, TableOptions, TableRow, TableRowKey, TableSelection,
    TableSelectionWith, TableSort, TableSortDirection, TableSorting, TableSortingWith,
};
pub use table_of_contents::{HeadingLevel, TableOfContentsConfigError, TableOfContentsOptions};
pub use theme::Theme;
pub use time::{
    ClockConfig, ClockError, ClockFormat, ClockTime, HourCycle, LocalTimeResolution, TimeOfDay,
    TimeOfDayError, TimePickerConfig, TimePickerConfigWith, TimePickerError, TimePickerLabels,
    TimeZone, TimeZoneError,
};
pub use widget::id::{WidgetId, WidgetIdError, WidgetIdSnapshot};
pub use widget::{
    AUTO_ID, ButtonVariant, CUSTOM_WIDGET_API_VERSION, CapturedCounterParameters, ChangeCallback,
    ContextMenuEntry, ContextMenuOptions, CounterConfig, CounterConfigError, CounterInput,
    CounterParameters, CounterValue, CustomAccessibility, CustomAccessibilityAction,
    CustomAccessibilityActions, CustomAccessibilityNode, CustomAccessibilityRole,
    CustomAccessibilityState, CustomEventOutcome, CustomInteraction, CustomLayout,
    CustomPaintContext, CustomPoint, CustomPointerEvent, CustomSize, CustomWidgetState,
    CustomWidgetStateError, CustomWidgetV1, DialogPosition, DrawerDismissReason, DrawerEvent,
    DrawerOptions, DrawerSide, DrawerSnapError, DrawerSnapPoints, GridSection, GridSectionMetrics,
    GridSections, GridSectionsError, InputState, KeyedVirtualItems, KeyedVirtualItemsError,
    MAX_CUSTOM_WIDGET_STATE_BYTES, VirtualItemKey, VirtualItemKeyError, VirtualSelection,
    VirtualSelectionWith, Widget, WidgetConfigError, validate_counter, validate_slider,
    validate_virtual_grid, validate_virtual_list,
};
pub use widgets::avatar::{
    Avatar, AvatarContext, AvatarError, AvatarGroup, AvatarMember, AvatarSize,
};
pub use widgets::badge::{Badge, BadgeAdornment, BadgeContext, BadgeError, BadgeVariant};
pub use widgets::breadcrumb::{
    BreadcrumbError, BreadcrumbItem, BreadcrumbModel, BreadcrumbOptions, BreadcrumbSeparator,
};
pub use widgets::color_picker::{
    ColorError, ColorFormat, ColorPickerCallbacks, ColorPickerCallbacksWith, ColorPickerEvent,
    ColorPickerIds, ColorPickerState, PickerColor,
};
pub use widgets::file_tree::{
    self, FileTreeAvailability, FileTreeError, FileTreeEvent, FileTreeItem, FileTreeKey,
    FileTreeKind, FileTreeModel, FileTreeOptions,
};
pub use widgets::kbd::Kbd;
pub use widgets::menubar::{
    MenubarError, MenubarMenu, MenubarModel, MenubarOptions, MenubarRadioGroup, MenubarRadioItem,
};
pub use widgets::tab_bar::{TabBarOptions, TabItem, TabOrientation, TabVariant};
pub use widgets::toast::{
    self, ToastActionProps, ToastContent, ToastOptions, ToastPhase, ToastPromise,
    ToastPromiseContent,
};
pub use widgets::{
    badge, breadcrumb, calendar, carousel, color_picker, combo_box, dropdown_menu, dynamic_island,
    menubar, rich_text, search, table, table_of_contents, time,
};

// ── Re-exports de dependências públicas ──────────────────────
pub use arboard;
pub use chrono_tz;
pub use cosmic_text;
pub use skia_safe;
pub use taffy;
#[cfg(test)]
extern crate self as rutter;
