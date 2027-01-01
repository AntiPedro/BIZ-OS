"""GTK title strip and in-memory Genie animation for Bız OS application windows."""
import json
from pathlib import Path
import cairo
from glass import lib
from operations import load
from gi.repository import Gdk, Gtk, GLib

LAYOUT = json.loads(Path("/usr/share/biz/layout.json").read_text())
SLOTS = {"files":0, "editor":3, "calc":4, "notes":5, "clock":7, "photos":8,
         "calendar":6, "media":9, "terminal":10, "monitor":11, "settings":12,
         "help":1, "reminders":1, "launcher":1, "preview":8}


class Genie(Gtk.Window):
    def __init__(self, app, pixel_map, target):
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
        self.source = Gdk.cairo_surface_create_from_pixbuf(pixel_map, 1, None)
        self.frame = (x-left,y-top,w,h)
        self.dest = (dx-left,dy-top)
        self.count = min(int(lib.gate_metric(1)),max(16,h//5))
        self.start = None
        self.progress = 0
        self.connect("draw", self.draw_frame)
        self.connect("realize",lambda win:win.get_window().input_shape_combine_region(cairo.Region(),0,0))
        self.add_tick_callback(self.advance)

    def advance(self,_,clock):
        now = clock.get_frame_time()
        if self.start is None:
            self.start = now
        self.progress = (now-self.start)/(1e6*lib.gate_metric(0))
        if self.progress>=1:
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
        count = self.count
        cr.translate(x,y)
        # Use actual window and Dock coordinates, including off-centre targets.
        cr.set_antialias(cairo.ANTIALIAS_NONE)
        for j in range(count):
            row = lib.genie_band(self.progress,j/count,(j+1)/count,w,h,dx-x,dy-y,self.tile)
            top,bottom = round(row.top),round(row.bottom)
            width = row.right-row.left
            if bottom<=top or width<=0:
                continue
            cr.save()
            cr.rectangle(row.left,top,width,bottom-top)
            cr.clip()
            cr.translate(row.left,top)
            cr.scale(width/w,(bottom-top)*count/h)
            cr.set_source_surface(self.source,0,-j*h/count)
            cr.get_source().set_filter(cairo.FILTER_BILINEAR)
            cr.get_source().set_extend(cairo.EXTEND_PAD)
            cr.paint_with_alpha(row.alpha)
            cr.restore()
        return True


def shrink(app):
    screen = app.get_screen()
    surface = app.get_window()
    if not load("dock-options").get("genie",True) or not screen.is_composited() or not screen.get_rgba_visual() or not surface:
        app.iconify()
        return
    w,h = surface.get_width(),surface.get_height()
    if w*h > 3200000:
        app.iconify()
        return
    image = Gdk.pixbuf_get_from_window(surface,0,0,w,h)
    if not image:
        app.iconify()
        return
    width = screen.get_width()
    # Keep a small last-visible frame on the guest X window, never on disk.
    from backdrop import remember
    remember(surface.get_xid(),image)
    from pins import PATH,DEFAULTS
    try:
        order = json.loads(PATH.read_text())
        if not isinstance(order,list) or not 2<=len(order)<=48:
            order = DEFAULTS
    except (OSError,ValueError):
        order = DEFAULTS
    key = DEFAULTS[SLOTS[app.mode]]
    slot = order.index(key) if key in order else len(order)-2
    step = min(width//(len(order)+3),64,max(LAYOUT["STEP"],width//40))
    step = min(width//(len(order)+3),load("dock-options").get("size",step))
    tile,_,pad,_,margin,_,_ = LAYOUT["METRICS"][step]
    tx = round(width/2+(slot-(len(order)-1)/2)*step-tile/2)
    target = (tx,screen.get_height()-margin-pad-tile,tile)
    app.genie = Genie(app,image,target)
    app.iconify()
    app.genie.show_all()


def decorate(app, tools=None, sidebar=100):
    from appearance import Theme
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
    from glass import Panels
    layers = [(header, 1, 0)]
    if hasattr(app,"side"):
        layers.append((app.side,1,0))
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
