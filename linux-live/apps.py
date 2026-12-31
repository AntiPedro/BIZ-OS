"""Bız OS live session applications. All user content stays in the live home."""
from pathlib import Path
import json
import subprocess
import sys
import time

import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GdkPixbuf, GLib, Gio

ROOT = Path("/usr/share/biz")
HOME = Path.home()
DATA = HOME / ".local/share/biz"
DATA.mkdir(parents=True, exist_ok=True)
LAYOUT = json.loads((ROOT/"layout.json").read_text())
NAMES = dict(calc="Hesap Makinesi", editor="Metin Düzenleyici", clock="Saat",
             files="Dosyalar", photos="Fotoğraflar", settings="Sistem Ayarları",
             notes="Notlar", reminders="Hatırlatıcılar", media="Medya", help="Kısayollar")


def run(*args):
    subprocess.Popen([str(a) for a in args])


def button(box, text, action):
    b = Gtk.Button(label=text)
    b.connect("clicked", lambda _: action())
    box.pack_start(b, False, False, 0)
    return b


def clear(box):
    for child in box.get_children():
        child.destroy()


def column():
    return Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=7)


def scroll(parent, content):
    pane = Gtk.ScrolledWindow()
    pane.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
    pane.add(content)
    parent.pack_start(pane, True, True, 0)


def label(text):
    return Gtk.Label(label=text, xalign=0, wrap=True)


class App(Gtk.Window):
    def __init__(self, mode):
        super().__init__(title="Bız OS · "+NAMES[mode])
        self.mode = mode
        self.get_style_context().add_class("gate")
        screen = self.get_screen()
        width = min(1250 if mode == "photos" else 940, screen.get_width()-58)
        self.set_default_size(width, min(740, screen.get_height()-190))
        self.set_position(Gtk.WindowPosition.CENTER)
        self.connect("destroy", Gtk.main_quit)
        if mode in ("calc", "editor", "clock"):
            from utilities import Calculator, Editor, clock
            w, h = {"calc": (230, 399), "editor": (800, 520), "clock": (360, 430)}[mode]
            self.set_default_size(w, h)
            self.set_resizable(mode == "editor")
            self.add({"calc": Calculator, "editor": lambda: Editor(self), "clock": clock}[mode]())
            return
        row = Gtk.Box(spacing=10)
        self.add(row)
        self.side = column()
        self.side.set_size_request(162, -1)
        self.side.get_style_context().add_class("side")
        row.pack_start(self.side, False, False, 0)
        self.main = column()
        self.main.set_border_width(9)
        row.pack_start(self.main, True, True, 0)
        self.tools = Gtk.Box(spacing=6)
        self.tools.set_size_request(-1, LAYOUT["PHOTO_HEADER"])
        self.main.pack_start(self.tools, False, False, 0)
        self.tools.add(label(NAMES[mode]))
        self.status = label("")
        self.main.pack_end(self.status, False, False, 0)
        if mode in ("files", "photos"):
            self.browser()
        elif mode in ("notes", "reminders"):
            self.notes()
        elif mode == "settings":
            self.settings()
        elif mode == "media":
            self.media()
        else:
            self.main.add(label("Super + Boşluk    Uygulamalar\nSuper + Tab    Pencereler\n"
                                "Super + E    Dosyalar\nSuper + P    Fotoğraflar\n"
                                "Super + N    Notlar\nSuper + A    Sistem Ayarları\n"
                                "Ctrl + Alt + T    Terminal\nAlt + F4    Kapat"))

    def browser(self):
        self.history = []
        self.index = -1
        self.generation = 0
        self.compact = False
        self.path = HOME
        for text, path in [("Ev", HOME), ("Masaüstü", HOME/"Desktop"),
                           ("Resimler", HOME/"Pictures"), ("İndirilenler", HOME/"Downloads"),
                           ("Duvar kâğıtları", ROOT)]:
            if path.parent == HOME:
                path.mkdir(exist_ok=True)
            button(self.side, text, lambda p=path: self.visit(p))
        button(self.side, "Çöp Kutusu", lambda: run("pcmanfm", "trash:///"))
        button(self.side, "Dosya işlemleri", lambda: run("pcmanfm", self.path))
        button(self.tools, "‹", lambda: self.back(-1))
        button(self.tools, "›", lambda: self.back(1))
        button(self.tools, "↑", lambda: self.visit(self.path.parent))
        button(self.tools, "−", lambda: self.zoom(True))
        button(self.tools, "+", lambda: self.zoom(False))
        self.query = Gtk.SearchEntry()
        self.query.set_placeholder_text("Ara")
        self.query.set_width_chars(12)
        self.query.connect("search-changed", lambda _: self.refresh())
        self.tools.pack_end(self.query, False, False, 0)
        self.grid = Gtk.FlowBox()
        self.grid.set_valign(Gtk.Align.START)
        self.grid.set_column_spacing(13)
        self.grid.set_row_spacing(13)
        self.grid.set_homogeneous(True)
        self.grid.set_min_children_per_line(1)
        self.grid.set_max_children_per_line(32)
        self.connect("size-allocate", self.fit_grid)
        self.grid.set_activate_on_single_click(False)
        self.grid.connect("child-activated", lambda _, c: self.open_path(c.path))
        scroll(self.main, self.grid)
        self.visit(ROOT if self.mode=="photos" else HOME)

    def fit_grid(self, *_):
        width = min(4096, max(320, self.get_allocated_width()))
        cols, _ = LAYOUT["PHOTO_GRID"][width][int(self.compact)]
        if self.grid.get_max_children_per_line() != cols:
            self.grid.set_max_children_per_line(cols)

    def visit(self, path):
        self.history[self.index+1:] = [path]
        self.index += 1
        self.path = path
        self.refresh()

    def back(self, delta):
        if 0 <= self.index+delta < len(self.history):
            self.index += delta
            self.path = self.history[self.index]
            self.refresh()

    def zoom(self, compact):
        self.compact = compact
        self.fit_grid()
        self.refresh()

    def open_path(self, path):
        if path.is_dir():
            self.visit(path)
        elif self.mode == "photos":
            run("ristretto", path)
        else:
            try:
                Gio.AppInfo.launch_default_for_uri(path.as_uri(), None)
            except GLib.Error as exc:
                self.status.set_text(exc.message)

    def refresh(self):
        self.generation += 1
        clear(self.grid)
        try:
            paths = sorted((p for p in self.path.iterdir() if not p.name.startswith(".")
                            and self.query.get_text().casefold() in p.name.casefold()),
                           key=lambda p: (not p.is_dir(), p.name.casefold()))
        except OSError as exc:
            self.status.set_text(str(exc))
            return
        if self.mode == "photos":
            paths = [p for p in paths if p.suffix.lower() in (".jpg", ".png", ".jpeg", ".webp") or
                     (p.is_dir() and self.path != ROOT)]
        self.status.set_text(f"{self.path}   ·   {len(paths)} öğe")
        GLib.idle_add(self.populate, iter(paths), self.generation)

    def populate(self, paths, generation):
        if generation != self.generation:
            return False
        p = next(paths, None)
        if p is None:
            return False
        size = 84 if self.compact else 132
        tile = column()
        tile.set_size_request(size, size)
        if p.suffix.lower() in (".jpg", ".png", ".jpeg", ".webp") and p.is_file():
            try:
                image = Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_scale(str(p), size, size, True))
            except GLib.Error:
                image = Gtk.Image.new_from_icon_name("image-missing", Gtk.IconSize.DIALOG)
        elif p.is_dir():
            image = Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_scale(
                str(ROOT/"tahoe/folder default.png"), 68, 68, True))
        else:
            image = Gtk.Image.new_from_icon_name("text-x-generic", Gtk.IconSize.DIALOG)
        tile.pack_start(image, True, True, 0)
        if self.mode != "photos" or p.is_dir():
            tile.add(Gtk.Label(label=p.name[:15]))
        child = Gtk.FlowBoxChild()
        child.path = p
        child.set_tooltip_text(p.name)
        child.add(tile)
        self.grid.add(child)
        child.show_all()
        return True

    def notes(self):
        self.store = DATA/self.mode
        self.store.mkdir(exist_ok=True)
        self.current = None
        self.list = Gtk.ListBox()
        scroll(self.side, self.list)
        self.text = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR)
        self.text.set_left_margin(12)
        self.text.set_top_margin(10)
        scroll(self.main, self.text)
        self.buffer = self.text.get_buffer()
        self.buffer.connect("changed", self.save)
        self.list.connect("row-activated", lambda _, row: self.select(row))
        button(self.tools, "Yeni", self.new_note)
        if self.mode == "reminders":
            button(self.tools, "Tamamlandı", self.toggle)
        for path in sorted(self.store.glob("*.txt")):
            self.add_row(path)
        if self.list.get_children():
            self.select(self.list.get_children()[0])
        else:
            self.new_note()

    def toggle(self):
        value = self.buffer.get_text(*self.buffer.get_bounds(), True)
        self.buffer.set_text(value[2:] if value.startswith("✓ ") else "✓ "+value)

    def add_row(self, path):
        row = Gtk.ListBoxRow()
        row.path = path
        row.add(label(path.read_text()[:15] or "Yeni"))
        self.list.add(row)
        row.show_all()
        return row

    def new_note(self):
        path = self.store/f"{time.time_ns()}.txt"
        path.touch(exist_ok=False)
        self.select(self.add_row(path))

    def select(self, row):
        self.current = None
        self.buffer.set_text(row.path.read_text())
        self.current = row
        self.list.select_row(row)
        self.text.grab_focus()

    def save(self, buf):
        if self.current:
            value = buf.get_text(*buf.get_bounds(), True)
            try:
                tmp = self.current.path.with_suffix(".tmp")
                tmp.write_text(value)
                tmp.replace(self.current.path)
                self.current.get_child().set_text(value[:15] or "Yeni")
                self.status.set_text("Canlı oturuma kaydedildi")
            except OSError as exc:
                self.status.set_text(str(exc))

    def settings(self):
        panel = column()
        scroll(self.main, panel)
        def page(name):
            clear(panel)
            panel.add(label(name))
            if name == "Duvar kâğıdı":
                for file in ("baker-beach.jpg", "strait.png"):
                    pic = Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_scale(
                        str(ROOT/file), 250, 140, True))
                    b = button(panel, "", lambda f=file: run("feh", "--no-fehbg", "--bg-fill", ROOT/f))
                    b.set_image(pic)
                    b.set_always_show_image(True)
            elif name == "Görünüm":
                button(panel, "Tema ve yazı tipi", lambda: run("lxappearance"))
                button(panel, "Ekran çözünürlüğü", lambda: run("arandr"))
            elif name == "Sistem":
                panel.add(label("Bız OS Linux Live\nDebian 13 · Openbox\nOturum kapandığında değişiklikler kaybolur."))
                button(panel, "Sistem izleyici", lambda: run("xfce4-taskmanager"))
                button(panel, "Klavye kısayolları", lambda: run("python3", ROOT/"apps.py", "help"))
            else:
                for key, title in [("tr","Türkçe Q"), ("us","ABD")]:
                    button(panel, title, lambda k=key: run("setxkbmap", k))
            panel.show_all()
        for name in ("Görünüm", "Duvar kâğıdı", "Klavye", "Sistem"):
            button(self.side, name, lambda n=name: page(n))
        page("Görünüm")

    def media(self):
        def choose():
            dialog = Gtk.FileChooserDialog(title="Medya aç", transient_for=self, action=Gtk.FileChooserAction.OPEN)
            dialog.add_buttons("Vazgeç", Gtk.ResponseType.CANCEL, "Oynat", Gtk.ResponseType.OK)
            if dialog.run() == Gtk.ResponseType.OK:
                name = dialog.get_filename()
                button(self.main, Path(name).name, lambda: run("mpv", "--force-window", "--", name))
                self.show_all()
                run("mpv", "--force-window", "--", name)
            dialog.destroy()
        button(self.side, "Dosya aç", choose)
        self.main.add(label("Yerel müzik veya video dosyası seçin."))


if __name__ == "__main__":
    app = App(sys.argv[1])
    app.show_all()
    Gtk.main()
