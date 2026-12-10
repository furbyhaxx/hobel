//! The field guide's habitat, query and tag inputs.

use super::{State, card};
use hobel::{El, col, text};
use hobel_fluent::{ChoiceOption, EditableChoice, EditableChoiceState, FluentTheme};

#[derive(Default)]
pub(super) struct Choices {
    pub(super) habitat: EditableChoiceState,
    pub(super) query: EditableChoiceState,
    pub(super) tags: EditableChoiceState,
}

impl Choices {
    pub(super) fn dismiss(&mut self) {
        self.habitat.dismiss();
        self.query.dismiss();
        self.tags.dismiss();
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
    card("Field guide inputs", theme)
        .max_w(528.0)
        .self_start()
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
}
