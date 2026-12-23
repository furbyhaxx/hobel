//! Building blocks for whole screens that fit phones, tablets and desktop windows unchanged.

mod adaptive;
mod blocks;
mod list_detail;
mod modal;
mod page;
#[cfg(test)]
mod tests;

pub use adaptive::Adaptive;
pub use adaptive::WidthClass;
pub use adaptive::SIDEBAR_BREAKPOINT;
pub use adaptive::SIDEBAR_WIDTH;
pub use blocks::ListGroup;
pub use blocks::Section;
pub use blocks::StatTile;
pub use list_detail::ListDetail;
pub use modal::Modal;
pub use page::Screen;

/// Widest a [`Screen`]'s content gets by default.
pub(crate) const STANDARD_WIDTH: f32 = 1120.0;
