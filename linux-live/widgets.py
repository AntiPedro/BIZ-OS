"""Live desktop cards and placement. Only redraw the card strip on a time change."""
from datetime import datetime
from pathlib import Path
from gi.repository import GLib,Pango,PangoCairo
from glass import background,texture
from PIL import ImageFilter
import operations as ops
from gi.repository import Gdk


class Cards:
    options = ("Saat","Takvim","Bellek")
    def __init__(self,desk):
        self.desk = desk
        self.enabled = ops.load("widgets")
        ops.STATE.mkdir(exist_ok=True,parents=True)
        from gi.repository import Gio
        self.watch = Gio.File.new_for_path(str(ops.STATE)).monitor_directory(Gio.FileMonitorFlags.NONE,None)
        self.watch.connect("changed",self.reload)
        self.timer = None
        self.images = {}
        desk.connect("destroy",self.dispose)
        self.schedule()

    def reload(self,monitor,file,*_):
        if file.get_basename()=="widgets":
            self.enabled = ops.load("widgets")
            self.schedule()
            self.update()

    def dispose(self,*_):
        if _:
            self.watch.cancel()
        if self.timer:
            GLib.source_remove(self.timer)
            self.timer = None

    def schedule(self):
        self.dispose()
        if any(self.enabled.values()):
            self.timer = GLib.timeout_add_seconds(5,self.update)

    def update(self):
        self.desk.queue_draw_area(14,44,244,380)
        return True

    def toggle(self,name):
        self.enabled[name] = not self.enabled.get(name)
        ops.save("widgets",self.enabled)
        self.schedule()
        self.update()

    def menu(self):
        return [(("✓  " if self.enabled.get(k) else "")+k,lambda name=k:self.toggle(name)) for k in self.options]

    def paint(self,cr):
        y = 48
        for key in self.options:
            if not self.enabled.get(key):
                continue
            if y not in self.images:
                img = background(self.desk).crop((20,y,244,y+106))
                pix = texture(img.filter(ImageFilter.GaussianBlur(12)),22,1)
                if pix:
                    self.images[y] = Gdk.cairo_surface_create_from_pixbuf(pix,1,None)
            if y in self.images:
                cr.set_source_surface(self.images[y],20,y)
                cr.paint()
            now = datetime.now()
            if key=="Bellek":
                stats = {s.split(":")[0]:int(s.split()[1]) for s in Path("/proc/meminfo").read_text().splitlines()}
                value = str(stats["MemAvailable"]//1024)+" MiB boş"
            else:
                value = now.strftime("%H:%M" if key=="Saat" else "%d %B")
            for text,dy,size in ((key,15,14),(value,42,25)):
                layout = self.desk.create_pango_layout(text)
                layout.set_font_description(Pango.FontDescription(f"Inter Semi-Bold {size}px"))
                cr.move_to(38,y+dy)
                cr.set_source_rgb(1,1,1)
                PangoCairo.show_layout(cr,layout)
            y += 119
