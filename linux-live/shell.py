"""X11 window actions shared by the menu bar and Dock."""
import datetime
import math
import cairo
import json
import subprocess
import sys
from pathlib import Path

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("Wnck", "3.0")
from gi.repository import Gtk, Gdk, GLib, Wnck, GdkPixbuf, Pango
from Xlib import display, Xatom
from glass import Strip, lib, controls, Panels
import documents as docs
import menus

ROOT = Path("/usr/share/biz")
HEIGHT = json.loads((ROOT/"layout.json").read_text())["BAR"]
screen = Wnck.Screen.get_default()
screen.force_update()


def windows():
    return [w for w in screen.get_windows_stacked() if not w.is_skip_tasklist()]


def minimize(w):
    if (w.get_name() or "").startswith("Bız OS · "):
        from apps import NAMES
        from activation import send
        for key,name in [*NAMES.items(),("--apps","Uygulamalar")]:
            if w.get_name()=="Bız OS · "+name and send(key,b"minimize"):
                return
    w.minimize()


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
    from appearance import Theme
    panel.theme = Theme(panel)
    panel.mode = "overview"
    panel.surface = Panels(panel,(box,1,16))
    controls(panel)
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
    from backdrop import thumbnail
    previews = []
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
            image = Gtk.Image.new_from_pixbuf(w.get_icon())
            previews.append((w,image,max(32,bw-40),max(32,bh-55)))
            content.pack_start(image,True,True,0)
            caption = Gtk.Label(label=w.get_name())
            caption.set_ellipsize(Pango.EllipsizeMode.END)
            content.add(caption)
            button.connect("clicked", lambda _, target=w: (show(target), panel.destroy()))
            def actions(widget,event,target=w):
                if event.button!=3:
                    return False
                moves = [("Masaüstü "+str(space.get_number()+1),
                          lambda ws=space:target.move_to_workspace(ws)) for space in screen.get_workspaces()]
                return menus.popup(panel,event,[("Masaüstüne Taşı",moves),None,
                    ("Kapat",lambda:target.close(Gtk.get_current_event_time()))])
            button.connect("button-press-event",actions)
            grid.put(button,int(x*width/1920),int((y-108)*(height-80)/972))
    def update():
        if not panel.get_mapped():
            return False
        if previews:
            row = previews.pop(0)
            win,image,w,h = row
            if win in screen.get_windows():
                previews.append(row)
                if image.get_mapped():
                    pix = thumbnail(win,w,h)
                    if pix:
                        image.set_from_pixbuf(pix)
        return bool(previews)
    panel.connect("map",lambda *_:GLib.timeout_add(220,update))
    start_time = GLib.get_monotonic_time()
    def fade(widget, clock):
        t = max(0,(clock.get_frame_time()-start_time)/180000)
        widget.set_opacity(lib.transition(t))
        return t<1
    panel.add_tick_callback(fade)
    return panel


def status_glyph(name):
    """Path icons at menu text scale, independent of the installed icon theme."""
    area = Gtk.DrawingArea()
    area.set_size_request(19,18)
    def paint(widget,cr):
        cr.translate(0,(widget.get_allocated_height()-18)/2)
        cr.set_source_rgb(.96,.96,.97)
        cr.set_line_width(1.8)
        cr.set_line_cap(cairo.LINE_CAP_ROUND)
        if name=="moon":
            cr.push_group()
            cr.arc(9.5,9,8.7,0,math.tau)
            cr.fill()
            cr.set_operator(cairo.OPERATOR_CLEAR)
            cr.arc(14,4,7.6,0,math.tau)
            cr.fill()
            cr.pop_group_to_source()
            cr.set_operator(cairo.OPERATOR_OVER)
            cr.paint()
        elif name=="search":
            cr.arc(8,7.5,5.9,0,math.tau)
            cr.move_to(12.3,12)
            cr.line_to(17,16.7)
            cr.stroke()
        else:
            from desktop import rounded
            for y,x in ((1.5,14),(10.5,5)):
                rounded(cr,1.5,y,16,6,3)
                cr.set_line_width(1.4)
                cr.stroke()
                cr.arc(x,y+3,1.65,0,math.tau)
                cr.fill()
        return True
    area.connect("draw",paint)
    return area


class Bar(Gtk.Window):
    def __init__(self):
        super().__init__()
        self.set_type_hint(Gdk.WindowTypeHint.DOCK)
        self.set_name("bar")
        self.set_app_paintable(True)
        self.offline = False
        if self.get_screen().get_width()<1150:
            self.get_style_context().add_class("compact")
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
        self.left,self.right = Gtk.MenuBar(),Gtk.Box(spacing=1)
        self.left.highlight = menus.Highlight(self.left,True)
        self.panel = None
        self.box.pack_start(self.left,False,False,12)
        self.box.pack_end(self.right,False,False,6)
        self.menu = None
        self.active = None
        logo = self.item("B", lambda: [
            ("Bız OS Hakkında", lambda: run("python3", str(ROOT/"dock.py"), "--about")),
            ("Uygulama Mağazası",lambda:run("gnome-software")),
            None,("Sistem Ayarları…", lambda: self.open_app("settings"),"Super+A"),
            ("Uygulamalar", self.launcher,"Super+Boşluk"),
            ("Görevler", lambda: self.open_app("monitor"),"Super+F7"),
            None,("Pencereler",self.overview,"Super+Tab"),
            ("Ekranı Kilitle",lambda:run("python3",str(ROOT/"services.py"),"lock"),"Super+L"),
            ("Oturumu kapat", lambda: run("openbox", "--exit"))])
        logo.set_name("bizmark")
        self.title = self.item("Masaüstü",self.app_menu)
        self.title.set_name("frontapp")
        self.item("Dosya",self.file_menu)
        self.item("Düzen",self.edit_menu)
        self.view = self.item("Görüntü",self.view_menu)
        self.places_item = self.item("Git",self.places)
        self.view.set_no_show_all(True)
        self.places_item.set_no_show_all(True)
        self.item("Pencere", self.window_menu)
        self.item("Yardım", lambda: [("Kısayollar", lambda: self.open_app("help"))])
        def control(title,mode,icon=None):
            b = Gtk.Button()
            b.set_can_focus(False)
            b.set_tooltip_text(title)
            if icon in ("moon","switches","search"):
                b.add(status_glyph(icon))
            elif icon:
                b.set_image(Gtk.Image.new_from_icon_name(icon,Gtk.IconSize.MENU))
                b.set_always_show_image(True)
            b.connect("clicked",lambda *_:self.fly(mode))
            self.right.add(b)
            return b
        self.focus = control("Odak","center","moon")
        self.power = control("Pil","center")
        self.power.set_no_show_all(True)
        self.net = control("Ağ durumu","network","network-offline-symbolic")
        self.keyboard = control("Klavye düzeni","keyboard")
        self.keyboard.set_name("language")
        control("Spotlight","search","search")
        control("Denetim Merkezi","center","switches")
        self.clock = control("Bildirim Merkezi","notes")
        screen.connect("active-window-changed", self.changed)
        controls(self)
        self.changed()
        self.tick()
        GLib.timeout_add_seconds(1, self.tick)
        self.add_events(Gdk.EventMask.BUTTON_PRESS_MASK)
        self.connect("button-press-event",self.press)

    def island(self):
        # Keep a gap on both sides even with a long active application name.
        left,right = self.left.get_allocation(),self.right.get_allocation()
        x = (self.get_allocated_width()-160)//2
        if left.x+left.width+20<=x and x+180<=right.x:
            return x

    def press(self,_,event):
        x = self.island()
        if event.button==1 and x is not None and x<=event.x<x+160:
            self.fly("center")
            return True
        return menus.popup(self,event,self.view_menu()) if event.button==3 else False

    def fly(self,mode):
        if mode in ("keyboard","network"):
            docs.launch("settings","Klavye" if mode=="keyboard" else "Ağ")
            return
        if self.panel:
            old = self.panel
            if old.mode==mode:
                old.dismiss()
                return
            old.destroy()
        from panels import Flyout
        self.panel = Flyout(mode)
        self.panel.connect("destroy",lambda *_:setattr(self,"panel",None))
        self.panel.show_all()
        self.panel.present()

    def glass(self, widget, cr):
        from desktop import rounded
        self.strip.draw_bar(cr)
        x = self.island()
        if x is not None:
            cr.save()
            rounded(cr,x,1,160,HEIGHT-2,(HEIGHT-2)/2)
            cr.set_source_rgb(0,0,0)
            cr.fill()
            if self.offline:
                cr.arc(x+144,HEIGHT/2,4,0,math.tau)
                cr.set_source_rgb(1,.65,0)
                cr.fill()
            cr.restore()
        return False

    def launcher(self):
        run("python3", str(ROOT/"dock.py"), "--apps")

    def open_app(self, app):
        run("python3", str(ROOT/"apps.py"), app)

    def overview(self):
        run("python3",str(ROOT/"shell.py"),"--overview")

    def app_menu(self):
        if not self.active:
            return [("Masaüstünü Göster",lambda:screen.toggle_showing_desktop(True)),
                    ("Dosyalar",lambda:docs.launch("files")),("Masaüstü Ayarları…",
                     lambda:docs.launch("settings","Masaüstü ve Dock"))]
        return [("Tüm Pencereler",self.overview,"Super+Tab"),None,
                ("Küçült",lambda w=self.active:minimize(w)),
                ("Kapat",lambda w=self.active:w.close(Gtk.get_current_event_time()),"Alt+F4")]

    def file_menu(self):
        name = self.title.get_label()
        rows = []
        if not self.active:
            rows = self.desk.context()[:2]+[None]
        elif name=="Dosyalar":
            rows = [("Yeni Klasör…",lambda:docs.launch("files","new"),"Ctrl+Shift+N"),
                    ("Yeni Sekme",lambda:docs.launch("files","tab"),"Ctrl+T"),
                    ("Sekmeyi Kapat",lambda:docs.launch("files","close-tab"),"Ctrl+W"),None]
        elif name=="Terminal":
            rows = [("Yeni Sekme",lambda:keypress("ctrl+shift+t"),"Ctrl+Shift+T"),
                    ("Sekmeyi Kapat",lambda:keypress("ctrl+shift+w"),"Ctrl+Shift+W"),None]
        elif name=="Metin Düzenleyici":
            rows = [(text,lambda a=action:docs.launch("editor",a),key) for text,action,key in
                    [("Yeni","new","Ctrl+N"),("Aç…","load","Ctrl+O"),("Kaydet","save","Ctrl+S")]]+[None]
        return rows+[("Dosyalar",lambda:docs.launch("files"),"Super+E"),
                     ("Yeni Not",lambda:docs.launch("notes","new")),
                     ("Yeni Hatırlatıcı",lambda:docs.launch("reminders","new")),None,
                     ("Ekran Görüntüsü",lambda:run("scrot","-d","1",
                                               str(self.desk.folder/"Bız-%Y%m%d-%H%M%S.png")))]

    def edit_menu(self):
        if not self.active:
            import operations as ops
            files = [p for p in self.desk.selected if isinstance(p,Path) and ops.accessible(p)]
            return [("Kes",(lambda:ops.copy(files,True)) if files else None,"Ctrl+X"),
                    ("Kopyala",(lambda:ops.copy(files)) if files else None,"Ctrl+C"),
                    ("Yapıştır",lambda:ops.paste(self.desk,self.desk.folder,self.desk.refresh),"Ctrl+V"),None,
                    ("Tümünü Seç",lambda:self.desk.select(set(self.desk.items)),"Ctrl+A"),
                    ("Seçimi Kaldır",lambda:self.desk.select(set()),"Esc")]
        term = self.title.get_label()=="Terminal"
        prefix = "ctrl+shift+" if term else "ctrl+"
        keys = [("Kopyala","c"),("Yapıştır","v")] if term else [
            ("Kes","x"),("Kopyala","c"),("Yapıştır","v"),("Tümünü Seç","a")]
        return [(label,lambda k=prefix+key:keypress(k),prefix.title()+key.upper()) for label,key in keys]

    def view_menu(self):
        mode = {"Dosyalar":"files","Fotoğraflar":"photos"}.get(self.title.get_label())
        rows = []
        if mode:
            rows = [(label,lambda a=action:docs.launch(mode,a)) for label,action in
                    [("Simgeler","grid"),("Liste","list"),("Sütunlar","columns"),
                     ("Önizleme Paneli","details"),("Gizli Dosyalar","hidden"),("Yenile","reload")]]+[None]
        return rows+[("Masaüstü Simgeleri",self.desk.view_menu()),
                     ("Duvar Kâğıdı…",lambda:docs.launch("settings","Duvar kâğıdı")),
                     ("Tüm Pencereler",self.overview,"Super+Tab")]

    def places(self):
        paths = [("Ev",docs.HOME),("Masaüstü",self.desk.folder)]
        for name,key in [("Belgeler","DOCUMENTS"),("İndirilenler","DOWNLOAD"),("Resimler","PICTURES")]:
            p = GLib.get_user_special_dir(getattr(GLib.UserDirectory,"DIRECTORY_"+key))
            if p and Path(p).is_dir():
                paths.append((name,Path(p)))
        return [(n,lambda target=p:docs.launch("files",target)) for n,p in paths]+[
            None,("Uygulamalar",self.launcher)]

    def changed(self, *_):
        self.strip.invalidate()
        win = screen.get_active_window()
        if win and win.is_skip_tasklist():
            if win.get_window_type()!=Wnck.WindowType.DESKTOP:
                return
            win = None
        self.active = win
        title = "Masaüstü"
        if win:
            title = win.get_name() or title
            if title.startswith("Bız OS · "):
                title = title[9:]
            elif win.get_application():
                title = win.get_application().get_name() or title
        self.title.set_label(title[:20])
        for entry in (self.view,self.places_item):
            if entry.get_child():
                entry.get_child().show()
        self.view.set_visible(title in ("Masaüstü","Dosyalar","Fotoğraflar") and self.strip.width>=910)
        self.places_item.set_visible(title in ("Masaüstü","Dosyalar") and self.strip.width>=1020)

    def tick(self):
        now = datetime.datetime.now()
        from operations import load
        prefs = load("general")
        fmt = "%H:%M" if prefs.get("clock24",True) else "%I:%M"
        if prefs.get("seconds"):
            fmt += ":%S"
        if not prefs.get("clock24",True):
            fmt += " %p"
        self.clock.set_label(f"{now.day} "+now.strftime("%b %a  "+fmt))
        # Do not query devices on each second tick.
        if getattr(self,"last_check",0)>GLib.get_monotonic_time():
            return True
        self.last_check = GLib.get_monotonic_time()+4800000
        from viewers import pool
        from services import output
        if not hasattr(self,"resources"):
            from organizer import Resources
            self.resources = Resources()
        def indicators():
            self.resources.report()
            devices = [p for p in Path("/sys/class/net").iterdir() if p.name!="lo"]
            up = [p for p in devices if (p/"operstate").read_text().strip()=="up"]
            icon = ("network-wireless-signal-good-symbolic" if any((p/"wireless").exists() for p in up)
                    else "network-wired-symbolic" if up else "network-offline-symbolic")
            level = next((int(f.read_text()) for f in Path("/sys/class/power_supply").glob("BAT*/capacity")),None)
            return icon,level
        def status(job):
            if not job.exception():
                icon,level = job.result()
                self.offline = "offline" in icon
                self.queue_draw()
                self.net.set_image(Gtk.Image.new_from_icon_name(icon,Gtk.IconSize.MENU))
                self.net.set_tooltip_text("Çevrimdışı" if "offline" in icon else "Ağ bağlantısı")
                if level is not None:
                    self.power.set_label(f"%{level}")
                    self.power.get_child().show()
                self.power.set_visible(level is not None)
            return False
        pool.submit(indicators).add_done_callback(lambda job:GLib.idle_add(status,job))
        def layout():
            for line in output("setxkbmap","-query").splitlines():
                if line.startswith("layout:"):
                    return line.split(":")[1].strip().split(",")[0].upper()[:3]
        def update(job):
            self.keyboard.set_label(job.result() if not job.exception() and job.result() else "⌨")
            return False
        pool.submit(layout).add_done_callback(lambda job:GLib.idle_add(update,job))
        return True

    def window_menu(self):
        w = self.active
        items = [("Tüm pencereler", lambda: run("python3", str(ROOT/"shell.py"), "--overview"))]
        if w:
            items += [("Küçült", lambda:minimize(w)), ("Geri yükle" if w.is_maximized() else "Büyüt",
                       w.unmaximize if w.is_maximized() else w.maximize),
                      ("Masaüstüne Taşı",[("Masaüstü "+str(space.get_number()+1),
                          lambda ws=space:w.move_to_workspace(ws)) for space in screen.get_workspaces()]),
                      ("Kapat", lambda: w.close(Gtk.get_current_event_time()))]
        return items + [(win.get_name()[:55], lambda target=win: show(target)) for win in windows()]

    def item(self,title,make,right=False,icon=None):
        entry = Gtk.MenuItem()
        if icon:
            entry.add(Gtk.Image.new_from_icon_name(icon,Gtk.IconSize.MENU))
            entry.set_tooltip_text(title)
        else:
            entry.set_label(title)
        entry.set_submenu(menus.make(entry,make))
        bar = self.right if right else self.left
        bar.highlight.bind(entry)
        bar.append(entry)
        return entry


if __name__ == "__main__":
    import activation
    if len(sys.argv)>1 and sys.argv[1] in ("search","notes","center"):
        activation.notify("menubar",sys.argv[1])
        sys.exit()
    endpoint = activation.claim("overview" if "--overview" in sys.argv else "menubar")
    window = overview() if "--overview" in sys.argv else Bar()
    if "--overview" in sys.argv:
        activation.listen(endpoint,window)
    else:
        activation.listen(endpoint,window,lambda mode:window.fly(mode) if mode in ("search","notes","center") else None,False)
        from desktop import Desktop
        window.desk = Desktop(window)
        window.desk.show_all()
    window.show_all()
    Gtk.main()
