"""Golden Gate desktop surface. The live XDG desktop directory is authoritative."""
import json
import math
import subprocess
import cairo
from gi.repository import Gtk,Gdk,GdkPixbuf,GLib,Gio,Pango,PangoCairo
import documents as docs
import menus
import operations as ops
from widgets import Cards
from glass import background,lib,PREF,ROOT

LAYOUT = json.loads((ROOT/"layout.json").read_text())
RIGHT, TOP, GAP = LAYOUT["GRID"]
BAR = LAYOUT["BAR"]


def rounded(cr,x,y,w,h,r):
    cr.new_sub_path()
    for i,(cx,cy) in enumerate(((x+w-r,y+r),(x+w-r,y+h-r),(x+r,y+h-r),(x+r,y+r))):
        cr.arc(cx,cy,r,(i-1)*math.pi/2,i*math.pi/2)
    cr.close_path()


def intersects(a,b):
    return a[0]<b[2] and b[0]<a[2] and a[1]<b[3] and b[1]<a[3]


class Desktop(Gtk.Window):
    def __init__(self,bar):
        super().__init__(title="Bız OS · Masaüstü")
        self.bar = bar
        self.set_type_hint(Gdk.WindowTypeHint.DESKTOP)
        self.set_skip_taskbar_hint(True)
        self.set_skip_pager_hint(True)
        self.set_keep_below(True)
        self.set_decorated(False)
        self.set_app_paintable(True)
        self.stick()
        self.folder = docs.desktop_dir()
        self.options = ops.load("desktop")
        self.positions = self.options.setdefault("positions",{})
        self.expanded = set()
        self.stacks = {}
        self.drag = None
        self.cards = Cards(self)
        self.drag_dest_set(Gtk.DestDefaults.ALL,[],Gdk.DragAction.COPY)
        self.drag_dest_add_uri_targets()
        self.connect("drag-data-received",self.receive)
        self.selected = set()
        self.items,self.icons = [],{}
        self.band,self.press = None,None
        self.dirty = None
        self.wall = None
        self.set_metrics(self.options.get("size",64))
        self.screen_size()
        self.get_screen().connect("size-changed",self.screen_size)
        self.add_events(Gdk.EventMask.BUTTON_PRESS_MASK|Gdk.EventMask.BUTTON_RELEASE_MASK|
                        Gdk.EventMask.BUTTON1_MOTION_MASK)
        for name,fn in [("draw",self.paint),("button-press-event",self.down),
                        ("button-release-event",self.up),("motion-notify-event",self.motion),
                        ("key-press-event",self.key),("grab-broken-event",self.cancel)]:
            self.connect(name,fn)
        self.watcher = Gio.File.new_for_path(str(self.folder)).monitor_directory(Gio.FileMonitorFlags.NONE,None)
        self.watcher.connect("changed",self.changed)
        self.pref = Gio.File.new_for_path(str(PREF)).monitor_file(Gio.FileMonitorFlags.NONE,None)
        self.pref.connect("changed",lambda *_: self.wallpaper())
        self.refresh()

    def set_metrics(self,size):
        self.icon = size
        self.cw,self.ch,self.font,self.lh = [int(lib.metric(i,size)) for i in range(4)]
        self.icons.clear()
        self.queue_draw()

    def screen_size(self,*_):
        screen = self.get_screen()
        self.w,self.h = screen.get_width(),screen.get_height()
        self.move(0,0)
        self.set_size_request(self.w,self.h)
        self.resize(self.w,self.h)
        self.wallpaper()

    def wallpaper(self):
        self.cards.images.clear()
        raw = background(self)
        pix = GdkPixbuf.Pixbuf.new_from_bytes(GLib.Bytes.new(raw.tobytes()),GdkPixbuf.Colorspace.RGB,
                                               False,8,self.w,self.h,3*self.w)
        self.wall = Gdk.cairo_surface_create_from_pixbuf(pix,1,None)
        self.queue_draw()

    def changed(self,*_):
        if not self.dirty:
            self.dirty = GLib.timeout_add(125,self.refresh)

    def refresh(self):
        self.dirty = None
        self.tags = ops.load("tags")
        order = self.options.get("sort","Ad")
        def sort(p):
            try:
                if order=="Boyut":
                    return -p.lstat().st_size
                if order=="Değişiklik Tarihi":
                    return -p.lstat().st_mtime
            except OSError:
                return 0 if order in ("Boyut","Değişiklik Tarihi") else (True,"",p.name.casefold())
            return (not p.is_dir(),p.suffix.lower() if order=="Tür" else "",p.name.casefold())
        actual = sorted((p for p in self.folder.iterdir() if self.options.get("hidden") or not p.name.startswith(".")),key=sort)
        self.stacks = {}
        if self.options.get("stacks"):
            loose = []
            for path in actual:
                suffix = path.suffix.lower().encode()[:8]
                shot = path.name.casefold().startswith(("screenshot","captura","ekran görüntüsü","ekran görüntü"))
                kind = -1 if path.is_dir() or path.suffix==".desktop" else lib.stack_type(int.from_bytes(suffix,"little"),shot)
                if kind<0:
                    loose.append(path)
                else:
                    key = ("Ekran Görüntüleri","Belgeler","Filmler","Görseller","Müzikler","PDF’ler","Tablolar","Sunular","Diğer")[kind]
                    self.stacks.setdefault(key,[]).append(path)
            actual = []
            for key,group in self.stacks.items():
                actual.append(key)
                if key in self.expanded:
                    actual.extend(group)
            actual.extend(loose)
        self.items = [] if self.options.get("hide_icons") else ["home","apps","trash"]+actual
        self.selected.intersection_update(self.items)
        self.queue_draw()
        return False

    def cell(self,i):
        rows = max(1,(self.h-BAR-TOP-90)//self.ch)
        col,row = divmod(i,rows)
        x = -RIGHT+col*self.cw if self.w>=1600 else self.w+RIGHT-(col+1)*self.cw
        y = BAR+TOP+row*self.ch
        if i<len(self.items):
            if not self.options.get("stacks"):
                x,y = self.positions.get(str(self.items[i]),(x,y))
            x = min(self.w-self.cw,max(0,x))
            y = min(self.h-80-self.ch,max(BAR+4,y))
        return x,y,x+self.cw,y+self.ch

    def hit(self,x,y):
        if x>=self.w or y<BAR:
            return None
        for i,item in enumerate(self.items):
            l,t,r,b = self.cell(i)
            if l+4<=x<r-4 and t<=y<b-4:
                return item
        return None

    def image(self,item):
        if item in self.stacks:
            return self.image(self.stacks[item][0])
        if isinstance(item,str):
            name = {"home":"Finder","apps":"Launchpad","trash":"trashempty@2x"}[item]
        else:
            name = "folder default" if item.is_dir() else "TextEdit" if item.suffix in docs.TEXT else "document"
            if item.is_dir() and str(item) in self.tags:
                color = ops.icon(item,self.tags)
                if Gtk.IconTheme.get_default().has_icon(color):
                    name = color
        if name not in self.icons:
            if name=="document" or name.startswith("folder-"):
                pix = Gtk.IconTheme.get_default().load_icon("text-x-generic" if name=="document" else name,self.icon,Gtk.IconLookupFlags.FORCE_SIZE)
            else:
                pix = GdkPixbuf.Pixbuf.new_from_file_at_scale(str(ROOT/"tahoe"/(name+".png")),self.icon,self.icon,True)
            self.icons[name] = Gdk.cairo_surface_create_from_pixbuf(pix,1,None)
        return self.icons[name]

    def paint(self,_,cr):
        cr.set_source_surface(self.wall,0,0)
        cr.paint()
        self.cards.paint(cr)
        clip = cr.clip_extents()
        for i,item in enumerate(self.items):
            cell = self.cell(i)
            if not intersects(cell,clip):
                continue
            l,t,r,_ = cell
            cx = (l+r)//2
            x = cx-self.icon//2
            selected = item in self.selected
            if selected:
                rounded(cr,x-4,t-3,self.icon+8,self.icon+7,10)
                cr.set_source_rgba(.12,.16,.23,.44)
                cr.fill_preserve()
                cr.set_source_rgba(1,1,1,.48)
                cr.set_line_width(1)
                cr.stroke()
            cr.set_source_surface(self.image(item),x,t)
            cr.rectangle(x,t,self.icon,self.icon)
            cr.fill()
            tag = self.tags.get(str(item))
            if tag in ops.COLORS:
                c = Gdk.RGBA()
                c.parse(ops.COLORS[tag])
                cr.set_source_rgb(c.red,c.green,c.blue)
                cr.arc(x+self.icon-6,t+self.icon-6,7,0,2*math.pi)
                cr.fill()
            text = {"home":"Ev","apps":"Uygulamalar","trash":"Çöp Sepeti"}.get(item)
            if item in self.stacks:
                text = ("▾ " if item in self.expanded else "▸ ")+item+" · "+str(len(self.stacks[item]))
            layout = self.create_pango_layout(text or item.name)
            layout.set_font_description(Pango.FontDescription(f"Inter Semi-Bold {self.font}px"))
            layout.set_width((self.cw-10)*Pango.SCALE)
            layout.set_alignment(Pango.Alignment.CENTER)
            layout.set_height(-2)
            layout.set_ellipsize(Pango.EllipsizeMode.MIDDLE)
            layout.set_wrap(Pango.WrapMode.WORD_CHAR)
            ink,_ = layout.get_pixel_extents()
            y = t+self.icon+GAP+1
            if selected:
                rounded(cr,l+ink.x,y-1,ink.width+10,ink.height+6,5)
                cr.set_source_rgb(.04,.43,.94)
                cr.fill()
            else:
                cr.move_to(l+5,y+1)
                PangoCairo.layout_path(cr,layout)
                cr.set_line_width(2.5)
                cr.set_source_rgba(0,0,0,.46)
                cr.stroke()
            cr.move_to(l+5,y)
            cr.set_source_rgb(1,1,1)
            PangoCairo.show_layout(cr,layout)
        if self.drag and self.drag[-1]:
            item,_,_,dx,dy,_ = self.drag
            cr.set_source_surface(self.image(item),dx-self.icon/2,dy-self.icon/2)
            cr.paint_with_alpha(.8)
        if self.band:
            l,t,r,b = self.band
            cr.rectangle(l+.5,t+.5,r-l,b-t)
            cr.set_source_rgba(.23,.59,1,.22)
            cr.fill_preserve()
            cr.set_source_rgba(1,1,1,.84)
            cr.set_line_width(1)
            cr.stroke()
        return True

    def select(self,items):
        for item in self.selected ^ items:
            l,t,_,_ = self.cell(self.items.index(item))
            self.queue_draw_area(l,t-4,self.cw,self.ch+6)
        self.selected = items

    def down(self,_,event):
        target = self.hit(event.x,event.y)
        self.bar.active = None
        self.bar.title.set_label("Masaüstü")
        self.cancel()
        if event.button==3 and event.type==Gdk.EventType.BUTTON_PRESS:
            if target not in self.selected:
                self.select({target} if target else set())
            return menus.popup(self,event,self.context(target),desktop=not target or target in self.stacks)
        if event.button!=1:
            return False
        if target in self.stacks:
            if event.type==Gdk.EventType.BUTTON_PRESS:
                self.open(target)
            return True
        if event.type==Gdk.EventType.DOUBLE_BUTTON_PRESS:
            if target:
                self.open(target)
            return True
        if event.type!=Gdk.EventType.BUTTON_PRESS:
            return True
        if not target and self.cards.click(event.x,event.y):
            return True
        toggle = event.state & (Gdk.ModifierType.CONTROL_MASK|Gdk.ModifierType.SHIFT_MASK)
        if target:
            if toggle or target not in self.selected:
                self.select(self.selected^{target} if toggle else {target})
            if not toggle:
                self.drag = (target,event.x,event.y,event.x,event.y,False)
        else:
            if not toggle:
                self.select(set())
            self.press = (event.x,event.y,self.selected.copy())
        return True

    def invalidate_band(self):
        if self.band:
            l,t,r,b = self.band
            self.queue_draw_area(int(l)-2,int(t)-2,int(r-l)+6,int(b-t)+6)

    def motion(self,_,event):
        if self.drag:
            item,x,y,dx,dy,moved = self.drag
            if moved or abs(event.x-x)+abs(event.y-y)>6:
                for a,b in ((dx,dy),(event.x,event.y)):
                    self.queue_draw_area(int(a)-self.icon,int(b)-self.icon,2*self.icon,2*self.icon)
                self.drag = (item,x,y,event.x,event.y,True)
            return True
        if self.press:
            x,y,original = self.press
            self.invalidate_band()
            self.band = min(x,event.x),min(y,event.y),max(x,event.x),max(y,event.y)
            hits = {p for i,p in enumerate(self.items) if intersects(self.cell(i),self.band)}
            self.select(original^hits)
            self.invalidate_band()
        return True

    def cancel(self,*_):
        if self.drag and self.drag[-1]:
            self.queue_draw()
        self.drag = None
        self.invalidate_band()
        self.press = self.band = None
        return False

    def up(self,_,event):
        if event.button==1:
            if self.drag:
                item,x,y,dx,dy,moved = self.drag
                dest = self.hit(event.x,event.y)
                files = [p for p in self.selected if not isinstance(p,str)]
                if not moved:
                    self.select({item} if item in self.items else set())
                elif dest and dest not in self.selected and files and not isinstance(dest,str) and dest.is_dir():
                    ops.work(self,self.refresh,lambda:ops.transfer(files,dest,True))
                else:
                    for p in self.selected:
                        l,t,_,_ = self.cell(self.items.index(p))
                        u,v = l+dx-x,t+dy-y
                        if self.options.get("grid"):
                            edge = -RIGHT if self.w>=1600 else self.w+RIGHT
                            u = edge+round((u-edge)/self.cw)*self.cw
                            v = BAR+TOP+round((v-BAR-TOP)/self.ch)*self.ch
                        self.positions[str(p)] = [round(u),round(v)]
                    ops.save("desktop",self.options)
            self.cancel()
        return True

    def receive(self,widget,context,x,y,data,info,stamp):
        from browser import drop
        dest = self.hit(x,y)
        drop(self,dest if dest and not isinstance(dest,str) and dest.is_dir() else self.folder,
             data,self.refresh,context,stamp)

    def option(self,name,value):
        self.options[name] = value
        if name=="sort":
            self.positions.clear()
        if name=="size":
            self.set_metrics(value)
        ops.save("desktop",self.options)
        self.refresh()

    def preview(self,p):
        from apps import App
        App.quick_look(self,p)

    def open(self,item):
        if item in self.stacks:
            self.expanded.symmetric_difference_update({item})
            self.refresh()
            return
        if item=="home":
            docs.launch("files",docs.HOME)
        elif item=="apps":
            self.bar.launcher()
        elif item=="trash":
            subprocess.Popen(["pcmanfm","trash:///"])
        else:
            docs.guard(self,lambda:docs.open_item(item))

    def context(self,item=None):
        if item in self.stacks:
            item = None
        if isinstance(item,str):
            rows = [("Aç",lambda:self.open(item),"Enter","document-open-symbolic")]
            if item=="home":
                rows += [("Bilgi Ver",lambda:ops.info(self,docs.HOME),"Ctrl+I"),
                         ("Ev Klasöründe Terminal Aç",lambda:subprocess.Popen(["xfce4-terminal","--working-directory="+str(docs.HOME)]))]
            elif item=="apps":
                rows += [("Uygulama Mağazası",lambda:subprocess.Popen(["gnome-software"])),
                         ("Dock Ayarları",lambda:docs.launch("settings","Masaüstü ve Dock"))]
            elif item=="trash":
                def trash_info():
                    directory = docs.HOME/".local/share/Trash/files"
                    n = sum(1 for _ in directory.iterdir()) if directory.exists() else 0
                    docs.notice(self,"Çöp Sepeti",f"Ev klasöründe {n} öğe")
                rows += [("Bilgi Ver",lambda:docs.guard(self,trash_info))]
            return rows+[None,("Masaüstü Ayarları…",lambda:docs.launch("settings"))]
        files = [p for p in self.selected if not isinstance(p,str)] if item else []
        rows = docs.actions(self,self.folder,files,self.refresh,self.open)
        if len(files)==1:
            rows.insert(1,("Hızlı Bak",lambda:self.preview(item),"Boşluk"))
        if not item:
            def flip(key):
                return lambda:self.option(key,not self.options.get(key))
            def check(key):
                return "✓  " if self.options.get(key) else ""
            types = [(name,lambda ext=ext:docs.change(self,self.folder,self.refresh,"file",suffix=ext))
                     for name,ext in (("Metin (.txt)",".txt"),("Markdown (.md)",".md"),("Tablo (.csv)",".csv"),("Python (.py)",".py"))]
            rows = [("Yeni Klasör",lambda:docs.change(self,self.folder,self.refresh,"folder"),"Ctrl+Shift+N"),
                    ("Yeni Dosya",types),None,
                    ("Bilgi Al",lambda:ops.info(self,self.folder)),
                    ("Yapıştır",(lambda:ops.paste(self,self.folder,self.refresh)) if ops.load("clipboard") else None,"Ctrl+V"),
                    None,("Duvar Kâğıdını Değiştir…",lambda:docs.launch("settings","Duvar kâğıdı")),
                    ("Widget’ları Düzenle…",self.cards.menu()),None,
                    ("Masaüstü Simgelerini "+("Göster" if self.options.get("hide_icons") else "Gizle"),flip("hide_icons")),
                    (check("hidden")+"Gizli dosyaları göster",flip("hidden"),"Ctrl+Shift+."),
                    (check("stacks")+"Yığınları Kullan",flip("stacks"))]
            if not self.options.get("stacks"):
                rows += [("Sıralama Ölçütü",[("Serbest",lambda:self.option("grid",False)),
                                          (check("grid")+"Izgaraya Hizala",lambda:self.option("grid",True))]),
                         ("Temizle",lambda:self.option("sort",self.options.get("sort","Ad"))),
                         ("Şuna Göre Temizle",[(key,lambda k=key:self.option("sort",k))
                          for key in ("Ad","Tür","Değişiklik Tarihi","Boyut")])]
            rows += [None,("Ekran Ayarları…",lambda:subprocess.Popen(["arandr"])),
                     ("Etkinlik Monitörü",lambda:docs.launch("monitor"),"Ctrl+Shift+Esc"),
                     ("Kişiselleştir…",lambda:docs.launch("settings","Görünüm")),
                     None,("Diğer Masaüstü Seçenekleri",self.view_menu()+[None,("Yenile",self.refresh,"F5"),
                     ("Burada Terminal Aç",lambda:subprocess.Popen(["xfce4-terminal","--working-directory="+str(self.folder)])),
                     ("Dosyalarda Aç",lambda:docs.launch("files",self.folder))])]
        return rows

    def view_menu(self):
        return [(("✓  " if self.icon==size else "")+name,lambda s=size:self.option("size",s))
                for size,name in [(48,"Küçük Simgeler"),(64,"Orta Simgeler"),(80,"Büyük Simgeler")]]

    def key(self,_,event):
        key = Gdk.keyval_name(event.keyval)
        files = [p for p in self.selected if not isinstance(p,str)]
        if ops.shortcut(self,event,self.folder,files,self.refresh):
            return True
        if key=="space" and len(files)==1:
            self.preview(files[0])
        elif key in ("period","greater") and event.state & Gdk.ModifierType.CONTROL_MASK:
            self.option("hidden",not self.options.get("hidden"))
        elif key=="Escape":
            self.select(set())
        elif key=="F5":
            self.refresh()
        elif key=="Return" and len(self.selected)==1:
            self.open(next(iter(self.selected)))
        elif key=="F2" and len(files)==1:
            docs.change(self,self.folder,self.refresh,"rename",files)
        elif key=="Delete" and files:
            docs.change(self,self.folder,self.refresh,"trash",files)
        elif event.state & Gdk.ModifierType.CONTROL_MASK and key.lower()=="a":
            self.select(set(self.items))
        elif event.state & Gdk.ModifierType.CONTROL_MASK and key=="N":
            docs.change(self,self.folder,self.refresh,"folder")
        else:
            return False
        return True
