# Fluent follow-up verification

| Scenario | Host and settings | Result |
| --- | --- | --- |
| Existing native walkthrough | Windows, dark, debug gallery | The first launch drew its first frame after the replay's 10-second startup limit. A second launch of the same binary reached Overview, Notebook, detail, Preferences and search, and emitted `hobel-script-done 24 24.001`. These marks verify that the native replay ran. Visual comparison and spoken output require their own checks. |
| Priority fitting | Windows, standalone Rust unit tests | Both tests passed. They cover exact fit, trigger space, priority and pinned groups, and zero-width fallback. The mounted focus and resize scenarios remain separate checks. |
| Read-only table | Windows, Kit integration runtime | The focused test passed. It checks table and cell roles, logical coordinates, and suppression of sort, row activation and selection. |
| Existing gallery regression suite | Windows, gallery integration runtime | 21 tests passed, including archive grid sorting and activation, split action dispatch, responsive breadcrumbs, search resizing, IME, and Escape behavior. A new TagGroup focus test was added after that run. |

Replay the existing walkthrough with:

```powershell
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/native-walkthrough.json
```

The [archive scenario](archive-grid.json) archives a note, changes the grid sort twice and opens the selected row with Enter. Run it against a build containing the new archive page:

```powershell
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0006-fluent-follow-up/evidence/archive-grid.json
```
