//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod film;
pub mod pdf;
pub mod reading;
pub mod typed;
pub mod around;
pub mod adopt;
pub mod agents;
pub mod annotate;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod dust;
pub mod effect;
pub mod goo;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod map;
pub mod moment;
pub mod office;
pub mod own;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod logon;
pub mod night;
pub mod search;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod tidy;
pub mod usage;
pub mod combo;
pub mod files;
pub mod tuck;
pub mod voice;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Charmillion";
