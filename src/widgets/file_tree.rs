// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Controlled, keyed file explorer. The widget does not access the filesystem.

use std::{collections::HashMap, fmt, num::NonZeroU64, sync::Arc};

use crate::engine::widget_state::ScrollState;

pub(crate) const OPEN_ACTION_ID: i32 = 1;

/// Stable, nonzero application identity, independent of name, path or order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileTreeKey(NonZeroU64);

impl FileTreeKey {
    pub const fn new(value: u64) -> Option<Self> {
        match NonZeroU64::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileTreeKind {
    File,
    Folder,
}

/// Controls interaction without hiding a row or changing controlled selection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FileTreeAvailability {
    #[default]
    Enabled,
    /// Disables this row only, including its disclosure control.
    DisabledItem,
    /// Disables this row and all descendants, including subsequently loaded nodes.
    DisabledSubtree,
}

/// An owned item. A folder can be expanded even when its children have not loaded.
#[derive(Debug, Clone)]
pub struct FileTreeItem {
    key: FileTreeKey,
    parent: Option<FileTreeKey>,
    name: String,
    kind: FileTreeKind,
    availability: FileTreeAvailability,
    expanded: bool,
}

impl FileTreeItem {
    pub fn new(key: FileTreeKey, name: impl Into<String>, kind: FileTreeKind) -> Self {
        Self {
            key,
            parent: None,
            name: name.into(),
            kind,
            availability: FileTreeAvailability::Enabled,
            expanded: false,
        }
    }

    /// Assigns the parent folder. Sibling order follows input order.
    pub fn with_parent(mut self, parent: FileTreeKey) -> Self {
        self.parent = Some(parent);
        self
    }

    pub fn with_availability(mut self, availability: FileTreeAvailability) -> Self {
        self.availability = availability;
        self
    }

    /// Updates the app-controlled expansion state. Has no effect on files.
    pub fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded && self.kind == FileTreeKind::Folder;
        self
    }

    pub fn key(&self) -> FileTreeKey {
        self.key
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn kind(&self) -> FileTreeKind {
        self.kind
    }
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileTreeError {
    DuplicateKey(FileTreeKey),
    MissingParent {
        item: FileTreeKey,
        parent: FileTreeKey,
    },
    ParentIsFile {
        item: FileTreeKey,
        parent: FileTreeKey,
    },
    CyclicAncestry(FileTreeKey),
}

impl fmt::Display for FileTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::DuplicateKey(key) => write!(f, "duplicate file tree key {}", key.get()),
            Self::MissingParent { item, parent } => write!(
                f,
                "file tree item {} references missing parent {}",
                item.get(),
                parent.get()
            ),
            Self::ParentIsFile { item, parent } => write!(
                f,
                "file tree item {} cannot have file {} as parent",
                item.get(),
                parent.get()
            ),
            Self::CyclicAncestry(key) => write!(
                f,
                "file tree item {} is in or descends from a parent cycle",
                key.get()
            ),
        }
    }
}

impl std::error::Error for FileTreeError {}

/// Requests sent to the app. Apply accepted changes and return a new view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileTreeEvent {
    Select(FileTreeKey),
    SetExpanded { key: FileTreeKey, expanded: bool },
    Open(FileTreeKey),
}

/// Visible and accessible labels with the app-controlled selection.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct FileTreeOptions<'a> {
    pub label: &'a str,
    pub empty_label: &'a str,
    pub selected: Option<FileTreeKey>,
}

impl<'a> FileTreeOptions<'a> {
    pub const fn new(label: &'a str) -> Self {
        Self {
            label,
            empty_label: "No files",
            selected: None,
        }
    }

    pub const fn with_selected(mut self, selected: Option<FileTreeKey>) -> Self {
        self.selected = selected;
        self
    }

    pub const fn with_empty_label(mut self, empty_label: &'a str) -> Self {
        self.empty_label = empty_label;
        self
    }
}

/// Validated snapshot with a cached projection of expanded rows. Cloning is cheap.
/// Rebuild when nodes, expansion, order, or availability change, not per frame.
#[derive(Debug, Clone)]
pub struct FileTreeModel(Arc<Snapshot>);

#[derive(Debug)]
struct Snapshot {
    items: Vec<FileTreeItem>,
    indices: HashMap<FileTreeKey, usize>,
    rows: Vec<FileTreeRow>,
    visible: HashMap<FileTreeKey, usize>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FileTreeRow {
    item_index: usize,
    pub parent: Option<usize>,
    pub depth: usize,
    pub position: usize,
    pub siblings: usize,
    pub enabled: bool,
}

impl FileTreeModel {
    /// Accepts items in any parent/child order. Each parent must be a folder.
    pub fn try_new(items: Vec<FileTreeItem>) -> Result<Self, FileTreeError> {
        let mut indices = HashMap::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            if indices.insert(item.key, index).is_some() {
                return Err(FileTreeError::DuplicateKey(item.key));
            }
        }
        let (roots, children) = hierarchy(&items, &indices)?;
        let (rows, visible) = project(&items, &roots, &children)?;
        Ok(Self(Arc::new(Snapshot {
            items,
            indices,
            rows,
            visible,
        })))
    }

    pub fn items(&self) -> &[FileTreeItem] {
        &self.0.items
    }

    pub fn item(&self, key: FileTreeKey) -> Option<&FileTreeItem> {
        Some(&self.0.items[*self.0.indices.get(&key)?])
    }

    pub(crate) fn rows(&self) -> &[FileTreeRow] {
        &self.0.rows
    }

    pub(crate) fn row_item(&self, row: FileTreeRow) -> &FileTreeItem {
        &self.0.items[row.item_index]
    }

    pub(crate) fn enabled_index(&self, key: FileTreeKey) -> Option<usize> {
        let index = *self.0.visible.get(&key)?;
        self.0.rows[index].enabled.then_some(index)
    }

    pub(crate) fn replacement(&self, mut key: FileTreeKey) -> Option<FileTreeKey> {
        loop {
            if self.enabled_index(key).is_some() {
                return Some(key);
            }
            key = self.item(key)?.parent?;
        }
    }

    pub(crate) fn first_enabled(&self) -> Option<FileTreeKey> {
        self.rows()
            .iter()
            .find(|row| row.enabled)
            .map(|row| self.row_item(*row).key)
    }
}

type Hierarchy = (Vec<usize>, Vec<Vec<usize>>);

fn hierarchy(
    items: &[FileTreeItem],
    indices: &HashMap<FileTreeKey, usize>,
) -> Result<Hierarchy, FileTreeError> {
    let mut roots = Vec::new();
    let mut children = vec![Vec::new(); items.len()];
    for (index, item) in items.iter().enumerate() {
        let Some(parent) = item.parent else {
            roots.push(index);
            continue;
        };
        let &parent_index = indices.get(&parent).ok_or(FileTreeError::MissingParent {
            item: item.key,
            parent,
        })?;
        if items[parent_index].kind != FileTreeKind::Folder {
            return Err(FileTreeError::ParentIsFile {
                item: item.key,
                parent,
            });
        }
        children[parent_index].push(index);
    }
    Ok((roots, children))
}

type Projection = (Vec<FileTreeRow>, HashMap<FileTreeKey, usize>);

fn project(
    items: &[FileTreeItem],
    roots: &[usize],
    children: &[Vec<usize>],
) -> Result<Projection, FileTreeError> {
    let mut rows = Vec::new();
    let mut visible = HashMap::new();
    let mut stack = vec![(roots.iter().enumerate(), None, 0, true, false)];
    // Visit collapsed branches too for validation, but do not project their rows.
    // Each node has one parent; any node unreachable from a root has cyclic ancestry.
    let mut visited = vec![false; items.len()];
    while let Some((siblings, parent, depth, shown, blocked)) = stack.last_mut() {
        let Some((position, &index)) = siblings.next() else {
            stack.pop();
            continue;
        };
        visited[index] = true;
        let item = &items[index];
        let row_index = shown.then(|| {
            let row_index = rows.len();
            visible.insert(item.key, row_index);
            rows.push(FileTreeRow {
                item_index: index,
                parent: *parent,
                depth: *depth,
                position,
                siblings: position + 1 + siblings.len(),
                enabled: !*blocked && item.availability == FileTreeAvailability::Enabled,
            });
            row_index
        });
        let child_frame = (
            children[index].iter().enumerate(),
            row_index,
            *depth + 1,
            *shown && item.expanded,
            *blocked || item.availability == FileTreeAvailability::DisabledSubtree,
        );
        if !children[index].is_empty() {
            stack.push(child_frame);
        }
    }
    if let Some(index) = visited.iter().position(|seen| !seen) {
        return Err(FileTreeError::CyclicAncestry(items[index].key));
    }
    Ok((rows, visible))
}

#[doc(hidden)]
#[derive(Debug, Clone, Default)]
pub struct FileTreeState {
    pub(crate) active: Option<FileTreeKey>,
    pub(crate) active_index: Option<usize>,
    pub(crate) scroll: ScrollState,
}

impl FileTreeState {
    pub(crate) fn reveal(&mut self, index: usize) {
        let top = index as f32 * geometry::ROW_HEIGHT;
        let bottom = top + geometry::ROW_HEIGHT;
        if top < self.scroll.offset_y || self.scroll.viewport_h < geometry::ROW_HEIGHT {
            self.scroll.set_offset(top);
        } else if bottom > self.scroll.offset_y + self.scroll.viewport_h {
            self.scroll.set_offset(bottom - self.scroll.viewport_h);
        }
    }
}

#[path = "file_tree_geometry.rs"]
pub(crate) mod geometry;

#[cfg(test)]
mod tests {
    use super::*;

    fn item(value: u64, kind: FileTreeKind) -> FileTreeItem {
        FileTreeItem::new(
            FileTreeKey::new(value).unwrap(),
            format!("Item {value}"),
            kind,
        )
    }

    #[test]
    fn file_tree_rejects_invalid_topology_in_hidden_branches() {
        use FileTreeKind::{File, Folder};
        let root = item(1, Folder);
        let second = item(2, Folder);
        let file = item(3, File);
        assert!(matches!(
            FileTreeModel::try_new(vec![root.clone(), root.clone()]),
            Err(FileTreeError::DuplicateKey(_))
        ));
        assert!(matches!(
            FileTreeModel::try_new(vec![second.clone().with_parent(root.key())]),
            Err(FileTreeError::MissingParent { .. })
        ));
        assert!(matches!(
            FileTreeModel::try_new(vec![file.clone(), second.clone().with_parent(file.key())]),
            Err(FileTreeError::ParentIsFile { .. })
        ));
        assert!(matches!(
            FileTreeModel::try_new(vec![
                root.clone().with_parent(second.key()),
                second.with_parent(root.key())
            ]),
            Err(FileTreeError::CyclicAncestry(_))
        ));
    }

    #[test]
    fn file_tree_flattens_deep_hierarchies_iteratively_and_preserves_inherited_disabled() {
        use FileTreeKind::Folder;
        let n = 10_000;
        let items = (1..=n)
            .map(|id| {
                let node = item(id, Folder).with_expanded(true);
                match FileTreeKey::new(id - 1) {
                    Some(parent) => node.with_parent(parent),
                    None => node.with_availability(FileTreeAvailability::DisabledSubtree),
                }
            })
            .collect();
        let model = FileTreeModel::try_new(items).unwrap();
        assert_eq!(model.rows().len(), n as usize);
        assert_eq!(model.rows().last().unwrap().depth, n as usize - 1);
        assert!(model.rows().iter().all(|row| !row.enabled));
    }
}
