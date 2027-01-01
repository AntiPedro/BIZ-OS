"""One cached refraction texture per strip. Only the highlights move per frame."""
import ctypes as c
from pathlib import Path
from PIL import ImageFilter
from backdrop import behind, wallpaper
from gi.repository import GLib, GdkPixbuf, Gdk, Gio
import cairo

ROOT = Path("/usr/share/biz")
PREF = Path.home()/".config/biz-wallpaper"
lib = c.CDLL(str(ROOT/"libglass.so"))
F, I, U, P = c.c_float, c.c_int, c.c_size_t, c.c_void_p
for name, result, args in [
    ("metric", F, [U,F]),
    ("render", I, [P,U,P,U,U,U,F,I]), ("blur_radius", F, [I]),
    ("advance", I, [F,F,F]),
    ("zoom", F, [F,F]), ("shift", F, [F,F]), ("transition", F, [F])
]:
    fn = getattr(lib, name)
    fn.argtypes, fn.restype = args, result


def texture(image, radius, kind):
    w,h = image.size
    raw = image.tobytes()
    out = c.create_string_buffer(w*h*4)
    if not lib.render(raw,len(raw),out,len(out),w,h,radius,kind):
        return None
    return GdkPixbuf.Pixbuf.new_from_bytes(
        GLib.Bytes.new(out.raw), GdkPixbuf.Colorspace.RGB, True, 8, w, h, w*4)


def background(widget):
    src = PREF.read_text().strip() if PREF.exists() else "strait.png"
    screen = widget.get_screen()
    if src not in ("strait.png", "baker-beach.jpg"):
        src = "strait.png"
    return wallpaper(ROOT/src, (screen.get_width(), screen.get_height()))


class Panels:
    """One debounced backdrop pass per window, never during interactive resize."""
    def __init__(self, window, *layers):
        self.window, self.layers = window, layers
        self.images = {}
        self.pending = None
        for widget, kind, radius in layers:
            widget.get_style_context().add_class("liquid")
            widget.connect("draw", self.paint)
            widget.connect("size-allocate", self.schedule)
        for name in ("map", "configure-event", "notify::is-active"):
            window.connect(name, self.schedule)
        self.monitor = Gio.File.new_for_path(str(PREF)).monitor_file(Gio.FileMonitorFlags.NONE, None)
        self.monitor.connect("changed", self.schedule)
        window.connect("destroy", self.dispose)

    def dispose(self, *_):
        self.monitor.cancel()
        if self.pending:
            GLib.source_remove(self.pending)
        self.images.clear()

    def schedule(self, *_):
        if self.pending:
            GLib.source_remove(self.pending)
        self.pending = GLib.timeout_add(145, self.update)
        return False

    def update(self):
        self.pending = None
        if not self.window.get_mapped():
            return False
        _,ox,oy = self.window.get_window().get_origin()
        frame = background(self.window)
        for widget,kind,radius in self.layers:
            xy = widget.translate_coordinates(self.window,0,0)
            w,h = widget.get_allocated_width(),widget.get_allocated_height()
            if not xy or w<8 or h<4 or w*h>4194304:
                continue
            x,y = ox+xy[0],oy+xy[1]
            band = behind(self.window,frame,(x,y,x+w,y+h))
            pixels = texture(band.filter(ImageFilter.GaussianBlur(lib.blur_radius(kind))),radius,kind)
            if pixels:
                self.images[widget] = Gdk.cairo_surface_create_from_pixbuf(pixels,1,None)
            widget.queue_draw()
        return False

    def paint(self, widget, cr):
        img = self.images.get(widget)
        cr.save()
        width,height = widget.get_allocated_width(),widget.get_allocated_height()
        cr.rectangle(0,0,width,height)
        cr.clip()
        side = getattr(self.window,"side",None)
        if widget is side or widget is self.window.get_titlebar():
            cr.set_source_rgb(.122,.122,.127)
            cr.paint()
            if side:
                cr.set_source_rgb(.153,.15,.155)
                cr.rectangle(0,0,side.get_allocated_width(),height)
                cr.fill()
        if img:
            cr.set_source_surface(img,0,0)
            amount = self.window.theme.opacity
            cr.paint_with_alpha(amount*(.42 if widget is self.window.get_titlebar() else .69))
        cr.restore()
        return False


class Strip:
    def __init__(self, widget, height, bottom=False):
        self.widget = widget
        self.height = int(height)
        self.bottom = bottom
        self.width = widget.get_screen().get_width()
        self.cache = {}
        self.pending = None
        self.reload()
        self.monitor = Gio.File.new_for_path(str(PREF)).monitor_file(Gio.FileMonitorFlags.NONE, None)
        self.monitor.connect("changed", self.changed)

    def changed(self, *args):
        if args[3] == Gio.FileMonitorEvent.CHANGES_DONE_HINT:
            self.reload()
            self.widget.queue_draw()

    def invalidate(self):
        if not self.pending:
            self.pending = GLib.timeout_add(190,self.reload)

    def reload(self):
        self.pending = None
        frame = background(self.widget)
        y = frame.height-self.height if self.bottom else 0
        self.band = behind(self.widget,frame,(0,y,self.width,y+self.height),True).filter(
            ImageFilter.GaussianBlur(lib.blur_radius(0)))
        self.cache.clear()
        self.widget.queue_draw()
        return False

    def draw(self, cr, left, top, width, height, radius):
        w, h = round(width), round(height)
        if w < 8 or w > min(self.width,8192) or not 4 <= h <= 256:
            return
        # A continuously varying Dock must not run the whole lens shader every
        # frame. Keep the caps at 1:1 scale and stretch only the middle band.
        key = (h,radius,round(top))
        if key not in self.cache:
            x = round(left)
            y = round(top)
            img = texture(self.band.crop((x,y,x+w,y+h)),radius,6 if self.bottom else 0)
            if not img:
                return
            self.cache[key] = Gdk.cairo_surface_create_from_pixbuf(img,1,None),w
        cr.save()
        cr.set_operator(cairo.OPERATOR_OVER)
        cr.translate(round(left),round(top))
        surface,base = self.cache[key]
        edge = min(round(radius*2),base//3,w//3) if w!=base else 0
        for dest,source,dw,sw in ((0,0,edge,edge),(edge,edge,w-2*edge,base-2*edge),
                                  (w-edge,base-edge,edge,edge)):
            if dw:
                cr.save()
                cr.rectangle(dest,0,dw,h)
                cr.clip()
                cr.translate(dest,0)
                cr.scale(dw/sw,1)
                cr.set_source_surface(surface,-source,0)
                cr.get_source().set_filter(cairo.FILTER_BILINEAR)
                cr.paint_with_alpha(.89)
                cr.restore()
        cr.restore()
