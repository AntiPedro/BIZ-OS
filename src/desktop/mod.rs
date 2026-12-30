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
mod gallery;
mod image;
mod interaction;
mod library;
mod menu_bar;
mod paint;
mod preferences;
mod profiles;
mod search;
mod session;
#[path = "desktop.rs"]
mod shell;
mod tasks;
mod text;
pub(crate) mod theme;
mod tools;
pub(crate) use tools::symbol as utility_icon;
mod utilities;
mod video;
pub mod window_manager;
mod workspace;
pub use shell::run;
use shell::Desktop;
#[cfg(feature = "scheduler-tests")]
pub(crate) use tools::check_calculator;
