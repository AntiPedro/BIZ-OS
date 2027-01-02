"""Shared Golden Gate popup lists for the shell, Dock and GTK clients."""
from gi.repository import Gtk, Gdk, GLib, Pango
import cairo
from glass import lib, texture, background, Motion, blur, ButtonContact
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
      border:1px solid rgba(255,255,255,.26); background:rgba(30,30,33,.39);
      color:white; font:{FONT}px "Noto Sans";
    }}
    menu.golden menuitem {{
      min-height:{ROW}px; border-radius:{HOT}px; padding:0 8px;
      color:#fafafa; background:transparent;
    }}
    menu.golden menuitem:hover {{background:transparent;color:white;}}
    menu.golden menuitem:disabled {{color:#999;}}
    menu.golden separator {{
      min-height:1px; margin:{(SEP-1)/2}px 7px; background:rgba(255,255,255,.16);
    }}
    menu.golden .hint {{opacity:.70;}}
    menu.golden.desk {{ background:rgba(35,35,38,.32); border-radius:8px; padding:6px 9px; }}
    menu.golden.desk menuitem {{ min-height:27px; padding:0 8px; }}
    menu.golden.desk menuitem label {{ font:500 16px Inter; }}
    menu.golden.desk .hint {{ opacity:.56; }}
    menu.golden.desk separator {{ margin:6px 8px; }}
    """.encode())
    Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(),_provider,
                                              Gtk.STYLE_PROVIDER_PRIORITY_USER+2)


class GlassMenu(Gtk.Menu):
    surface = None
    progress = 1
    clock_id = None

    def start(self,*_):
        self.birth = GLib.get_monotonic_time()
        self.progress = .02 if self.get_settings().get_property("gtk-enable-animations") else 1
        if self.progress==1:
            self.surface = None
            return
        self.surface = None
        if self.clock_id is None:
            self.clock_id = self.add_tick_callback(self.advance)

    def advance(self,widget,clock):
        self.progress = max(.02,(clock.get_frame_time()-self.birth)/1e6)
        self.queue_draw()
        if self.progress>=.42 or not self.get_mapped():
            self.progress = 1
            self.clock_id = None
            return False
        return True

    def do_draw(self,cr):
        w,h = self.get_allocated_width(),self.get_allocated_height()
        cr.save()
        if self.progress<1 and w>1 and h>1:
            f = lib.popup_frame(w,h,self.progress,RADIUS)
            cr.translate(f.x,f.y)
            cr.scale(f.w/w,f.h/h)
            cr.push_group()
        if self.surface:
            cr.set_source_surface(self.surface,0,0)
            cr.paint()
        Gtk.Menu.do_draw(self,cr)
        if self.progress<1 and w>1 and h>1:
            cr.pop_group_to_source()
            cr.paint_with_alpha(f.alpha*(.65+.35*f.show))
        cr.restore()
        return True


def make(owner, rows):
    install()
    menu = GlassMenu()
    menu.connect("map",menu.start)
    menu.highlight = Highlight(menu)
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
        menu.highlight.bind(item)
        box = Gtk.Box(spacing=9)
        if len(detail)>1:
            image = (Gtk.Image.new_from_icon_name(detail[1],Gtk.IconSize.MENU)
                     if isinstance(detail[1],str) else Gtk.Image.new_from_pixbuf(detail[1]))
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


class Highlight:
    """A selection follows keyboard and mouse focus across adjacent items.

    Draw below GTK labels, retaining GTK's real hit boxes and submenu grabs.
    Each popup has its own spring so child menus cannot move their parent.
    """
    def __init__(self,menu,bar=False):
        self.bar = bar
        self.menu = menu
        self.center = self.tick = None
        self.alpha = Motion(0)
        self.size = Motion(0)
        menu.connect("unmap",self.reset)

    def reset(self,*_):
        if self.tick is not None:
            self.menu.remove_tick_callback(self.tick)
        self.tick = self.center = None
        self.alpha = Motion(0)

    def bind(self,item):
        item._contact = ButtonContact(item)
        item.connect("select",self.start)
        item.connect("deselect",self.start)
        item.connect("draw",self.paint)

    def bounds(self,item):
        rect = item.get_allocation()
        return (rect.x,rect.width) if self.bar else (rect.y,rect.height)

    def start(self,*_):
        if self.tick is None:
            self.last = None
            self.tick = self.menu.add_tick_callback(self.frame)

    def frame(self,menu,clock):
        now = clock.get_frame_time()
        dt = (now-self.last)/1e6 if self.last else 1/60
        self.last = now
        item = menu.get_selected_item()
        on = item is not None and item.get_sensitive()
        moving = self.alpha.step(1 if on else 0,dt,1)
        if on:
            pos,length = self.bounds(item)
            center = pos+length/2
            if self.center is None:
                self.center,self.size = Motion(center),Motion(length)
            moving |= self.center.step(center,dt,1)
            moving |= self.size.step(length,dt)
        menu.queue_draw()
        if not moving:
            self.tick = None
            if not on:
                self.center = None
        return moving

    def paint(self,item,cr):
        if self.center is None or self.alpha.value<=0:
            return False
        pos,length = self.bounds(item)
        stretch = min(9,abs(self.center.velocity)*.006)
        width = self.size.value+stretch
        start = self.center.value-pos-width/2
        if start>length or start+width<0:
            return False
        from desktop import rounded
        w,h = item.get_allocated_width(),item.get_allocated_height()
        cr.save()
        cr.rectangle(0,0,w,h)
        cr.clip()
        if self.bar:
            rounded(cr,start,0,width,h,6)
            cr.set_source_rgba(1,1,1,.22*self.alpha.value)
        else:
            rounded(cr,0,start,w,width,HOT)
            cr.set_source_rgba(.03,.46,.98,.95*self.alpha.value)
        cr.fill_preserve()
        sheen = cairo.LinearGradient(0,0,0,h)
        sheen.add_color_stop_rgba(0,1,1,1,(.10+.025*stretch)*self.alpha.value)
        sheen.add_color_stop_rgba(.65,1,1,1,0)
        sheen.add_color_stop_rgba(1,1,1,1,.09*self.alpha.value)
        cr.set_source(sheen)
        cr.fill()
        cr.restore()
        return False


def attach_glass(menu):
    # One backdrop texture per visible menu. No capture on highlight changes.
    def capture():
        if not menu.get_mapped():
            return False
        _,x,y = menu.get_window().get_origin()
        w,h = menu.get_allocated_width(),menu.get_allocated_height()
        if 8<=w<=1024 and 4<=h<=2160:
            band = behind(menu,background(menu),(x,y,x+w,y+h),True)
            from viewers import pool
            birth = menu.birth
            radius = 8 if menu.get_style_context().has_class("desk") else RADIUS
            def paint(job):
                if menu.get_mapped() and menu.birth==birth and not job.exception():
                    pix = job.result()
                    if pix:
                        menu.surface = Gdk.cairo_surface_create_from_pixbuf(pix,1,None)
                        menu.queue_draw()
                return False
            # Avoid blocking the GTK menu grab. Never publish a stale capture
            # to a later popup using the same menu.
            pool.submit(lambda:texture(blur(band,lib.blur_radius(1)),radius,1)).add_done_callback(
                lambda job:GLib.idle_add(paint,job))
        return False
    menu.connect("map",lambda *_:GLib.idle_add(capture))


def popup(owner, event, rows,desktop=False):
    menu = make(owner,rows)
    if desktop:
        menu.get_style_context().add_class("desk")
        menu.set_size_request(min(432,owner.get_screen().get_width()-24),-1)
    menu.popup_at_pointer(event)
    return True


def text_actions(view):
    def context(widget,event):
        if event.button!=3:
            return False
        buf = view.get_buffer()
        clip = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
        if not buf.get_has_selection():
            x,y = view.window_to_buffer_coords(Gtk.TextWindowType.TEXT,int(event.x),int(event.y))
            hit = view.get_iter_at_location(x,y)
            if hit[0]:
                buf.place_cursor(hit[1])
        selected,editable = buf.get_has_selection(),view.get_editable()
        return popup(view,event,[
            ("Kes",(lambda:buf.cut_clipboard(clip,True)) if selected and editable else None,"Ctrl+X"),
            ("Kopyala",(lambda:buf.copy_clipboard(clip)) if selected else None,"Ctrl+C"),
            ("Yapıştır",(lambda:buf.paste_clipboard(clip,None,True)) if editable else None,"Ctrl+V"),
            None,("Tümünü Seç",lambda:buf.select_range(*buf.get_bounds()),"Ctrl+A"),
            ("Seçimi Kaldır",lambda:buf.place_cursor(buf.get_iter_at_mark(buf.get_insert())))])
    view.connect("button-press-event",context)
