use super::{files::Files, preferences::Prefs, session::Session, Desktop};
use crate::{
    graphics::{canvas::Canvas, virtio_gpu::Gpu},
    input::Input,
    system::System,
};
use alloc::boxed::Box;
use core::fmt::Write;

// Only one profile is active. No VFS handles or editor state cross the swap.
#[derive(Default)]
pub(super) struct Profile {
    space: super::workspace::Workspace,
    session: Session,
    files: Files,
    prefs: Prefs,
    theme: usize,
    dock: super::dock::Dock,
}
impl Desktop<'_> {
    pub(super) fn switch_profile(
        &mut self,
        name: &str,
        c: &mut Canvas<'_>,
        input: &mut Input,
        sys: &mut System,
        gpu: &mut Option<Gpu>,
    ) -> bool {
        if !matches!(name, "owner" | "guest") || name == self.session.name() {
            let _ = writeln!(self.term, "Choose the other profile: owner / guest");
            return false;
        }
        if self.session.owner() && !self.session.secured() {
            let _ = writeln!(self.term, "Set a session PIN with F12 first");
            return false;
        }
        let other = self.parked.get_or_insert_with(|| {
            let mut profile = Box::<Profile>::default();
            profile.session.guest = true;
            profile.files.guest = true;
            profile.dock.guest = true;
            profile
        });
        core::mem::swap(&mut other.space, &mut self.space);
        core::mem::swap(&mut other.session, &mut self.session);
        core::mem::swap(&mut other.files, &mut self.files);
        core::mem::swap(&mut other.prefs, &mut self.prefs);
        core::mem::swap(&mut other.theme, &mut self.theme);
        core::mem::swap(&mut other.dock, &mut self.dock);
        self.interaction = Default::default();
        self.editor = Default::default();
        self.term.clear();
        self.wm = Default::default();
        self.menu = None;
        self.search = None;
        self.hover = None;
        self.tasks = Default::default();
        self.library = Default::default();
        self.motion = Default::default();
        self.wallpaper(c);
        if self.session.secured() {
            self.lock(c, input, sys, gpu);
        }
        self.wm
            .launch(super::window_manager::App::Terminal, self.bounds);
        let _ = writeln!(self.term, "Profile {}", self.session.name());
        true
    }
}
