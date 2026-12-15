# Command palette

`state.rs` owns query, category, and selection transitions. `view.rs` resolves caller entries through `CommandSet`, mounts the modal at the Kit root, and applies focus effects through `Tx`. Keep disabled commands visible but out of keyboard selection.
