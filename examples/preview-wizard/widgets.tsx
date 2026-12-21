// Custom TSX widget module imported via `@hobel/widgets` (zero Rust recompile).

export function DesignOptionCard(props: {
  id: string;
  title: string;
  tagline: string;
  selected: boolean;
  tags: string[];
  onPick: () => void;
}) {
  return (
    <card
      key={`opt-${props.id}`}
      title={props.title}
      subtitle={props.tagline}
      accent={props.selected ? "accent" : undefined}
    >
      <row gap={6} wrap>
        {props.tags.map((tag, i) => (
          <badge
            key={`opt-${props.id}-tag-${i}`}
            label={tag}
            variant={props.selected ? "accent" : "neutral"}
          />
        ))}
      </row>
      <row w="full" justify="between" align="center" pt={6}>
        <text size={12} color={props.selected ? "accent" : "text-secondary"}>
          {props.selected ? "Selected direction" : "Click to choose"}
        </text>
        <button
          key={`pick-${props.id}`}
          label={props.selected ? "Selected" : "Choose"}
          variant={props.selected ? "primary" : "secondary"}
          onPress={props.onPick}
        />
      </row>
    </card>
  );
}
