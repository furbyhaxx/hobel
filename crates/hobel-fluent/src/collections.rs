//! Fluent list row content and an external file drop target. Kit owns list and reorder behavior.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use hobel::{DragOperation, DropFeedback, El, Icon, Tx, col, icon, row, text};

use crate::FluentTheme;

/// Visual content for a list row or a draggable item. The owning list supplies the row action.
pub struct ListRow {
    title: String,
    detail: Option<String>,
    glyph: Option<&'static Icon>,
}

impl ListRow {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            glyph: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.glyph = Some(glyph);
        self
    }

    pub fn build(self, theme: &FluentTheme) -> El {
        let glyph = self.glyph.map(|glyph| {
            icon(glyph, 16.0)
                .color(theme.secondary_text())
                .a11y_hidden()
        });
        let detail = self.detail.map(|detail| {
            text(detail)
                .font(FluentTheme::CAPTION)
                .color(theme.secondary_text())
                .wrap()
        });
        row()
            .w_full()
            .min_w(0.0)
            .min_h(32.0)
            .px(8.0)
            .py(4.0)
            .gap(8.0)
            .items_center()
            .children(glyph)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        text(self.title)
                            .font(FluentTheme::BODY)
                            .color(theme.text())
                            .wrap(),
                    )
                    .children(detail),
            )
    }
}

/// An external, path-backed file drop target with declared extensions and drop operation.
pub struct FileDropZone {
    key: String,
    name: String,
    content: El,
    extensions: Vec<String>,
    operation: DragOperation,
    hovered: bool,
}

impl FileDropZone {
    pub fn new(
        key: impl Into<String>,
        name: impl Into<String>,
        extensions: &[&str],
        content: El,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            content,
            extensions: extensions
                .iter()
                .map(|ext| ext.trim_start_matches('.').to_ascii_lowercase())
                .collect(),
            operation: DragOperation::Copy,
            hovered: false,
        }
    }

    /// The operation the target advertises. The application performs it in the drop handler.
    pub fn operation(mut self, operation: DragOperation) -> Self {
        self.operation = operation;
        self
    }

    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// A desktop drop accepts the whole batch if every path has a supported extension
    /// and the source supports the requested operation.
    pub fn build<S: 'static>(
        self,
        theme: &FluentTheme,
        hover: impl Fn(&mut S, bool, &mut Tx) + 'static,
        drop: impl Fn(&mut S, &[PathBuf], &mut Tx) + 'static,
    ) -> El {
        let stroke = if self.hovered {
            theme.accent()
        } else {
            theme.stroke
        };
        let fill = if self.hovered {
            theme.selected()
        } else {
            theme.surface()
        };
        let extensions = Rc::new(self.extensions);
        let drop_extensions = Rc::clone(&extensions);
        let accepts = move |paths: &[PathBuf], extensions: &[String]| {
            !paths.is_empty() && paths.iter().all(|path| matches_extension(path, extensions))
        };
        let operation = self.operation;
        col()
            .key(self.key)
            .role("region")
            .label(self.name)
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .radius(6.0)
            .fill(fill)
            .border(1.0, stroke)
            .border_dash(4.0, 3.0)
            .child(self.content)
            .on_drop_files(move |s: &mut S, paths, tx| {
                if accepts(paths, &drop_extensions) && tx.drop_operation() == Some(operation) {
                    drop(s, paths, tx);
                }
            })
            .accepts_drag(move |_: &S, paths| accepts(paths, &extensions))
            .drop_feedback(move |_: &S, _| DropFeedback::from(operation))
            .on_drop_hover(hover)
    }
}

fn matches_extension(path: &Path, extensions: &[String]) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            extensions
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(ext))
        })
}
