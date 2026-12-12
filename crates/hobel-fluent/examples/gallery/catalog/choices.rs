//! The field guide's habitat, query and tag inputs.

use super::{State, card};
use hobel::{El, TextEdit, col, text};
use hobel_fluent::{
    Button, ChoiceOption, EditableChoice, EditableChoiceState, FluentTheme, SearchBinding,
    SearchSuggestions, SuggestingSearchBox, Tag, TagGroup,
};

#[derive(Default)]
pub(super) struct Choices {
    pub(super) habitat: EditableChoiceState,
    pub(super) query: EditableChoiceState,
    pub(super) tags: EditableChoiceState,
    hidden_filters: u8,
    note_search: TextEdit,
    note_suggestions: SearchSuggestions,
}

impl Choices {
    pub(super) fn dismiss(&mut self) {
        self.habitat.dismiss();
        self.query.dismiss();
        self.tags.dismiss();
        self.note_suggestions = SearchSuggestions::default();
    }
}

pub(super) fn view(s: &State, theme: &FluentTheme, layer: &mut Vec<El>) -> El {
    let choices = &s.catalog.choices;
    let mut options = [
        ChoiceOption::new("river", "Riverbank"),
        ChoiceOption::new("ridge-east", "Ridge trail"),
        ChoiceOption::new("ridge-west", "Ridge trail"),
        ChoiceOption::new("woodland", "Woodland"),
        ChoiceOption::new("wetland", "Wetland"),
        ChoiceOption::new("meadow", "Meadow"),
        ChoiceOption::new("orchard", "Orchard"),
    ];
    options[0].detail = "Closed for restoration".into();
    options[0].disabled = true;
    options[1].detail = "East entrance".into();
    options[2].detail = "West entrance".into();
    let habitat = EditableChoice::combo_box("habitat", "Habitat", "Show habitats")
        .placeholder("Choose a habitat")
        .empty_message("No matching habitats")
        .build(
            &choices.habitat,
            &options,
            theme,
            |s: &mut State| &mut s.catalog.choices.habitat,
            layer,
        );
    let queries = [
        ChoiceOption::new("birdsong", "Birdsong"),
        ChoiceOption::new("wildflowers", "Wildflowers"),
        ChoiceOption::new("water-level", "Water level"),
    ];
    let query = EditableChoice::auto_suggest_box(
        "guide-query",
        "Field guide query",
        "Submit field guide query",
    )
    .placeholder("Find a topic or enter your own")
    .empty_message("No matches. Enter to use this query.")
    .build(
        &choices.query,
        &queries,
        theme,
        |s: &mut State| &mut s.catalog.choices.query,
        layer,
    );
    let tag_options = [
        ChoiceOption::new("flora", "Flora"),
        ChoiceOption::new("fauna", "Fauna"),
        ChoiceOption::new("water", "Water"),
        ChoiceOption::new("weather", "Weather"),
    ];
    let tags = EditableChoice::tag_picker(
        "guide-tags",
        "Observation tags",
        "Show observation tags",
        |tag| format!("Remove {}", tag.label()),
        "Press Backspace in the empty field to remove the last tag.",
    )
    .placeholder("Add a tag")
    .empty_message("No matches. Enter to add this tag.")
    .free_text(true)
    .build(
        &choices.tags,
        &tag_options,
        theme,
        |s: &mut State| &mut s.catalog.choices.tags,
        layer,
    );

    let label = |value| text(value).font(FluentTheme::BODY).color(theme.text());
    let summary = |value: String| {
        text(value)
            .font(FluentTheme::CAPTION)
            .color(theme.secondary_text())
            .wrap()
    };
    let chosen = choices.habitat.value().map(|value| {
        let detail = options
            .iter()
            .find(|option| Some(option.id.as_str()) == value.id())
            .map_or("", |option| option.detail.as_str());
        summary(if detail.is_empty() {
            format!("Selected {}", value.label())
        } else {
            format!("Selected {} ({detail})", value.label())
        })
    });
    let (notes, popup) = SuggestingSearchBox {
        key: "guide-search",
        placeholder: "Search field notes",
        clear_label: "Clear field notes search",
        results_label: "Matching field notes",
        empty_label: "No matching notes",
        footer: None,
    }
    .build(
        s,
        &choices.note_search,
        &choices.note_suggestions,
        SearchBinding {
            edit: |s: &mut State| &mut s.catalog.choices.note_search,
            suggestions: |s: &mut State| &mut s.catalog.choices.note_suggestions,
            results: |s| super::super::search::results_for(s, &s.catalog.choices.note_search.text),
            choose: super::super::search::open_note,
            on_query_change: None,
        },
        theme,
    );
    layer.extend(popup);
    card("Field guide inputs", theme)
        .max_w(528.0)
        .self_start()
        .child(notes)
        .child(
            col()
                .gap(5.0)
                .child(label("Habitat"))
                .child(habitat)
                .children(chosen),
        )
        .child(
            col()
                .gap(5.0)
                .child(label("Field guide query"))
                .child(query)
                .children(
                    choices
                        .query
                        .value()
                        .map(|value| summary(format!("Submitted “{}”", value.label()))),
                ),
        )
        .child(col().gap(5.0).child(label("Observation tags")).child(tags))
        .child(filters(choices, theme))
}

fn filters(choices: &Choices, theme: &FluentTheme) -> El {
    let categories = [
        ("flora", "Flora", "Wildflower survey"),
        ("fauna", "Fauna", "Birdsong record"),
    ];
    let mut tags = Vec::new();
    let mut visible = Vec::new();
    for (index, (id, label, note)) in categories.into_iter().enumerate() {
        let bit = 1 << index;
        if choices.hidden_filters & bit == 0 {
            tags.push(Tag::new(format!("filter-{id}"), label).dismissible(
                format!("Remove {label} filter"),
                Some(format!("Removed {label} filter")),
                move |s: &mut State, _| s.catalog.choices.hidden_filters |= bit,
            ));
            visible.push(note);
        }
    }
    let summary = if visible.is_empty() {
        "No matching field notes".to_owned()
    } else {
        visible.join(" · ")
    };
    col()
        .gap(6.0)
        .child(Tag::<State>::new("filter-category", "Field guide").build(theme))
        .child(
            TagGroup::new("active-filters", "Active filters")
                .focus_fallback("reset-filters")
                .build(tags, theme),
        )
        .child(
            text(summary)
                .font(FluentTheme::CAPTION)
                .color(theme.secondary_text())
                .wrap(),
        )
        .child(
            Button::new("reset-filters", "Reset filters").build(theme, |s: &mut State, _| {
                s.catalog.choices.hidden_filters = 0;
            }),
        )
}
