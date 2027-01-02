"""One cached refraction texture per strip. Only the highlights move per frame."""
import ctypes as c
from pathlib import Path
from PIL import ImageFilter
from backdrop import behind, wallpaper
from gi.repository import GLib, GdkPixbuf, Gdk, Gio, Gtk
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


class Response(c.Structure):
    _fields_ = [(name,F) for name in ("sx","sy","dx","dy","glow","shine")]+[("moving",I)]


class Lens(c.Structure):
    _fields_ = [(name,F) for name in ("center","width","height","fill","lift","face",
                                      "inner_width","inner_height")]+[("moving",I)]


class Contact:
    """Drive Clisse from the GTK frame clock without taking pointer grabs."""
    def __init__(self):
        self.frame = None
        self.x = self.y = 0
        self.w = self.h = 1

    def send(self,op,dt=0):
        self.frame = lib.interaction(id(self),op,self.x,self.y,self.w,self.h,dt)
        return self.frame.moving

    def down(self,x,y,w,h):
        self.x,self.y,self.w,self.h = x,y,w,h
        self.send(1)

    def cancel(self,*_):
        self.send(0)
        self.frame = None

    def sheen(self,cr):
        f = self.frame
        if not f or f.glow<.002:
            return
        from desktop import rounded
        w,h = self.w,self.h
        cr.save()
        rounded(cr,1,1,w-2,h-2,min(13,w/2-1,h/2-1))
        cr.clip()
        cr.translate(self.x+f.dx,self.y+f.dy)
        cr.scale(f.sx,f.sy)
        grad = cairo.RadialGradient(0,0,0,0,0,max(18,min(105,w*.75)))
        grad.add_color_stop_rgba(0,1,1,1,.33*f.glow)
        grad.add_color_stop_rgba(.55,.76,.9,1,.13*f.glow)
        grad.add_color_stop_rgba(1,1,1,1,.035*f.shine)
        cr.set_source(grad)
        cr.paint()
        cr.restore()


class ButtonContact(Contact):
    def __init__(self,button):
        super().__init__()
        self.tick = None
        self.held = self.key = False
        self.hover,self.focus = Motion(0),Motion(0)
        self.toggle = isinstance(button,Gtk.Switch)
        self.range = isinstance(button,Gtk.Scale) and not button.get_draw_value() and (
            button.get_orientation()==Gtk.Orientation.HORIZONTAL)
        self.lens = None
        if self.toggle or self.range:
            if self.toggle:
                compact = button.get_style_context().has_class("compact")
                button.set_size_request(36 if compact else 62,20 if compact else 30)
            button.connect("notify::active" if self.toggle else "value-changed",self.wake)
            button.connect("draw",self.draw_lens)
            self.update_lens(button,4,0)
        else:
            button.connect_after("draw",self.draw)
        # Observe before GTK gestures consume events. GTK retains sole ownership
        # of grabs, activation and the value delivered to application callbacks.
        button.connect("event",self.event)
        button.connect("state-flags-changed",self.wake)
        button.connect("notify::has-focus",self.wake)
        button.connect("unmap",self.stop)
        button.connect("grab-broken-event",self.stop)
        button.connect("destroy",self.stop)

    def update_lens(self,b,op,dt):
        if self.toggle:
            v = float(b.get_active())
        elif self.range:
            a = b.get_adjustment()
            v = (b.get_value()-a.get_lower())/max(1e-6,a.get_upper()-a.get_lower())
            if b.get_inverted():
                v = 1-v
        else:
            return
        self.lens = lib.control_lens(id(self),self.toggle,op,v,self.x/max(1,self.w),
                                     b.get_allocated_width(),dt)

    def stop(self,button,*_):
        if self.tick is not None:
            button.remove_tick_callback(self.tick)
        self.tick = None
        self.held = self.key = False
        self.hover,self.focus = Motion(0),Motion(0)
        if self.lens is not None:
            lib.control_lens(id(self),0,0,0,0,0,0)
            self.lens = None
        self.cancel()
        return False

    def wake(self,b,*_):
        if b.get_mapped() and self.tick is None:
            self.last = None
            self.tick = b.add_tick_callback(self.advance)

    def pointer(self,b,op,x,y):
        self.w,self.h = b.get_allocated_width(),b.get_allocated_height()
        self.x,self.y = x,y
        self.held = op in (1,2)
        if self.toggle or self.range:
            self.update_lens(b,op,0)
        else:
            self.send(op)
        self.wake(b)

    def event(self,b,e):
        if not b.get_mapped() or not b.is_sensitive():
            return False
        kind = e.type
        if kind in (Gdk.EventType.BUTTON_PRESS,Gdk.EventType.BUTTON_RELEASE,Gdk.EventType.MOTION_NOTIFY):
            if kind==Gdk.EventType.MOTION_NOTIFY:
                if not self.held:
                    return False
                op = 2
            elif e.get_button()[1]==1:
                op = 1 if kind==Gdk.EventType.BUTTON_PRESS else 3
            else:
                return False
            _,x,y = e.get_coords()
            self.pointer(b,op,x,y)
        elif kind in (Gdk.EventType.KEY_PRESS,Gdk.EventType.KEY_RELEASE):
            if e.get_keyval()[1] in (Gdk.KEY_Return,Gdk.KEY_KP_Enter,Gdk.KEY_space):
                down = kind==Gdk.EventType.KEY_PRESS
                if self.key!=down:
                    self.key = down
                    self.pointer(b,5 if down else 6,b.get_allocated_width()/2,b.get_allocated_height()/2)
        elif kind==Gdk.EventType.FOCUS_CHANGE and self.key and not b.has_focus():
            self.stop(b)
        return False

    def advance(self,b,clock):
        now = clock.get_frame_time()
        dt = (now-self.last)/1e6 if self.last else 1/60
        self.last = now
        if not b.is_sensitive() or not b.get_settings().get_property("gtk-enable-animations"):
            self.tick = None
            self.stop(b)
            b.queue_draw()
            return False
        moving = self.hover.step(int(bool(b.get_state_flags() & Gtk.StateFlags.PRELIGHT)),dt,1)
        moving |= self.focus.step(int(b.has_visible_focus()),dt,1)
        if self.toggle or self.range:
            self.update_lens(b,4,dt)
            moving |= bool(self.lens.moving)
        elif self.frame:
            moving |= bool(self.send(4,dt))
            if not self.held and not self.key and not self.frame.moving:
                self.frame = None
        b.queue_draw()
        if not moving:
            self.tick = None
        return bool(moving)

    def draw(self,b,cr):
        from desktop import rounded
        w,h = b.get_allocated_width(),b.get_allocated_height()
        if min(w,h)<6:
            return False
        if self.hover.value or self.focus.value:
            cr.save()
            rounded(cr,1,1,w-2,h-2,min(11,(min(w,h)-2)/2))
            cr.set_source_rgba(1,1,1,.07*self.hover.value)
            cr.fill_preserve()
            cr.set_source_rgba(.53,.79,1,min(1,.8*self.focus.value+.13*self.hover.value))
            cr.set_line_width(1+self.focus.value)
            cr.stroke()
            cr.restore()
        if self.frame:
            self.sheen(cr)
        return False

    def draw_lens(self,b,cr):
        from desktop import rounded
        w,h = b.get_allocated_width(),b.get_allocated_height()
        if w<30 or h<12:
            return False
        if self.lens is None or not b.get_settings().get_property("gtk-enable-animations"):
            if self.lens is not None:
                lib.control_lens(id(self),0,0,0,0,0,0)
            self.update_lens(b,4,0)
        f = self.lens
        cr.save()
        if not b.is_sensitive():
            cr.push_group()
        if self.toggle:
            scale = min(1.,w/62,h/26)
            cr.translate((w-62*scale)/2,h/2)
            cr.scale(scale,scale)
            w = 62
        else:
            cr.translate(0,h/2)
        def track(x,width,height,fill):
            rounded(cr,x,-height/2,width,height,height/2)
            cr.set_source_rgba(.48,.49,.53,.56)
            cr.fill_preserve()
            cr.save()
            cr.clip()
            cr.set_source_rgba(.055,.47,1,fill if self.toggle else 1)
            cr.rectangle(x,-height/2,width if self.toggle else fill,height)
            cr.fill()
            cr.restore()
        track(0,w,26 if self.toggle else 6,f.fill)
        cr.save()
        rounded(cr,f.center-f.width/2,-f.height/2,f.width,f.height,f.height/2)
        cr.clip()
        if f.lift>.01:
            if self.toggle:
                track((w-f.inner_width)/2,f.inner_width,f.inner_height,f.fill)
            else:
                track(0,w,f.inner_height,f.inner_width)
        cr.set_source_rgba(.98,.99,1,f.face)
        cr.paint()
        rim = cairo.LinearGradient(0,-f.height/2,0,f.height/2)
        rim.add_color_stop_rgba(0,1,1,1,.8)
        rim.add_color_stop_rgba(.49,1,1,1,.04+.1*self.hover.value)
        rim.add_color_stop_rgba(1,.68,.83,1,.34)
        cr.set_source(rim)
        cr.paint()
        cr.restore()
        rounded(cr,f.center-f.width/2,-f.height/2,f.width,f.height,f.height/2)
        cr.set_line_width(1+1.5*self.focus.value)
        cr.set_source_rgba(.36,.7,1,.96) if self.focus.value>.1 else cr.set_source_rgba(1,1,1,.65)
        cr.stroke()
        if not b.is_sensitive():
            cr.pop_group_to_source()
            cr.paint_with_alpha(.45)
        cr.restore()
        return True


def controls(root):
    """Bind once, including controls inserted by an application page change."""
    def visit(widget):
        if isinstance(widget,(Gtk.Button,Gtk.Switch,Gtk.Scale)):
            if not hasattr(widget,"_contact"):
                widget._contact = ButtonContact(widget)
        elif isinstance(widget,Gtk.Container):
            for child in widget.get_children():
                visit(child)
    # Only scan when GTK reallocates content, never from the draw loop.
    def bind(*_):
        root._binding = None
        if root.get_mapped():
            visit(root)
            if root.get_titlebar():
                visit(root.get_titlebar())
        return False
    def changed(*_):
        if root._binding is None:
            root._binding = GLib.timeout_add(95,bind)
    root._binding = None
    def mapped(*_):
        # Request one full client repaint after the WM has finalized the
        # initial X11 placement. Later draws stay clipped to GTK damage.
        def refresh():
            if root.get_mapped():
                root.queue_draw()
            return False
        GLib.timeout_add(180,refresh)
        bind()
    root.connect("map",mapped)
    root.connect("size-allocate",changed)


class Slide(c.Structure):
    _fields_ = [("center",F),("length",F),("width",F),("lift",F),("moving",I)]


class Popup(c.Structure):
    _fields_ = [(k,F) for k in ("x","y","w","h","alpha","show","r")]


class Band(c.Structure):
    _fields_ = [(k,F) for k in ("left","right","top","bottom","alpha")]


for name, result, args in [
    ("control_lens",Lens,[U,I,I,F,F,F,F]),
    ("interaction",Response,[U,I,F,F,F,F,F]),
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
    if not (8<=w<=8192 and 4<=h<=4320 and w*h<=4194304):
        return None
    raw = image.tobytes()
    out = c.create_string_buffer(w*h*4)
    if not lib.render(raw,len(raw),out,len(out),w,h,radius,kind):
        return None
    return GdkPixbuf.Pixbuf.new_from_bytes(
        GLib.Bytes.new(out.raw), GdkPixbuf.Colorspace.RGB, True, 8, w, h, w*4)


def background(widget):
    src = PREF.read_text().strip() if PREF.exists() else "strait.png"
    screen = widget.get_screen()
    photo = PREF.parent/"biz-photo.jpg"
    if src==str(photo) and photo.is_file():
        try:
            return wallpaper(photo,(screen.get_width(),screen.get_height()),photo.stat().st_mtime_ns)
        except (ValueError,OSError):
            pass
    if src not in ("strait.png", "baker-beach.jpg"):
        src = "strait.png"
    return wallpaper(ROOT/src, (screen.get_width(), screen.get_height()))


def dialog_surface(dialog):
    from appearance import Theme
    dialog.get_style_context().add_class("gate")
    dialog.theme = Theme(dialog)
    dialog.mode = "dialog"
    dialog.panels = Panels(dialog,(dialog.get_content_area(),1,14))
    controls(dialog)


class Panels:
    """One debounced backdrop pass per window, never during interactive resize."""
    def __init__(self, window, *layers):
        self.window, self.layers = window, layers
        self.images = {}
        self.geometry = {}
        self.signatures = {}
        self.render_count = 0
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
        self.signatures.clear()

    def resized(self,widget,rect):
        geometry = rect.x,rect.y,rect.width,rect.height
        if self.geometry.get(widget)!=geometry:
            self.geometry[widget] = geometry
            self.schedule()

    def schedule(self, *_):
        if self.disposed:
            return False
        if self.pending:
            GLib.source_remove(self.pending)
        self.pending = GLib.timeout_add(85, self.update)
        return False

    def update(self):
        self.pending = None
        if not self.window.get_mapped():
            return False
        if self.busy:
            self.schedule()
            return False
        _,ox,oy = self.window.get_window().get_origin()
        from health import constrained
        if constrained() and self.images:
            # Retain already-painted glass instead of re-reading the full desktop.
            wallpaper.cache_clear()
            return False
        frame = background(self.window)
        for widget,kind,radius in self.layers:
            xy = widget.translate_coordinates(self.window,0,0)
            w,h = widget.get_allocated_width(),widget.get_allocated_height()
            if not xy or w<8 or h<4 or w*h>4194304:
                continue
            x,y = ox+xy[0],oy+xy[1]
            if not widget.get_mapped():
                continue
            band = behind(self.window,frame,(x,y,x+w,y+h))
            # Reject identical X11 captures before blurring or allocating RGBA.
            key = (w,h,hash(band.tobytes()))
            if self.signatures.get(widget)==key:
                continue
            # Restrict X11 and Cairo calls to the GTK thread. Only a private
            # crop and the stateless CPU lens shader run on the worker.
            from viewers import pool
            self.busy += 1
            def finish(job,target=widget,dimensions=(w,h),signature=key):
                self.busy -= 1
                if self.disposed or not target.get_mapped():
                    return False
                if dimensions!=(target.get_allocated_width(),target.get_allocated_height()):
                    self.schedule()
                    return False
                pixels = job.result()
                if pixels:
                    self.render_count += 1
                    self.signatures[target] = signature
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
        settings = getattr(self.window,"mode",None)=="settings"
        if settings and widget is not side:
            cr.set_source_rgb(.125,.129,.137)
            cr.rectangle(268 if widget is self.window.get_titlebar() else 0,0,width,height)
            cr.fill()
        if img:
            cr.set_source_surface(img,0,0)
            amount = self.window.theme.opacity
            weight = .86 if widget is self.window.get_titlebar() else .94
            if widget is getattr(self.window,"main",None):
                weight = .48
            if settings:
                if widget is self.window.get_titlebar():
                    cr.rectangle(0,0,268,height)
                    cr.clip()
                weight = .28 if widget is not self.window.main else .035
            cr.paint_with_alpha(amount*weight)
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
        signature = hash(raw.tobytes())
        if getattr(self,"signature",None)==signature:
            return False
        self.signature = signature
        if self.bottom:
            self.band = blur(raw,max(4,lib.blur_radius(6)))
        else:
            from PIL import Image, ImageEnhance
            band = blur(raw,max(16,lib.blur_radius(0))).crop((0,0,self.width,self.height))
            band = ImageEnhance.Color(band.convert("RGB")).enhance(.21)
            band = Image.blend(band,Image.new("RGB",band.size,(16,16,18)),.48)
            self.backplate = Gdk.cairo_surface_create_from_pixbuf(texture(band,0,7),1,None)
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
            cr.rectangle(x-125,0,250,h)
            cr.clip()
            cr.scale(w/base,1)
            glow = cairo.RadialGradient(x*base/w,y,0,x*base/w,y,124)
            glow.add_color_stop_rgba(0,1,1,1,.33)
            glow.add_color_stop_rgba(.62,.74,.91,1,.105)
            glow.add_color_stop_rgba(1,1,1,1,0)
            cr.set_source(glow)
            cr.mask_surface(surface,0,0)
            cr.restore()
        cr.restore()
