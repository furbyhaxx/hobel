//! Fluent styling for Kit's virtualized tabular views.

use hobel::El;
use hobel_kit::{Table as KitTable, TableStyle};

use crate::FluentTheme;

/// Read-only tabular data with named column headers.
pub struct Table<S>(KitTable<S>);

impl<S: 'static> Table<S> {
    /// Use the column definitions, stable row IDs and cells from a Kit table.
    pub fn new(table: KitTable<S>) -> Self {
        Self(table.read_only())
    }

    pub fn build(self, state: &S, theme: &FluentTheme, dark: bool) -> El {
        build(self.0, state, theme, dark)
    }
}

/// An interactive grid with Kit's sorting, selection and row activation.
pub struct DataGrid<S>(KitTable<S>);

impl<S: 'static> DataGrid<S> {
    /// Use the columns, stable row IDs, cell content and callbacks from a Kit table.
    pub fn new(table: KitTable<S>) -> Self {
        Self(table.cell_navigation())
    }

    pub fn build(self, state: &S, theme: &FluentTheme, dark: bool) -> El {
        build(self.0, state, theme, dark)
    }
}

fn build<S: 'static>(table: KitTable<S>, state: &S, theme: &FluentTheme, dark: bool) -> El {
    let kit = theme.kit(dark);
    let style = TableStyle {
        row_height: theme.scaled_height(36.0),
        header_height: theme.scaled_height(36.0),
        font: theme.scaled_text(FluentTheme::BODY),
        header_font: theme.scaled_text(FluentTheme::BUTTON),
        text: theme.text(),
        muted: theme.secondary_text(),
        header_text: theme.text(),
        selected: theme.selected(),
        rule: theme.stroke,
        ..TableStyle::from_kit(&kit)
    };
    table
        .logical_coordinates()
        .scroll_wide(true)
        .style(style)
        .build(state, &kit)
}
