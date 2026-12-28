mod apps;
mod controls;
mod dock;
mod events;
mod library;
mod menu_bar;
mod search;
#[path = "desktop.rs"]
mod shell;
pub(crate) mod theme;
pub mod window_manager;
pub use shell::run;
use shell::Desktop;
