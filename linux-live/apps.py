"""Bız OS live session applications. All user content stays in the live home."""
from pathlib import Path
from datetime import datetime
import json
import subprocess
import sys
import time

import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GdkPixbuf, GLib, Gio, Gdk, GObject
from windows import decorate

ROOT = Path("/usr/share/biz")
HOME = Path.home()
DATA = HOME / ".local/share/biz"
DATA.mkdir(parents=True, exist_ok=True)
LAYOUT = json.loads((ROOT/"layout.json").read_text())
NAMES = dict(calc="Hesap Makinesi", editor="Metin Düzenleyici", clock="Saat",
             calendar="Takvim", monitor="Görevler",
             files="Dosyalar", photos="Fotoğraflar", settings="Sistem Ayarları",
             notes="Notlar", reminders="Hatırlatıcılar", media="Medya", help="Kısayollar")


def run(*args):
    subprocess.Popen([str(a) for a in args])


def button(box, text, action):
    b = Gtk.Button(label=text)
    if box.get_style_context().has_class("side"):
        b.get_child().set_xalign(0)
        def choose(_):
            for other in box.get_children():
                other.get_style_context().remove_class("chosen")
            b.get_style_context().add_class("chosen")
        b.connect("clicked", choose)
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
        w, h = {"photos": (1250,780), "settings": (840,690), "files": (1004,668),
                "notes": (948,635), "reminders": (850,570)}.get(mode, (880,580))
        self.set_default_size(min(w,screen.get_width()-58), min(h,screen.get_height()-190))
        self.set_position(Gtk.WindowPosition.CENTER)
        self.connect("destroy", Gtk.main_quit)
        if mode in ("calc", "editor", "clock"):
            from utilities import Calculator, Editor, clock
            w, h = {"calc": (230, 399), "editor": (800, 520), "clock": (360, 430)}[mode]
            self.set_default_size(w, h)
            self.set_resizable(mode == "editor")
            decorate(self)
            self.add({"calc": Calculator, "editor": lambda: Editor(self), "clock": clock}[mode]())
            return
        row = Gtk.Box(spacing=10)
        self.add(row)
        self.side = column()
        sidebar = {"settings": 226, "files": 210, "notes": 202}.get(mode,162)
        self.side.set_size_request(sidebar, -1)
        self.side.get_style_context().add_class("side")
        row.pack_start(self.side, False, False, 0)
        self.main = column()
        self.main.set_border_width(9)
        row.pack_start(self.main, True, True, 0)
        self.tools = Gtk.Box(spacing=6)
        self.tools.set_size_request(-1, LAYOUT["PHOTO_HEADER"])
        decorate(self, self.tools, sidebar)
        self.heading = label(NAMES[mode])
        self.heading.get_style_context().add_class("heading")
        self.tools.add(self.heading)
        self.status = label("")
        self.main.pack_end(self.status, False, False, 0)
        if mode == "calendar":
            from organizer import agenda
            agenda(self,DATA,button,label,clear,scroll)
        elif mode == "monitor":
            from organizer import monitor
            monitor(self,button,label,scroll)
        elif mode in ("files", "photos"):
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
        section = label("Favoriler" if self.mode == "files" else "Arşiv")
        section.get_style_context().add_class("section")
        self.side.add(section)
        places = [("Ev", HOME, "user-home")]
        for name, key, icon in [("Masaüstü","DESKTOP","user-desktop"), ("Belgeler","DOCUMENTS","folder-documents"),
                                ("Resimler","PICTURES","folder-pictures"), ("İndirilenler","DOWNLOAD","folder-download"),
                                ("Müzik","MUSIC","folder-music"), ("Videolar","VIDEOS","folder-videos")]:
            value = GLib.get_user_special_dir(getattr(GLib.UserDirectory, "DIRECTORY_"+key))
            path = Path(value) if value else HOME/name
            if path.is_dir() and path != HOME:
                places.append((name,path,icon))
        places.append(("Duvar kâğıtları", ROOT, "image-x-generic"))
        for text, path, icon in places:
            item = button(self.side, text, lambda p=path: self.visit(p))
            item.set_image(Gtk.Image.new_from_icon_name(icon+"-symbolic", Gtk.IconSize.MENU))
            item.set_always_show_image(True)
            item.set_alignment(0, .5)
            if path == (HOME if self.mode=="files" else ROOT):
                item.get_style_context().add_class("chosen")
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
        self.views = Gtk.Stack()
        self.main.pack_start(self.views, True, True, 0)
        pane = Gtk.ScrolledWindow()
        pane.add(self.grid)
        self.views.add_named(pane, "grid")
        self.model = Gtk.ListStore(str, str, str, str, str, str, GObject.TYPE_INT64, float)
        self.table = Gtk.TreeView(model=self.model)
        for i, name in enumerate(("Ad", "Boyut", "Tür", "Değiştirilme")):
            renderer = Gtk.CellRendererText(ypad=8)
            col = Gtk.TreeViewColumn(name)
            if i == 0:
                image = Gtk.CellRendererPixbuf(xpad=8)
                col.pack_start(image,False)
                col.add_attribute(image,"icon-name",5)
            col.pack_start(renderer,True)
            col.add_attribute(renderer,"text",i)
            col.set_expand(i == 0)
            col.set_resizable(True)
            col.set_sort_column_id((0,6,2,7)[i])
            self.table.append_column(col)
        self.table.connect("row-activated", lambda _, path, col: self.open_path(Path(self.model[path][4])))
        pane = Gtk.ScrolledWindow()
        pane.add(self.table)
        self.views.add_named(pane, "list")
        self.views.show_all()
        self.listing = self.mode == "files"
        button(self.tools, "☷", self.switch_view)
        self.connect("key-press-event", self.preview)
        self.visit(ROOT if self.mode=="photos" else HOME)

    def switch_view(self):
        self.listing = not self.listing
        self.refresh()

    def preview(self, _, event):
        if event.keyval != Gdk.KEY_space or self.query.has_focus():
            return False
        if self.listing:
            model, it = self.table.get_selection().get_selected()
            if it is None:
                return False
            path = Path(model[it][4])
        else:
            selection = self.grid.get_selected_children()
            if not selection:
                return False
            path = selection[0].path
        dialog = Gtk.Dialog(title=path.name, transient_for=self, modal=True)
        dialog.add_button("Kapat", Gtk.ResponseType.CLOSE)
        try:
            if path.suffix.lower() in (".jpg",".jpeg",".png",".webp"):
                widget = Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_scale(
                    str(path), min(960,self.get_screen().get_width()-100), min(630,self.get_screen().get_height()-160), True))
            elif path.is_file():
                with path.open("rb") as f:
                    content = f.read(4096)
                widget = label(content.decode("utf-8",errors="replace").replace(chr(0)," ")[:1000])
                widget.set_max_width_chars(72)
                widget.set_lines(20)
            else:
                widget = label(str(path))
        except (OSError, GLib.Error) as err:
            widget = label(str(err))
        dialog.get_content_area().add(widget)
        dialog.show_all()
        dialog.run()
        dialog.destroy()
        return True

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
        self.listing = False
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
        self.model.clear()
        self.views.set_visible_child_name("list" if self.listing else "grid")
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
        if self.listing:
            self.views.set_visible_child_name("list")
        GLib.idle_add(self.populate, iter(paths), self.generation)

    def populate(self, paths, generation):
        if generation != self.generation:
            return False
        p = next(paths, None)
        if p is None:
            return False
        if self.listing:
            try:
                info = p.stat()
                directory = p.is_dir()
                self.model.append([p.name, "—" if directory else GLib.format_size(info.st_size),
                                   "Klasör" if directory else p.suffix[1:].upper() or "Dosya",
                                   datetime.fromtimestamp(info.st_mtime).strftime("%d %b %Y  %H:%M"), str(p),
                                   "folder" if directory else "text-x-generic", info.st_size,
                                   float(info.st_mtime)])
            except (OSError, ValueError, OverflowError):
                pass
            return True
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
        panel.set_border_width(14)
        scroll(self.main, panel)
        search = Gtk.SearchEntry()
        search.set_placeholder_text("Ayarlarda ara")
        search.set_width_chars(13)
        self.side.add(search)
        def search_items(entry):
            for child in self.side.get_children():
                if isinstance(child, Gtk.Button):
                    child.set_visible(entry.get_text().casefold() in child.get_label().casefold())
        search.connect("search-changed", search_items)

        def wallpaper(file):
            (HOME/".config/biz-wallpaper").write_text(file)
            run("feh", "--no-fehbg", "--bg-fill", ROOT/file)

        def page(name):
            clear(panel)
            self.heading.set_text(name)
            if name == "Duvar kâğıdı":
                for file in ("strait.png","baker-beach.jpg"):
                    pic = Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_scale(
                        str(ROOT/file), 250, 140, True))
                    b = button(panel, "", lambda f=file: wallpaper(f))
                    b.set_image(pic)
                    b.set_always_show_image(True)
            elif name == "Görünüm":
                panel.add(label("Liquid Glass"))
                preview = button(panel, "Golden Gate", lambda: page("Duvar kâğıdı"))
                preview.set_image_position(Gtk.PositionType.TOP)
                preview.set_image(Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_scale(
                    str(ROOT/"strait.png"), 345, 175, True)))
                preview.set_always_show_image(True)
                button(panel, "Tema ve yazı tipi", lambda: run("lxappearance"))
                button(panel, "Ekran çözünürlüğü", lambda: run("arandr"))
            elif name == "Masaüstü ve Dock":
                panel.add(label("Dock büyütmesi"))
                scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 65, 1)
                pref = HOME/".config/biz-zoom"
                scale.set_value(int(pref.read_text()) if pref.exists() and pref.read_text().isdigit() else 52)
                scale.connect("value-changed", lambda s: pref.write_text(str(round(s.get_value()))))
                panel.add(scale)
                def measure():
                    stats = HOME/".cache/biz-frames"
                    self.status.set_text(stats.read_text() if stats.is_file() else "Önce imleci Dock üzerinde hareket ettirin.")
                button(panel, "Son Dock animasyonunu ölç", measure)
                panel.add(label("Ölçüm yalnızca Dock çizim döngüsünü kapsar."))
            elif name == "Sistem":
                panel.add(label("Bız OS Linux Live\nDebian 13 · Openbox\nOturum kapandığında değişiklikler kaybolur."))
                button(panel, "Sistem izleyici", lambda: run("python3",ROOT/"apps.py","monitor"))
                button(panel, "Klavye kısayolları", lambda: run("python3", ROOT/"apps.py", "help"))
            else:
                for key, title in [("tr","Türkçe Q"), ("us","ABD")]:
                    button(panel, title, lambda k=key: run("setxkbmap", k))
            panel.show_all()
        for name, icon in [("Görünüm","preferences-desktop-theme"),("Masaüstü ve Dock","preferences-desktop"),
                           ("Duvar kâğıdı","preferences-desktop-wallpaper"),("Klavye","input-keyboard"),
                           ("Sistem","computer")]:
            b = button(self.side, name, lambda n=name: page(n))
            b.set_image(Gtk.Image.new_from_icon_name(icon,Gtk.IconSize.BUTTON))
            b.set_always_show_image(True)
            b.set_alignment(0, .5)
            if name == "Görünüm":
                b.get_style_context().add_class("chosen")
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
