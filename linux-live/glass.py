"""One cached refraction texture per strip. Only the highlights move per frame."""
import ctypes as c
from pathlib import Path
from PIL import Image, ImageOps, ImageFilter
from gi.repository import GLib, GdkPixbuf, Gdk, Gio
import cairo

ROOT = Path("/usr/share/biz")
PREF = Path.home()/".config/biz-wallpaper"
lib = c.CDLL(str(ROOT/"libglass.so"))
F, I, U, P = c.c_float, c.c_int, c.c_size_t, c.c_void_p
for name, result, args in [
    ("render", I, [P,U,P,U,U,U,F]), ("blur_radius", F, []),
    ("advance", I, [F,F,F]), ("light", F, [I]),
    ("zoom", F, [F,F]), ("transition", F, [F])
]:
    fn = getattr(lib, name)
    fn.argtypes, fn.restype = args, result


class Strip:
    def __init__(self, widget, height, bottom=False):
        self.widget = widget
        self.height = int(height)
        self.bottom = bottom
        self.width = widget.get_screen().get_width()
        self.cache = {}
        self.reload()
        self.monitor = Gio.File.new_for_path(str(PREF)).monitor_file(Gio.FileMonitorFlags.NONE, None)
        self.monitor.connect("changed", self.changed)

    def changed(self, *args):
        if args[3] == Gio.FileMonitorEvent.CHANGES_DONE_HINT:
            self.reload()
            self.widget.queue_draw()

    def reload(self):
        src = PREF.read_text().strip() if PREF.exists() else "strait.png"
        if src not in ("strait.png", "baker-beach.jpg"):
            src = "strait.png"
        size = self.width, self.widget.get_screen().get_height()
        y = size[1]-self.height if self.bottom else 0
        with Image.open(ROOT/src) as image:
            image.draft("RGB", size)
            frame = ImageOps.fit(image.convert("RGB"), size, method=Image.Resampling.BILINEAR)
            self.band = frame.crop((0, y, self.width, y+self.height)).filter(
                ImageFilter.GaussianBlur(lib.blur_radius()))
        self.cache.clear()

    def draw(self, cr, left, top, width, height, radius):
        w, h = round(width), round(height)
        if w < 8 or w > min(self.width,8192) or not 4 <= h <= 256:
            return
        key = (w, h, radius)
        if key not in self.cache:
            x = round(left)
            y = round(top)
            raw = self.band.crop((x, y, x+w, y+h)).tobytes()
            out = c.create_string_buffer(w*h*4)
            if not lib.render(raw, len(raw), out, len(out), w, h, radius):
                return
            if len(self.cache) >= 24:
                self.cache.pop(next(iter(self.cache)))
            self.cache[key] = GdkPixbuf.Pixbuf.new_from_bytes(
                GLib.Bytes.new(out.raw), GdkPixbuf.Colorspace.RGB, True, 8, w, h, w*4)
        cr.save()
        cr.set_operator(cairo.OPERATOR_OVER)
        Gdk.cairo_set_source_pixbuf(cr, self.cache[key], round(left), round(top))
        cr.paint_with_alpha(.89)
        cr.restore()
