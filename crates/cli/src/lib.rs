//! The `phonedriver` command line, daemon and their wire types.

mod assertion;
pub mod bug;
mod camera;
mod chaos;
pub mod client;
pub mod commands;
pub mod compare;
pub mod daemon;
#[cfg(windows)]
mod detach;
mod dev;
pub mod diffbuilds;
pub mod doctor;
mod envfile;
mod fanout;
pub mod farm;
pub mod init;
mod ios_wifi;
pub mod layout;
pub mod live;
mod matrix;
pub mod mcp;
pub mod ocr;
mod output;
mod paths;
mod private;
mod profile;
mod scene;
pub mod screen;
pub mod start;
mod storeshots;
mod variables;
pub mod why;
pub mod wire;
#[cfg(feature = "android")]
pub mod wireless;
