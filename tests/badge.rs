//! Public construction, validation and identity contracts.
use rutter::skia_safe::Color;
use rutter::{Badge, BadgeAdornment, BadgeError, BadgeVariant, Widget, WidgetId, WidgetIdSnapshot};
use taffy::prelude::Style;

#[test]
fn badge_validates_labels_and_all_exposed_geometry() {
    for label in ["", " \n\t", "\u{2003}", "\0\u{0007}"] {
        assert!(matches!(
            Badge::<()>::new(label),
            Err(BadgeError::EmptyLabel)
        ));
    }
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 1025.0] {
        assert!(matches!(
            Badge::<()>::new("Status").unwrap().with_radius(value),
            Err(BadgeError::InvalidRadius)
        ));
        assert!(matches!(
            Badge::<()>::new("Status")
                .unwrap()
                .with_border(Color::BLACK, value),
            Err(BadgeError::InvalidBorderWidth)
        ));
    }
    assert!(
        Badge::<()>::new("Status")
            .unwrap()
            .with_accessible_label(" ")
            .is_err()
    );
    let badge = Badge::new("Ready")
        .unwrap()
        .with_variant(BadgeVariant::Success)
        .with_colors(Color::WHITE, Color::BLACK)
        .with_border(Color::BLACK, 0.0)
        .unwrap()
        .with_radius(1024.0)
        .unwrap()
        .with_start(BadgeAdornment::Spinner)
        .with_end(BadgeAdornment::Svg(b"not SVG"))
        .with_accessible_label("All changes are ready")
        .unwrap()
        .on_follow(7);
    assert_eq!(badge.label(), "Ready");
    assert_eq!(badge.accessible_label(), "All changes are ready");
    assert!(badge.is_interactive() && badge.has_spinner());
}

#[test]
fn badge_manual_ids_are_real_and_passive_action_transitions_preserve_ownership() {
    let first = Widget::badge(Badge::<u8>::new("Ready").unwrap(), Style::default())
        .with_widget_id(WidgetId::manual(42).unwrap())
        .unwrap();
    let next = Widget::badge(Badge::new("Ready").unwrap().on_press(1), Style::default())
        .try_with_id(42)
        .unwrap();
    assert!(matches!(first, Widget::Badge { id: 42, .. }));
    WidgetIdSnapshot::capture(&first)
        .unwrap()
        .validate_transition_to(&WidgetIdSnapshot::capture(&next).unwrap())
        .unwrap();
    let duplicate = Widget::Row {
        children: vec![first, next],
        style: Style::default(),
    };
    assert!(WidgetIdSnapshot::capture(&duplicate).is_err());
    assert!(
        Widget::badge(Badge::<()>::new("Ready").unwrap(), Style::default())
            .try_with_id(0)
            .is_err()
    );
}
