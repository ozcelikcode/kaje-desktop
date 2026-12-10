use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local, NaiveDate};
use kaje_core::{
    lock::EditingStatus,
    repo::{Entry, FileKind, RepoRootKind, TrashItem as CoreTrashItem},
};
use slint::{Image, SharedString};

use super::{
    Repository, RootState,
    edit::{Draft, User},
    preview::Preview,
};
use crate::{
    AppWindow, EditLine, PreviewLine, RepoEntry, RepoRootItem, TrashItem, TreeNode,
    ranking_view::{model, slint_index},
};

const MONTHS: [&str; 12] = [
    "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
];

fn path_text(path: &Path) -> SharedString {
    path.to_string_lossy().as_ref().into()
}

fn root_item(root: &RootState) -> RepoRootItem {
    RepoRootItem {
        id: root.root.id.as_str().into(),
        label: root.root.label.as_str().into(),
        path: path_text(&root.root.path),
        network: root.root.kind == RepoRootKind::Network,
        reachable: root.problem.is_none(),
    }
}

fn folder_name(path: &Path) -> SharedString {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .as_ref()
        .into()
}

fn tree_node(path: &Path, depth: usize, children: Option<&Vec<PathBuf>>) -> TreeNode {
    TreeNode {
        path: path_text(path),
        name: folder_name(path),
        depth: slint_index(depth),
        expanded: children.is_some_and(|children| !children.is_empty()),
        has_children: children.is_none_or(|children| !children.is_empty()),
        loading: false,
    }
}

fn size_label(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    for unit in ["KB", "MB", "GB", "TB", "PB", "EB"] {
        value /= 1024.0;
        if value < 1024.0 || unit == "EB" {
            let label = format!("{value:.1}");
            return format!(
                "{} {unit}",
                label.strip_suffix(".0").unwrap_or(&label).replace('.', ",")
            );
        }
    }
    String::new()
}

fn modified_label(modified: DateTime<Local>, today: NaiveDate) -> String {
    if modified.date_naive() == today {
        modified.format("%H:%M").to_string()
    } else {
        format!(
            "{:02} {}",
            modified.day(),
            MONTHS[modified.month0() as usize]
        )
    }
}

fn entry_item(entry: &Entry, editing: &str, today: NaiveDate) -> RepoEntry {
    let kind = if entry.is_dir {
        "folder"
    } else {
        match entry.kind {
            FileKind::Docx => "docx",
            FileKind::Doc => "doc",
            FileKind::Txt => "txt",
            FileKind::Pdf => "pdf",
            FileKind::Image => "image",
            FileKind::Other => "other",
        }
    };
    RepoEntry {
        path: path_text(&entry.path),
        name: entry.name.as_str().into(),
        is_dir: entry.is_dir,
        kind: kind.into(),
        size_label: if entry.is_dir {
            SharedString::default()
        } else {
            size_label(entry.size).into()
        },
        modified_label: modified_label(entry.modified.into(), today).into(),
        editing: editing.into(),
    }
}

fn trash_item(item: &CoreTrashItem, today: NaiveDate) -> TrashItem {
    TrashItem {
        id: item.id().into(),
        name: folder_name(item.original_path()),
        original_path: path_text(item.original_path()),
        deleted_by: item.deleted_by().into(),
        deleted_at: modified_label(item.deleted_at().with_timezone(&Local), today).into(),
    }
}

pub(super) fn edit_line(draft: &Draft, index: usize) -> Option<EditLine> {
    let line = draft.lines.get(index)?;
    let (is_kj, is_heading) = line.kind();
    Some(EditLine {
        index: slint_index(index),
        text: line.text.as_str().into(),
        is_kj,
        is_heading,
        dirty: draft.line_dirty(line),
    })
}

pub(super) fn editing_label(status: EditingStatus, user: &User) -> String {
    let name = match status {
        EditingStatus::App(info) if !info.is_owned_by(&user.name, &user.machine) => Some(info.user),
        EditingStatus::Word(owner) => Some(owner.name.unwrap_or_default()),
        _ => None,
    };
    name.map_or_else(String::new, |name| {
        if name.trim().is_empty() {
            "Birisi düzenliyor".into()
        } else {
            format!("{name} düzenliyor")
        }
    })
}

pub(super) struct View {
    roots: Vec<RepoRootItem>,
    current_root: SharedString,
    current_path: SharedString,
    ready: bool,
    tree: Vec<TreeNode>,
    breadcrumb: Vec<SharedString>,
    breadcrumb_paths: Vec<SharedString>,
    entries: Vec<RepoEntry>,
    selected_entry: i32,
    trash: Vec<TrashItem>,
    preview: Preview,
    edit_lines: Vec<EditLine>,
    edit_file_name: SharedString,
    edit_dirty_count: i32,
    editing_banner: SharedString,
    template_preview: SharedString,
    error: SharedString,
}

impl View {
    pub fn new(repo: &Repository, error: &str) -> Self {
        let today = Local::now().date_naive();
        let active = repo.active_root().ok();
        let root_path = active.map(|item| item.root.path.as_path());
        let error = if error.is_empty() {
            active
                .and_then(|item| item.problem.as_deref())
                .unwrap_or_default()
        } else {
            error
        };
        let mut tree = Vec::new();
        if let Some(children) = root_path.and_then(|path| repo.folders.get(path)) {
            let mut pending: Vec<_> = children.iter().rev().map(|path| (path, 0)).collect();
            while let Some((path, depth)) = pending.pop() {
                let children = repo.folders.get(path);
                tree.push(tree_node(path, depth, children));
                if let Some(children) = children {
                    pending.extend(children.iter().rev().map(|child| (child, depth + 1)));
                }
            }
        }
        let mut breadcrumb = Vec::new();
        let mut breadcrumb_paths = Vec::new();
        if let (Some(root), Some(current)) = (root_path, repo.current.as_deref()) {
            for path in current
                .ancestors()
                .take_while(|path| path.starts_with(root))
            {
                breadcrumb.push(if path == root {
                    path_text(path)
                } else {
                    folder_name(path)
                });
                breadcrumb_paths.push(path_text(path));
            }
            breadcrumb.reverse();
            breadcrumb_paths.reverse();
        }
        let (edit_lines, edit_file_name, edit_dirty_count) = repo
            .draft
            .as_ref()
            .map(|draft| {
                (
                    (0..draft.lines.len())
                        .filter_map(|index| edit_line(draft, index))
                        .collect(),
                    folder_name(&draft.path),
                    slint_index(draft.dirty_count()),
                )
            })
            .unwrap_or_default();
        Self {
            roots: repo.roots.iter().map(root_item).collect(),
            current_root: active
                .map(|item| item.root.id.as_str())
                .unwrap_or_default()
                .into(),
            current_path: repo.current.as_deref().map(path_text).unwrap_or_default(),
            ready: repo.listing_ready,
            tree,
            breadcrumb,
            breadcrumb_paths,
            entries: repo
                .entries
                .iter()
                .map(|(entry, editing)| entry_item(entry, editing, today))
                .collect(),
            selected_entry: repo
                .entries
                .iter()
                .position(|(entry, _)| repo.selected.as_ref() == Some(&entry.path))
                .map_or(-1, slint_index),
            trash: repo
                .trash
                .iter()
                .map(|item| trash_item(item, today))
                .collect(),
            preview: repo.preview.clone(),
            edit_lines,
            edit_file_name,
            edit_dirty_count,
            editing_banner: repo.editing_banner.as_str().into(),
            template_preview: repo.template_preview.as_str().into(),
            error: error.into(),
        }
    }

    pub fn apply(self, window: &AppWindow) {
        window.set_roots(model(self.roots));
        window.set_current_root(self.current_root);
        window.set_current_path(self.current_path);
        window.set_repo_folder_ready(self.ready);
        window.set_tree(model(self.tree));
        window.set_breadcrumb(model(self.breadcrumb));
        window.set_repo_breadcrumb_paths(model(self.breadcrumb_paths));
        window.set_entries(model(self.entries));
        window.set_selected_entry(self.selected_entry);
        window.set_trash(model(self.trash));
        let lines = match (&self.preview, self.edit_file_name.is_empty()) {
            (Preview::Document(lines), true) => lines
                .iter()
                .map(|line| PreviewLine {
                    text: line.text.as_str().into(),
                    is_kj: line.is_kj,
                    is_heading: line.is_heading,
                })
                .collect(),
            _ => Vec::new(),
        };
        window.set_preview_lines(model(lines));
        let (kind, image, page, count) = match self.preview {
            _ if !self.edit_file_name.is_empty() => ("text", Image::default(), 1, 0),
            Preview::None => ("none", Image::default(), 1, 0),
            Preview::Unsupported(_) => ("unsupported", Image::default(), 1, 0),
            Preview::Image(pixels) => ("image", Image::from_rgba8(pixels), 1, 0),
            Preview::Pdf {
                pixels,
                page,
                count,
            } => ("pdf", Image::from_rgba8(pixels), page, count),
            Preview::Document(_) => ("document", Image::default(), 1, 0),
        };
        window.set_preview_kind(kind.into());
        window.set_preview_image(image);
        window.set_pdf_page(page);
        window.set_pdf_page_count(count);
        window.set_edit_lines(model(self.edit_lines));
        window.set_edit_file_name(self.edit_file_name);
        window.set_repo_edit_dirty_count(self.edit_dirty_count);
        window.set_editing_banner(self.editing_banner);
        window.set_template_preview(self.template_preview);
        window.set_error_text(self.error);
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use chrono::{NaiveDate, TimeZone};

    use super::*;

    #[test]
    fn maps_types_sizes_and_dates_in_turkish() {
        let today = NaiveDate::from_ymd_opt(2026, 2, 4).unwrap();
        let at = |day| {
            Local
                .with_ymd_and_hms(2026, 2, day, 12, 18, 0)
                .single()
                .unwrap()
        };
        let entry = Entry {
            name: "I\u{307}Ş.TXT".into(),
            path: "I\u{307}Ş.TXT".into(),
            is_dir: false,
            size: 1_468_006,
            modified: SystemTime::from(at(4)),
            kind: FileKind::Txt,
        };
        let item = entry_item(&entry, "Ayşe Y. düzenliyor", today);
        assert_eq!(item.name, "I\u{307}Ş.TXT");
        assert_eq!(item.kind, "txt");
        assert_eq!(item.size_label, "1,4 MB");
        assert_eq!(item.modified_label, "12:18");
        assert_eq!(item.editing, "Ayşe Y. düzenliyor");
        assert_eq!(modified_label(at(3), today), "03 Şub");
        assert_eq!(size_label(0), "0 B");
        assert_eq!(size_label(1024), "1 KB");
        assert_eq!(tree_node(Path::new("İçerik"), 2, None).depth, 2);
        assert!(!tree_node(Path::new("İçerik"), 0, Some(&Vec::new())).has_children);
    }
}
