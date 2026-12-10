//! Curated general-purpose [Lucide](https://lucide.dev) vector icon catalog for Hobel.
//!
//! Every icon is a `pub static` [`hobel_text::Icon`] on a 24×24 viewBox using 2 px rounded
//! strokes in `currentColor`. Icons are organized into category modules (`editor`, `files`,
//! `media`, `nav`, `system`) and re-exported flat at the crate root.

#![forbid(unsafe_code)]

pub mod editor;
pub mod files;
pub mod media;
pub mod nav;
pub mod system;

#[cfg(test)]
mod tests;

pub use hobel_text::Icon;
pub use media::AIRPLAY;
pub use system::ALERT_CIRCLE;
pub use system::ALERT_TRIANGLE;
pub use editor::ALIGN_CENTER;
pub use editor::ALIGN_LEFT;
pub use editor::ALIGN_RIGHT;
pub use editor::ARCHIVE;
pub use nav::ARROW_DOWN;
pub use nav::ARROW_LEFT;
pub use nav::ARROW_RIGHT;
pub use nav::ARROW_UP;
pub use editor::ARROW_UP_DOWN;
pub use nav::ARROW_UP_RIGHT;
pub use media::AUDIO_LINES;
pub use system::BELL;
pub use system::BELL_OFF;
pub use media::BLUETOOTH;
pub use editor::BOLD;
pub use media::BOOK;
pub use media::BOOKMARK;
pub use media::BOOKMARK_CHECK;
pub use media::BOOKMARK_MINUS;
pub use media::BOOKMARK_PLUS;
pub use media::BOOK_HEADPHONES;
pub use media::BOOK_OPEN;
pub use system::CALENDAR;
pub use system::CAMERA;
pub use media::CAPTIONS;
pub use media::CAST;
pub use nav::CHECK;
pub use system::CHECK_CIRCLE_2;
pub use editor::CHECK_SQUARE;
pub use nav::CHEVRONS_LEFT;
pub use nav::CHEVRONS_RIGHT;
pub use nav::CHEVRONS_UP_DOWN;
pub use nav::CHEVRON_DOWN;
pub use nav::CHEVRON_LEFT;
pub use nav::CHEVRON_RIGHT;
pub use nav::CHEVRON_UP;
pub use media::CIRCLE_PLAY;
pub use editor::CLIPBOARD;
pub use editor::CLIPBOARD_CHECK;
pub use media::CLOCK;
pub use files::CLOUD;
pub use files::CLOUD_DOWNLOAD;
pub use files::CLOUD_OFF;
pub use files::CLOUD_UPLOAD;
pub use editor::CODE;
pub use editor::CODE_2;
pub use nav::COMPASS;
pub use editor::COPY;
pub use editor::COPY_CHECK;
pub use nav::CORNER_DOWN_LEFT;
pub use nav::CORNER_UP_LEFT;
pub use files::DATABASE;
pub use media::DISC_3;
pub use files::DOWNLOAD;
pub use editor::EDIT_3;
pub use editor::ERASER;
pub use nav::EXTERNAL_LINK;
pub use system::EYE;
pub use system::EYE_OFF;
pub use media::FAST_FORWARD;
pub use files::FILE;
pub use files::FILE_CHECK;
pub use files::FILE_CODE;
pub use files::FILE_PLUS;
pub use editor::FILE_TEXT;
pub use editor::FILTER;
pub use files::FOLDER;
pub use files::FOLDER_MINUS;
pub use files::FOLDER_OPEN;
pub use files::FOLDER_PLUS;
pub use media::GAUGE;
pub use system::GLOBE;
pub use nav::GRIP_VERTICAL;
pub use files::HARD_DRIVE;
pub use editor::HASH;
pub use editor::HEADING_1;
pub use editor::HEADING_2;
pub use editor::HEADING_3;
pub use media::HEADPHONES;
pub use media::HEART;
pub use system::HELP_CIRCLE;
pub use editor::HIGHLIGHTER;
pub use media::HISTORY;
pub use nav::HOME;
pub use editor::IMAGE;
pub use files::INBOX;
pub use system::INFO;
pub use editor::ITALIC;
pub use system::KEY;
pub use system::KEYBOARD;
pub use system::LANGUAGES;
pub use nav::LAYOUT_GRID;
pub use media::LIBRARY;
pub use editor::LINK;
pub use nav::LIST;
pub use editor::LIST_CHECKS;
pub use media::LIST_MUSIC;
pub use editor::LIST_ORDERED;
pub use editor::LIST_TODO;
pub use system::LOADER_2;
pub use system::LOCK;
pub use system::LOG_IN;
pub use system::LOG_OUT;
pub use system::MAIL;
pub use nav::MAXIMIZE_2;
pub use nav::MENU;
pub use system::MESSAGE_SQUARE;
pub use system::MIC;
pub use system::MIC_OFF;
pub use nav::MINIMIZE_2;
pub use nav::MINUS;
pub use system::MONITOR;
pub use media::MOON;
pub use nav::MORE_HORIZONTAL;
pub use nav::MORE_VERTICAL;
pub use media::MUSIC;
pub use editor::NOTEBOOK;
pub use editor::NOTEBOOK_PEN;
pub use system::PALETTE;
pub use nav::PANEL_BOTTOM;
pub use nav::PANEL_LEFT;
pub use nav::PANEL_LEFT_CLOSE;
pub use nav::PANEL_LEFT_OPEN;
pub use nav::PANEL_RIGHT;
pub use editor::PAPERCLIP;
pub use media::PAUSE;
pub use editor::PENCIL;
pub use editor::PEN_LINE;
pub use editor::PIN;
pub use editor::PIN_OFF;
pub use media::PLAY;
pub use nav::PLUS;
pub use media::PODCAST;
pub use editor::QUOTE;
pub use media::RADIO;
pub use editor::REDO_2;
pub use files::REFRESH_CCW;
pub use files::REFRESH_CW;
pub use media::REPEAT;
pub use media::REPEAT_1;
pub use media::REWIND;
pub use media::ROTATE_CCW;
pub use media::ROTATE_CW;
pub use files::SAVE;
pub use editor::SCISSORS;
pub use editor::SEARCH;
pub use files::SEND;
pub use files::SERVER;
pub use system::SETTINGS;
pub use files::SHARE;
pub use files::SHARE_2;
pub use system::SHIELD;
pub use system::SHIELD_CHECK;
pub use media::SHUFFLE;
pub use media::SKIP_BACK;
pub use media::SKIP_FORWARD;
pub use editor::SLIDERS_HORIZONTAL;
pub use system::SMARTPHONE;
pub use editor::SORT_ASC;
pub use editor::SORT_DESC;
pub use system::SPARKLES;
pub use media::SPEAKER;
pub use media::SQUARE;
pub use media::STAR;
pub use editor::STICKY_NOTE;
pub use editor::STRIKETHROUGH;
pub use system::SUN;
pub use system::SUN_MOON;
pub use editor::TABLE;
pub use system::TABLET;
pub use editor::TAG;
pub use editor::TAGS;
pub use system::TERMINAL;
pub use media::TIMER;
pub use editor::TRASH_2;
pub use system::TYPE;
pub use editor::UNDERLINE;
pub use editor::UNDO_2;
pub use editor::UNLINK;
pub use system::UNLOCK;
pub use files::UPLOAD;
pub use system::USER;
pub use system::USERS;
pub use media::VOLUME_1;
pub use media::VOLUME_2;
pub use media::VOLUME_X;
pub use files::WIFI;
pub use files::WIFI_OFF;
pub use nav::X;
pub use system::X_CIRCLE;
pub use system::ZAP;
pub use system::ZOOM_IN;
pub use system::ZOOM_OUT;

/// Every icon in the catalog, sorted alphabetically by constant name.
pub const ALL: &[&Icon] = &[
    &AIRPLAY,
    &ALERT_CIRCLE,
    &ALERT_TRIANGLE,
    &ALIGN_CENTER,
    &ALIGN_LEFT,
    &ALIGN_RIGHT,
    &ARCHIVE,
    &ARROW_DOWN,
    &ARROW_LEFT,
    &ARROW_RIGHT,
    &ARROW_UP,
    &ARROW_UP_DOWN,
    &ARROW_UP_RIGHT,
    &AUDIO_LINES,
    &BELL,
    &BELL_OFF,
    &BLUETOOTH,
    &BOLD,
    &BOOK,
    &BOOKMARK,
    &BOOKMARK_CHECK,
    &BOOKMARK_MINUS,
    &BOOKMARK_PLUS,
    &BOOK_HEADPHONES,
    &BOOK_OPEN,
    &CALENDAR,
    &CAMERA,
    &CAPTIONS,
    &CAST,
    &CHECK,
    &CHECK_CIRCLE_2,
    &CHECK_SQUARE,
    &CHEVRONS_LEFT,
    &CHEVRONS_RIGHT,
    &CHEVRONS_UP_DOWN,
    &CHEVRON_DOWN,
    &CHEVRON_LEFT,
    &CHEVRON_RIGHT,
    &CHEVRON_UP,
    &CIRCLE_PLAY,
    &CLIPBOARD,
    &CLIPBOARD_CHECK,
    &CLOCK,
    &CLOUD,
    &CLOUD_DOWNLOAD,
    &CLOUD_OFF,
    &CLOUD_UPLOAD,
    &CODE,
    &CODE_2,
    &COMPASS,
    &COPY,
    &COPY_CHECK,
    &CORNER_DOWN_LEFT,
    &CORNER_UP_LEFT,
    &DATABASE,
    &DISC_3,
    &DOWNLOAD,
    &EDIT_3,
    &ERASER,
    &EXTERNAL_LINK,
    &EYE,
    &EYE_OFF,
    &FAST_FORWARD,
    &FILE,
    &FILE_CHECK,
    &FILE_CODE,
    &FILE_PLUS,
    &FILE_TEXT,
    &FILTER,
    &FOLDER,
    &FOLDER_MINUS,
    &FOLDER_OPEN,
    &FOLDER_PLUS,
    &GAUGE,
    &GLOBE,
    &GRIP_VERTICAL,
    &HARD_DRIVE,
    &HASH,
    &HEADING_1,
    &HEADING_2,
    &HEADING_3,
    &HEADPHONES,
    &HEART,
    &HELP_CIRCLE,
    &HIGHLIGHTER,
    &HISTORY,
    &HOME,
    &IMAGE,
    &INBOX,
    &INFO,
    &ITALIC,
    &KEY,
    &KEYBOARD,
    &LANGUAGES,
    &LAYOUT_GRID,
    &LIBRARY,
    &LINK,
    &LIST,
    &LIST_CHECKS,
    &LIST_MUSIC,
    &LIST_ORDERED,
    &LIST_TODO,
    &LOADER_2,
    &LOCK,
    &LOG_IN,
    &LOG_OUT,
    &MAIL,
    &MAXIMIZE_2,
    &MENU,
    &MESSAGE_SQUARE,
    &MIC,
    &MIC_OFF,
    &MINIMIZE_2,
    &MINUS,
    &MONITOR,
    &MOON,
    &MORE_HORIZONTAL,
    &MORE_VERTICAL,
    &MUSIC,
    &NOTEBOOK,
    &NOTEBOOK_PEN,
    &PALETTE,
    &PANEL_BOTTOM,
    &PANEL_LEFT,
    &PANEL_LEFT_CLOSE,
    &PANEL_LEFT_OPEN,
    &PANEL_RIGHT,
    &PAPERCLIP,
    &PAUSE,
    &PENCIL,
    &PEN_LINE,
    &PIN,
    &PIN_OFF,
    &PLAY,
    &PLUS,
    &PODCAST,
    &QUOTE,
    &RADIO,
    &REDO_2,
    &REFRESH_CCW,
    &REFRESH_CW,
    &REPEAT,
    &REPEAT_1,
    &REWIND,
    &ROTATE_CCW,
    &ROTATE_CW,
    &SAVE,
    &SCISSORS,
    &SEARCH,
    &SEND,
    &SERVER,
    &SETTINGS,
    &SHARE,
    &SHARE_2,
    &SHIELD,
    &SHIELD_CHECK,
    &SHUFFLE,
    &SKIP_BACK,
    &SKIP_FORWARD,
    &SLIDERS_HORIZONTAL,
    &SMARTPHONE,
    &SORT_ASC,
    &SORT_DESC,
    &SPARKLES,
    &SPEAKER,
    &SQUARE,
    &STAR,
    &STICKY_NOTE,
    &STRIKETHROUGH,
    &SUN,
    &SUN_MOON,
    &TABLE,
    &TABLET,
    &TAG,
    &TAGS,
    &TERMINAL,
    &TIMER,
    &TRASH_2,
    &TYPE,
    &UNDERLINE,
    &UNDO_2,
    &UNLINK,
    &UNLOCK,
    &UPLOAD,
    &USER,
    &USERS,
    &VOLUME_1,
    &VOLUME_2,
    &VOLUME_X,
    &WIFI,
    &WIFI_OFF,
    &X,
    &X_CIRCLE,
    &ZAP,
    &ZOOM_IN,
    &ZOOM_OUT,
];
