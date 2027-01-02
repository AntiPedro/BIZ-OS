"""Bız OS live session applications. All user content stays in the live home."""
from pathlib import Path
from datetime import datetime
import json
import subprocess
import sys
import time

import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GdkPixbuf, GLib, Gio, Gdk, GObject, Pango
from windows import decorate
import viewers
import documents as docs
import menus
import content
import operations as ops
from browser import Browser
import os
from appearance import S, controls

ROOT = Path("/usr/share/biz")
HOME = Path.home()
DATA = HOME / ".local/share/biz"
DATA.mkdir(parents=True, exist_ok=True)
LAYOUT = json.loads((ROOT/"layout.json").read_text())
NAMES = dict(calc="Hesap Makinesi", editor="Metin Düzenleyici", clock="Saat",
             terminal="Terminal",
             calendar="Takvim", monitor="Görevler",
             files="Dosyalar", photos="Fotoğraflar", settings="Sistem Ayarları",
             notes="Notlar", reminders="Hatırlatıcılar", media="Medya", help="Kısayollar")
from suite import CATALOG
NAMES.update({mode:title for mode,(_,title) in CATALOG.items()})


def run(*args):
    subprocess.Popen([str(a) for a in args])


def button(box, text, action):
    b = Gtk.Button(label=text)
    if box.get_style_context().has_class("side"):
        b.get_child().set_xalign(0)
        def choose(_):
            for other in box.get_children():
                other.get_style_context().remove_class("chosen")
            b.get_style_context().add_class("chosen")
            window = b.get_toplevel()
            if getattr(window,"mode",None) in ("settings","files","photos",*CATALOG) and box==window.side:
                window.panels.choose(b)
        b.connect("clicked", choose)
    b.connect("clicked", lambda _: action())
    box.pack_start(b, False, False, 0)
    return b


def clear(box):
    for child in box.get_children():
        child.destroy()


def column():
    return Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=7)


def scroll(parent, content):
    pane = Gtk.ScrolledWindow()
    pane.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
    pane.add(content)
    parent.pack_start(pane, True, True, 0)


def label(text):
    return Gtk.Label(label=text, xalign=0, wrap=True)


class App(Gtk.Window):
    def __init__(self, mode):
        super().__init__(title="Bız OS · "+NAMES[mode])
        self.mode = mode
        self.get_style_context().add_class("gate")
        screen = self.get_screen()
        self.get_style_context().add_class("app-"+mode)
        w, h = {"sentez":(950,670),"photos": (1250,780), "settings": (1120,804), "files": (1004,668),
                "calendar": (1120,705), "notes": (842,635), "reminders": (940,570)}.get(mode, (880,580))
        self.set_default_size(min(w,screen.get_width()-58), min(h,screen.get_height()-190))
        self.set_position(Gtk.WindowPosition.CENTER)
        self.connect("destroy", Gtk.main_quit)
        if mode == "terminal":
            decorate(self)
            viewers.terminal(self,LAYOUT["TERM"])
            return
        if mode in ("calc", "editor", "clock"):
            from utilities import Calculator, Editor, clock
            w, h = {"calc": (230, 399), "editor": (800, 520), "clock": (360, 430)}[mode]
            self.set_default_size(w, h)
            self.set_resizable(mode == "editor")
            decorate(self)
            self.add({"calc": Calculator, "editor": lambda: Editor(self), "clock": clock}[mode]())
            return
        row = Gtk.Box(spacing=0)
        self.add(row)
        self.side = column()
        self.side.set_spacing(2)
        sidebar = {"settings":268,"files":210,"notes":282,"reminders":302,"calendar":218}.get(mode,210 if mode in CATALOG else 162)
        self.side.set_size_request(sidebar, -1)
        self.side.get_style_context().add_class("side")
        if mode in ("settings","sentez"):
            wrap = Gtk.ScrolledWindow()
            wrap.set_policy(Gtk.PolicyType.NEVER,Gtk.PolicyType.AUTOMATIC)
            wrap.set_size_request(sidebar,-1)
            wrap.add(self.side)
            row.pack_start(wrap,False,False,0)
        else:
            row.pack_start(self.side, False, False, 0)
        self.main = column()
        self.main.set_border_width(0 if mode in ("files","settings","photos") else 9)
        row.pack_start(self.main, True, True, 0)
        self.tools = Gtk.Box(spacing=6)
        tool_h = {"photos":LAYOUT["PHOTO_HEADER"],"notes":int(menus.lib.metric(14,64)),
                  "reminders":int(menus.lib.metric(14,64))}
        self.tools.set_size_request(-1,tool_h.get(mode,S["BTN"]+12))
        decorate(self, self.tools, sidebar)
        self.heading = label(NAMES[mode])
        self.heading.get_style_context().add_class("heading")
        self.tools.add(self.heading)
        self.status = label("")
        self.status.set_size_request(-1,S["PATH_H"])
        self.status.set_halign(Gtk.Align.CENTER)
        self.main.pack_end(self.status, False, False, 0)
        if mode == "calendar":
            from organizer import agenda
            agenda(self,DATA,button,label,clear,scroll)
        elif mode == "monitor":
            from organizer import monitor
            monitor(self,button,label,scroll)
        elif mode in ("files", "photos"):
            self.browser()
        elif mode in ("notes", "reminders"):
            self.notes()
        elif mode == "settings":
            self.settings()
        elif mode == "media":
            viewers.player(self,button)
        elif mode in CATALOG:
            import suite
            suite.build(self,button,column,label,clear,scroll)
        else:
            self.main.add(label("Super + Boşluk    Uygulamalar\nSuper + Tab    Pencereler\nSuper + Q    Sentez AI\n"
                                "Super + E    Dosyalar\nSuper + P    Fotoğraflar\n"
                                "Super + N    Notlar\nSuper + A    Sistem Ayarları\n"
                                "Ctrl + Alt + T    Terminal\nAlt + F4    Kapat"))

    def request(self,value):
        if self.mode=="settings":
            name,_,field = value.partition("›")
            self.open_setting(name,field)
        elif self.mode in ("files","photos") and value in ("columns","tab","details","hidden","close-tab"):
            ui = self.browser_ui
            {"columns":lambda:ui.panel(True),"details":lambda:ui.panel(False),
             "tab":lambda:ui.new(self.path),"hidden":ui.toggle,"close-tab":ui.remove}[value]()
        elif self.mode in ("files","photos") and value in ("grid","list","back","forward","find","reload","new"):
            {"grid":lambda:self.zoom(False),"list":lambda:self.switch_view(True),
             "back":lambda:self.back(-1),"forward":lambda:self.back(1),
             "find":self.query.grab_focus,"reload":self.refresh,
             "new":lambda:docs.change(self,self.path,self.refresh,"folder")}[value]()
        elif self.mode in ("notes","reminders") and value=="new":
            self.new_note()
        elif self.mode=="editor" and value in ("new","save","load"):
            getattr(self.get_child(),value)()
        elif value in getattr(self,"commands",{}):
            docs.guard(self,self.commands[value])
        else:
            path = Path(value)
            if not path.is_absolute() or not path.resolve().is_relative_to(HOME):
                return
            if self.mode in (*CATALOG,"media") and hasattr(self,"open_path") and ops.accessible(path):
                if path.is_file() or self.mode=="music":
                    docs.guard(self,lambda:self.open_path(path))
            elif self.mode=="files" and path.is_dir():
                self.query.set_text("")
                self.visit(path)
            elif self.mode=="editor" and path.is_file():
                self.get_child().load(path)

    def browser(self):
        self.jobs = set()
        self.connect("destroy",viewers.cancel)
        self.history = []
        self.index = -1
        self.generation = 0
        self.compact = False
        self.path = HOME
        section = label("Favoriler" if self.mode == "files" else "Arşiv")
        section.get_style_context().add_class("section")
        self.side.add(section)
        places = [("Ev", HOME, "user-home")]
        for name, key, icon in [("Masaüstü","DESKTOP","user-desktop"), ("Belgeler","DOCUMENTS","folder-documents"),
                                ("Resimler","PICTURES","folder-pictures"), ("İndirilenler","DOWNLOAD","folder-download"),
                                ("Müzik","MUSIC","folder-music"), ("Videolar","VIDEOS","folder-videos")]:
            value = GLib.get_user_special_dir(getattr(GLib.UserDirectory, "DIRECTORY_"+key))
            path = Path(value) if value else HOME/name
            if path.is_dir() and path != HOME:
                places.append((name,path,icon))
        places.append(("Duvar kâğıtları", ROOT, "image-x-generic"))
        artwork = {"user-desktop":"desktop","folder-documents":"docs","folder-pictures":"pictures",
                   "folder-download":"downloads","folder-music":"music","folder-videos":"videos",
                   "user-home":"home"}
        self.folder_icons = {p:"folder "+artwork[icon] for _,p,icon in places if icon in artwork}
        for text, path, icon in places:
            item = button(self.side, text, lambda p=path: self.visit(p))
            item.connect("button-press-event",lambda w,e,p=path:self.browser_ui.sidebar(w,e,p))
            item.set_image(Gtk.Image.new_from_icon_name(icon+"-symbolic", Gtk.IconSize.MENU))
            item.set_always_show_image(True)
            item.set_alignment(0, .5)
            if path == (HOME if self.mode=="files" else ROOT):
                item.get_style_context().add_class("chosen")
        if self.mode=="files":
            button(self.side, "Çöp Sepeti", lambda: run("pcmanfm", "trash:///"))
            button(self.side, "Dosya işlemleri", lambda: run("pcmanfm", self.path))
        nav = Gtk.Box()
        nav.get_style_context().add_class("capsule")
        self.tools.pack_start(nav,False,False,0)
        self.tools.reorder_child(nav,0)
        button(nav, "‹", lambda: self.back(-1))
        button(nav, "›", lambda: self.back(1))
        self.heading.set_max_width_chars(15)
        self.heading.set_line_wrap(False)
        self.heading.set_ellipsize(Pango.EllipsizeMode.END)
        self.tools.pack_start(Gtk.Box(),True,True,0)
        views = Gtk.Box()
        views.get_style_context().add_class("capsule")
        self.tools.pack_start(views,False,False,0)
        def tool(icon,tip,action):
            item = button(views,"",action)
            item.set_image(Gtk.Image.new_from_icon_name(icon+"-symbolic",Gtk.IconSize.MENU))
            item.set_always_show_image(True)
            item.set_tooltip_text(tip)
            return item
        self.tiles = tool("view-grid","Simgeler",lambda:self.zoom(False))
        self.rows = tool("view-list","Liste",lambda:self.switch_view(True))
        tool("go-up","Üst klasör",lambda:self.visit(self.path.parent))
        tool("zoom-out","Küçük resimler",lambda:self.zoom(True))
        tool("zoom-in","Büyük resimler",lambda:self.zoom(False))
        self.query = Gtk.SearchEntry()
        self.query.set_placeholder_text("Ara")
        self.query.set_width_chars(10)
        self.query.set_size_request(S["SEARCH_W"],-1)
        self.query.connect("search-changed", lambda _: self.refresh())
        self.tools.pack_end(self.query, False, False, 0)
        self.grid = Gtk.FlowBox()
        self.grid.set_valign(Gtk.Align.START)
        self.grid.set_column_spacing(13)
        self.grid.set_row_spacing(13)
        self.grid.set_homogeneous(True)
        self.grid.set_min_children_per_line(1)
        self.grid.set_max_children_per_line(32)
        self.connect("size-allocate", self.fit_grid)
        self.grid.set_activate_on_single_click(False)
        self.grid.set_selection_mode(Gtk.SelectionMode.MULTIPLE)
        self.grid.connect("child-activated", lambda _, c: self.open_path(c.path))
        self.views = Gtk.Stack()
        pane = Gtk.ScrolledWindow()
        pane.add(self.grid)
        self.views.add_named(pane, "grid")
        self.model = Gtk.ListStore(str, str, str, str, str, str, GObject.TYPE_INT64, float)
        self.table = Gtk.TreeView(model=self.model)
        self.table.get_selection().set_mode(Gtk.SelectionMode.MULTIPLE)
        self.table.set_rubber_banding(True)
        for i, name in enumerate(("Ad", "Boyut", "Tür", "Değiştirilme")):
            renderer = Gtk.CellRendererText(ypad=2,height=S["ROW_H"])
            renderer.set_property("ellipsize",Pango.EllipsizeMode.END)
            col = Gtk.TreeViewColumn(name)
            if i == 0:
                image = Gtk.CellRendererPixbuf(xpad=8)
                col.pack_start(image,False)
                col.add_attribute(image,"icon-name",5)
            col.pack_start(renderer,True)
            def stripe(column,cell,model,it,*_):
                odd = model.get_path(it).get_indices()[0]%2
                cell.set_property("cell-background","#28282a" if odd else "#1f1f20")
            col.set_cell_data_func(renderer,stripe)
            if i==0:
                col.set_cell_data_func(image,stripe)
            else:
                col.set_sizing(Gtk.TreeViewColumnSizing.FIXED)
                col.set_fixed_width(S[("","SIZE_W","KIND_W","DATE_W")[i]])
            col.add_attribute(renderer,"text",i)
            col.set_expand(i == 0)
            col.set_resizable(True)
            col.set_sort_column_id((0,6,2,7)[i])
            self.table.append_column(col)
        self.table.connect("row-activated", lambda _, path, col: self.open_path(Path(self.model[path][4])))
        pane = Gtk.ScrolledWindow()
        pane.add(self.table)
        self.views.add_named(pane, "list")
        self.views.show_all()
        self.listing = self.mode == "files"
        self.browser_ui = Browser(self)
        tool("tab-new","Yeni Sekme",lambda:self.browser_ui.new(self.path))
        tool("view-dual","Sütunlar",lambda:self.browser_ui.panel(True))
        tool("view-reveal","Önizleme",lambda:self.browser_ui.panel(False))
        if self.mode=="photos":
            button(self.side,"Yeni Albüm…",self.browser_ui.album)
        self.status.set_ellipsize(Pango.EllipsizeMode.MIDDLE)
        self.table.connect("button-press-event",self.context)
        self.grid.connect("button-press-event",self.context)
        self.connect("key-press-event",self.browser_key)
        self.connect("key-press-event", self.preview)
        self.visit(ROOT if self.mode=="photos" else HOME)

    def chosen(self):
        if self.listing:
            model,paths = self.table.get_selection().get_selected_rows()
            return [Path(model[path][4]) for path in paths]
        return [child.path for child in self.grid.get_selected_children()]

    def browser_key(self,_,event):
        if self.query.has_focus():
            return False
        key = Gdk.keyval_name(event.keyval)
        picked = self.chosen()
        if ops.shortcut(self,event,self.path,picked,self.refresh):
            return True
        if event.state & Gdk.ModifierType.CONTROL_MASK and key in ("t","w","greater","period"):
            if key=="t":
                self.browser_ui.new(self.path)
            elif key=="w":
                self.browser_ui.remove()
            else:
                self.browser_ui.toggle()
        elif key=="F2" and len(picked)==1:
            docs.change(self,self.path,self.refresh,"rename",picked)
        elif key=="Delete" and picked:
            docs.change(self,self.path,self.refresh,"trash",picked)
        elif key=="F5":
            self.refresh()
        elif key=="N" and event.state & Gdk.ModifierType.CONTROL_MASK:
            self.request("new")
        elif key=="f" and event.state & Gdk.ModifierType.CONTROL_MASK:
            self.query.grab_focus()
        else:
            return False
        return True

    def context(self,widget,event):
        if event.button!=3 or event.type!=Gdk.EventType.BUTTON_PRESS:
            return False
        if self.listing:
            selection = self.table.get_selection()
            hit = self.table.get_path_at_pos(int(event.x),int(event.y))
            if not hit or not selection.path_is_selected(hit[0]):
                selection.unselect_all()
                if hit:
                    selection.select_path(hit[0])
        else:
            hit = self.grid.get_child_at_pos(int(event.x),int(event.y))
            if not hit or not hit.is_selected():
                self.grid.unselect_all()
                if hit:
                    self.grid.select_child(hit)
        picked = self.chosen()
        rows = docs.actions(self,self.path,picked,self.refresh,self.open_path)
        if len(picked)==1:
            rows.insert(1,("Hızlı Bak",self.quick_look,"Boşluk","view-fullscreen-symbolic"))
        rows += [None,("Görünüm",[("Simgeler",lambda:self.zoom(False)),("Liste",lambda:self.switch_view(True))]+self.browser_ui.menu([])[2:5])]
        extra = self.browser_ui.menu(picked)
        rows += extra[:2]+extra[5:]
        return menus.popup(self,event,rows)

    def switch_view(self, listing):
        self.listing = listing
        self.refresh()

    def preview(self, _, event):
        if event.keyval != Gdk.KEY_space or self.query.has_focus():
            return False
        return self.quick_look()

    def quick_look(self,path=None):
        if path is None:
            picked = self.chosen()
            if not picked:
                return False
            path = picked[0]
        dialog = Gtk.Window(title=path.name,transient_for=self,modal=True,destroy_with_parent=True)
        dialog.get_style_context().add_class("gate")
        dialog.mode = "preview"
        tools = Gtk.Box(spacing=5)
        caption = Gtk.Label(label=path.name)
        caption.set_ellipsize(Pango.EllipsizeMode.MIDDLE)
        caption.set_max_width_chars(32)
        tools.add(caption)
        decorate(dialog,tools)
        dialog.connect("key-press-event",lambda _,e:dialog.close() if e.keyval in (Gdk.KEY_Escape,Gdk.KEY_space) else False)
        try:
            if path.suffix.lower() in (".jpg",".jpeg",".png",".webp"):
                widget = Gtk.ScrolledWindow()
                image = Gtk.Image()
                widget.add(image)
                dialog.jobs = set()
                dialog.connect("destroy",viewers.cancel)
                span = min(1040,self.get_screen().get_width()-80)
                height = min(680,self.get_screen().get_height()-170)
                dialog.set_default_size(span,height)
                dialog.scale = span
                def zoom(amount):
                    dialog.scale = max(200,min(2400,dialog.scale+amount)) if amount else span
                    viewers.cancel(dialog)
                    viewers.decode(dialog,image,path,dialog.scale,round(height*dialog.scale/span))
                button(tools,"−",lambda:zoom(-240))
                button(tools,"Sığdır",lambda:zoom(0))
                button(tools,"+",lambda:zoom(240))
                zoom(0)
            elif path.is_file():
                with path.open("rb") as f:
                    content = f.read(4096)
                widget = label(content.decode("utf-8",errors="replace").replace(chr(0)," ")[:1000])
                widget.set_max_width_chars(72)
                widget.set_lines(20)
            else:
                widget = label(str(path))
        except (OSError, GLib.Error) as err:
            widget = label(str(err))
        dialog.add(widget)
        dialog.show_all()
        return True

    def fit_grid(self, *_):
        width = min(4096, max(320, self.get_allocated_width()))
        cols, _ = LAYOUT["PHOTO_GRID"][width][int(self.compact)]
        if self.grid.get_max_children_per_line() != cols:
            self.grid.set_max_children_per_line(cols)

    def visit(self, path):
        self.history[self.index+1:] = [path]
        self.index += 1
        self.path = path
        self.refresh()

    def back(self, delta):
        if 0 <= self.index+delta < len(self.history):
            self.index += delta
            self.path = self.history[self.index]
            self.refresh()

    def zoom(self, compact):
        self.listing = False
        self.compact = compact
        self.fit_grid()
        self.refresh()

    def open_path(self, path):
        if path.is_dir():
            self.visit(path)
        elif self.mode == "photos":
            self.quick_look(path)
        else:
            try:
                docs.open_item(path)
            except GLib.Error as exc:
                self.status.set_text(exc.message)

    def refresh(self):
        viewers.cancel(self)
        self.browser_ui.update()
        self.heading.set_text("Ev" if self.path==HOME else "Arşiv" if self.path==ROOT else self.path.name or "/")
        for item,active in ((self.rows,self.listing),(self.tiles,not self.listing)):
            ctx = item.get_style_context()
            (ctx.add_class if active else ctx.remove_class)("selected")
        self.generation += 1
        clear(self.grid)
        self.model.clear()
        self.views.set_visible_child_name("list" if self.listing else "grid")
        try:
            paths = sorted((p for p in self.path.iterdir() if (self.browser_ui.hidden or not p.name.startswith("."))
                            and self.query.get_text().casefold() in p.name.casefold()),
                           key=lambda p: (not p.is_dir(), p.name.casefold()))
        except OSError as exc:
            self.status.set_text(str(exc))
            return
        if self.mode == "photos":
            paths = [p for p in paths if p.suffix.lower() in (".jpg", ".png", ".jpeg", ".webp") or
                     (p.is_dir() and self.path != ROOT)]
        self.status.set_text(f"{self.path}   ·   {len(paths)} öğe")
        if self.listing:
            self.views.set_visible_child_name("list")
        GLib.idle_add(self.populate, iter(paths), self.generation)

    def populate(self, paths, generation):
        if generation != self.generation:
            return False
        p = next(paths, None)
        if p is None:
            return False
        if self.listing:
            try:
                info = p.stat()
                directory = p.is_dir()
                tag = self.browser_ui.tags.get(str(p))
                self.model.append([p.name+("  · "+tag if tag else ""), "—" if directory else GLib.format_size(info.st_size),
                                   "Klasör" if directory else p.suffix[1:].upper() or "Dosya",
                                   datetime.fromtimestamp(info.st_mtime).strftime("%d %b %Y  %H:%M"), str(p),
                                   ops.icon(p,self.browser_ui.tags) if directory else "text-x-generic", info.st_size,
                                   float(info.st_mtime)])
            except (OSError, ValueError, OverflowError):
                pass
            return True
        size = 84 if self.compact else 132
        tile = column()
        tile.set_size_request(size, size)
        if p.suffix.lower() in (".jpg", ".png", ".jpeg", ".webp") and p.is_file():
            image = Gtk.Image.new_from_icon_name("image-x-generic", Gtk.IconSize.DIALOG)
            viewers.decode(self,image,p,size)
        elif p.is_dir():
            folder = self.folder_icons.get(p,"folder default")
            image = Gtk.Image.new_from_pixbuf(viewers.folder_icon(folder))
        else:
            image = Gtk.Image.new_from_icon_name("text-x-generic", Gtk.IconSize.DIALOG)
        tile.pack_start(image, True, True, 0)
        tag = self.browser_ui.tags.get(str(p))
        if tag in ops.COLORS:
            marker = Gtk.Label()
            marker.set_markup('<span foreground="'+ops.COLORS[tag]+'">● '+tag+'</span>')
            tile.add(marker)
        if self.mode != "photos" or p.is_dir():
            tile.add(Gtk.Label(label=p.name[:15]))
        child = Gtk.FlowBoxChild()
        child.path = p
        child.set_tooltip_text(p.name)
        child.add(tile)
        self.grid.add(child)
        child.show_all()
        return True

    def notes(self):
        self.store = DATA/self.mode
        self.store.mkdir(exist_ok=True)
        self.current = None
        self.filter_mode = "all"
        self.list = Gtk.ListBox()
        self.search = Gtk.SearchEntry(placeholder_text="Ara",width_chars=12)
        self.tools.pack_end(self.search,False,False,0)
        self.search.connect("search-changed",lambda *_:self.list.invalidate_filter())
        self.list.set_filter_func(lambda row:self.search.get_text().casefold() in row.content.casefold()
                and (self.filter_mode=="all" or
                     (self.filter_mode=="done")==row.content.startswith("✓ ")))
        self.counts = {}
        if self.mode=="reminders":
            cards = Gtk.Grid(column_homogeneous=True,column_spacing=6,row_spacing=6)
            for i,(key,title) in enumerate([("open","Bekleyen"),("done","Tamamlanan"),("all","Tümü")]):
                tab = Gtk.Button(label=title)
                tab.set_name("filter-"+key)
                tab.set_size_request(-1,int(menus.lib.metric(16,64)))
                tab.connect("clicked",lambda _,k=key:self.filter_notes(k))
                self.counts[key] = (tab,title)
                cards.attach(tab,i%2,i//2,1,1)
            self.side.add(cards)
        self.section = label("")
        self.section.get_style_context().add_class("section")
        self.side.add(self.section)
        scroll(self.side, self.list)
        self.stamp = Gtk.Label()
        self.stamp.get_style_context().add_class("modified")
        self.main.add(self.stamp)
        self.text = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR)
        menus.text_actions(self.text)
        self.text.set_left_margin(int(menus.lib.metric(17,64)))
        self.text.set_right_margin(20)
        self.text.set_top_margin(10)
        scroll(self.main, self.text)
        self.buffer = self.text.get_buffer()
        self.buffer.connect("changed", self.save)
        if self.mode=="notes":
            self.result = Gtk.Button(label="")
            self.result.set_no_show_all(True)
            self.result.set_tooltip_text("Son işlemin sonucunu kopyala")
            self.result.connect("clicked",lambda b:content.copy(b.get_label()[2:]))
            self.tools.add(self.result)
            def calculate(buf):
                result = ""
                if buf.get_char_count()<=16384:
                    value = buf.get_text(*buf.get_bounds(),True).rstrip()
                    if value.endswith("="):
                        result = content.query(2,value)
                self.result.set_label("= "+result)
                self.result.set_visible(bool(result))
            self.buffer.connect("changed",calculate)
        self.list.connect("row-activated", lambda _, row: self.select(row))
        button(self.tools, "+", self.new_note).set_tooltip_text("Yeni")
        if self.mode == "reminders":
            from organizer import schedule
            button(self.tools,"Tarih ve Saat",lambda:docs.guard(self,lambda:schedule(self)))
            button(self.tools, "Tamamlandı", self.toggle)
        for path in sorted(self.store.glob("*.txt"),reverse=True):
            self.add_row(path)
        if self.list.get_children():
            self.select(self.list.get_children()[0])
        else:
            self.new_note()

    def filter_notes(self,key):
        self.filter_mode = key
        self.list.invalidate_filter()
        first = next((r for r in self.list.get_children() if r.get_child_visible()),None)
        if first:
            self.select(first)
        else:
            self.current = None
            self.buffer.set_text("")
            self.stamp.set_text("Bu görünümde kayıt yok")
            self.text.set_editable(False)

    def toggle(self):
        if self.current is None:
            return
        value = self.buffer.get_text(*self.buffer.get_bounds(), True)
        if not value.startswith("✓ "):
            from organizer import advance
            items = ops.load("schedule")
            key = self.current.path.name
            if key in items and items[key].get("repeat"):
                try:
                    items[key] = advance(items[key],datetime.now())
                    ops.save("schedule",items)
                    self.summary(self.current,value)
                    self.select(self.current)
                except (ValueError,OverflowError,OSError) as exc:
                    self.status.set_text(str(exc))
                return
        self.buffer.set_text(value[2:] if value.startswith("✓ ") else "✓ "+value)
        if self.filter_mode!="all":
            self.filter_notes(self.filter_mode)

    def summary(self,row,text):
        row.content = text
        title,_,body = text.strip().partition("\n")
        row.title.set_text(title[:80] or "Adsız")
        when = datetime.fromtimestamp(row.path.stat().st_mtime)
        row.detail.set_text(when.strftime("%d %b  %H:%M")+"   "+(body.strip().split("\n")[0][:60] or ""))
        if self.mode=="reminders":
            from organizer import scheduled
            row.detail.set_text(scheduled(row.path) or row.detail.get_text())
        row.changed()
        rows = self.list.get_children()
        self.section.set_text(f"{len(rows)} kayıt")
        if self.counts:
            done = sum(r.content.startswith("✓ ") for r in rows)
            for key,n in (("done",done),("open",len(rows)-done),("all",len(rows))):
                tab,name = self.counts[key]
                tab.set_label(f"{name}  {n}")

    def note_menu(self,row,event):
        if event.button!=3:
            return False
        self.select(row)
        def duplicate():
            text = row.content
            self.new_note()
            self.buffer.set_text(text)
        def trash():
            Gio.File.new_for_path(str(row.path)).trash(None)
            if self.mode=="reminders":
                items = ops.load("schedule")
                if items.pop(row.path.name,None):
                    ops.save("schedule",items)
            row.destroy()
            if self.list.get_children():
                first = self.list.get_children()[0]
                self.select(first)
                self.summary(first,first.content)
            else:
                self.new_note()
        return menus.popup(self,event,[("Yeni",self.new_note),("Çoğalt",duplicate),
                         None,("Çöp Sepetine Taşı",lambda:docs.guard(self,trash))])

    def add_row(self, path):
        row = Gtk.ListBoxRow()
        row.path = path
        row.content = path.read_text()
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=3)
        row.title = Gtk.Label(xalign=0)
        row.detail = Gtk.Label(xalign=0)
        for item,style in ((row.title,"subject"),(row.detail,"excerpt")):
            item.set_max_width_chars(24)
            item.set_ellipsize(Pango.EllipsizeMode.END)
            item.get_style_context().add_class(style)
            box.add(item)
        row.set_size_request(-1,int(menus.lib.metric(13,64)))
        row.add(box)
        row.connect("button-press-event",self.note_menu)
        self.list.add(row)
        self.summary(row,row.content)
        row.show_all()
        return row

    def new_note(self):
        self.search.set_text("")
        self.filter_mode = "all"
        self.list.invalidate_filter()
        path = self.store/f"{time.time_ns()}.txt"
        path.touch(exist_ok=False)
        self.select(self.add_row(path))

    def select(self, row):
        self.current = None
        self.text.set_editable(True)
        self.buffer.set_text(row.path.read_text())
        self.stamp.set_text(datetime.fromtimestamp(row.path.stat().st_mtime).strftime("%d %B %Y  %H:%M"))
        if self.mode=="reminders":
            from organizer import scheduled
            self.stamp.set_text(scheduled(row.path) or self.stamp.get_text())
        self.current = row
        self.list.select_row(row)
        self.text.grab_focus()

    def save(self, buf):
        if self.current:
            value = buf.get_text(*buf.get_bounds(), True)
            try:
                tmp = self.current.path.with_suffix(".tmp")
                tmp.write_text(value)
                tmp.replace(self.current.path)
                self.summary(self.current,value)
                self.status.set_text("Canlı oturuma kaydedildi")
            except OSError as exc:
                self.status.set_text(str(exc))

    def settings(self):
        import preferences
        self.side.set_spacing(0)
        self.status.set_no_show_all(True)
        self.status.connect("notify::label",lambda w,*_:w.set_visible(bool(w.get_text())))
        self.pages = {}
        panel = column()
        pad = round(menus.lib.gate_metric(10)*1.25)
        panel.set_margin_start(pad)
        panel.set_margin_end(pad)
        panel.set_margin_top(9)
        panel.set_margin_bottom(pad)
        panel.set_spacing(round(menus.lib.gate_metric(11)*1.1))
        scroll(self.main, panel)
        search = Gtk.SearchEntry()
        search.set_placeholder_text("Ara")
        search.set_size_request(-1,round(menus.lib.gate_metric(12)*1.25))
        search.set_width_chars(13)
        self.side.add(search)
        user = button(self.side,"",lambda:page("Hesabım"))
        user.remove(user.get_child())
        profile = Gtk.Box(spacing=10)
        profile.add(preferences.badge("avatar-default",0xe7e7e8,47))
        profile.add(label(HOME.name+"\nBız OS Hesabı"))
        user.add(profile)
        user.set_margin_top(12)
        user.set_size_request(-1,57)
        self.pages["Hesabım"] = user
        self.search = search
        hits = column()
        hits.set_no_show_all(True)
        self.side.add(hits)
        def search_items(entry):
            text = entry.get_text().strip()
            clear(hits)
            for b in self.pages.values():
                b.set_visible(not text)
            user.set_visible(not text)
            hits.set_visible(bool(text))
            if not text:
                return
            entries = content.find(text,ops.load("general").get("individual",True))
            for _,name,field in entries[:18]:
                title = name+(" › "+field if field else "")
                b = button(hits,title,lambda n=name,f=field:open_setting(n,f))
                b.get_child().set_xalign(0)
                b.get_child().set_max_width_chars(23)
                b.get_child().set_ellipsize(Pango.EllipsizeMode.MIDDLE)
                b.set_tooltip_text(title)
                b.show_all()
            if not entries:
                info = label("Sonuç bulunamadı")
                hits.add(info)
                info.show()
        def open_setting(name,field=""):
            if name not in self.pages:
                return
            search.set_text("")
            search_items(search)
            self.pages[name].clicked()
            if field:
                def locate(widget):
                    if widget.get_tooltip_text()==field or isinstance(widget,Gtk.Label) and widget.get_text()==field:
                        return widget
                    if isinstance(widget,Gtk.Container):
                        for child in widget.get_children():
                            found = locate(child)
                            if found:
                                return found
                def mark():
                    if self.heading.get_text()!=name:
                        return False
                    found = locate(panel)
                    if found:
                        found.get_style_context().add_class("search-target")
                        xy = found.translate_coordinates(panel,0,0)
                        if xy:
                            panel.get_parent().get_vadjustment().set_value(max(0,xy[1]-76))
                        def reset():
                            if found.get_parent():
                                found.get_style_context().remove_class("search-target")
                            return False
                        GLib.timeout_add(1800,reset)
                    return False
                GLib.timeout_add(130,mark)
        self.open_setting = open_setting
        search.connect("search-changed",search_items)
        def first(*_):
            search_items(search)
            rows = hits.get_children()
            if rows and isinstance(rows[0],Gtk.Button):
                rows[0].clicked()
        search.connect("activate",first)

        def wallpaper(file):
            (HOME/".config/biz-wallpaper").write_text(file)
            run("feh", "--no-fehbg", "--bg-fill", ROOT/file)

        history = []
        cursor = -1
        def travel(delta):
            nonlocal cursor
            if 0<=cursor+delta<len(history):
                cursor += delta
                navigate(history[cursor])
        previous = button(self.tools,"",lambda:travel(-1))
        following = button(self.tools,"",lambda:travel(1))
        for index,b in enumerate((previous,following)):
            b.set_image(Gtk.Image.new_from_icon_name(("go-previous-symbolic","go-next-symbolic")[index],Gtk.IconSize.LARGE_TOOLBAR))
            b.set_always_show_image(True)
            self.tools.reorder_child(b,index)
        def section(title=""):
            if title:
                heading = label(title)
                heading.get_style_context().add_class("heading")
                if panel.get_children():
                    heading.set_margin_top(22)
                panel.add(heading)
            group = column()
            group.set_spacing(0)
            group.get_style_context().add_class("preferences")
            panel.add(group)
            return group
        def line(group,text,control=None,action=None,icon=None,detail=None):
            if group.get_children():
                group.add(Gtk.Separator())
            row = Gtk.Box(spacing=10)
            row.set_margin_start(3)
            row.set_margin_end(3)
            row.set_size_request(-1,66 if detail else 52 if icon else 47)
            if icon:
                row.add(preferences.badge(icon,preferences.color(icon)))
            title = column()
            title.set_spacing(2)
            title.set_valign(Gtk.Align.CENTER)
            title.add(label(text))
            if detail:
                note = label(detail)
                note.set_max_width_chars(85)
                note.get_style_context().add_class("detail")
                title.add(note)
            row.pack_start(title,True,True,0)
            if control is not None:
                if isinstance(control,Gtk.Switch):
                    control.get_style_context().add_class("compact")
                    control.set_size_request(36,20)
                control.set_valign(Gtk.Align.CENTER)
                row.add(control)
            if action:
                row.add(Gtk.Image.new_from_icon_name("go-next-symbolic",Gtk.IconSize.MENU))
                b = button(group,"",action)
                b.remove(b.get_child())
                b.add(row)
            else:
                group.add(row)
        def navigate(name):
            if name in self.pages:
                self.pages[name].clicked()
            else:
                page(name)

        def page(name):
            nonlocal cursor
            if cursor<0 or history[cursor]!=name:
                del history[cursor+1:]
                history.append(name)
                cursor += 1
            previous.set_sensitive(cursor>0)
            following.set_sensitive(cursor<len(history)-1)
            clear(panel)
            self.status.set_text("")
            self.heading.set_text(name)
            if panel.get_parent():
                panel.get_parent().get_vadjustment().set_value(0)
            if name=="Genel":
                group = section()
                line(group,"Hakkında",action=lambda:navigate("Sistem"),icon="computer")
                line(group,"Yazılım Güncelleme",action=lambda:run("gnome-software","--mode=updates"),icon="system-software-update",
                     detail="Yazılım Merkezi’ni açar. Değişiklikler canlı oturumla sınırlıdır.")
                line(group,"Bu Sürümdeki Yenilikler",action=lambda:page("Bu Sürümdeki Yenilikler"),icon="starred")
                group = section()
                line(group,"Depolama",action=lambda:run("baobab"),icon="drive-harddisk")
                line(group,"Uygulamalar",action=lambda:run("python3",ROOT/"dock.py","--apps"),icon="view-grid-symbolic")
                group = section()
                line(group,"Giriş Öğeleri",action=lambda:page("Giriş Öğeleri"),icon="system-run")
                line(group,"Oturum ve Tercihler",action=lambda:navigate("Oturum"),icon="system-lock-screen")
                line(group,"Tek tek ayarlarda ara",content.switch("individual",True),
                     detail="Her ayarın yolunu göster ve bir sonucu açınca denetimi vurgula.")
                group = section("Bız OS Dili")
                line(group,"Dil ve Bölge",action=lambda:page("Dil ve Bölge"),icon="preferences-desktop-locale")
                line(group,"Tarih ve Saat",action=lambda:page("Tarih ve Saat"),icon="preferences-system-time")
                line(group,"Klavye Kısayolları",action=lambda:docs.launch("help"),icon="input-keyboard")
            elif name in ("Tarih ve Saat","Dil ve Bölge","Giriş Öğeleri","Bu Sürümdeki Yenilikler"):
                content.session_page(name,panel,section,line,label)
            elif name=="Widget’lar":
                from widgets import Cards
                group = section("Masaüstü")
                def toggle_widget(key):
                    values = Cards.settings(self.get_screen())
                    values[key] = not values.get(key)
                    ops.save("widgets",values)
                for key in Cards.options:
                    switch = Gtk.Switch()
                    switch.set_active(bool(Cards.settings(self.get_screen()).get(key)))
                    switch.connect("notify::active",lambda *_,k=key:toggle_widget(k))
                    line(group,key,switch)
            elif name == "Duvar kâğıdı":
                gallery = Gtk.Box(spacing=14)
                panel.add(gallery)
                for file in ("strait.png","baker-beach.jpg"):
                    if not (ROOT/file).is_file():
                        continue
                    pic = Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_scale(
                        str(ROOT/file), 250, 140, True))
                    b = button(gallery, "", lambda f=file: wallpaper(f))
                    b.set_image(pic)
                    b.set_always_show_image(True)
                line(section("Fotoğraflarınız"),"Fotoğraf ekle…",action=lambda:preferences.pick_wallpaper(self,wallpaper),icon="image-x-generic")
                line(section(),"Ekran Koruyucu",action=lambda:navigate("Ekran Koruyucu"))
            elif name == "Görünüm":
                controls(panel,lambda:page("Duvar kâğıdı"))
                button(panel, "Tema ve yazı tipi", lambda: run("lxappearance"))
                button(panel, "Ekran çözünürlüğü", lambda: run("arandr"))
            elif name == "Masaüstü ve Dock":
                from pins import PATH
                def reset():
                    PATH.unlink(missing_ok=True)
                    self.status.set_text("Varsayılan Dock düzeni geri yüklendi")
                group = section("Dock")
                options = ops.load("dock-options")
                def save(k,v):
                    options.clear()
                    options.update(ops.load("dock-options"))
                    options[k] = v
                    ops.save("dock-options",options)
                def toggle(text,k,default=True,detail=None):
                    sw = Gtk.Switch()
                    sw.set_active(options.get(k,default))
                    sw.connect("notify::active",lambda w,*_:save(k,w.get_active()))
                    sw.set_valign(Gtk.Align.CENTER)
                    line(group,text,sw,detail=detail)
                def slider(title,start,end,v,fn):
                    slide = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,start,end,1)
                    slide.set_draw_value(False)
                    slide.set_size_request(300,-1)
                    slide.set_value(v)
                    slide.connect("value-changed",lambda w:fn(round(w.get_value())))
                    line(group,title,slide)
                show = Gtk.Switch()
                show.set_active(options.get("hide",2)!=3)
                line(group,"Dock",show,detail="Kapalıyken Dock görünmez ve ekranda yer ayırmaz.")
                slider("Boyut",34,74,options.get("size",max(LAYOUT["STEP"],self.get_screen().get_width()//40)),lambda v:save("size",v))
                toggle("Büyütme","magnify")
                pref = HOME/".config/biz-zoom"
                def zoom(v):
                    pref.write_text(str(v))
                    save("zoom",v)
                slider("Büyütme boyutu",0,65,int(pref.read_text()) if pref.exists() and pref.read_text().isdigit() else 52,zoom)
                hide = Gtk.ComboBoxText()
                for title in ("Asla","Her zaman","Bir pencere ona değdiğinde","Dock’u kapat"):
                    hide.append_text(title)
                hide.set_active(options.get("hide",1 if (HOME/".config/biz-dock-hide").exists() else 2))
                def visibility(b):
                    save("hide",b.get_active())
                    show.set_active(b.get_active()!=3)
                hide.connect("changed",visibility)
                show.connect("notify::active",lambda w,*_:hide.set_active(2 if w.get_active() else 3)
                             if w.get_active()==(hide.get_active()==3) else None)
                line(group,"Dock’u gizle",hide)
                toggle("Dock gizliyken çubuk göster","handle")
                toggle("Cin efektiyle küçült","genie",True,"Pencereler açılırken ve geri yüklenirken aynı yolu tersine izler.")
                toggle("Simgesine tıklayınca uygulamayı gizle","toggle",False,"Yalnızca zaten önde olan uygulama için.")
                toggle("Dock simgelerini kilitle","lock",False,"Açıkken simgeler başka bir yere ya da Dock’un dışına sürüklenemez.")
                toggle("Uygulamaları açarken canlandır","bounce")
                group = section("Pencereler")
                line(group,"Tüm pencereleri göster",label("Super + Tab"),action=lambda:run("python3",ROOT/"shell.py","--overview"))
                line(group,"Uygulamalardan Ekle…",action=lambda:run("python3",ROOT/"dock.py","--apps"))
                line(group,"Varsayılan Dock Düzenini Geri Yükle",action=reset)
                def measure():
                    stats = HOME/".cache/biz-frames"
                    self.status.set_text(stats.read_text() if stats.is_file() else "Önce imleci Dock üzerinde hareket ettirin.")
                line(group,"Son Dock animasyonunu ölç",action=measure,detail="Ölçüm yalnızca Dock çizim döngüsünü kapsar.")
            elif name == "Ağ":
                import network
                preferences.adapters(section,line,label,navigate)
                network.page(section("Bağlantı ayrıntıları"),button,label)
            elif name=="Oturum":
                import services
                services.page(name,panel,button,label)
            elif name == "Sistem":
                group = section("Hakkında")
                for key,value in content.system_info():
                    info = label(value)
                    info.set_max_width_chars(42)
                    info.set_selectable(True)
                    line(group,key,info)
                from health import session_note
                panel.add(label(session_note()))
                button(panel, "Sistem izleyici", lambda: run("python3",ROOT/"apps.py","monitor"))
                button(panel, "Klavye kısayolları", lambda: run("python3", ROOT/"apps.py", "help"))
            elif name=="Klavye":
                for key, title in [("tr","Türkçe Q"), ("us","ABD")]:
                    line(section(),title,action=lambda k=key:run("setxkbmap",k),icon="input-keyboard")
            else:
                preferences.page(name,panel,section,line,label,navigate)
            panel.show_all()
        self.show_settings_page = navigate
        last = None
        for name, icon in content.PAGES:
            if name=="Hesabım":
                continue
            _,group,rgb = content.STYLES[name]
            b = button(self.side, name, lambda n=name: page(n))
            self.pages[name] = b
            if group!=last:
                b.set_margin_top(16)
            last = group
            b.remove(b.get_child())
            row = Gtk.Box(spacing=6)
            row.add(preferences.badge(icon,rgb))
            row.add(label(name))
            b.add(row)
            b.set_size_request(-1,35)
            if name=="Genel":
                b.get_style_context().add_class("chosen")
        page("Genel")



if __name__ == "__main__":
    import activation
    arg = sys.argv[2] if len(sys.argv)>2 else None
    endpoint = activation.claim(sys.argv[1],b"open:"+os.fsencode(arg) if arg else b"present")
    app = App(sys.argv[1])
    activation.listen(endpoint,app,app.request)
    app.show_all()
    if arg:
        app.request(arg)
    Gtk.main()
