"""GTK title strip and in-memory Genie animation for Bız OS application windows."""
import json
from pathlib import Path
import cairo
import ctypes
from glass import lib
from operations import load
from gi.repository import Gdk, Gtk, GLib

LAYOUT = json.loads(Path("/usr/share/biz/layout.json").read_text())
SLOTS = {"files":0, "editor":3, "calc":4, "notes":5, "clock":7, "photos":8,
         "calendar":6, "media":9, "terminal":10, "monitor":11, "settings":12,
         "help":1, "reminders":1, "launcher":1, "preview":8}


class Genie(Gtk.Window):
    def __init__(self, app, pixel_map, target, reverse=False):
        self.reverse = reverse
        super().__init__(type=Gtk.WindowType.POPUP)
        self.set_visual(app.get_screen().get_rgba_visual())
        self.set_app_paintable(True)
        self.set_accept_focus(False)
        self.set_type_hint(Gdk.WindowTypeHint.DOCK)
        self.set_keep_above(True)
        x, y = app.get_position()
        w, h = pixel_map.get_width(), pixel_map.get_height()
        dx, dy, self.tile = target
        left, top = min(x,dx), min(y,dy)
        self.move(left, top)
        self.set_default_size(max(x+w, dx+self.tile)-left, max(y+h,dy+self.tile)-top)
        # Bound the CPU raster cost only during motion. Keep the real window native.
        self.scale = 2 if w*h>1000000 else 1
        if self.scale==2:
            from gi.repository import GdkPixbuf
            w,h = (w+1)//2,(h+1)//2
            pixel_map = pixel_map.scale_simple(w,h,GdkPixbuf.InterpType.BILINEAR)
            self.tile = (self.tile+1)//2
        self.source = cairo.ImageSurface(cairo.FORMAT_ARGB32,w,h)
        context = cairo.Context(self.source)
        Gdk.cairo_set_source_pixbuf(context,pixel_map,0,0)
        context.paint()
        self.source.flush()
        # Separate image buffers stay alive until the animation ends.
        self.output = cairo.ImageSurface(cairo.FORMAT_ARGB32,max((x-left)//self.scale+w,(dx-left)//self.scale+self.tile),max(h,(dy-y)//self.scale+self.tile))
        self.pixels = (ctypes.c_uint32*(w*h)).from_buffer(self.source.get_data())
        self.canvas = (ctypes.c_uint32*(self.output.get_width()*self.output.get_height())).from_buffer(self.output.get_data())
        self.frame = ((x-left)//self.scale,y-top,w,h)
        self.dest = ((dx-left)//self.scale,y-top+(dy-y)//self.scale)
        self.count = min(int(lib.gate_metric(1)),max(16,h//5))
        self.start = None
        self.progress = float(reverse)
        self.connect("draw", self.draw_frame)
        self.connect("realize",lambda win:win.get_window().input_shape_combine_region(cairo.Region(),0,0))
        self.add_tick_callback(self.advance)

    def advance(self,_,clock):
        now = clock.get_frame_time()
        if self.start is None:
            self.start = now
        elapsed = min(1.,(now-self.start)/(1e6*lib.gate_metric(0)))
        self.progress = 1-elapsed if self.reverse else elapsed
        if elapsed>=1:
            self.destroy()
            return False
        self.queue_draw()
        return True

    def draw_frame(self,_,cr):
        cr.set_operator(cairo.OPERATOR_SOURCE)
        cr.set_source_rgba(0,0,0,0)
        cr.paint()
        x,y,w,h = self.frame
        dx,dy = self.dest
        self.output.flush()
        if lib.genie_pixels(self.pixels,len(self.pixels),self.canvas,len(self.canvas),
                            w,h,self.output.get_width(),dx-x,dy-y,self.tile,self.progress):
            self.output.mark_dirty()
            cr.translate(0,y)
            cr.scale(self.scale,self.scale)
            cr.set_source_surface(self.output,0,0)
            cr.paint_with_alpha(lib.genie_band(self.progress,0,1,w,h,dx-x,dy-y,self.tile).alpha)
        return True


def target_for(app):
    screen = app.get_screen()
    width = screen.get_width()
    from backdrop import connection
    from Xlib import Xatom
    d = connection()
    if d:
        win = d.create_resource_object("window",app.get_window().get_xid())
        prop = win.get_full_property(d.intern_atom("_NET_WM_ICON_GEOMETRY"),Xatom.CARDINAL)
        if prop and len(prop.value)==4:
            x,y,t,_ = prop.value
            if x<width and y<screen.get_height() and 0<t<160:
                return x,y,t
    from pins import PATH,DEFAULTS
    try:
        order = json.loads(PATH.read_text())
        if not isinstance(order,list) or not 2<=len(order)<=48:
            order = DEFAULTS
    except (OSError,ValueError):
        order = DEFAULTS
    from suite import CATALOG
    key = CATALOG[app.mode][0] if app.mode in CATALOG else DEFAULTS[SLOTS.get(app.mode,1)]
    slot = order.index(key) if key in order else len(order)-2
    step = min(width//(len(order)+3),64,max(LAYOUT["STEP"],width//40))
    step = max(12,min(width//(len(order)+3),load("dock-options").get("size",step)))
    tile,_,pad,_,margin,_,_ = LAYOUT["METRICS"][step]
    tx = round(width/2+(slot-(len(order)-1)/2)*step-tile/2)
    return tx,screen.get_height()-margin-pad-tile,tile


def enabled(app):
    from health import constrained
    screen = app.get_screen()
    return (not constrained() and screen.is_composited() and screen.get_rgba_visual() and
            load("dock-options").get("genie",True) and not load("general").get("reduce"))


def animate(app,reverse):
    surface = app.get_window()
    if not surface or not enabled(app):
        return False
    w,h = surface.get_width(),surface.get_height()
    if not 0<w*h<=3200000:
        return False
    image = Gdk.pixbuf_get_from_window(surface,0,0,w,h)
    if not image:
        return False
    if not reverse:
        from backdrop import remember
        remember(surface.get_xid(),image)
    anim = Genie(app,image,target_for(app),reverse)
    app.genie = anim
    def finished(*_):
        if app.genie is anim:
            app.genie = None
            if reverse and app.get_window():
                app.get_window().set_opacity(1.)
    def expire():
        if app.genie is anim:
            anim.destroy()
        return False
    # Recover visibility even if a compositor stops delivering frame ticks.
    GLib.timeout_add(1200,expire)
    anim.connect("destroy",finished)
    anim.show_all()
    return True


def cancel(app):
    if app.reveal_timer:
        GLib.source_remove(app.reveal_timer)
        app.reveal_timer = None
    if app.genie:
        app.genie.destroy()
    if app.get_window():
        app.get_window().set_opacity(1.)


def shrink(app):
    cancel(app)
    try:
        animate(app,False)
    finally:
        app.iconify()


def motion(app):
    app.genie = app.reveal_timer = None
    def reveal():
        app.reveal_timer = None
        started = False
        try:
            if app.get_mapped() and not app.get_window().get_state() & Gdk.WindowState.ICONIFIED:
                started = animate(app,True)
        finally:
            if not started and app.get_window():
                app.get_window().set_opacity(1.)
        return False

    def begin(*_):
        cancel(app)
        if enabled(app):
            # The compositor hides the X surface, GTK still paints into its pixmap.
            app.get_window().set_opacity(0.)
            app.reveal_timer = GLib.timeout_add(70,reveal)

    def changed(_,event):
        if event.changed_mask & Gdk.WindowState.ICONIFIED:
            if not event.new_window_state & Gdk.WindowState.ICONIFIED:
                begin()
            elif app.reveal_timer or (app.genie and app.genie.reverse):
                cancel(app)
        return False

    # Launchpad, shortcuts, file associations and the Dock share the same map path.
    def register(*_):
        from backdrop import connection
        from Xlib import Xatom
        d = connection()
        if d:
            app.get_display().sync()
            win = d.create_resource_object("window",app.get_window().get_xid())
            win.change_property(d.intern_atom("_BIZ_NATIVE_GENIE"),Xatom.CARDINAL,32,[1])
            d.sync()
        begin()
    app.connect("realize",register)
    app.connect("window-state-event",changed)
    app.connect("destroy",lambda *_:cancel(app))


def decorate(app, tools=None, sidebar=100):
    from appearance import Theme
    motion(app)
    app.theme = Theme(app)
    screen = app.get_screen()
    if screen.is_composited() and screen.get_rgba_visual():
        app.set_visual(screen.get_rgba_visual())
    header = Gtk.HeaderBar()
    header.set_show_close_button(False)
    header.set_custom_title(Gtk.Box())
    header.set_has_subtitle(False)
    header.set_name("gate-title")
    lights = Gtk.Box(spacing=11)
    lights.set_valign(Gtk.Align.CENTER)
    lights.set_size_request(sidebar-13,-1)
    for i,(name, tip, mark, action) in enumerate([
        ("close","Kapat","×",app.close),
        ("minimize","Küçült","−",lambda:shrink(app)),
        ("maximize","Büyüt","+",lambda:app.unmaximize() if app.is_maximized() else app.maximize())
    ]):
        button = Gtk.Button(label="")
        button.set_valign(Gtk.Align.CENTER)
        button.set_name("light-"+name)
        button.set_tooltip_text(tip)
        button.set_can_focus(False)
        button.connect("clicked",lambda _, f=action:f())
        button.connect("enter-notify-event",lambda b,_,m=mark:b.set_label(m))
        button.connect("leave-notify-event",lambda b,_:b.set_label(""))
        if i==2 and not app.get_resizable():
            button.set_sensitive(False)
        lights.pack_start(button,False,False,0)
    header.pack_start(lights)
    if tools is not None:
        tools.set_hexpand(True)
        header.pack_start(tools)
    elif app.mode not in ("calc","clock"):
        header.set_title(app.get_title().split(" · ")[-1])
    name = app.get_title()
    app.set_titlebar(header)
    from glass import Panels, controls
    controls(app)
    layers = [(header,1,12)]
    if hasattr(app,"main"):
        app.main.get_style_context().add_class("content-glass")
        layers.append((app.main,1,12))
    elif app.mode in ("calc","clock","editor"):
        app.connect("add",lambda _,child:setattr(app,"body_glass",Panels(app,(child,1,12))))
    if hasattr(app,"side"):
        layers.append((app.side,1,10))
    app.panels = Panels(app,*layers)
    app.set_title(name)
    header.show_all()
    def shortcut(_, event):
        if event.keyval == Gdk.KEY_m and event.state & Gdk.ModifierType.CONTROL_MASK:
            shrink(app)
            return True
        return False
    app.connect("key-press-event",shortcut)
    def context(_,event):
        if event.button!=3:
            return False
        import menus
        rows = [("Küçült",lambda:shrink(app),"Ctrl+M","window-minimize-symbolic")]
        if app.get_resizable():
            rows.append(("Önceki Boyut" if app.is_maximized() else "Büyüt",
                         app.unmaximize if app.is_maximized() else app.maximize,
                         "","window-maximize-symbolic"))
        rows += [None,("Kapat",app.close,"Alt+F4","window-close-symbolic")]
        return menus.popup(app,event,rows)
    header.add_events(Gdk.EventMask.BUTTON_PRESS_MASK)
    header.connect("button-press-event",context)
