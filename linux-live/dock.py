"""Golden Gate motion tables with a native X11/GTK presentation layer."""
import json
import sys
import subprocess
import time
import math
from functools import lru_cache
from pathlib import Path

import cairo
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GdkPixbuf, Gtk
import shell
from glass import Strip, lib
import activation

endpoint = activation.claim(next((k for k in ("--apps","--stats","--about") if k in sys.argv),"dock"))

ROOT = Path("/usr/share/biz")
layout = json.loads((ROOT / "layout.json").read_text())
apps = [
    ("Finder", "Dosyalar", ["python3", str(ROOT/"apps.py"), "files"]),
    ("Launchpad", "Uygulamalar", ["python3", str(ROOT/"dock.py"), "--apps"]),
    ("Safari", "Firefox", ["firefox-esr", "-profile", str(Path.home()/".config/biz-browser")]),
    ("TextEdit", "Metin Düzenleyici", ["python3", str(ROOT/"apps.py"), "editor"]),
    ("Calculator", "Hesap Makinesi", ["python3", str(ROOT/"apps.py"), "calc"]),
    ("Notes", "Notlar", ["python3", str(ROOT/"apps.py"), "notes"]),
    ("Calendar", "Takvim", ["python3", str(ROOT/"apps.py"), "calendar"]),
    ("Clock", "Saat", ["python3", str(ROOT/"apps.py"), "clock"]),
    ("Photos", "Fotoğraflar", ["python3", str(ROOT/"apps.py"), "photos"]),
    ("Music", "Medya", ["python3", str(ROOT/"apps.py"), "media"]),
    ("Terminal", "Terminal", ["/usr/local/bin/biz-terminal"]),
    ("Activity Monitor", "Görevler", ["python3", str(ROOT/"apps.py"), "monitor"]),
    ("Settings", "Sistem Ayarları", ["python3", str(ROOT/"apps.py"), "settings"]),
    ("trashempty@2x", "Çöp Kutusu", ["pcmanfm", "trash:///"]),
]
images = [GdkPixbuf.Pixbuf.new_from_file(str(ROOT / "tahoe" / (a[0]+".png"))) for a in apps]


@lru_cache(maxsize=192)
def icon(i, size):
    return images[i].scale_simple(size, size, GdkPixbuf.InterpType.BILINEAR)


@lru_cache(maxsize=384)
def sprite(i,size):
    return Gdk.cairo_surface_create_from_pixbuf(icon(i,size),1,None)


class Dock(Gtk.Window):
    def __init__(self):
        super().__init__()
        self.set_title("Bız OS Dock")
        self.set_type_hint(Gdk.WindowTypeHint.DOCK)
        self.set_decorated(False)
        self.set_accept_focus(False)
        self.set_keep_above(True)
        self.stick()
        self.set_app_paintable(True)
        screen = self.get_screen()
        if not screen.is_composited() or not screen.get_rgba_visual():
            raise RuntimeError("No alpha compositor")
        self.set_visual(screen.get_rgba_visual())
        self.width = screen.get_width()
        self.height = 146
        self.gain = .52
        self.texture = Strip(self, self.height, bottom=True)
        self.last_frame = None
        self.pointer_y = 0
        self.indicators = set()
        self.frame_times = []
        self.set_default_size(self.width, self.height)
        self.move((screen.get_width()-self.width)//2, screen.get_height()-self.height)
        self.step = min(self.width//(len(apps)+3), 64, max(layout["STEP"], self.width//40))
        self.tile, self.top, self.bottom, self.pad, self.margin, _, self.radius = layout["METRICS"][self.step]
        self.hover = None
        self.boxes = []
        self.sizes = [float(self.tile)] * len(apps)
        self.centers = [self.width/2+(i-(len(apps)-1)/2)*self.step for i in range(len(apps))]
        self.positions = self.centers.copy()
        self.span = len(apps)*self.step+2*self.pad
        self.shape = None
        self.bounce = {}
        self.pending = {}
        self.last_click = {}
        self.pressed = None
        self.connect("realize", lambda win: shell.reserve(win, bottom=self.tile+self.top+self.bottom+self.margin))
        for signal in ("window-opened", "window-closed", "active-window-changed"):
            shell.screen.connect(signal, self.refresh_windows)
        self.refresh_windows()
        self.ticking = False
        self.add_events(Gdk.EventMask.POINTER_MOTION_MASK | Gdk.EventMask.LEAVE_NOTIFY_MASK |
                        Gdk.EventMask.BUTTON_PRESS_MASK | Gdk.EventMask.BUTTON_RELEASE_MASK)
        self.connect("motion-notify-event", self.motion)
        self.connect("leave-notify-event", self.leave)
        self.connect("button-press-event", self.click)
        self.connect("button-release-event", self.release)
        self.connect("grab-broken-event", self.cancel_press)
        self.connect("draw", self.paint)

    def refresh_windows(self, *_):
        self.texture.invalidate()
        current = shell.windows()
        self.indicators = {i for i in range(len(apps)) if self.running(i, current)}
        for i in self.indicators:
            self.pending.pop(i,None)
        self.queue_draw()

    def animate(self):
        if not self.ticking:
            self.last_frame = None
            self.frame_times = []
            pref = Path.home()/".config/biz-zoom"
            value = pref.read_text().strip() if pref.is_file() else ""
            self.gain = min(65,int(value))/100 if value.isdigit() and len(value)<4 else .52
            self.ticking = True
            self.add_tick_callback(self.frame)

    def motion(self, _, event):
        self.hover = event.x
        self.pointer_y = event.y
        self.animate()

    def leave(self, *_):
        self.hover = None
        self.animate()

    def running(self, i, current=None):
        if current is None:
            current = shell.windows()
        _, label, args = apps[i]
        if args[0] in ("python3", "/usr/local/bin/biz-terminal"):
            return [w for w in current if w.get_name() == "Bız OS · "+label]
        if args[0] == "pcmanfm":
            return []
        return [w for w in current if args[0].split("-esr")[0] in (w.get_class_group_name() or "").lower()]

    def activate_icon(self, i):
        now = time.monotonic()
        if now-self.last_click.get(i,-10)<(1.0 if i in (0,len(apps)-1) else .45):
            return
        self.last_click[i] = now
        matches = self.running(i)
        if matches:
            shell.show(matches[-1])
            return
        if i in self.pending:
            process, started = self.pending[i]
            if process.poll() is None and now-started < 12:
                return
        self.pending[i] = subprocess.Popen(apps[i][2]),now
        self.bounce[i] = now
        self.animate()

    def click(self, _, event):
        if event.type != Gdk.EventType.BUTTON_PRESS or event.button not in (1, 3):
            return
        self.cancel_press()
        for i, (x, y, size) in enumerate(self.boxes):
            if x <= event.x < x+size and y <= event.y < y+size:
                if event.button == 3:
                    matches = self.running(i)
                    import menus
                    actions = [(apps[i][1]+" aç", lambda index=i: self.activate_icon(index))]
                    for w in matches:
                        actions += [(w.get_name(), lambda target=w: shell.show(target)),
                                    ("Kapat", lambda target=w: target.close(Gtk.get_current_event_time()))]
                    actions += [None,("Dock Ayarları…",lambda:subprocess.Popen(
                        ["python3",str(ROOT/"apps.py"),"settings","Masaüstü ve Dock"]))]
                    return menus.popup(self,event,actions)
                self.pressed = i
                self.queue_draw_area(x,y,size,size)
                return True

    def cancel_press(self, *_):
        if self.pressed is not None:
            self.pressed = None
            self.queue_draw()
        return False

    def release(self, _, event):
        # Mirror dock.rs WM_LBUTTONUP. Consume the press before activation so
        # neither a repeated release nor a drag to another icon can launch.
        if event.button != 1 or self.pressed is None:
            return False
        i = self.pressed
        self.cancel_press()
        x,y,size = self.boxes[i]
        if x <= event.x < x+size and y <= event.y < y+size:
            self.activate_icon(i)
        return True

    def frame(self, _, clock):
        now = clock.get_frame_time()
        elapsed = (now-self.last_frame)/1000000 if self.last_frame else 1/60
        if self.last_frame and elapsed > 0:
            self.frame_times.append(elapsed)
        self.last_frame = now
        moving = lib.advance(-1 if self.hover is None else self.hover, self.pointer_y, elapsed)
        gain = min(self.gain, (self.width-len(apps)*self.step-2*self.pad-4)/(4*self.tile))
        gain = max(0,gain)
        rest = len(apps)*self.step
        sl,sr = [gain*lib.shift((self.width+sign*rest)/2,self.tile) for sign in (-1,1)]
        self.span = rest+2*self.pad+sr-sl
        for i, center in enumerate(self.centers):
            self.positions[i] = center+gain*lib.shift(center,self.tile)-(sl+sr)/2
            self.sizes[i] = self.tile*(1 + max(0, gain)*lib.zoom(center, self.tile))
        span = min(self.width, (len(apps)+3)*self.step+2*self.pad+12)
        self.queue_draw_area((self.width-span)//2, 0, span, self.height)
        self.ticking = bool(moving or self.bounce)
        if (not self.ticking or len(self.frame_times)>=240) and len(self.frame_times)>=5:
            samples = sorted(self.frame_times)
            mean = sum(samples)/len(samples)
            p99 = samples[math.ceil(.99*len(samples))-1]
            (Path.home()/".cache").mkdir(exist_ok=True)
            (Path.home()/".cache/biz-frames").write_text(
                f"Dock · {len(samples)} kare · {1/mean:.1f} FPS · {1000*mean:.1f} ms · p99 {1000*p99:.1f} ms")
            self.frame_times.clear()
        return self.ticking

    def paint(self, _, cr):
        cr.set_operator(cairo.OPERATOR_SOURCE)
        cr.set_source_rgba(0, 0, 0, 0)
        cr.paint()
        cr.set_operator(cairo.OPERATOR_OVER)
        width = self.span
        left = (self.width-width)/2
        base = self.height-self.margin
        top = base-self.tile-self.top-self.bottom
        r = self.radius
        self.texture.draw(cr, left, top, width, base-top, r)
        for j, (x, y) in enumerate(((left+width-r, top+r), (left+width-r, base-r),
                                     (left+r, base-r), (left+r, top+r))):
            cr.arc(x, y, r, (j-1)*math.pi/2, j*math.pi/2)
        cr.close_path()
        glass = cairo.LinearGradient(0, top, 0, base)
        glass.add_color_stop_rgba(0, .87, .92, 1, .14)
        glass.add_color_stop_rgba(1, .10, .14, .21, .19)
        cr.set_source(glass)
        cr.fill_preserve()
        cr.set_line_width(1.2)
        cr.set_source_rgba(1, 1, 1, .24)
        cr.stroke()
        self.boxes = []
        stamp = time.monotonic()
        for i, value in enumerate(self.sizes):
            size = round(value)
            x = round(self.positions[i]-size/2)
            t = int((stamp-self.bounce.get(i, -1))*100)
            if t >= 62:
                self.bounce.pop(i, None)
                t = 0
            y = base-self.bottom-size-round(self.tile*.38*layout["HOP"][t]/256)
            self.boxes.append((round(x), y, size))
            cr.set_source_surface(sprite(i,size),x,y)
            if self.pressed == i:
                cr.paint_with_alpha(.62)
            else:
                cr.rectangle(x,y,size,size)
                cr.fill()
            if i in self.indicators:
                cr.set_source_rgba(1, 1, 1, .95)
                cr.arc(x+size/2, base-3, 1.8, 0, 2*math.pi)
                cr.fill()
        # Keep the hit area still while the icons animate beneath the pointer.
        expanded = self.hover is not None
        if expanded != self.shape:
            self.shape = expanded
            extent = min(self.width,len(apps)*self.step+2*self.pad+(2*self.tile if expanded else 0))
            start = max(0,top-(self.tile*2//3 if expanded else 0))
            region = cairo.Region(cairo.RectangleInt((self.width-extent)//2,start,extent,base-start))
            self.get_window().input_shape_combine_region(region,0,0)
        return True


def launcher():
    window = Gtk.Window(title="Bız OS · Uygulamalar")
    from windows import decorate
    from glass import Panels
    window.mode = "launcher"
    window.get_style_context().add_class("gate")
    decorate(window)
    window.set_position(Gtk.WindowPosition.CENTER)
    window.set_border_width(22)
    window.connect("destroy", Gtk.main_quit)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16)
    window.add(box)
    window.surface = Panels(window,(box,1,22))
    search = Gtk.SearchEntry()
    search.set_placeholder_text("Uygulama ara")
    box.pack_start(search, False, False, 0)
    grid = Gtk.FlowBox()
    grid.set_min_children_per_line(4)
    grid.set_max_children_per_line(4)
    grid.set_selection_mode(Gtk.SelectionMode.NONE)
    pane = Gtk.ScrolledWindow()
    pane.set_size_request(min(760, window.get_screen().get_width()-60),
                          min(580, window.get_screen().get_height()-220))
    pane.add(grid)
    box.pack_start(pane, True, True, 0)

    launched = False
    def launch(_, args):
        nonlocal launched
        if launched:
            return
        launched = True
        subprocess.Popen(args)
        window.destroy()

    def options(widget,event,title,args):
        if event.button==3:
            import menus
            return menus.popup(window,event,[(title+" aç",lambda:launch(widget,args)),
                ("Uygulamalar",lambda:search.grab_focus())])
        return False

    for i, (_, label, args) in enumerate(apps):
        button = Gtk.Button(label=label)
        button.set_image(Gtk.Image.new_from_pixbuf(icon(i, 72)))
        button.set_image_position(Gtk.PositionType.TOP)
        button.set_always_show_image(True)
        button.set_relief(Gtk.ReliefStyle.NONE)
        button.connect("clicked", launch, args)
        button.connect("button-press-event",options,label,args)
        grid.add(button)

    for label, cmd in [
        ("Arşiv", ["file-roller"]), ("Kişiler", ["gnome-contacts"]),
        ("Hatırlatıcılar", ["python3", str(ROOT/"apps.py"), "reminders"]),
        ("Önizleme", ["ristretto"]), ("PDF", ["evince"]),
        ("Kamera", ["cheese"]), ("Haritalar", ["gnome-maps"]),
        ("Hava Durumu", ["gnome-weather"]), ("Depolama", ["baobab"]),
        ("Yedekleme", ["deja-dup"]), ("Pencereler", ["python3", str(ROOT/"shell.py"), "--overview"]),
        ("Ekran görüntüsü", ["scrot", "-d", "2", str(Path.home()/"Bız-%Y%m%d-%H%M%S.png")]),
        ("Dosya işlemleri", ["pcmanfm"]), ("Paketler", ["/usr/sbin/synaptic"]),
    ]:
        if not __import__("shutil").which(cmd[0]):
            continue
        button = Gtk.Button(label=label)
        button.connect("clicked", launch, cmd)
        button.connect("button-press-event",options,label,cmd)
        grid.add(button)

    def matches(child):
        text = child.get_child().get_label().casefold()
        return search.get_text().casefold() in text

    def first(_):
        for child in grid.get_children():
            if matches(child):
                child.get_child().clicked()
                break

    grid.set_filter_func(matches)
    search.connect("search-changed", lambda _: grid.invalidate_filter())
    search.connect("activate", first)
    search.connect("stop-search", lambda _: window.destroy())
    return window


if "--stats" in sys.argv:
    path = Path.home()/".cache/biz-frames"
    dialog = Gtk.MessageDialog(text="Bız OS · Dock", buttons=Gtk.ButtonsType.CLOSE)
    activation.listen(endpoint,dialog)
    dialog.format_secondary_text(path.read_text() if path.is_file() else "Önce imleci Dock üzerinde hareket ettirin.")
    dialog.set_position(Gtk.WindowPosition.CENTER)
    dialog.run()
    dialog.destroy()
    sys.exit(0)

if "--about" in sys.argv:
    about = Gtk.AboutDialog()
    activation.listen(endpoint,about)
    about.set_program_name("Bız OS")
    about.set_version("Linux Live")
    about.set_comments("Debian 13 tabanlı canlı masaüstü\nOpenbox · GTK · Golden Gate")
    about.set_website("https://github.com/AntiPedro/BIZ-OS")
    about.run()
    about.destroy()
    sys.exit(0)

surface = launcher() if "--apps" in sys.argv else Dock()
if "--apps" in sys.argv:
    activation.listen(endpoint,surface)
surface.show_all()
Gtk.main()
