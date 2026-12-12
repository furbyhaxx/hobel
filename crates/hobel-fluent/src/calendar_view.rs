//! Inline calendar using the same Kit date model and interaction as a date field popover.

use hobel::El;
use hobel_kit::Kit;

use crate::controls::DatePicker;

/// A single-selection, inline month calendar with a Fluent header.
pub struct CalendarView;

impl CalendarView {
    /// Builds the inline calendar. Set dates, selection and first weekday on the shared builder.
    pub fn build(calendar: DatePicker, kit: &Kit) -> El {
        calendar.year_buttons(false).build(kit)
    }
}
