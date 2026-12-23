//! Curated general-purpose [Lucide](https://lucide.dev) vector icon catalog for Hobel.
//!
//! Every icon is a `pub static` [`hobel_text::Icon`] on a 24×24 viewBox using 2 px rounded
//! strokes in `currentColor`. Icons are organized into category modules (`actions`, `dev`, `editor`, `files`, `health`, `home_food`, `learning`, `media`, `money`, `nav`, `people`, `places`, `system`, `weather_time`)
//! and re-exported flat at the crate root.

#![forbid(unsafe_code)]

pub mod actions;
pub mod dev;
pub mod editor;
pub mod files;
pub mod health;
pub mod home_food;
pub mod learning;
pub mod media;
pub mod money;
pub mod nav;
pub mod people;
pub mod places;
pub mod system;
pub mod weather_time;

#[cfg(test)]
mod tests;

pub use hobel_text::Icon;
pub use dev::ACTIVITY;
pub use media::AIRPLAY;
pub use weather_time::ALARM_CLOCK;
pub use system::ALERT_CIRCLE;
pub use system::ALERT_TRIANGLE;
pub use editor::ALIGN_CENTER;
pub use editor::ALIGN_LEFT;
pub use editor::ALIGN_RIGHT;
pub use health::APPLE;
pub use editor::ARCHIVE;
pub use actions::ARCHIVE_ARROW_UP;
pub use home_food::ARMCHAIR;
pub use nav::ARROW_DOWN;
pub use nav::ARROW_LEFT;
pub use money::ARROW_LEFT_RIGHT;
pub use nav::ARROW_RIGHT;
pub use nav::ARROW_UP;
pub use editor::ARROW_UP_DOWN;
pub use nav::ARROW_UP_RIGHT;
pub use people::AT_SIGN;
pub use media::AUDIO_LINES;
pub use health::AWARD;
pub use learning::BABY;
pub use money::BANKNOTE;
pub use home_food::BATH;
pub use health::BED;
pub use home_food::BEEF;
pub use home_food::BEER;
pub use system::BELL;
pub use system::BELL_OFF;
pub use actions::BELL_RING;
pub use media::BLUETOOTH;
pub use editor::BOLD;
pub use media::BOOK;
pub use media::BOOKMARK;
pub use media::BOOKMARK_CHECK;
pub use media::BOOKMARK_MINUS;
pub use media::BOOKMARK_PLUS;
pub use media::BOOK_HEADPHONES;
pub use media::BOOK_OPEN;
pub use dev::BOX;
pub use dev::BOXES;
pub use health::BRAIN;
pub use dev::BRIEFCASE;
pub use learning::BRUSH;
pub use dev::BUG;
pub use dev::BUILDING_COMPLEX;
pub use places::BUS;
pub use home_food::CAKE;
pub use system::CALENDAR;
pub use weather_time::CALENDAR_CHECK;
pub use weather_time::CALENDAR_DAYS;
pub use weather_time::CALENDAR_PLUS;
pub use system::CAMERA;
pub use media::CAPTIONS;
pub use places::CAR;
pub use home_food::CARROT;
pub use media::CAST;
pub use learning::CAT;
pub use money::CHART_COLUMN;
pub use money::CHART_LINE;
pub use money::CHART_PIE;
pub use nav::CHECK;
pub use system::CHECK_CIRCLE_2;
pub use editor::CHECK_SQUARE;
pub use home_food::CHEF_HAT;
pub use nav::CHEVRONS_LEFT;
pub use nav::CHEVRONS_RIGHT;
pub use nav::CHEVRONS_UP_DOWN;
pub use nav::CHEVRON_DOWN;
pub use nav::CHEVRON_LEFT;
pub use nav::CHEVRON_RIGHT;
pub use nav::CHEVRON_UP;
pub use actions::CIRCLE_CHECK;
pub use actions::CIRCLE_DASHED;
pub use actions::CIRCLE_DOT;
pub use actions::CIRCLE_MINUS;
pub use media::CIRCLE_PLAY;
pub use actions::CIRCLE_PLUS;
pub use actions::CIRCLE_QUESTION_MARK;
pub use learning::CLAPPERBOARD;
pub use editor::CLIPBOARD;
pub use editor::CLIPBOARD_CHECK;
pub use dev::CLIPBOARD_LIST;
pub use media::CLOCK;
pub use files::CLOUD;
pub use files::CLOUD_DOWNLOAD;
pub use files::CLOUD_OFF;
pub use weather_time::CLOUD_RAIN;
pub use weather_time::CLOUD_SUN;
pub use files::CLOUD_UPLOAD;
pub use editor::CODE;
pub use editor::CODE_2;
pub use dev::CODE_XML;
pub use home_food::COFFEE;
pub use money::COINS;
pub use nav::COMPASS;
pub use dev::CONTAINER;
pub use home_food::COOKIE;
pub use home_food::COOKING_POT;
pub use editor::COPY;
pub use editor::COPY_CHECK;
pub use nav::CORNER_DOWN_LEFT;
pub use nav::CORNER_UP_LEFT;
pub use dev::CPU;
pub use money::CREDIT_CARD;
pub use home_food::CUP_SODA;
pub use files::DATABASE;
pub use learning::DICES;
pub use media::DISC_3;
pub use learning::DOG;
pub use money::DOLLAR_SIGN;
pub use files::DOWNLOAD;
pub use health::DROPLET;
pub use health::DROPLETS;
pub use health::DUMBBELL;
pub use editor::EDIT_3;
pub use home_food::EGG;
pub use actions::ELLIPSIS;
pub use actions::ELLIPSIS_VERTICAL;
pub use editor::ERASER;
pub use money::EURO;
pub use nav::EXTERNAL_LINK;
pub use system::EYE;
pub use system::EYE_OFF;
pub use health::FACE_NEUTRAL;
pub use health::FACE_SLIGHTLY_FROWNING;
pub use health::FACE_SLIGHTLY_SMILING;
pub use people::FACE_SLIGHTLY_SMILING_PLUS;
pub use dev::FACTORY;
pub use media::FAST_FORWARD;
pub use files::FILE;
pub use files::FILE_CHECK;
pub use files::FILE_CODE;
pub use files::FILE_PLUS;
pub use editor::FILE_TEXT;
pub use learning::FILM;
pub use editor::FILTER;
pub use dev::FINGERPRINT_PATTERN;
pub use home_food::FISH;
pub use actions::FLAG;
pub use health::FLAME;
pub use learning::FLOWER_2;
pub use files::FOLDER;
pub use files::FOLDER_MINUS;
pub use files::FOLDER_OPEN;
pub use files::FOLDER_PLUS;
pub use health::FOOTPRINTS;
pub use places::FUEL;
pub use learning::GAMEPAD_2;
pub use media::GAUGE;
pub use home_food::GIFT;
pub use dev::GIT_BRANCH;
pub use dev::GIT_COMMIT_HORIZONTAL;
pub use dev::GIT_MERGE;
pub use dev::GIT_PULL_REQUEST;
pub use system::GLOBE;
pub use learning::GRADUATION_CAP;
pub use nav::GRIP_VERTICAL;
pub use dev::HAMMER;
pub use money::HAND_COINS;
pub use files::HARD_DRIVE;
pub use editor::HASH;
pub use editor::HEADING_1;
pub use editor::HEADING_2;
pub use editor::HEADING_3;
pub use media::HEADPHONES;
pub use media::HEART;
pub use health::HEART_PULSE;
pub use system::HELP_CIRCLE;
pub use editor::HIGHLIGHTER;
pub use media::HISTORY;
pub use nav::HOME;
pub use places::HOTEL;
pub use weather_time::HOURGLASS;
pub use home_food::HOUSE_PLUG;
pub use home_food::ICE_CREAM_CONE;
pub use editor::IMAGE;
pub use learning::IMAGES;
pub use files::INBOX;
pub use system::INFO;
pub use editor::ITALIC;
pub use dev::KANBAN;
pub use system::KEY;
pub use system::KEYBOARD;
pub use home_food::KEY_ROUND;
pub use home_food::LAMP;
pub use money::LANDMARK;
pub use system::LANGUAGES;
pub use dev::LAYERS;
pub use dev::LAYOUT_DASHBOARD;
pub use nav::LAYOUT_GRID;
pub use health::LEAF;
pub use media::LIBRARY;
pub use learning::LIGHTBULB;
pub use editor::LINK;
pub use nav::LIST;
pub use editor::LIST_CHECKS;
pub use actions::LIST_FILTER;
pub use media::LIST_MUSIC;
pub use editor::LIST_ORDERED;
pub use editor::LIST_TODO;
pub use system::LOADER_2;
pub use actions::LOADER_CIRCLE;
pub use system::LOCK;
pub use actions::LOCK_OPEN;
pub use system::LOG_IN;
pub use system::LOG_OUT;
pub use places::LUGGAGE;
pub use system::MAIL;
pub use places::MAP;
pub use places::MAP_PIN;
pub use nav::MAXIMIZE_2;
pub use health::MEDAL;
pub use people::MEGAPHONE;
pub use dev::MEMORY_STICK;
pub use nav::MENU;
pub use people::MESSAGES_SQUARE;
pub use people::MESSAGE_CIRCLE;
pub use system::MESSAGE_SQUARE;
pub use system::MIC;
pub use system::MIC_OFF;
pub use home_food::MILK;
pub use nav::MINIMIZE_2;
pub use nav::MINUS;
pub use system::MONITOR;
pub use media::MOON;
pub use nav::MORE_HORIZONTAL;
pub use nav::MORE_VERTICAL;
pub use places::MOUNTAIN;
pub use actions::MOVE;
pub use media::MUSIC;
pub use places::NAVIGATION;
pub use dev::NETWORK;
pub use learning::NEWSPAPER;
pub use editor::NOTEBOOK;
pub use editor::NOTEBOOK_PEN;
pub use home_food::PACKAGE;
pub use system::PALETTE;
pub use nav::PANEL_BOTTOM;
pub use nav::PANEL_LEFT;
pub use nav::PANEL_LEFT_CLOSE;
pub use nav::PANEL_LEFT_OPEN;
pub use nav::PANEL_RIGHT;
pub use editor::PAPERCLIP;
pub use people::PARTY_POPPER;
pub use media::PAUSE;
pub use learning::PAW_PRINT;
pub use editor::PENCIL;
pub use editor::PEN_LINE;
pub use learning::PEN_TOOL;
pub use money::PERCENT;
pub use people::PHONE;
pub use money::PIGGY_BANK;
pub use health::PILL;
pub use editor::PIN;
pub use editor::PIN_OFF;
pub use home_food::PIZZA;
pub use places::PLANE;
pub use media::PLAY;
pub use dev::PLUG;
pub use nav::PLUS;
pub use media::PODCAST;
pub use learning::PUZZLE;
pub use dev::QR_CODE;
pub use editor::QUOTE;
pub use learning::RABBIT;
pub use media::RADIO;
pub use money::RECEIPT;
pub use editor::REDO_2;
pub use files::REFRESH_CCW;
pub use files::REFRESH_CW;
pub use home_food::REFRIGERATOR;
pub use media::REPEAT;
pub use media::REPEAT_1;
pub use people::REPLY;
pub use media::REWIND;
pub use dev::ROCKET;
pub use media::ROTATE_CCW;
pub use media::ROTATE_CW;
pub use dev::ROUTER;
pub use learning::RSS;
pub use home_food::SALAD;
pub use home_food::SANDWICH;
pub use files::SAVE;
pub use home_food::SCALE;
pub use dev::SCAN;
pub use editor::SCISSORS;
pub use editor::SEARCH;
pub use files::SEND;
pub use files::SERVER;
pub use system::SETTINGS;
pub use files::SHARE;
pub use files::SHARE_2;
pub use system::SHIELD;
pub use system::SHIELD_CHECK;
pub use places::SHIP;
pub use home_food::SHOPPING_BAG;
pub use home_food::SHOPPING_CART;
pub use media::SHUFFLE;
pub use media::SKIP_BACK;
pub use media::SKIP_FORWARD;
pub use editor::SLIDERS_HORIZONTAL;
pub use system::SMARTPHONE;
pub use weather_time::SNOWFLAKE;
pub use home_food::SOFA;
pub use editor::SORT_ASC;
pub use editor::SORT_DESC;
pub use home_food::SOUP;
pub use system::SPARKLES;
pub use media::SPEAKER;
pub use learning::SPROUT;
pub use media::SQUARE;
pub use actions::SQUARE_PEN;
pub use dev::SQUARE_TERMINAL;
pub use media::STAR;
pub use editor::STICKY_NOTE;
pub use home_food::STORE;
pub use editor::STRIKETHROUGH;
pub use system::SUN;
pub use weather_time::SUNRISE;
pub use weather_time::SUNSET;
pub use system::SUN_MOON;
pub use editor::TABLE;
pub use system::TABLET;
pub use editor::TAG;
pub use editor::TAGS;
pub use health::TARGET;
pub use places::TENT;
pub use system::TERMINAL;
pub use weather_time::THERMOMETER;
pub use people::THUMBS_DOWN;
pub use people::THUMBS_UP;
pub use places::TICKET;
pub use media::TIMER;
pub use places::TRAIN_FRONT;
pub use editor::TRASH_2;
pub use learning::TREE_PINE;
pub use money::TRENDING_DOWN;
pub use money::TRENDING_UP;
pub use health::TROPHY;
pub use home_food::TRUCK;
pub use system::TYPE;
pub use weather_time::UMBRELLA;
pub use editor::UNDERLINE;
pub use editor::UNDO_2;
pub use editor::UNLINK;
pub use system::UNLOCK;
pub use dev::UNPLUG;
pub use files::UPLOAD;
pub use system::USER;
pub use system::USERS;
pub use people::USER_PLUS;
pub use home_food::UTENSILS;
pub use home_food::UTENSILS_CROSSED;
pub use people::VIDEO;
pub use media::VOLUME_1;
pub use media::VOLUME_2;
pub use media::VOLUME_X;
pub use money::WALLET;
pub use learning::WAND_SPARKLES;
pub use home_food::WASHING_MACHINE;
pub use dev::WEBHOOK;
pub use health::WEIGHT;
pub use home_food::WHEAT;
pub use files::WIFI;
pub use files::WIFI_OFF;
pub use weather_time::WIND;
pub use home_food::WINE;
pub use dev::WORKFLOW;
pub use dev::WRENCH;
pub use nav::X;
pub use system::X_CIRCLE;
pub use system::ZAP;
pub use system::ZOOM_IN;
pub use system::ZOOM_OUT;

/// Every icon in the curated catalog, sorted by constant name.
pub static ALL: &[&Icon] = &[
    &ACTIVITY,
    &AIRPLAY,
    &ALARM_CLOCK,
    &ALERT_CIRCLE,
    &ALERT_TRIANGLE,
    &ALIGN_CENTER,
    &ALIGN_LEFT,
    &ALIGN_RIGHT,
    &APPLE,
    &ARCHIVE,
    &ARCHIVE_ARROW_UP,
    &ARMCHAIR,
    &ARROW_DOWN,
    &ARROW_LEFT,
    &ARROW_LEFT_RIGHT,
    &ARROW_RIGHT,
    &ARROW_UP,
    &ARROW_UP_DOWN,
    &ARROW_UP_RIGHT,
    &AT_SIGN,
    &AUDIO_LINES,
    &AWARD,
    &BABY,
    &BANKNOTE,
    &BATH,
    &BED,
    &BEEF,
    &BEER,
    &BELL,
    &BELL_OFF,
    &BELL_RING,
    &BLUETOOTH,
    &BOLD,
    &BOOK,
    &BOOKMARK,
    &BOOKMARK_CHECK,
    &BOOKMARK_MINUS,
    &BOOKMARK_PLUS,
    &BOOK_HEADPHONES,
    &BOOK_OPEN,
    &BOX,
    &BOXES,
    &BRAIN,
    &BRIEFCASE,
    &BRUSH,
    &BUG,
    &BUILDING_COMPLEX,
    &BUS,
    &CAKE,
    &CALENDAR,
    &CALENDAR_CHECK,
    &CALENDAR_DAYS,
    &CALENDAR_PLUS,
    &CAMERA,
    &CAPTIONS,
    &CAR,
    &CARROT,
    &CAST,
    &CAT,
    &CHART_COLUMN,
    &CHART_LINE,
    &CHART_PIE,
    &CHECK,
    &CHECK_CIRCLE_2,
    &CHECK_SQUARE,
    &CHEF_HAT,
    &CHEVRONS_LEFT,
    &CHEVRONS_RIGHT,
    &CHEVRONS_UP_DOWN,
    &CHEVRON_DOWN,
    &CHEVRON_LEFT,
    &CHEVRON_RIGHT,
    &CHEVRON_UP,
    &CIRCLE_CHECK,
    &CIRCLE_DASHED,
    &CIRCLE_DOT,
    &CIRCLE_MINUS,
    &CIRCLE_PLAY,
    &CIRCLE_PLUS,
    &CIRCLE_QUESTION_MARK,
    &CLAPPERBOARD,
    &CLIPBOARD,
    &CLIPBOARD_CHECK,
    &CLIPBOARD_LIST,
    &CLOCK,
    &CLOUD,
    &CLOUD_DOWNLOAD,
    &CLOUD_OFF,
    &CLOUD_RAIN,
    &CLOUD_SUN,
    &CLOUD_UPLOAD,
    &CODE,
    &CODE_2,
    &CODE_XML,
    &COFFEE,
    &COINS,
    &COMPASS,
    &CONTAINER,
    &COOKIE,
    &COOKING_POT,
    &COPY,
    &COPY_CHECK,
    &CORNER_DOWN_LEFT,
    &CORNER_UP_LEFT,
    &CPU,
    &CREDIT_CARD,
    &CUP_SODA,
    &DATABASE,
    &DICES,
    &DISC_3,
    &DOG,
    &DOLLAR_SIGN,
    &DOWNLOAD,
    &DROPLET,
    &DROPLETS,
    &DUMBBELL,
    &EDIT_3,
    &EGG,
    &ELLIPSIS,
    &ELLIPSIS_VERTICAL,
    &ERASER,
    &EURO,
    &EXTERNAL_LINK,
    &EYE,
    &EYE_OFF,
    &FACE_NEUTRAL,
    &FACE_SLIGHTLY_FROWNING,
    &FACE_SLIGHTLY_SMILING,
    &FACE_SLIGHTLY_SMILING_PLUS,
    &FACTORY,
    &FAST_FORWARD,
    &FILE,
    &FILE_CHECK,
    &FILE_CODE,
    &FILE_PLUS,
    &FILE_TEXT,
    &FILM,
    &FILTER,
    &FINGERPRINT_PATTERN,
    &FISH,
    &FLAG,
    &FLAME,
    &FLOWER_2,
    &FOLDER,
    &FOLDER_MINUS,
    &FOLDER_OPEN,
    &FOLDER_PLUS,
    &FOOTPRINTS,
    &FUEL,
    &GAMEPAD_2,
    &GAUGE,
    &GIFT,
    &GIT_BRANCH,
    &GIT_COMMIT_HORIZONTAL,
    &GIT_MERGE,
    &GIT_PULL_REQUEST,
    &GLOBE,
    &GRADUATION_CAP,
    &GRIP_VERTICAL,
    &HAMMER,
    &HAND_COINS,
    &HARD_DRIVE,
    &HASH,
    &HEADING_1,
    &HEADING_2,
    &HEADING_3,
    &HEADPHONES,
    &HEART,
    &HEART_PULSE,
    &HELP_CIRCLE,
    &HIGHLIGHTER,
    &HISTORY,
    &HOME,
    &HOTEL,
    &HOURGLASS,
    &HOUSE_PLUG,
    &ICE_CREAM_CONE,
    &IMAGE,
    &IMAGES,
    &INBOX,
    &INFO,
    &ITALIC,
    &KANBAN,
    &KEY,
    &KEYBOARD,
    &KEY_ROUND,
    &LAMP,
    &LANDMARK,
    &LANGUAGES,
    &LAYERS,
    &LAYOUT_DASHBOARD,
    &LAYOUT_GRID,
    &LEAF,
    &LIBRARY,
    &LIGHTBULB,
    &LINK,
    &LIST,
    &LIST_CHECKS,
    &LIST_FILTER,
    &LIST_MUSIC,
    &LIST_ORDERED,
    &LIST_TODO,
    &LOADER_2,
    &LOADER_CIRCLE,
    &LOCK,
    &LOCK_OPEN,
    &LOG_IN,
    &LOG_OUT,
    &LUGGAGE,
    &MAIL,
    &MAP,
    &MAP_PIN,
    &MAXIMIZE_2,
    &MEDAL,
    &MEGAPHONE,
    &MEMORY_STICK,
    &MENU,
    &MESSAGES_SQUARE,
    &MESSAGE_CIRCLE,
    &MESSAGE_SQUARE,
    &MIC,
    &MIC_OFF,
    &MILK,
    &MINIMIZE_2,
    &MINUS,
    &MONITOR,
    &MOON,
    &MORE_HORIZONTAL,
    &MORE_VERTICAL,
    &MOUNTAIN,
    &MOVE,
    &MUSIC,
    &NAVIGATION,
    &NETWORK,
    &NEWSPAPER,
    &NOTEBOOK,
    &NOTEBOOK_PEN,
    &PACKAGE,
    &PALETTE,
    &PANEL_BOTTOM,
    &PANEL_LEFT,
    &PANEL_LEFT_CLOSE,
    &PANEL_LEFT_OPEN,
    &PANEL_RIGHT,
    &PAPERCLIP,
    &PARTY_POPPER,
    &PAUSE,
    &PAW_PRINT,
    &PENCIL,
    &PEN_LINE,
    &PEN_TOOL,
    &PERCENT,
    &PHONE,
    &PIGGY_BANK,
    &PILL,
    &PIN,
    &PIN_OFF,
    &PIZZA,
    &PLANE,
    &PLAY,
    &PLUG,
    &PLUS,
    &PODCAST,
    &PUZZLE,
    &QR_CODE,
    &QUOTE,
    &RABBIT,
    &RADIO,
    &RECEIPT,
    &REDO_2,
    &REFRESH_CCW,
    &REFRESH_CW,
    &REFRIGERATOR,
    &REPEAT,
    &REPEAT_1,
    &REPLY,
    &REWIND,
    &ROCKET,
    &ROTATE_CCW,
    &ROTATE_CW,
    &ROUTER,
    &RSS,
    &SALAD,
    &SANDWICH,
    &SAVE,
    &SCALE,
    &SCAN,
    &SCISSORS,
    &SEARCH,
    &SEND,
    &SERVER,
    &SETTINGS,
    &SHARE,
    &SHARE_2,
    &SHIELD,
    &SHIELD_CHECK,
    &SHIP,
    &SHOPPING_BAG,
    &SHOPPING_CART,
    &SHUFFLE,
    &SKIP_BACK,
    &SKIP_FORWARD,
    &SLIDERS_HORIZONTAL,
    &SMARTPHONE,
    &SNOWFLAKE,
    &SOFA,
    &SORT_ASC,
    &SORT_DESC,
    &SOUP,
    &SPARKLES,
    &SPEAKER,
    &SPROUT,
    &SQUARE,
    &SQUARE_PEN,
    &SQUARE_TERMINAL,
    &STAR,
    &STICKY_NOTE,
    &STORE,
    &STRIKETHROUGH,
    &SUN,
    &SUNRISE,
    &SUNSET,
    &SUN_MOON,
    &TABLE,
    &TABLET,
    &TAG,
    &TAGS,
    &TARGET,
    &TENT,
    &TERMINAL,
    &THERMOMETER,
    &THUMBS_DOWN,
    &THUMBS_UP,
    &TICKET,
    &TIMER,
    &TRAIN_FRONT,
    &TRASH_2,
    &TREE_PINE,
    &TRENDING_DOWN,
    &TRENDING_UP,
    &TROPHY,
    &TRUCK,
    &TYPE,
    &UMBRELLA,
    &UNDERLINE,
    &UNDO_2,
    &UNLINK,
    &UNLOCK,
    &UNPLUG,
    &UPLOAD,
    &USER,
    &USERS,
    &USER_PLUS,
    &UTENSILS,
    &UTENSILS_CROSSED,
    &VIDEO,
    &VOLUME_1,
    &VOLUME_2,
    &VOLUME_X,
    &WALLET,
    &WAND_SPARKLES,
    &WASHING_MACHINE,
    &WEBHOOK,
    &WEIGHT,
    &WHEAT,
    &WIFI,
    &WIFI_OFF,
    &WIND,
    &WINE,
    &WORKFLOW,
    &WRENCH,
    &X,
    &X_CIRCLE,
    &ZAP,
    &ZOOM_IN,
    &ZOOM_OUT,
];
