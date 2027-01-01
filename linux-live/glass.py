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


class Motion(c.Structure):
    _fields_ = [("value",F),("velocity",F)]

    def step(self,target,dt,mode=0):
        if self.value==target and not self.velocity:
            return False
        p = lib.glide(self.value,self.velocity,target,dt,mode)
        self.value,self.velocity = p.value,p.velocity
        return bool(self.velocity or abs(self.value-target)>.05)


class Slide(c.Structure):
    _fields_ = [("center",F),("length",F),("width",F),("lift",F),("moving",I)]


class Popup(c.Structure):
    _fields_ = [(k,F) for k in ("x","y","w","h","alpha","show","r")]


class Band(c.Structure):
    _fields_ = [(k,F) for k in ("left","right","top","bottom","alpha")]


for name, result, args in [
    ("genie_pixels",I,[P,U,P,U,U,U,U,I,I,I,F]),
    ("genie_band",Band,[F,F,F,I,I,I,I,I]),
    ("gate_metric",F,[U]), ("stack_type",I,[c.c_uint64,I]),
    ("edge",I,[I,F,F]), ("conceal",F,[F]),
    ("popup_frame",Popup,[F,F,F,F]),
    ("slide",Slide,[F,F,F,F,I]),
    ("light",F,[I]), ("glide",Motion,[F,F,F,F,I]),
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
        self.geometry = {}
        self.busy = 0
        self.disposed = False
        self.slide = self.row = self.tick = None
        self.pending = None
        for widget, kind, radius in layers:
            widget.get_style_context().add_class("liquid")
            widget.connect("draw", self.paint)
            widget.connect("size-allocate", self.resized)
        for name in ("map", "configure-event", "notify::is-active"):
            window.connect(name, self.schedule)
        self.monitor = Gio.File.new_for_path(str(PREF)).monitor_file(Gio.FileMonitorFlags.NONE, None)
        self.monitor.connect("changed", self.schedule)
        window.connect("destroy", self.dispose)

    def dispose(self, *_):
        self.disposed = True
        self.monitor.cancel()
        if self.pending:
            GLib.source_remove(self.pending)
        self.images.clear()

    def resized(self,widget,rect):
        geometry = rect.x,rect.y,rect.width,rect.height
        if self.geometry.get(widget)!=geometry:
            self.geometry[widget] = geometry
            self.schedule()

    def schedule(self, *_):
        if not self.pending and not self.disposed:
            self.pending = GLib.timeout_add(75, self.update)
        return False

    def update(self):
        self.pending = None
        if not self.window.get_mapped():
            return False
        if self.busy:
            self.schedule()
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
            # Restrict X11 and Cairo calls to the GTK thread. Only a private
            # crop and the stateless CPU lens shader run on the worker.
            from viewers import pool
            self.busy += 1
            def finish(job,target=widget,dimensions=(w,h)):
                self.busy -= 1
                if self.disposed or not target.get_mapped():
                    return False
                if dimensions!=(target.get_allocated_width(),target.get_allocated_height()):
                    self.schedule()
                    return False
                pixels = job.result()
                if pixels:
                    self.images[target] = Gdk.cairo_surface_create_from_pixbuf(pixels,1,None)
                    target.queue_draw()
                return False
            def render(image=band,r=radius,k=kind):
                return texture(blur(image,lib.blur_radius(k)),r,k)
            pool.submit(render).add_done_callback(lambda job,done=finish:GLib.idle_add(done,job))
        return False

    def choose(self,row):
        self.row = row
        self.start = None
        if self.tick is None:
            self.tick = self.window.add_tick_callback(self.animate)

    def animate(self,_,clock):
        now = clock.get_frame_time()
        if self.start is None:
            self.start = now
            self.previous = now-16000
        raised = now-self.start<100000
        self.place((now-self.previous)/1000000,raised)
        self.previous = now
        self.window.side.queue_draw()
        if not self.slide or not (self.slide.moving or raised):
            self.tick = None
            return False
        return True

    def place(self,dt,raised):
        xy = self.row.translate_coordinates(self.window.side,0,0)
        if xy:
            h = self.row.get_allocated_height()
            self.slide = lib.slide(xy[1]+h/2,h,self.row.get_allocated_width(),dt,int(raised))

    def selection(self,widget,cr):
        from desktop import rounded
        if not self.row:
            self.row = next((b for b in widget.get_children() if b.get_style_context().has_class("chosen")),None)
        if not self.row or not self.row.get_mapped():
            return
        if self.tick is None:
            self.place(0,False)
        s = self.slide
        if not s:
            return
        w = min(s.width,widget.get_allocated_width()-2)
        h = min(s.length,self.row.get_allocated_height()*1.6)
        x,y = (widget.get_allocated_width()-w)/2,s.center-h/2
        rounded(cr,x,y,w,h,min(8+6*s.lift,h/2))
        cr.set_source_rgba(*self.window.theme.accent,.97-.38*s.lift)
        cr.fill_preserve()
        grad = cairo.LinearGradient(x,y,x,y+h)
        grad.add_color_stop_rgba(0,1,1,1,.37*s.lift)
        grad.add_color_stop_rgba(.58,1,1,1,.02)
        grad.add_color_stop_rgba(1,1,1,1,.15*s.lift)
        cr.set_source(grad)
        cr.fill_preserve()
        cr.set_source_rgba(1,1,1,.14+.56*s.lift)
        cr.set_line_width(1)
        cr.stroke()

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
        if widget is side and side and self.window.mode in ("settings","files","photos"):
            self.selection(widget,cr)
        cr.restore()
        return False


def blur(image,radius):
    # Prefilter before decimation. Refraction and the rim remain native scale.
    from PIL import Image
    if radius<6 or image.width*image.height<24000:
        return image.filter(ImageFilter.GaussianBlur(radius))
    small = image.reduce(2).filter(ImageFilter.GaussianBlur(radius/2))
    return small.resize(image.size,Image.Resampling.BILINEAR)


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
        # The menu bar has no exposed glass edges. Sample past its lower
        # boundary so a maximized window contributes to the backdrop.
        end = y+self.height if self.bottom else min(frame.height,self.height+32)
        raw = behind(self.widget,frame,(0,y,self.width,end),True)
        if self.bottom:
            self.band = blur(raw,lib.blur_radius(6))
        else:
            from PIL import Image, ImageEnhance
            band = blur(raw,max(16,lib.blur_radius(0))).crop((0,0,self.width,self.height))
            band = ImageEnhance.Color(band.convert("RGB")).enhance(.21)
            band = Image.blend(band,Image.new("RGB",band.size,(16,16,18)),.48)
            rgb = GdkPixbuf.Pixbuf.new_from_bytes(
                GLib.Bytes.new(band.tobytes()),GdkPixbuf.Colorspace.RGB,False,
                8,self.width,self.height,self.width*3)
            self.backplate = Gdk.cairo_surface_create_from_pixbuf(rgb,1,None)
        self.cache.clear()
        self.widget.queue_draw()
        return False

    def draw_bar(self,cr):
        cr.save()
        cr.set_source_surface(self.backplate,0,0)
        cr.paint()
        shade = cairo.LinearGradient(0,0,self.width,0)
        for pos,amount in ((0,0),(.22,.09),(.39,.44),(.5,.77),(.61,.44),(.78,.09),(1,0)):
            shade.add_color_stop_rgba(pos,0,0,0,amount)
        cr.set_source(shade)
        cr.paint()
        cr.restore()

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
            img = texture(self.band.crop((x,y,x+w,y+h)),radius,6)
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
        if self.bottom and lib.light(0)>=0:
            # Clip the moving specular light to the surface alpha.
            x,y = lib.light(0)-left,lib.light(1)-top
            cr.save()
            cr.scale(w/base,1)
            glow = cairo.RadialGradient(x*base/w,y,0,x*base/w,y,124)
            glow.add_color_stop_rgba(0,1,1,1,.33)
            glow.add_color_stop_rgba(.62,.74,.91,1,.105)
            glow.add_color_stop_rgba(1,1,1,1,0)
            cr.set_source(glow)
            cr.mask_surface(surface,0,0)
            cr.restore()
        cr.restore()
