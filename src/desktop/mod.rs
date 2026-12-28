mod apps;
mod dock;
mod events;
mod menu_bar;
#[path = "desktop.rs"]
mod shell;
mod theme;
pub mod window_manager;
pub use shell::run;
use shell::Desktop;
