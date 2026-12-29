mod animation;
mod apps;
mod browser;
mod captions;
mod controls;
mod dock;
mod events;
pub(crate) mod golden {
    include!("../../build/golden.rs");
}
mod files;
mod interaction;
mod library;
mod menu_bar;
mod preferences;
mod profiles;
mod search;
mod session;
#[path = "desktop.rs"]
mod shell;
mod tasks;
mod text;
pub(crate) mod theme;
mod video;
pub mod window_manager;
pub use shell::run;
use shell::Desktop;
