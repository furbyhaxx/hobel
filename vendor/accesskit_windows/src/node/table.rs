// Licensed under the Apache License, Version 2.0 or the MIT license.

//! UI Automation table headers for mounted, logically indexed cells.

use std::sync::Arc;

use accesskit::Role;
use accesskit_consumer::NodeRef;
use windows::{
    Win32::{System::Com::SAFEARRAY, UI::Accessibility::IRawElementProviderSimple},
    core::{IUnknown, Interface, Result},
};

use super::{cell_row, containing_grid, filter};
use crate::{context::Context, util::safe_array_from_com_slice};

/// Collect only headers belonging to this table; a nested table has its own headers.
fn headers<'a>(table: &NodeRef<'a>, role: Role, result: &mut Vec<NodeRef<'a>>) {
    for child in table.filtered_children(&filter) {
        if matches!(child.role(), Role::Table | Role::Grid | Role::TreeGrid) {
            continue;
        }
        if child.role() == role {
            result.push(child.clone());
        }
        headers(&child, role, result);
    }
}

/// The axis a header covers. Column headers need no row index, and vice versa.
fn axis(node: &NodeRef<'_>, role: Role) -> Option<(usize, usize)> {
    let (start, span) = match role {
        Role::ColumnHeader => (node.data().column_index()?, node.data().column_span()),
        Role::RowHeader => (cell_row(node)?, node.data().row_span()),
        _ => return None,
    };
    Some((start, start.saturating_add(span.unwrap_or(1).max(1))))
}

fn matching_headers<'a>(cell: &NodeRef<'a>, role: Role) -> Vec<NodeRef<'a>> {
    let Some(table) = containing_grid(cell) else {
        return Vec::new();
    };
    let Some((start, end)) = axis(cell, role) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    headers(&table, role, &mut found);
    found.retain(|header| {
        header.id() != cell.id()
            && axis(header, role).is_some_and(|(h_start, h_end)| h_start < end && start < h_end)
    });
    found
}

fn array(headers: Vec<NodeRef<'_>>, context: &Arc<Context>) -> Result<*mut SAFEARRAY> {
    let providers = headers
        .into_iter()
        .map(|header| {
            context
                .get_or_create_platform_node(header.id())
                .into_interface::<IRawElementProviderSimple>()
                .cast::<IUnknown>()
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(safe_array_from_com_slice(&providers))
}

pub(super) fn all_headers(
    table: &NodeRef<'_>,
    context: &Arc<Context>,
    role: Role,
) -> Result<*mut SAFEARRAY> {
    let mut found = Vec::new();
    headers(table, role, &mut found);
    array(found, context)
}

pub(super) fn item_headers(
    cell: &NodeRef<'_>,
    context: &Arc<Context>,
    role: Role,
) -> Result<*mut SAFEARRAY> {
    array(matching_headers(cell, role), context)
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
