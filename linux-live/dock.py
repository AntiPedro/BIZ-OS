"""Golden Gate motion tables with a native X11/GTK presentation layer."""
import json
import os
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
from gi.repository import Gdk, GdkPixbuf, Gtk, Gio, GLib
import shell
from glass import Strip, lib, Motion, Contact, dialog_surface
from pins import Pins, preview
import activation

endpoint = activation.claim(next((k for k in ("--apps","--stats","--about") if k in sys.argv),"dock"))

ROOT = Path("/usr/share/biz")
def trace(stage,*values):
    # Only the CI guest has this dedicated virtual port. No paths or keys.
    import os
    if not hasattr(trace,"fd"):
        try:
            trace.fd = os.open("/dev/biz-dock-test",os.O_WRONLY|os.O_NONBLOCK)
        except OSError:
            trace.fd = None
    if trace.fd is not None:
        try:
            os.write(trace.fd,(" ".join(map(str,(stage,*values)))+"\n").encode())
        except OSError:
            pass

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
defaults = list(range(len(apps)))
apps += [
    ("accessories-todo","Hatırlatıcılar",["python3",str(ROOT/"apps.py"),"reminders"]),
    *[(icon,title,["python3",str(ROOT/"apps.py"),mode]) for mode,(icon,title) in {
        "archive":("package-x-generic","Arşiv"),"contacts":("x-office-address-book","Kişiler"),
        "preview":("image-x-generic","Önizleme"),"camera":("camera-web","Kamera"),
        "maps":("map","Haritalar"),"weather":("weather-clear","Hava Durumu"),
        "backup":("document-save","Yedekleme"),"store":("system-software-install","Uygulama Mağazası"),
        "music":("audio-x-generic","Müzik"),"capture":("camera-photo","Ekran Görüntüsü"),
        "quit":("application-exit","Çıkmaya Zorla"),"reading":("user-bookmarks","Okuma Listesi"),
        "welcome":("start-here","Hoş Geldiniz"),"gallery":("applications-graphics","Bileşen Galerisi"),
    }.items()],
    ("audio-volume-high","Ses",["pavucontrol"]),
]
pins = Pins(apps,defaults)


def artwork(key):
    from operations import load
    choice = load("dock-art").get(key)
    if choice and "/" not in choice and (ROOT/"tahoe"/(choice+".png")).is_file():
        key = choice
    file = ROOT/"tahoe"/(key+".png")
    if file.is_file():
        return GdkPixbuf.Pixbuf.new_from_file(str(file))
    theme = Gtk.IconTheme.get_default()
    for name in (key,"application-x-executable","image-missing"):
        try:
            return theme.load_icon(name,128,Gtk.IconLookupFlags.FORCE_SIZE)
        except GLib.Error:
            continue
    return GdkPixbuf.Pixbuf.new_from_file(str(ROOT/"tahoe"/"Launchpad.png"))


images = [artwork(a[0]) for a in apps]
app_count = len(apps)
from pins import files as pinned_files
from operations import accessible, load, STATE
from documents import open_item,guard


def sync_files():
    for key in pinned_files():
        if key in [a[0] for a in apps]:
            continue
        path = Path(key[5:])
        if not path.is_absolute():
            continue
        apps.append((key,path.name,[]))
        images.append(artwork("folder default" if path.is_dir() else "text-x-generic"))
    pins.keys = [a[0] for a in apps]


sync_files()
AUTO = Path.home()/".config/biz-dock-hide"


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
        self.height = 176
        self.gain = .52
        self.mode = 0
        self.opts = load("dock-options")
        self.edge_task = None
        self.covered = self.near = False
        self.texture = Strip(self, self.height, bottom=True)
        self.last_frame = None
        self.pointer_y = 0
        self.indicators = set()
        self.clients = {}
        self.previews = {}
        self.frame_times = []
        self.set_default_size(self.width, self.height)
        self.move((screen.get_width()-self.width)//2, screen.get_height()-self.height)
        self.pinned = self.order = pins.read()
        self.drag = self.external = self.ghost = None
        self.out = False
        self.out_since = None
        self.step = min(self.width//(len(self.order)+3), 64, max(layout["STEP"], self.width//40))
        self.tile, self.top, self.bottom, self.pad, self.margin, _, self.radius = layout["METRICS"][self.step]
        self.hover = None
        self.boxes = {}
        self.slots = {}
        self.sizes = {}
        self.positions = {}
        self.span = len(self.order)*self.step+2*self.pad
        self.touch = Contact()
        self.touch_id = None
        self.connect("unmap",self.touch.cancel)
        self.span_motion = Motion(self.span)
        self.relayout(self.order)
        self.watcher = Gio.File.new_for_path(str(pins.path)).monitor_file(Gio.FileMonitorFlags.NONE,None)
        self.watcher.connect("changed",self.changed)
        self.shape = None

        self.tip = Motion(0)
        self.tip_layout = None
        self.tip_id = None
        self.tip_x = None
        self.ticking = False
        self.reveal = Motion(1)
        self.inside = False
        self.hide_timeout = None
        self.hide_watch = Gio.File.new_for_path(str(AUTO)).monitor_file(Gio.FileMonitorFlags.NONE,None)
        self.hide_watch.connect("changed",self.visibility)
        STATE.mkdir(exist_ok=True,parents=True)
        self.options_watch = Gio.File.new_for_path(str(STATE)).monitor_directory(Gio.FileMonitorFlags.NONE,None)
        self.options_watch.connect("changed",lambda _,file,*args:
            self.visibility() if file.get_basename()=="dock-options" else None)
        self.connect("map",self.visibility)
        self.add_events(Gdk.EventMask.ENTER_NOTIFY_MASK)
        self.connect("enter-notify-event",self.enter)
        self.bounce = {}
        self.pending = {}
        self.last_click = {}
        self.pressed = None
        self.connect("realize", lambda win: shell.reserve(win, bottom=self.tile+self.top+self.bottom+self.margin))
        for signal in ("window-opened", "window-closed", "active-window-changed"):
            shell.screen.connect(signal, self.refresh_windows)
        self.refresh_windows()
        from transitions import Observer
        self.observer = Observer(self,shell.screen)
        self.add_events(Gdk.EventMask.POINTER_MOTION_MASK | Gdk.EventMask.LEAVE_NOTIFY_MASK |
                        Gdk.EventMask.BUTTON_PRESS_MASK | Gdk.EventMask.BUTTON_RELEASE_MASK)
        self.connect("motion-notify-event", self.motion)
        self.connect("leave-notify-event", self.leave)
        self.connect("button-press-event", self.click)
        self.connect("button-release-event", self.release)
        self.connect("grab-broken-event", self.cancel_press)
        self.connect("draw", self.paint)
        self.reset_drag = None

    def targets(self):
        # Export actual positions, including unpinned apps and open documents.
        y = self.get_screen().get_height()-self.margin-self.bottom-self.tile
        for i in self.indicators:
            if i in self.centers:
                for win in self.running(i):
                    win.set_icon_geometry(round(self.centers[i]-self.tile/2),y,self.tile,self.tile)

    def relayout(self,ids):
        default = min(64,max(layout["STEP"],self.width//40))
        self.step = max(12,min(self.width//(len(ids)+3),self.opts.get("size",default)))
        self.tile,self.top,self.bottom,self.pad,self.margin,_,self.radius = layout["METRICS"][self.step]
        self.display = ids
        self.centers = {i:self.width/2+(k-(len(ids)-1)/2)*self.step for k,i in enumerate(ids)}
        for i,x in self.centers.items():
            if i not in self.slots:
                self.slots[i] = Motion(x)
                self.sizes[i] = self.tile
                self.positions[i] = x
        self.shape = None

    def changed(self,*_):
        if self.drag is None and self.external is None:
            sync_files()
            self.pinned = pins.read()
            self.order = self.visible()
            self.relayout(self.order)
            self.targets()
            self.animate()

    def visible(self):
        transient = sorted(self.indicators.difference(self.pinned))
        return self.pinned[:-1]+transient+self.pinned[-1:]

    def visibility(self,*_):
        self.opts = load("dock-options")
        self.relayout(self.display)
        self.targets()
        self.mode = self.opts.get("hide",1 if AUTO.exists() else 2)
        self.autohide = bool(self.mode)
        if self.get_realized():
            shell.reserve(self,bottom=0 if self.mode else self.tile+self.top+self.bottom+self.margin)
        if self.edge_task:
            GLib.source_remove(self.edge_task)
            self.edge_task = None
        self.covered = self.near = False
        if self.mode in (1,2):
            self.edge_task = GLib.timeout_add(100,self.proximity)
            self.proximity()
        self.animate()
        self.queue_draw()
        return False

    def proximity(self):
        height = self.get_screen().get_height()
        _,x,y = self.get_display().get_default_seat().get_pointer().get_position()
        depth = self.tile+self.top+self.bottom+self.margin
        near = bool(lib.edge(height-y-1,self.reveal.value,depth))
        covered = self.mode==1
        if self.mode==2:
            win = shell.screen.get_active_window()
            if win and not win.is_minimized() and not win.is_skip_tasklist():
                l,t,w,h = win.get_geometry()
                covered = t+h>=height-depth and t<height and l<(self.width+self.span)/2 and l+w>(self.width-self.span)/2
        if (near,covered)!=(self.near,self.covered):
            self.near,self.covered = near,covered
            self.animate()
        return True

    def enter(self,*_):
        if self.hide_timeout:
            GLib.source_remove(self.hide_timeout)
            self.hide_timeout = None
        self.inside = True
        self.animate()
        return False

    def launcher_drag(self,message):
        trace("dock-receive",message[:36] if all(c in " 0123456789-" for c in message) else "cancel")
        # Use the actual Dock's geometry, even when its input region is
        # reduced to a few pixels. Only known app indices can be pinned.
        if self.reset_drag:
            GLib.source_remove(self.reset_drag)
            self.reset_drag = None
        if message=="cancel":
            self.abandon()
            return
        try:
            kind,i,x,y = map(int,message.split())
        except ValueError:
            return
        if not 0<=i<app_count or i in pins.fixed or kind not in (0,1):
            return
        h = self.get_screen().get_height()
        inside = (h-self.tile-self.margin-self.top-self.bottom-12<=y<h and
                  abs(x-self.width/2)<(len(self.order)+1)*self.step/2+self.pad)
        if not inside:
            if self.external:
                self.abandon()
            return
        self.hover = None
        order = preview(self.order,i,x,self.width,self.step,False)
        if kind:
            pins.change(i,True,order.index(i))
            self.abandon()
            trace("dock-pinned",i,len(self.order))
            return
        self.reset_drag = GLib.timeout_add(4000,self.abandon)
        self.external = [-1 if v==i else v for v in order]
        self.relayout(self.external)
        self.animate()

    def abandon(self,*_):
        self.reset_drag = None
        self.external = None
        self.changed()
        return False

    def refresh_windows(self, *_):
        self.texture.invalidate()
        current = shell.windows()
        for win in list(self.previews):
            if win not in current or not win.is_minimized():
                del self.previews[win]
        self.indicators = {i for i in range(app_count) if self.running(i,current)}
        # A session-only slot per unmatched window. Never persist the title
        # or use it as a path/command. Recycle slots after the client exits.
        unknown = [w for w in current if w.get_window_type()==shell.Wnck.WindowType.NORMAL
                   and not any(self.running(i,[w]) for i in self.indicators)]
        for i,w in list(self.clients.items()):
            if w not in unknown:
                del self.clients[i]
                apps[i] = ("live:","",[])
                images[i] = images[1]
                icon.cache_clear()
                sprite.cache_clear()
        for w in unknown[:24]:
            if w in self.clients.values():
                continue
            i = next((j for j,a in enumerate(apps) if a[0]=="live:" and j not in self.clients),len(apps))
            if i==len(apps):
                apps.append(None)
                images.append(None)
            self.clients[i] = w
            apps[i] = ("live:",(w.get_class_group_name() or "Uygulama")[:36],[])
            images[i] = w.get_icon() or artwork("application-x-executable")
        self.indicators.update(self.clients)
        for i in self.indicators:
            self.pending.pop(i,None)
        if self.drag is None and self.external is None and self.visible()!=self.order:
            self.order = self.visible()
            self.relayout(self.order)
            self.animate()
        self.targets()
        self.queue_draw()

    def preview_window(self,win):
        from backdrop import thumbnail
        self.previews.pop(win,None)
        if win.is_minimized():
            image = thumbnail(win,180,110)
            if image:
                self.previews[win] = Gdk.cairo_surface_create_from_pixbuf(image,1,None)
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
        if self.pressed is not None and self.pressed not in pins.fixed and self.pressed not in self.clients and not self.opts.get("lock"):
            # X11 may deliver a coalesced pointer move after a lost grab.
            # Without a held button this is a hover, never a drag.
            if not event.state & Gdk.ModifierType.BUTTON1_MASK:
                self.cancel_press()
                return False
            x,y = self.origin
            if self.drag is not None or abs(event.x_root-x)+abs(event.y_root-y)>6:
                self.drag = self.pressed
                self.hover = None
                self.drag_to(event)
                return True
        self.hover = event.x
        self.pointer_y = event.y
        self.animate()

    def drag_to(self,event):
        # dock.rs arrasta_paint: the transparent proxy follows the grab even
        # above the Dock's native X input region. It cannot receive clicks.
        if not self.ghost:
            ghost = self.ghost = Gtk.Window(type=Gtk.WindowType.POPUP)
            ghost.set_visual(self.get_visual())
            ghost.set_accept_focus(False)
            ghost.set_app_paintable(True)
            ghost.set_default_size(116,self.tile+34)
            ghost.connect("draw",self.paint_drag)
            ghost.realize()
            ghost.get_window().input_shape_combine_region(cairo.Region(),0,0)
        top = self.height-self.margin-self.top-self.bottom-self.tile
        outside = event.y<top-self.tile*1.2
        if outside and self.out_since is None:
            self.out_since = event.time
        elif not outside:
            self.out_since = None
        self.out = outside
        self.ghost.move(round(event.x_root)-58,round(event.y_root)-34-self.tile//2)
        self.ghost.show()
        self.ghost.queue_draw()
        ids = preview(self.order,self.drag,event.x,self.width,self.step,self.out)
        if ids!=self.display:
            self.relayout(ids)
        self.animate()

    def paint_drag(self,widget,cr):
        cr.set_operator(cairo.OPERATOR_SOURCE)
        cr.set_source_rgba(0,0,0,0)
        cr.paint()
        if self.drag is None:
            return True
        cr.set_operator(cairo.OPERATOR_OVER)
        cr.set_source_surface(sprite(self.drag,self.tile),58-self.tile//2,34)
        cr.paint_with_alpha(.5 if self.out else 1)
        if self.out:
            from desktop import rounded
            from gi.repository import PangoCairo
            rounded(cr,19,2,78,24,6)
            cr.set_source_rgba(.17,.17,.18,.92)
            cr.fill()
            text = widget.create_pango_layout("Kaldır")
            w,h = text.get_pixel_size()
            cr.move_to(58-w/2,14-h/2)
            cr.set_source_rgb(1,1,1)
            PangoCairo.show_layout(cr,text)
        return True

    def leave(self, *_):
        self.hover = None
        def hide():
            self.inside = False
            self.hide_timeout = None
            self.animate()
            return False
        if not self.hide_timeout:
            self.hide_timeout = GLib.timeout_add(350,hide)
        self.animate()

    def running(self, i, current=None):
        if i in self.clients:
            win = self.clients[i]
            return [win] if current is None or win in current else []
        if current is None:
            current = shell.windows()
        _, label, args = apps[i]
        if not args:
            return []
        if args[0] in ("python3", "/usr/local/bin/biz-terminal"):
            return [w for w in current if w.get_name() == "Bız OS · "+label]
        if args[0] == "pcmanfm":
            return []
        return [w for w in current if args[0].split("-esr")[0] in (w.get_class_group_name() or "").lower()]

    def activate_icon(self, i):
        if apps[i][0]=="live:":
            win = self.clients.get(i)
            if win:
                if win.is_active() and self.opts.get("toggle"):
                    shell.minimize(win)
                else:
                    shell.show(win)
            return
        if i>=app_count:
            path = Path(apps[i][0][5:])
            def execute():
                if not accessible(path):
                    raise ValueError("Bu öğe artık erişilebilir değil.")
                open_item(path)
            guard(self,execute)
            return
        now = time.monotonic()
        if now-self.last_click.get(i,-10)<(1.0 if i in pins.fixed else .45):
            return
        self.last_click[i] = now
        matches = self.running(i)
        if matches:
            if self.opts.get("toggle") and matches[-1].is_active():
                shell.minimize(matches[-1])
                return
            shell.show(matches[-1])
            return
        if i in self.pending:
            process, started = self.pending[i]
            if process.poll() is None and now-started < 12:
                return
        args = apps[i][2]
        self.pending[i] = subprocess.Popen(args),now
        if self.opts.get("bounce",True):
            self.bounce[i] = now
        self.animate()

    def click(self, _, event):
        if event.type != Gdk.EventType.BUTTON_PRESS or event.button not in (1, 3):
            return
        self.cancel_press()
        for i, (x, y, size) in self.boxes.items():
            if x <= event.x < x+size and y <= event.y < y+size:
                if event.button == 3:
                    matches = self.running(i)
                    import menus
                    actions = [(apps[i][1]+" aç", lambda index=i: self.activate_icon(index))]
                    from backdrop import thumbnail
                    for w in matches:
                        thumb = thumbnail(w,180,110)
                        actions += [(w.get_name(), lambda target=w: shell.show(target),"",thumb or w.get_icon()),
                                    ("Kapat", lambda target=w: target.close(Gtk.get_current_event_time()))]
                    if i<app_count:
                        choices = [(apps[j][1],lambda idx=i,k=apps[j][0]:self.replace_icon(idx,k))
                                   for j in defaults if j!=i]
                        actions += [("Simgeyi Değiştir",choices+[None,("Özgün Simge",lambda idx=i:self.replace_icon(idx,None))])]
                    if i in self.clients:
                        return menus.popup(self,event,actions)
                    if i not in self.pinned:
                        actions += [None,("Dock’ta Tut",lambda index=i:pins.change(index,True))]
                    elif i not in pins.fixed:
                        actions += [None,("Dock’tan Kaldır",lambda index=i:pins.change(index,False))]
                    actions += [None,("Dock’a Ekle",self.available()),
                                ("Dock Ayarları…",lambda:subprocess.Popen(
                        ["python3",str(ROOT/"apps.py"),"settings","Masaüstü ve Dock"]))]
                    return menus.popup(self,event,actions)
                # Consume a repeat press before starting another grab. Filtering
                # only in activate_icon was too late to stop a second drag.
                if time.monotonic()-self.last_click.get(i,-10)<.35:
                    return True
                self.touch.cancel()
                self.touch_id = i
                self.touch.down(event.x-x,event.y-y,size,size)
                self.animate()
                self.pressed = i
                self.origin = event.x_root,event.y_root
                self.queue_draw_area(x,y,size,size)
                return True
        if event.button==3:
            import menus
            return menus.popup(self,event,[("Dock’a Ekle",self.available()),
                ("Varsayılan Düzeni Geri Yükle",lambda:pins.save(lambda _:defaults))])

    def replace_icon(self,i,key):
        import operations as ops
        choices = ops.load("dock-art")
        choices[apps[i][0]] = key
        ops.save("dock-art",choices)
        images[i] = artwork(apps[i][0])
        icon.cache_clear()
        sprite.cache_clear()
        self.queue_draw()

    def available(self):
        return [(a[1],lambda index=i:pins.change(index,True)) for i,a in enumerate(apps)
                if i<app_count and i not in self.pinned] or [("Tüm uygulamalar sabitlenmiş",None)]

    def cancel_press(self, *_):
        if self.ghost:
            self.ghost.destroy()
            self.ghost = self.drag = None
            self.out = False
            self.out_since = None
            self.changed()
        if self.pressed is not None:
            self.pressed = None
            self.touch.send(3)
            self.animate()
            self.queue_draw()
        return False

    def release(self, _, event):
        # Mirror dock.rs WM_LBUTTONUP. Consume the press before activation so
        # neither a repeated release nor a drag to another icon can launch.
        if event.button != 1 or self.pressed is None:
            return False
        i = self.pressed
        if self.drag is not None:
            self.drag_to(event)
            # A fast double click followed by a pointer jump can be delivered
            # as a release outside the Dock. Require a deliberate drag-out.
            if not self.out:
                pins.change(i,True,self.display.index(i))
                trace("reorder",i,self.display.index(i))
            elif ((event.time-self.out_since)&0xffffffff) >= 160:
                pins.change(i,False)
                trace("unpin",i)
            else:
                trace("cancel-drag-out",i)
            self.cancel_press()
            return True
        self.cancel_press()
        if i not in self.boxes:
            return True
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
        prior = self.touch_id
        old_shape = (round(self.span), round(self.reveal.value*255),round((self.width-self.span)/2))
        old_light = lib.light(0)
        old_tip = self.tip_x.value if self.tip_x else None
        moving = lib.advance(-1 if self.hover is None else self.hover, self.pointer_y, elapsed)
        visible = self.mode!=3 and (not self.covered or self.near or self.inside or
                                self.pressed is not None or self.external is not None)
        moving |= self.reveal.step(int(visible),elapsed)
        if self.touch_id is not None:
            m = self.touch.send(4,elapsed)
            moving |= m
            if not m and self.pressed is None:
                self.touch_id = None
        gain = min(self.gain, (self.width-len(self.display)*self.step-2*self.pad-4)/(4*self.tile))
        gain = max(0,gain) if self.opts.get("magnify",True) else 0
        rest = len(self.display)*self.step
        sl,sr = [gain*lib.shift((self.width+sign*rest)/2,self.tile) for sign in (-1,1)]
        moving |= self.span_motion.step(rest+2*self.pad,elapsed)
        self.span = self.span_motion.value+sr-sl
        for i, center in self.centers.items():
            moving |= self.slots[i].step(center,elapsed)
            self.positions[i] = self.slots[i].value+gain*lib.shift(center,self.tile)-(sl+sr)/2
            self.sizes[i] = self.tile*(1 + max(0, gain)*lib.zoom(center, self.tile))
        hot = None
        if self.hover is not None and self.pressed is None:
            hot = min(self.display,key=lambda i:abs(self.positions[i]-self.hover))
            if hot<0 or abs(self.positions[hot]-self.hover)>self.sizes[hot]*.6:
                hot = None
        if hot is not None:
            self.tip_id = hot
            if self.tip_x is None:
                self.tip_x = Motion(self.positions[hot])
            moving |= self.tip_x.step(self.positions[hot],elapsed,1)
        moving |= self.tip.step(1 if hot is not None else 0,elapsed,1)
        if not self.tip.value:
            self.tip_x = self.tip_id = None
        span = min(self.width, round(max(rest,self.span)+4*self.step+2*self.pad+12))
        if old_shape!=(round(self.span),round(self.reveal.value*255),round((self.width-self.span)/2)) or self.drag is not None or self.external:
            self.queue_draw_area((self.width-span)//2,0,span,self.height)
        else:
            # Damage only old/new icon footprints and the specular lobe.
            # A held icon can animate for many frames after the zoom settles.
            left,right = self.width,0
            for i in self.display:
                if i<0:
                    continue
                x,y,n = self.boxes.get(i,(round(self.positions[i]),0,0))
                size = round(self.sizes[i])
                dest = round(self.positions[i]-size/2)
                if x!=dest or size!=n or i in self.bounce or i==prior:
                    left = min(left,x-12,dest-12)
                    right = max(right,x+n+12,dest+size+12)
            for x,radius in ((old_light,129),(lib.light(0),129),(old_tip,180),
                             (self.tip_x.value if self.tip_x else None,180)):
                if x is not None and x>=0:
                    left,right = min(left,int(x)-radius),max(right,int(x)+radius)
            if left<right:
                self.queue_draw_area(left,0,right-left,self.height)
            elif self.shape is None or self.shape[0]!=(self.hover is not None or self.external is not None):
                self.queue_draw_area((self.width-span)//2,0,span,self.height)
        self.ticking = bool(moving or self.bounce)
        if (not self.ticking or len(self.frame_times)>=240) and len(self.frame_times)>=5:
            samples = sorted(self.frame_times)
            mean = sum(samples)/len(samples)
            p99 = samples[math.ceil(.99*len(samples))-1]
            (Path.home()/".cache").mkdir(exist_ok=True)
            (Path.home()/".cache/biz-frames").write_text(
                f"Dock · {len(samples)} kare · {1/mean:.1f} FPS · {1000*mean:.1f} ms · p99 {1000*p99:.1f} ms")
            trace("clisse-frame",len(samples),round(1/mean,1),round(mean*1000,1),round(p99*1000,1))
            self.frame_times.clear()
        return self.ticking

    def paint(self, _, cr):
        cr.set_operator(cairo.OPERATOR_SOURCE)
        cr.set_source_rgba(0, 0, 0, 0)
        cr.paint()
        cr.set_operator(cairo.OPERATOR_OVER)
        width = self.span
        offset = round(lib.conceal(self.reveal.value)*(self.margin+self.tile+self.top+self.bottom+2))
        if self.mode in (1,2) and self.opts.get("handle",True) and self.reveal.value<.95:
            cr.set_source_rgba(1,1,1,.52*(1-self.reveal.value))
            cr.set_line_cap(cairo.LINE_CAP_ROUND)
            cr.set_line_width(5)
            cr.move_to(self.width/3,self.height-7)
            cr.line_to(self.width*2/3,self.height-7)
            cr.stroke()
        cr.translate(0,offset)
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
        self.boxes = {}
        clip_left,_,clip_right,_ = cr.clip_extents()
        stamp = time.monotonic()
        self.bounce = {i:t for i,t in self.bounce.items() if stamp-t<.62}
        for i in self.display:
            if i==self.drag or i<0:
                continue
            value = self.sizes[i]
            size = round(value)
            x = round(self.positions[i]-size/2)
            t = int((stamp-self.bounce.get(i, -1))*100)
            if t >= 62:
                self.bounce.pop(i, None)
                t = 0
            y = base-self.bottom-size-round(self.tile*.38*layout["HOP"][t]/256)
            self.boxes[i] = (round(x), y, size)
            if x+size+12<clip_left or x-12>clip_right:
                continue
            cr.save()
            cr.translate(x,y)
            response = self.touch.frame if self.touch_id==i else None
            if response and response.sx>0:
                cr.translate(size/2,size/2)
                cr.scale(response.sx,response.sy)
                cr.translate(-size/2,-size/2)
            # Keep each app's click target stable during the transition.
            # A minimized client replaces the tile face with its last frame.
            thumb = next((self.previews[w] for w in self.running(i,self.previews)),None) if self.previews else None
            if thumb:
                factor = min(size/thumb.get_width(),size/thumb.get_height())
                cr.save()
                cr.translate((size-factor*thumb.get_width())/2,(size-factor*thumb.get_height())/2)
                cr.scale(factor,factor)
                cr.set_source_surface(thumb,0,0)
                cr.paint()
                cr.restore()
                mini = max(8,round(size*.4))
                cr.set_source_surface(sprite(i,mini),size-mini,size-mini)
            else:
                cr.set_source_surface(sprite(i,size),0,0)
            cr.rectangle(0,0,size,size)
            cr.clip()
            if self.pressed==i:
                cr.paint_with_alpha(.82)
            else:
                cr.paint()
            if response:
                self.touch.sheen(cr)
            cr.restore()
            if i==self.pinned[-1] or (i not in self.pinned and self.display.index(i)==len(self.pinned)-1):
                cr.set_source_rgba(1,1,1,.28)
                cr.set_line_width(1)
                cr.move_to(x-5.5,top+11)
                cr.line_to(x-5.5,base-11)
                cr.stroke()
            if i in self.indicators:
                cr.set_source_rgba(1, 1, 1, .95)
                cr.arc(x+size/2, base-3, 1.8, 0, 2*math.pi)
                cr.fill()
        if self.tip_id in self.boxes and self.tip_x is not None and self.pressed is None:
            self.paint_tip(cr)
        # Keep the hit area still while the icons animate beneath the pointer.
        expanded = self.hover is not None or self.external is not None
        if (expanded,offset) != self.shape:
            self.shape = expanded,offset
            extent = min(self.width,len(self.display)*self.step+2*self.pad+(3*self.tile if expanded else 0))
            start = max(0,top-(self.tile*2//3 if expanded else 0))
            start = min(self.height-3,start+offset)
            region = cairo.Region(cairo.RectangleInt((self.width-extent)//2,start,extent,self.height-start))
            self.get_window().input_shape_combine_region(cairo.Region() if self.mode==3 else region,0,0)
        return True

    def paint_tip(self,cr):
        from desktop import rounded
        from gi.repository import PangoCairo
        caption = apps[self.tip_id][1]
        if not self.tip_layout or self.tip_layout[0]!=caption:
            text = self.create_pango_layout(caption)
            self.tip_layout = caption,text,text.get_pixel_size()
        _,text,(tw,th) = self.tip_layout
        width,height = tw+24,th+10
        x = round(max(2,min(self.width-2-width,self.tip_x.value-width/2)))
        y = max(2,round(self.boxes[self.tip_id][1]-height-10+5*(1-self.tip.value)))
        cr.save()
        rounded(cr,x+.5,y+.5,width,height,9)
        cr.set_source_rgba(.115,.12,.14,.89*self.tip.value)
        cr.fill_preserve()
        cr.set_line_width(1)
        cr.set_source_rgba(1,1,1,.26*self.tip.value)
        cr.stroke()
        cr.move_to(x+12,y+5)
        cr.set_source_rgba(1,1,1,self.tip.value)
        PangoCairo.show_layout(cr,text)
        cr.restore()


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
    # This is a pointer-driven grid. A kinetic scroll gesture must not
    # defer the first left press after dismissing a tile popup.
    pane.set_kinetic_scrolling(False)
    pane.set_size_request(min(760, window.get_screen().get_width()-60),
                          min(580, window.get_screen().get_height()-220))
    # Use a single input window above the entire flow box. Child button
    # gestures and row selection must never steal a drag between tiles.
    input_layer = Gtk.EventBox()
    input_layer.set_above_child(True)
    input_layer.add(grid)
    pane.add(input_layer)
    box.pack_start(pane, True, True, 0)

    launched = False
    def launch(_, args):
        nonlocal launched
        if launched:
            return
        launched = True
        subprocess.Popen(args)
        window.destroy()

    def options(widget,event,title,args,index=None):
        if event.button==3:
            import menus
            rows = [(title+" aç",lambda:launch(widget,args))]
            if index is not None and index not in pins.fixed:
                pinned = index in pins.read()
                rows.append(("Dock’tan Kaldır" if pinned else "Dock’a Ekle",
                             lambda:pins.change(index,not pinned)))
            result = menus.popup(window,event,rows)
            # A menu grab sends leave without a matching motion on dismissal.
            # Restore the tile under the actual pointer even if it stayed still.
            def restore_hover(*_):
                def refresh():
                    if input_layer.get_mapped() and origin is None:
                        pointer = input_layer.get_display().get_default_seat().get_pointer()
                        _,x,y = pointer.get_position()
                        _,ox,oy = input_layer.get_window().get_origin()
                        pt = input_layer.translate_coordinates(grid,x-ox,y-oy)
                        if pt:
                            feedback(grid.get_child_at_pos(*pt),*pt)
                    return False
                GLib.idle_add(refresh)
            window.menu.connect("deactivate",restore_hover)
            return result
        return False

    # One implicit button grab owns the press through release, including
    # motion over the desktop URI drop target and the transparent Dock.
    origin = ghost = selected = lit = None
    targets = {}
    # Launchpad captures input above its grid so GTK doesn't launch a tile
    # while dragging it. Forward visual state only, never another click.
    def feedback(child,x,y):
        nonlocal lit
        target = child.get_child() if child else None
        if lit is not target:
            if lit is not None:
                lit.unset_state_flags(Gtk.StateFlags.PRELIGHT)
                if hasattr(lit,"_contact") and lit._contact.held:
                    lit._contact.pointer(lit,3,lit._contact.x,lit._contact.y)
            lit = target
            if lit is not None:
                lit.set_state_flags(Gtk.StateFlags.PRELIGHT,False)
        if target is not None and origin is not None and hasattr(target,"_contact"):
            pt = grid.translate_coordinates(target,int(x),int(y))
            if pt:
                target._contact.pointer(target,2 if target._contact.held else 1,*pt)

    def cancel(*_):
        nonlocal origin,ghost,selected
        feedback(None,0,0)
        trace("launcher-cancel")
        if ghost is not None:
            ghost.destroy()
            activation.notify("dock","cancel")
        origin = ghost = selected = None
        return False

    def press(widget,event):
        nonlocal origin,selected
        trace("launcher-press",event.button,round(event.x_root),round(event.y_root))
        if event.type!=Gdk.EventType.BUTTON_PRESS:
            return True
        xy = widget.translate_coordinates(grid,int(event.x),int(event.y))
        child = grid.get_child_at_pos(*xy) if xy else None
        if child is None:
            return False
        label,args,i = targets[child.get_child()]
        trace("launcher-tile",i)
        if event.button==3:
            return options(widget,event,label,args,i)
        if event.button==1:
            selected = (args,i)
            origin = (event.x_root,event.y_root)
            feedback(child,*xy)
            return True
        return False

    # Capture left-down before the scrolling ancestor or a button can
    # claim it. The existing release handler is the only activation path.
    window.tile_press = Gtk.GestureMultiPress.new(input_layer)
    window.tile_press.set_button(1)
    window.tile_press.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
    def capture_press(gesture,count,x,y):
        nonlocal selected,origin
        if origin is not None:
            return
        pt = input_layer.translate_coordinates(grid,int(x),int(y))
        child = grid.get_child_at_pos(*pt) if pt else None
        if child is not None:
            _,args,i = targets[child.get_child()]
            _,ox,oy = input_layer.get_window().get_origin()
            selected = args,i
            origin = ox+x,oy+y
            feedback(child,*pt)
            trace("launcher-capture",i)
    window.tile_press.connect("pressed",capture_press)

    def move(widget,event):
        nonlocal ghost
        if origin is None:
            pt = widget.translate_coordinates(grid,int(event.x),int(event.y))
            if pt:
                feedback(grid.get_child_at_pos(*pt),*pt)
            return False
        _,i = selected
        if i is None or i in pins.fixed:
            return True
        x,y = round(event.x_root),round(event.y_root)
        if ghost is None:
            if abs(x-origin[0])+abs(y-origin[1])<=6:
                return True
            feedback(None,0,0)
            trace("launcher-drag",i)
            ghost = Gtk.Window(type=Gtk.WindowType.POPUP)
            ghost.set_visual(window.get_screen().get_rgba_visual())
            ghost.set_app_paintable(True)
            ghost.set_accept_focus(False)
            ghost.set_default_size(56,56)
            def paint(_,cr):
                cr.set_operator(cairo.OPERATOR_SOURCE)
                cr.set_source_surface(sprite(i,56),0,0)
                cr.paint()
                return True
            ghost.connect("draw",paint)
            ghost.realize()
            ghost.get_window().input_shape_combine_region(cairo.Region(),0,0)
        ghost.move(x-28,y-28)
        ghost.show()
        activation.notify("dock",f"0 {i} {x} {y}")
        return True

    def release(widget,event):
        nonlocal origin,ghost,selected
        trace("launcher-release",round(event.x_root),round(event.y_root))
        if event.button!=1 or origin is None:
            return False
        args,i = selected
        x,y = round(event.x_root),round(event.y_root)
        ox,oy = origin
        origin = selected = None
        feedback(None,0,0)
        if ghost is not None or abs(x-ox)+abs(y-oy)>6:
            if ghost is not None:
                ghost.destroy()
                ghost = None
            if i is not None and i not in pins.fixed:
                activation.notify("dock",f"1 {i} {x} {y}")
        else:
            launch(widget,args)
        return True
    input_layer.add_events(Gdk.EventMask.BUTTON_PRESS_MASK|Gdk.EventMask.BUTTON_RELEASE_MASK|Gdk.EventMask.POINTER_MOTION_MASK)
    input_layer.connect("button-press-event",press)
    input_layer.connect("motion-notify-event",move)
    input_layer.add_events(Gdk.EventMask.LEAVE_NOTIFY_MASK)
    input_layer.connect("leave-notify-event",lambda *_:feedback(None,0,0))
    input_layer.connect("button-release-event",release)
    input_layer.connect("grab-broken-event",cancel)
    window.connect("destroy",cancel)

    for i, (key, label, args) in enumerate(apps[:app_count]):
        button = Gtk.Button(label=label)
        button.set_image(Gtk.Image.new_from_pixbuf(icon(i, 72)))
        button.set_image_position(Gtk.PositionType.TOP)
        button.set_always_show_image(True)
        button.set_relief(Gtk.ReliefStyle.NONE)
        button.connect("clicked", launch, args)
        targets[button] = label,args,i
        grid.add(button)

    for label, cmd in [
        ("Pencereler", ["python3", str(ROOT/"shell.py"), "--overview"]),
        ("Ekran görüntüsü", ["scrot", "-d", "2", str(Path.home()/"Bız-%Y%m%d-%H%M%S.png")]),
        ("Dosya işlemleri", ["pcmanfm"]), ("Paketler", ["/usr/sbin/synaptic"]),
    ]:
        if not __import__("shutil").which(cmd[0]):
            continue
        button = Gtk.Button(label=label)
        button.connect("clicked", launch, cmd)
        targets[button] = label,cmd,None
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
    def ready(*_):
        GLib.idle_add(trace,"launcher-ready")
    window.connect("map",ready)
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
    dialog_surface(dialog)
    dialog.run()
    dialog.destroy()
    sys.exit(0)

if "--about" in sys.argv:
    about = Gtk.AboutDialog()
    activation.listen(endpoint,about)
    about.set_program_name("Bız OS")
    about.set_version("Golden Gate Desktop 3.0 · Clisse")
    about.set_comments("Debian 13 tabanlı canlı masaüstü\nOpenbox · GTK · Golden Gate")
    about.set_website("https://github.com/AntiPedro/BIZ-OS")
    dialog_surface(about)
    about.run()
    about.destroy()
    sys.exit(0)

surface = launcher() if "--apps" in sys.argv else Dock()
if "--apps" in sys.argv:
    activation.listen(endpoint,surface)
else:
    activation.listen(endpoint,surface,surface.launcher_drag,raise_window=False)
surface.show_all()
Gtk.main()
