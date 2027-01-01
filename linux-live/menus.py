"""Shared Golden Gate popup lists for the shell, Dock and GTK clients."""
from gi.repository import Gtk, Gdk, GLib, Pango
from PIL import ImageFilter
from glass import lib, texture, background
from backdrop import behind

ROW, SEP, PAD, INSET, HOT, RADIUS, WIDTH, FONT, CX = [lib.metric(i,64) for i in range(4,13)]
_provider = None


def install():
    global _provider
    if _provider:
        return
    _provider = Gtk.CssProvider()
    _provider.load_from_data(f"""
    menu.golden {{
      padding:{PAD}px {INSET}px; border-radius:{RADIUS}px;
      border:1px solid rgba(255,255,255,.23); background:rgba(30,30,33,.74);
      color:white; font:{FONT}px "Noto Sans";
    }}
    menu.golden menuitem {{
      min-height:{ROW}px; border-radius:{HOT}px; padding:0 8px;
      color:#fafafa; background:transparent;
    }}
    menu.golden menuitem:hover {{background:#087bfa;color:white;}}
    menu.golden menuitem:disabled {{color:#999;}}
    menu.golden separator {{
      min-height:1px; margin:{(SEP-1)/2}px 7px; background:rgba(255,255,255,.16);
    }}
    menu.golden .hint {{opacity:.70;}}
    """.encode())
    Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(),_provider,
                                              Gtk.STYLE_PROVIDER_PRIORITY_USER+2)


def make(owner, rows):
    install()
    menu = Gtk.Menu()
    owner.menu = menu
    menu.get_style_context().add_class("golden")
    menu.set_reserve_toggle_size(False)
    menu.set_size_request(int(WIDTH),-1)
    if callable(rows):
        menu.connect("show",lambda _:populate(menu,rows()))
    else:
        populate(menu,rows)
    attach_glass(menu)
    return menu


def populate(menu,rows):
    for child in menu.get_children():
        child.destroy()
    for row in rows:
        if row is None:
            menu.append(Gtk.SeparatorMenuItem())
            continue
        name,action,*detail = row
        item = Gtk.MenuItem()
        box = Gtk.Box(spacing=9)
        if len(detail)>1:
            image = Gtk.Image.new_from_icon_name(detail[1],Gtk.IconSize.MENU)
            image.set_size_request(round(CX)-6,-1)
            box.add(image)
        title = Gtk.Label(label=name,xalign=0)
        title.set_ellipsize(Pango.EllipsizeMode.END)
        title.set_max_width_chars(35)
        box.pack_start(title,True,True,0)
        if detail and detail[0]:
            hint = Gtk.Label(label=detail[0])
            hint.get_style_context().add_class("hint")
            box.pack_end(hint,False,False,3)
        item.add(box)
        if isinstance(action,list):
            item.set_submenu(make(item,action))
        elif action:
            item.connect("activate",lambda _,run=action:run())
        else:
            item.set_sensitive(False)
        menu.append(item)

    for child in menu.get_children():
        child.show_all()


def attach_glass(menu):
    # One backdrop texture per visible menu. No capture on highlight changes.
    def capture():
        if not menu.get_mapped():
            return False
        _,x,y = menu.get_window().get_origin()
        w,h = menu.get_allocated_width(),menu.get_allocated_height()
        if 8<=w<=1024 and 4<=h<=2160:
            band = behind(menu,background(menu),(x,y,x+w,y+h),True)
            pix = texture(band.filter(ImageFilter.GaussianBlur(lib.blur_radius(1))),RADIUS,1)
            if pix:
                menu.surface = Gdk.cairo_surface_create_from_pixbuf(pix,1,None)
                menu.queue_draw()
        return False
    def paint(_,cr):
        if getattr(menu,"surface",None):
            cr.save()
            cr.set_source_surface(menu.surface,0,0)
            cr.paint()
            cr.restore()
        return False
    menu.connect("map",lambda *_:GLib.idle_add(capture))
    menu.connect("draw",paint)


def popup(owner, event, rows):
    make(owner,rows).popup_at_pointer(event)
    return True
