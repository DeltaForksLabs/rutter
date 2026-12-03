use rutter::{
    BreadcrumbError, BreadcrumbItem as Item, BreadcrumbModel, BreadcrumbOptions,
    BreadcrumbSeparator, DropdownMenuEntry, Widget, WidgetIdSnapshot,
};
use taffy::prelude::Style;

#[test]
fn automatic_breadcrumb_level_owners_follow_keys_across_insert_remove_and_reorder() {
    let snapshot = |keys: &[u64]| {
        let mut items = vec![Item::link(1, "Home", ())];
        items.extend(
            keys.iter()
                .map(|key| Item::group(*key, "Group", vec![DropdownMenuEntry::item("Open", ())])),
        );
        items.push(Item::current(9, "Page"));
        WidgetIdSnapshot::capture(&Widget::breadcrumb(
            BreadcrumbModel::new(items).unwrap(),
            Default::default(),
            Style::default(),
        ))
        .unwrap()
    };
    let mut previous = snapshot(&[2, 3]);
    for keys in [&[4, 2, 3][..], &[3, 4, 2], &[3, 2], &[2, 3]] {
        let next = snapshot(keys);
        previous.validate_transition_to(&next).unwrap();
        next.validate_reconstruction(&snapshot(keys)).unwrap();
        previous = next;
    }
}

#[test]
fn breadcrumb_validates_nonempty_unique_keyed_path_and_one_terminal_page() {
    assert_eq!(
        BreadcrumbModel::<()>::new(vec![]).unwrap_err(),
        BreadcrumbError::EmptyPath
    );
    for items in [
        vec![Item::link(1, "Home", ())],
        vec![Item::current(1, "Home"), Item::current(2, "Page")],
        vec![Item::current(1, "Home"), Item::link(2, "Page", ())],
    ] {
        assert_eq!(
            BreadcrumbModel::new(items).unwrap_err(),
            BreadcrumbError::InvalidCurrentPage
        );
    }
    assert_eq!(
        BreadcrumbModel::<()>::new(vec![Item::current(0, "Page")]).unwrap_err(),
        BreadcrumbError::InvalidKey(0)
    );
    assert_eq!(
        BreadcrumbModel::new(vec![Item::link(1, "Home", ()), Item::current(1, "Page")])
            .unwrap_err(),
        BreadcrumbError::DuplicateKey(1)
    );
    assert_eq!(
        BreadcrumbModel::<()>::new(vec![Item::current(1, " ")]).unwrap_err(),
        BreadcrumbError::EmptyLabel(1)
    );
    assert!(BreadcrumbModel::<()>::new(vec![Item::current(1, "Page")]).is_ok());
}

#[test]
fn breadcrumb_typography_rejects_nonfinite_or_nonpositive_sizes() {
    for size in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(
            BreadcrumbOptions::default().with_font_size(size),
            Err(BreadcrumbError::InvalidFontSize)
        );
    }
    assert_eq!(
        BreadcrumbOptions::default()
            .with_font_size(19.0)
            .unwrap()
            .font_size(),
        19.0
    );
}

#[test]
fn breadcrumb_preserves_recursive_groups_and_public_manual_identity() {
    let model = BreadcrumbModel::new(vec![
        Item::link(1, "Home", 1),
        Item::group(
            2,
            "Projects",
            vec![DropdownMenuEntry::submenu(
                "Archived",
                vec![DropdownMenuEntry::item("2025", 5)],
            )],
        ),
        Item::current(3, "Current"),
    ])
    .unwrap();
    let options = BreadcrumbOptions::default().with_separator(BreadcrumbSeparator::Text {
        text: "/",
        rtl_text: Some("\\"),
    });
    let widget = Widget::breadcrumb(model, options, Style::default())
        .try_with_id(42)
        .unwrap();
    let snapshot = WidgetIdSnapshot::capture(&widget).unwrap();
    let Widget::Breadcrumb {
        id, model, options, ..
    } = &widget
    else {
        panic!("built-in breadcrumb");
    };
    assert_eq!(*id, 42);
    assert_eq!(
        model.items().iter().map(Item::key).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert!(matches!(
        options.separator,
        BreadcrumbSeparator::Text { text: "/", .. }
    ));
    snapshot
        .validate_reconstruction(&WidgetIdSnapshot::capture(&widget).unwrap())
        .unwrap();
}
