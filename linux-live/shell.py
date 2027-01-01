"""X11 window actions shared by the menu bar and Dock."""
import datetime
import json
import subprocess
import sys
from pathlib import Path

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("Wnck", "3.0")
from gi.repository import Gtk, Gdk, GLib, Wnck, GdkPixbuf, Pango
from Xlib import display, Xatom
from glass import Strip, lib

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
    gi.require_version("GdkX11","3.0")
    from gi.repository import GdkX11
    candidates = list(reversed(windows()))
    panel = Gtk.Window(title="Pencereler")
    panel.set_position(Gtk.WindowPosition.CENTER)
    panel.get_style_context().add_class("gate")
    panel.set_decorated(False)
    panel.fullscreen()
    panel.set_keep_above(True)
    panel.connect("destroy", Gtk.main_quit)
    panel.connect("key-press-event", lambda _, e: panel.destroy() if e.keyval==Gdk.KEY_Escape else False)
    box = Gtk.Fixed()
    panel.add(box)
    spaces = Gtk.Box(spacing=10)
    box.put(spaces,24,25)
    close = Gtk.Button(label="Pencereler   ×")
    close.connect("clicked",lambda *_: panel.destroy())
    spaces.add(close)
    for space in screen.get_workspaces():
        button = Gtk.Button(label="Masaüstü "+str(space.get_number()+1))
        button.connect("clicked", lambda _, ws=space: (ws.activate(Gtk.get_current_event_time()), panel.destroy()))
        spaces.add(button)
    table = json.loads((ROOT/"layout.json").read_text())["OVERVIEW"]
    width,height = panel.get_screen().get_width(),panel.get_screen().get_height()
    pages = Gtk.Stack()
    pages.set_size_request(width,height-80)
    box.put(pages,0,80)
    for start in range(0,max(1,len(candidates)),12):
        group = candidates[start:start+12]
        grid = Gtk.Fixed()
        pages.add_named(grid,str(start))
        if not group:
            grid.put(Gtk.Label(label="Açık pencere yok"),40,35)
        if len(candidates)>12:
            page = Gtk.Button(label=str(start//12+1))
            page.connect("clicked",lambda _,key=str(start):pages.set_visible_child_name(key))
            spaces.add(page)
        offset = len(group)*(len(group)-1)//2
        for idx,w in enumerate(group):
            x,y,bw,bh = table[offset+idx]
            bw,bh = int(bw*width/1920),int(bh*(height-80)/972)
            button = Gtk.Button()
            button.set_size_request(bw,bh)
            content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=5)
            button.add(content)
            preview = w.get_icon()
            if not w.is_minimized() and w.is_on_workspace(screen.get_active_workspace()):
                display = Gdk.Display.get_default()
                display.error_trap_push()
                try:
                    foreign = GdkX11.X11Window.foreign_new_for_display(display,w.get_xid())
                    if foreign and foreign.get_width()*foreign.get_height() <= 4096000:
                        snap = Gdk.pixbuf_get_from_window(foreign,0,0,foreign.get_width(),foreign.get_height())
                        if snap:
                            ratio = min((bw-40)/snap.get_width(),(bh-55)/snap.get_height(),1)
                            preview = snap.scale_simple(max(1,int(snap.get_width()*ratio)),
                                max(1,int(snap.get_height()*ratio)),GdkPixbuf.InterpType.BILINEAR)
                finally:
                    display.error_trap_pop_ignored()
            content.pack_start(Gtk.Image.new_from_pixbuf(preview),True,True,0)
            caption = Gtk.Label(label=w.get_name())
            caption.set_ellipsize(Pango.EllipsizeMode.END)
            content.add(caption)
            button.connect("clicked", lambda _, target=w: (show(target), panel.destroy()))
            grid.put(button,int(x*width/1920),int((y-108)*(height-80)/972))
    start_time = GLib.get_monotonic_time()
    def fade(widget, clock):
        t = max(0,(clock.get_frame_time()-start_time)/180000)
        widget.set_opacity(lib.transition(t))
        return t<1
    panel.add_tick_callback(fade)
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
        self.clock = self.item("", lambda: [("Takvim", lambda: self.open_app("calendar")),
                                             ("Saat", lambda: self.open_app("clock"))], True)
        self.item("Ayarlar", lambda: [("Görünüm", lambda: self.open_app("settings")),
                                       ("Etkinlik", lambda: self.open_app("monitor"))], True)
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
        self.strip.invalidate()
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
    import activation
    endpoint = activation.claim("overview" if "--overview" in sys.argv else "menubar")
    window = overview() if "--overview" in sys.argv else Bar()
    if "--overview" in sys.argv:
        activation.listen(endpoint,window)
    window.show_all()
    Gtk.main()
