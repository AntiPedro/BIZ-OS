"""Tabbed folders, sibling navigation, previews and photo albums for the live guest."""
from pathlib import Path
from gi.repository import Gtk,Gdk,Gio,GLib,Pango
import documents as docs
import operations as ops
import menus
import viewers


class Browser:
    def __init__(self,app):
        self.app = app
        self.hidden = False
        self.columns = False
        self.preview = False
        self.tabs = []
        self.active = 0
        self.watch = self.pending = None
        self.tabbar = Gtk.Box(spacing=5)
        self.tabbar.set_no_show_all(True)
        app.main.pack_start(self.tabbar,False,False,0)
        self.stack = Gtk.Box(spacing=4)
        app.main.pack_start(self.stack,True,True,0)
        self.siblings = Gtk.ListBox()
        self.rail = Gtk.ScrolledWindow()
        self.rail.set_size_request(155,-1)
        self.rail.add(self.siblings)
        self.rail.set_no_show_all(True)
        self.stack.pack_start(self.rail,False,False,0)
        self.stack.pack_start(app.views,True,True,0)
        self.detail = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=10)
        self.detail.set_size_request(190,-1)
        self.detail.set_border_width(8)
        self.detail.set_no_show_all(True)
        self.stack.pack_end(self.detail,False,False,0)
        app.connect("destroy",self.close)
        self.siblings.connect("row-activated",lambda _,r:app.visit(r.folder))
        for obj,signal in ((app.table.get_selection(),"changed"),(app.grid,"selected-children-changed")):
            obj.connect(signal,self.describe)
        for view in (app.table,app.grid):
            self.dnd(view)
        self.tags = {}

    def close(self,*_):
        if self.watch:
            self.watch.cancel()
        if self.pending:
            GLib.source_remove(self.pending)
            self.pending = None

    def on_change(self,*_):
        if not self.pending:
            def redraw():
                self.pending = None
                self.app.refresh()
                return False
            self.pending = GLib.timeout_add(180,redraw)

    def dnd(self,view):
        def send(_,context,data,info,stamp):
            data.set_uris([p.as_uri() for p in self.app.chosen() if ops.accessible(p)])
        def receive(_,context,x,y,data,info,stamp):
            folder = self.app.path
            if view is self.app.grid:
                hit = view.get_child_at_pos(x,y)
                dest = hit.path if hit else None
            else:
                hit = view.get_path_at_pos(*view.convert_widget_to_bin_window_coords(x,y))
                dest = Path(self.app.model[hit[0]][4]) if hit else None
            if dest and dest.is_dir():
                folder = dest
            drop(self.app,folder,data,self.app.refresh,context,stamp)
        view.drag_source_set(Gdk.ModifierType.BUTTON1_MASK,[],Gdk.DragAction.COPY)
        view.drag_source_add_uri_targets()
        view.drag_dest_set(Gtk.DestDefaults.MOTION|Gtk.DestDefaults.HIGHLIGHT|Gtk.DestDefaults.DROP,[],Gdk.DragAction.COPY)
        view.drag_dest_add_uri_targets()
        view.connect("drag-data-get",send)
        view.connect("drag-data-received",receive)

    def describe(self,*_):
        if not self.preview:
            return
        for child in self.detail.get_children():
            child.destroy()
        items = self.app.chosen()
        if len(items)!=1:
            self.detail.add(Gtk.Label(label=f"{len(items)} öğe"))
        else:
            p = items[0]
            image = Gtk.Image.new_from_icon_name("folder" if p.is_dir() else "text-x-generic",Gtk.IconSize.DIALOG)
            self.detail.add(image)
            if p.suffix.lower() in (".png",".webp",".jpg",".jpeg"):
                viewers.decode(self.app,image,p,165,175)
            try:
                note = p.name+"\n"+("Klasör" if p.is_dir() else GLib.format_size(p.stat().st_size))
                if p.suffix.lower() in docs.TEXT and p.is_file():
                    with p.open("rb") as stream:
                        note += "\n\n"+stream.read(400).decode("utf8","replace").replace(chr(0)," ")
            except OSError:
                note = p.name
            label = Gtk.Label(label=note,wrap=True,max_width_chars=20)
            label.set_line_wrap_mode(Pango.WrapMode.WORD_CHAR)
            label.set_ellipsize(Pango.EllipsizeMode.END)
            label.set_lines(12)
            self.detail.add(label)
        self.detail.show_all()
        for child in self.detail.get_children():
            child.show()

    def panel(self,columns):
        if columns:
            self.columns = not self.columns
            self.preview = self.columns
        else:
            self.preview = not self.preview
        self.detail.set_visible(self.preview)
        self.describe()
        self.update()

    def snapshot(self):
        a = self.app
        return (a.path,a.history.copy(),a.index,a.listing,a.query.get_text())

    def switch(self,index):
        if index==self.active:
            return
        self.tabs[self.active] = self.snapshot()
        self.active = index
        a = self.app
        a.path,a.history,a.index,a.listing,query = self.tabs[index]
        a.query.set_text(query)
        a.refresh()

    def new(self,path):
        if len(self.tabs)>=8:
            self.app.status.set_text("Aynı anda en fazla 8 sekme açılabilir.")
            return
        if not self.tabs:
            self.tabs.append(self.snapshot())
        self.tabs.append((path,[path],0,self.app.listing,""))
        self.switch(len(self.tabs)-1)

    def remove(self):
        if len(self.tabs)<2:
            return
        old = self.active
        self.switch(old-1 if old else 1)
        self.tabs.pop(old)
        if not old:
            self.active = 0
        self.update()

    def update(self):
        a = self.app
        self.tags = ops.load("tags")
        if getattr(self,"watched",None)!=a.path:
            self.close()
            self.watched = a.path
            try:
                self.watch = Gio.File.new_for_path(str(a.path)).monitor_directory(Gio.FileMonitorFlags.NONE,None)
                self.watch.connect("changed",self.on_change)
            except GLib.Error:
                self.watch = None
        if self.tabs:
            self.tabs[self.active] = self.snapshot()
        for b in self.tabbar.get_children():
            b.destroy()
        if len(self.tabs)>1:
            for i,state in enumerate(self.tabs):
                b = Gtk.Button(label=("● " if i==self.active else "")+(state[0].name or "/")[:13])
                b.get_child().set_ellipsize(Pango.EllipsizeMode.END)
                b.get_child().set_max_width_chars(12)
                b.connect("clicked",lambda _,n=i:self.switch(n))
                self.tabbar.pack_start(b,True,True,0)
                b.show()
            close = Gtk.Button(label="×")
            close.connect("clicked",lambda _:self.remove())
            self.tabbar.add(close)
            close.show()
        self.tabbar.set_visible(len(self.tabs)>1)
        self.rail.set_visible(self.columns)
        if self.columns:
            for child in self.siblings.get_children():
                child.destroy()
            try:
                for p in sorted(a.path.parent.iterdir()):
                    if not p.is_dir() or (p.name.startswith(".") and not self.hidden):
                        continue
                    r = Gtk.ListBoxRow()
                    r.folder = p
                    r.add(Gtk.Label(label=p.name[:18],xalign=0))
                    self.siblings.add(r)
                    if p==a.path:
                        self.siblings.select_row(r)
            except OSError:
                pass
            self.siblings.show_all()
            self.siblings.get_parent().show()

    def toggle(self):
        self.hidden = not self.hidden
        self.app.refresh()

    def sidebar(self,widget,event,path):
        if event.button!=3:
            return False
        return menus.popup(self.app,event,[("Aç",lambda:self.app.visit(path)),
            ("Yeni Sekmede Aç",lambda:self.new(path)),
            ("Bilgi Ver",lambda:docs.guard(self.app,lambda:ops.info(self.app,path)))]+
            ops.menu(self.app,path.parent,[path],self.app.refresh))

    def menu(self,items):
        a = self.app
        path = items[0] if len(items)==1 and items[0].is_dir() else a.path
        result = [("Yeni Sekmede Aç",lambda:self.new(path),"Ctrl+T"),
                  ("Sekmeyi Kapat",self.remove if len(self.tabs)>1 else None,"Ctrl+W"),
                  ("Gizli Dosyaları "+("Gizle" if self.hidden else "Göster"),self.toggle,"Ctrl+Shift+."),
                  ("Sütunları "+("Gizle" if self.columns else "Göster"),lambda:self.panel(True)),
                  ("Önizleme Paneli",lambda:self.panel(False))]
        if a.mode=="photos":
            result.append(("Yeni Albüm…",self.album))
            if len(items)==1 and items[0].is_file():
                result.append(("Görseli Düzenle",[(name,lambda op=op:ops.work(a,a.refresh,lambda:edit_photo(items[0],op)))
                    for name,op in [("Sağa Döndür","rotate"),("Yatay Çevir","flip"),("Siyah Beyaz","gray")]]))
        return result

    def album(self):
        def make():
            base = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_PICTURES)
            root = Path(base) if base else docs.HOME/"Resimler"
            if not root.resolve().is_relative_to(docs.HOME):
                raise ValueError("Geçersiz konum")
            name = docs.prompt(self.app,"Yeni Albüm","Albüm")
            if name:
                (root/name).mkdir(parents=True)
                self.app.visit(root/name)
        docs.guard(self.app,make)


def drop(owner,folder,data,refresh,context,stamp):
    paths = [Gio.File.new_for_uri(uri).get_path() for uri in data.get_uris() or []]
    items = [Path(p) for p in paths if p]
    if items:
        ops.work(owner,refresh,lambda:ops.transfer(items,folder))


def edit_photo(path,op):
    from PIL import Image,ImageOps
    folder = path.parent if docs.editable(path.parent) else docs.HOME/"Resimler"
    if not folder.resolve().is_relative_to(docs.HOME):
        raise ValueError("Geçersiz konum")
    folder.mkdir(exist_ok=True)
    with Image.open(path) as src:
        if src.width*src.height>24000000:
            raise ValueError("Görsel çok büyük")
        image = ImageOps.exif_transpose(src)
        out = {"rotate":lambda:image.transpose(Image.Transpose.ROTATE_270),
               "flip":lambda:ImageOps.mirror(image),"gray":lambda:ImageOps.grayscale(image)}[op]()
        target = ops.unique(folder/(path.stem+" - "+op+".png"))
        with target.open("xb") as file:
            out.save(file,format="PNG")
        return target
