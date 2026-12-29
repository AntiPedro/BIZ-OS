mod animation;
mod apps;
mod controls;
mod dock;
mod events;
mod files;
mod interaction;
mod library;
mod menu_bar;
mod preferences;
mod search;
#[path = "desktop.rs"]
mod shell;
mod tasks;
mod text;
pub(crate) mod theme;
pub mod window_manager;
pub use shell::run;
use shell::Desktop;
