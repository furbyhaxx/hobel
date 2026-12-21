// Interactive UI design round powered by `hobel preview`.
// Run: hobel preview examples/preview-wizard --theme fluent --viewport split --answers /tmp/answers.jsonl

import { DesignOptionCard } from "@hobel/widgets";
const preview = require("@hobel/preview");

let selectedOption = "islands";
let density = 65;
let enableBlur = true;
let submittedCount = 0;

export default {
  render() {
    const vp = preview.viewport();
    const isPhone = vp === "phone";

    return (
      <col w="full" pad={isPhone ? 12 : 24} gap={16}>
        <row w="full" justify="between" align="center" wrap gap={8}>
          <col gap={2} shrink minW={0}>
            <text size={isPhone ? 18 : 22} weight="semibold" wrap>
              Hobel Preview — Interactive Design Round
            </text>
            <text size={13} color="text-secondary" wrap>
              Real Hobel GPU widgets · Live SSE reload · State preserved across edits
            </text>
          </col>
          <row gap={6} align="center">
            <badge label={`Theme: ${preview.theme()}`} variant="accent" />
            <badge label={`Viewport: ${vp}`} variant="neutral" />
          </row>
        </row>

        <notice
          title="Zero-recompile live workflow"
          message="Edit init.tsx or widgets.tsx while typing in the notes box below — your notes stay intact."
          severity="info"
        />

        <col w="full" gap={10}>
          <DesignOptionCard
            id="fluent"
            title="Direction A — Fluent Workbench"
            tagline="Windows 11 / Fluent 2 spacing, crisp elevation, command bar header."
            selected={selectedOption === "fluent"}
            tags={["Fluent 2", "Dense", "Desktop-first"]}
            onPick={() => {
              selectedOption = "fluent";
            }}
          />
          <DesignOptionCard
            id="islands"
            title="Direction B — JetBrains Islands"
            tagline="Grouped tool islands with high-contrast dark surfaces and dock stripes."
            selected={selectedOption === "islands"}
            tags={["Islands", "IDE", "Multi-pane"]}
            onPick={() => {
              selectedOption = "islands";
            }}
          />
        </col>

        <card key="controls-card" title="Interactive Controls & Feedback">
          <slider
            key="density-slider"
            label="Layout density"
            min={20}
            max={100}
            step={5}
            value={density}
            onChange={(ev: { value: number }) => {
              density = Math.round(ev.value);
            }}
          />
          <switch
            key="blur-switch"
            label="Enable translucent surface materials"
            checked={enableBlur}
            onChange={(ev: { checked: boolean }) => {
              enableBlur = ev.checked;
            }}
          />
          <textArea
            key="reviewer-notes"
            label="Your notes (preserved across live reloads)"
            placeholder="Write what you like or want changed..."
            rows={4}
          />
        </card>

        <accordion key="arch-diagram" title="Preview Pipeline Diagram" defaultOpen={false}>
          <mermaid source={"graph LR\n  TSX[Edit TSX] -->|SSE| WASM[Hobel WASM]\n  WASM -->|POST| JSONL[answers.jsonl]"} />
        </accordion>

        <row w="full" justify="between" align="center" gap={12}>
          <text size={12} color="text-secondary">
            {submittedCount > 0
              ? `Submitted ${submittedCount} answer(s) to answers.jsonl`
              : "Pick a direction, add notes, and submit"}
          </text>
          <button
            key="submit-round"
            label="Submit Decision"
            variant="primary"
            onPress={async () => {
              const notes = preview.fieldValue("reviewer-notes");
              const res = await preview.submit({
                round: 1,
                direction: selectedOption,
                density,
                enableBlur,
                notes,
                theme: preview.theme(),
              });
              submittedCount += 1;
              preview.notify(`Saved decision #${res.seq} (${selectedOption})`);
            }}
          />
        </row>
      </col>
    );
  },
};
