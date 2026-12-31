"""X11 window actions shared by the menu bar and Dock."""
import datetime
import json
import subprocess
import sys
from pathlib import Path

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("Wnck", "3.0")
from gi.repository import Gtk, Gdk, GLib, Wnck
from Xlib import display, Xatom
from glass import Strip

ROOT = Path("/usr/share/biz")
HEIGHT = json.loads((ROOT/"layout.json").read_text())["BAR"]
screen = Wnck.Screen.get_default()
screen.force_update()


def windows():
    return [w for w in screen.get_windows_stacked() if not w.is_skip_tasklist()]


def show(w):
    stamp = Gtk.get_current_event_time()
    workspace = w.get_workspace()
    if workspace and workspace != screen.get_active_workspace():
        workspace.activate(stamp)
    if w.is_minimized():
        w.unminimize(stamp)
    w.activate(stamp)


def reserve(widget, top=0, bottom=0):
    gi.require_version("GdkX11", "3.0")
    from gi.repository import GdkX11
    client = display.Display()
    window = client.create_resource_object("window", GdkX11.X11Window.get_xid(widget.get_window()))
    window.change_property(client.intern_atom("_NET_WM_STRUT"), Xatom.CARDINAL, 32, [0,0,top,bottom])
    client.sync()
    client.close()


def run(*args):
    subprocess.Popen(args)


def keypress(key):
    GLib.timeout_add(130, lambda: run("xdotool", "key", "--clearmodifiers", key))


def overview():
    panel = Gtk.Window(title="Pencereler")
    panel.set_position(Gtk.WindowPosition.CENTER)
    panel.set_border_width(15)
    panel.set_keep_above(True)
    panel.connect("destroy", Gtk.main_quit)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
    panel.add(box)
    spaces = Gtk.Box(spacing=4)
    box.add(spaces)
    for space in screen.get_workspaces():
        button = Gtk.Button(label=str(space.get_number()+1))
        button.connect("clicked", lambda _, ws=space: (ws.activate(Gtk.get_current_event_time()), panel.destroy()))
        spaces.add(button)
    for w in reversed(windows()):
        button = Gtk.Button(label=w.get_name()[:54])
        button.set_image(Gtk.Image.new_from_pixbuf(w.get_icon()))
        button.set_always_show_image(True)
        button.connect("clicked", lambda _, target=w: (show(target), panel.destroy()))
        box.add(button)
    return panel


class Bar(Gtk.Window):
    def __init__(self):
        super().__init__()
        self.set_type_hint(Gdk.WindowTypeHint.DOCK)
        self.set_name("bar")
        self.set_decorated(False)
        self.set_keep_above(True)
        self.set_accept_focus(False)
        self.stick()
        visual = self.get_screen().get_rgba_visual()
        if visual:
            self.set_visual(visual)
        self.set_default_size(self.get_screen().get_width(), HEIGHT)
        self.strip = Strip(self, HEIGHT)
        self.connect("draw", self.glass)
        self.move(0, 0)
        self.connect("realize", lambda win: reserve(win, top=HEIGHT))
        self.box = Gtk.Box()
        self.add(self.box)
        self.menu = None
        self.active = None
        self.item("Bız OS", lambda: [
            ("Bız OS Hakkında", lambda: run("python3", str(ROOT/"dock.py"), "--about")),
            ("Uygulamalar", self.launcher),
            ("Sistem Ayarları", lambda: self.open_app("settings")),
            ("Oturumu kapat", lambda: run("openbox", "--exit"))])
        self.title = self.item("Masaüstü", self.window_menu)
        self.item("Dosya", lambda: [
            ("Dosyalar", lambda: self.open_app("files")),
            ("Yeni not", lambda: self.open_app("notes")),
            ("Ekran görüntüsü", lambda: run("scrot", "-d", "1", str(Path.home()/"Bız-%Y%m%d-%H%M%S.png")))])
        self.item("Düzen", lambda: [(text, lambda k=key: keypress(k)) for text, key in
                                    [("Kes", "ctrl+x"), ("Kopyala", "ctrl+c"), ("Yapıştır", "ctrl+v"), ("Tümünü seç", "ctrl+a")]])
        self.item("Pencere", self.window_menu)
        self.item("Yardım", lambda: [("Kısayollar", lambda: self.open_app("help"))])
        self.clock = self.item("", lambda: [("Takvim", lambda: run("gnome-calendar")),
                                             ("Saat", lambda: run("gnome-clocks"))], True)
        self.item("Ayarlar", lambda: [("Görünüm", lambda: self.open_app("settings")),
                                       ("Etkinlik", lambda: run("xfce4-taskmanager"))], True)
        self.item("⌕", lambda: [("Uygulama ara", self.launcher)], True)
        screen.connect("active-window-changed", self.changed)
        self.changed()
        self.tick()
        GLib.timeout_add_seconds(5, self.tick)

    def glass(self, widget, cr):
        self.strip.draw(cr, 0, 0, self.strip.width, HEIGHT, 0)
        return False

    def launcher(self):
        run("python3", str(ROOT/"dock.py"), "--apps")

    def open_app(self, app):
        run("python3", str(ROOT/"apps.py"), app)

    def changed(self, *_):
        win = screen.get_active_window()
        if win and win.is_skip_tasklist():
            return
        self.active = win
        title = "Masaüstü"
        if win:
            title = win.get_name() or title
            if title.startswith("Bız OS · "):
                title = title[9:]
            elif win.get_application():
                title = win.get_application().get_name() or title
        self.title.set_label(title[:20])

    def tick(self):
        self.clock.set_label(datetime.datetime.now().strftime("%a %d %b  %H:%M"))
        return True

    def window_menu(self):
        w = self.active
        items = [("Tüm pencereler", lambda: run("python3", str(ROOT/"shell.py"), "--overview"))]
        if w:
            items += [("Küçült", w.minimize), ("Geri yükle" if w.is_maximized() else "Büyüt",
                       w.unmaximize if w.is_maximized() else w.maximize),
                      ("Kapat", lambda: w.close(Gtk.get_current_event_time()))]
        return items + [(win.get_name()[:55], lambda target=win: show(target)) for win in windows()]

    def item(self, title, make, right=False):
        button = Gtk.Button(label=title)
        button.set_focus_on_click(False)
        def popup(anchor):
            self.menu = Gtk.Menu()
            for label, action in make():
                entry = Gtk.MenuItem(label=label)
                entry.connect("activate", lambda _, f=action: f())
                self.menu.append(entry)
            self.menu.show_all()
            self.menu.popup_at_widget(anchor, Gdk.Gravity.SOUTH_WEST, Gdk.Gravity.NORTH_WEST, None)
        button.connect("clicked", popup)
        pack = self.box.pack_end if right else self.box.pack_start
        pack(button, False, False, 0)
        return button


if __name__ == "__main__":
    window = overview() if "--overview" in sys.argv else Bar()
    window.show_all()
    Gtk.main()
