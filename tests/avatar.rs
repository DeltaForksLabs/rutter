//! Public Avatar validation and stable ownership contracts.
use rutter::skia_safe::Color;
use rutter::{
    Avatar, AvatarError as Error, AvatarGroup, AvatarMember, AvatarSize,
    DropdownMenuEntry as Entry, Widget, WidgetId, WidgetIdSnapshot,
};
use taffy::Style;

fn face() -> Avatar<'static> {
    Avatar::new("Ana · القاهرة 東京").unwrap()
}
fn group(keys: &[u64]) -> AvatarGroup<'static> {
    AvatarGroup::new(
        "Team",
        keys.iter()
            .map(|key| AvatarMember::new(*key, face()).unwrap())
            .collect(),
    )
    .unwrap()
}

#[test]
fn avatar_validates_user_text_diameter_and_grapheme_initials() {
    for text in ["", " \n\t", "\u{2003}", "\0\u{7}"] {
        assert_eq!(Avatar::new(text).unwrap_err(), Error::BlankName);
        assert_eq!(
            face().with_status(Color::GREEN, text).unwrap_err(),
            Error::BlankStatus
        );
        assert_eq!(
            face().with_notifications(1, text).unwrap_err(),
            Error::BlankNotificationLabel
        );
        assert_eq!(
            AvatarGroup::new(text, vec![]).unwrap_err(),
            Error::BlankGroupLabel
        );
    }
    for diameter in [f32::NAN, f32::INFINITY, -1.0, 0.0, 23.0, 513.0] {
        assert_eq!(
            face().with_diameter(diameter).unwrap_err(),
            Error::InvalidDiameter
        );
        assert_eq!(
            group(&[1]).with_diameter(diameter).unwrap_err(),
            Error::InvalidDiameter
        );
    }
    for initials in ["", "  ", "ABC", "A\nB"] {
        assert_eq!(
            face().with_initials(initials).unwrap_err(),
            Error::InvalidInitials
        );
    }
    for initials in ["A\u{301}B", "👩🏽‍💻", "🇧🇷🇵🇹", "東京"] {
        assert!(face().with_initials(initials).is_ok());
    }
    for (size, diameter) in [
        (AvatarSize::Small, 24.0),
        (AvatarSize::Medium, 32.0),
        (AvatarSize::Large, 48.0),
        (AvatarSize::ExtraLarge, 64.0),
        (AvatarSize::Hero, 96.0),
    ] {
        assert_eq!(face().with_size(size).diameter(), diameter);
    }
    assert!(face().with_diameter(512.0).is_ok());
}

#[test]
fn avatar_group_validates_keys_limits_and_counter_policy() {
    assert_eq!(
        AvatarMember::new(0, face()).unwrap_err(),
        Error::ZeroMemberKey
    );
    assert_eq!(
        AvatarGroup::new("Team", vec![]).unwrap_err(),
        Error::EmptyGroup
    );
    assert_eq!(
        AvatarGroup::new(
            "Team",
            vec![
                AvatarMember::new(1, face()).unwrap(),
                AvatarMember::new(1, face()).unwrap()
            ]
        )
        .unwrap_err(),
        Error::DuplicateMemberKey(1)
    );
    assert_eq!(
        group(&[1]).with_visible_limit(0).unwrap_err(),
        Error::ZeroVisibleLimit
    );
    let group = group(&[u64::MAX, 2, 3, 4]).with_visible_limit(2).unwrap();
    assert_eq!(
        (
            group.visible_count(),
            group.omitted_count(),
            group.shows_counter()
        ),
        (2, 2, true)
    );
    let hidden = group.clone().with_counter(false);
    assert_eq!(
        (
            hidden.visible_count(),
            hidden.omitted_count(),
            hidden.shows_counter()
        ),
        (2, 2, false)
    );
    assert_eq!(
        group
            .with_visible_limit(usize::MAX)
            .unwrap()
            .omitted_count(),
        0
    );
    let label = face()
        .with_status(Color::GREEN, "Available")
        .unwrap()
        .with_notifications(u64::MAX, "notifications")
        .unwrap()
        .accessible_label();
    assert!(label.contains("18446744073709551615 notifications"));
    assert!(
        !face()
            .with_notifications(0, "notifications")
            .unwrap()
            .accessible_label()
            .contains("notifications")
    );
}

#[test]
fn avatar_manual_identity_and_menu_snapshot_are_validated() {
    let passive: Widget<'_, u8> = Widget::avatar(face(), Style::default())
        .with_widget_id(WidgetId::manual(42).unwrap())
        .unwrap();
    let menu = Widget::avatar_menu(
        face(),
        vec![Entry::submenu(
            "Account",
            vec![Entry::checkbox("Notify", true, 1).with_shortcut("N")],
        )],
        Style::default(),
    )
    .with_id(42);
    WidgetIdSnapshot::capture(&passive)
        .unwrap()
        .validate_transition_to(&WidgetIdSnapshot::capture(&menu).unwrap())
        .unwrap();
    assert!(
        WidgetIdSnapshot::capture(&Widget::Row {
            children: vec![passive, menu],
            style: Style::default()
        })
        .is_err()
    );
    assert!(
        Widget::<()>::avatar(face(), Style::default())
            .try_with_id(0)
            .is_err()
    );
    let first: Widget<'_, ()> =
        Widget::avatar_group(group(&[1, u64::MAX, 3]), Style::default()).with_id(7);
    let moved: Widget<'_, ()> =
        Widget::avatar_group(group(&[3, 1, u64::MAX]), Style::default()).with_id(7);
    WidgetIdSnapshot::capture(&first)
        .unwrap()
        .validate_reconstruction(&WidgetIdSnapshot::capture(&moved).unwrap())
        .unwrap();
}
