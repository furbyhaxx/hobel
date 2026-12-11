# Fluent follow-up verification

| Scenario | Host and settings | Result |
| --- | --- | --- |
| Existing native walkthrough | Windows, dark, debug gallery | The first launch drew its first frame after the replay's 10-second startup limit. A second launch of the same binary reached Overview, Notebook, detail, Preferences and search, and emitted `hobel-script-done 24 24.001`. These marks verify that the native replay ran. Visual comparison and spoken output require their own checks. |

Replay the existing walkthrough with:

```powershell
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0004-fluent-ui/evidence/native-walkthrough.json
```

The [archive scenario](archive-grid.json) archives a note, changes the grid sort twice and opens the selected row with Enter. Run it against a build containing the new archive page:

```powershell
cargo run -p hobel-fluent --example gallery -- --theme dark --window-script .project/plans/0006-fluent-follow-up/evidence/archive-grid.json
```
