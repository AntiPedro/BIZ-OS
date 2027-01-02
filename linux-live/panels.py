"""Golden Gate flyouts for the guest. Never send Spotlight queries to the network."""
from datetime import datetime
import math
import json
import os
import re
from pathlib import Path
import subprocess
import cairo
from gi.repository import Gtk,Gdk,GLib,Pango
from glass import controls, lib, background, texture, blur
from backdrop import behind
from viewers import pool
from services import output
import documents as docs


def px(i):
    return round(lib.gate_metric(i)*1.25)


def clock_face(widget,cr):
    w,h = widget.get_allocated_width(),widget.get_allocated_height()
    r = min(w,h)/2-4
    cr.translate(w/2,h/2)
    cr.scale(r/90,r/90)
    cr.set_source_rgb(.068,.068,.079)
    cr.arc(0,0,90,0,math.tau)
    cr.fill()
    cr.set_source_rgb(.97,.97,1)
    cr.select_font_face("Inter",cairo.FONT_SLANT_NORMAL,cairo.FONT_WEIGHT_BOLD)
    cr.set_font_size(20)
    for i in range(12):
        a = i*math.pi/6
        s = str(i or 12)
        x,y,b,c,*_ = cr.text_extents(s)
        cr.move_to(73*math.sin(a)-x-b/2,-73*math.cos(a)-y-c/2)
        cr.show_text(s)
    now = datetime.now()
    cr.set_line_cap(cairo.LINE_CAP_ROUND)
    for val,length,weight in ((now.hour*5+now.minute/12,42,6),(now.minute+now.second/60,61,4),(now.second,82,1.6)):
        if weight<2:
            cr.set_source_rgb(1,.67,.04)
        cr.save()
        cr.rotate(math.tau*val/60)
        cr.set_line_width(weight)
        cr.move_to(0,9)
        cr.line_to(0,-length)
        cr.stroke()
        cr.restore()
    return True


def history():
    data = json.loads(output("dunstctl","history")).get("data",[])
    return [(str(i.get("appname",{}).get("data","")),str(i["summary"]["data"]),
             str(i.get("body",{}).get("data",""))) for i in (data[0] if data else [])[:30]]


def matches(query):
    from apps import NAMES
    def fold(s):
        return s.casefold().replace("i\u0307","i")
    q = fold(query.strip())
    if not q:
        return []
    results = [(title,"Uygulama",lambda m=mode:docs.launch(m)) for mode,title in NAMES.items() if q in fold(title)]
    import content
    from operations import load
    prefs = load("general")
    conversion = content.query(1,query) if prefs.get("search-units",True) else ""
    if conversion:
        results.insert(0,(conversion,"Sonucu Kopyala",lambda:content.copy(conversion)))
    for _,page,field in (content.find(query)[:6] if prefs.get("search-prefs",True) else []):
        path = page+("›"+field if field else "")
        results.append((field or page,"Ayarlar · "+page,lambda n=path:docs.launch("settings",n)))
    if not prefs.get("search-files",True):
        return results
    count = 0
    for root,dirs,files in os.walk(docs.HOME):
        dirs[:] = [d for d in dirs if not d.startswith(".") and not (Path(root)/d).is_symlink()]
        for name in dirs+files:
            count += 1
            if count>10000 or len(results)>=50:
                return results
            if name.startswith(".") or q not in fold(name):
                continue
            p = Path(root)/name
            if not p.is_symlink() and (p.is_dir() or p.is_file()):
                results.append((name,str(p.parent.relative_to(docs.HOME)) or "Ev",lambda path=p:docs.open_item(path)))
    return results


def box(gap=10):
    return Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=gap)


def label(value,style=""):
    t = Gtk.Label(label=value,xalign=0)
    t.set_ellipsize(Pango.EllipsizeMode.END)
    t.set_max_width_chars(32)
    if style:
        t.get_style_context().add_class(style)
    return t


def card():
    b = box(5)
    b.get_style_context().add_class("tile")
    return b


def run(*args):
    subprocess.Popen(list(map(str,args)))


class Flyout(Gtk.Window):
    def __init__(self,mode):
        super().__init__(title="Bız OS · "+mode)
        self.mode = mode
        self.live = True
        self.version = 0
        self.surface = None
        self.set_decorated(False)
        self.set_resizable(False)
        self.set_skip_taskbar_hint(True)
        self.set_skip_pager_hint(True)
        self.set_keep_above(True)
        self.set_type_hint(Gdk.WindowTypeHint.UTILITY)
        s = self.get_screen()
        self.width = min(s.get_width()-36,{"search":900,"center":px(2),"notes":px(5)+20,"island":375}[mode])
        self.move((s.get_width()-self.width)//2 if mode in ("search","island") else s.get_width()-self.width-16,
                  max(48,s.get_height()//6) if mode=="search" else 1 if mode=="island" else 40)
        self.set_size_request(self.width,-1)
        self.set_app_paintable(True)
        if s.get_rgba_visual():
            self.set_visual(s.get_rgba_visual())
        self.get_style_context().add_class("fly")
        self.get_style_context().add_class("fly-"+mode)
        self.inner = box(12)
        self.inner.set_border_width(12)
        self.add(self.inner)
        self.connect("focus-out-event",lambda *_:self.dismiss())
        self.connect("destroy",self.closed)
        self.connect("key-press-event",self.key)
        self.sliding = mode=="notes" and s.is_composited() and bool(s.get_rgba_visual())
        self.slide = 0. if self.sliding else 1.
        self.closing = False
        self.motion_tick = None
        if self.sliding:
            self.connect("map",lambda *_:self.glide(True))
        self.connect("configure-event",self.capture)
        self.connect("map",self.capture)
        self.pending = None
        self.timer = None
        getattr(self,mode)()
        controls(self)

    def key(self,_,event):
        if event.keyval==Gdk.KEY_Escape:
            self.dismiss()
            return True
        return False

    def dismiss(self):
        if self.live and not self.closing:
            self.closing = True
            if self.sliding and self.slide:
                self.glide(False)
            else:
                self.destroy()
        return False

    def glide(self,opening):
        if self.motion_tick is not None:
            self.remove_tick_callback(self.motion_tick)
        origin = self.slide
        start = GLib.get_monotonic_time()
        duration = 295000 if opening else 215000
        def tick(_,clock):
            t = min(1.,max(0.,(clock.get_frame_time()-start)/duration))
            self.slide = 1-(1-origin)*(1-t)**3 if opening else origin*(1-t*t)
            self.queue_draw()
            if t<1:
                return True
            self.motion_tick = None
            if not opening:
                self.destroy()
            return False
        self.motion_tick = self.add_tick_callback(tick)

    def do_draw(self,cr):
        # Translate the whole subtree and its cached glass together. Moving
        # the X11 window would trigger another backdrop read on every frame.
        cr.save()
        cr.set_operator(cairo.OPERATOR_SOURCE)
        cr.set_source_rgba(0,0,0,0)
        cr.paint()
        cr.set_operator(cairo.OPERATOR_OVER)
        cr.translate(round((1-self.slide)*self.get_allocated_width()),0)
        self.paint(self,cr)
        self.propagate_draw(self.inner,cr)
        cr.restore()
        return True

    def closed(self,*_):
        self.live = False
        if self.timer:
            GLib.source_remove(self.timer)

    def capture(self,*_):
        if not self.pending:
            self.pending = GLib.timeout_add(65,self.snapshot)
        return False

    def snapshot(self):
        self.pending = None
        if not self.live or not self.get_mapped():
            return False
        _,x,y = self.get_window().get_origin()
        w,h = self.get_size()
        image = behind(self,background(self),(x,y,x+w,y+h))
        def finish(pix):
            if pix and self.get_size()==(w,h) and self.get_window().get_origin()[1:]==(x,y):
                self.surface = Gdk.cairo_surface_create_from_pixbuf(pix,1,None)
                self.queue_draw()
        self.work(lambda:texture(blur(image,18),px(8 if self.mode=="search" else 4),1),finish)
        return False

    def paint(self,_,cr):
        from desktop import rounded
        cr.save()
        cr.set_operator(cairo.OPERATOR_SOURCE)
        cr.set_source_rgba(0,0,0,0)
        cr.paint()
        w,h = self.get_size()
        rounded(cr,.5,.5,w-1,h-1,px(8 if self.mode=="search" else 4))
        cr.set_source_rgba(.10,.10,.12,.93)
        cr.fill_preserve()
        cr.set_operator(cairo.OPERATOR_OVER)
        if self.surface:
            cr.save()
            cr.clip_preserve()
            cr.set_source_surface(self.surface,0,0)
            cr.paint_with_alpha(.78)
            cr.restore()
        cr.set_source_rgba(1,1,1,.17)
        cr.set_line_width(1)
        cr.stroke()
        cr.restore()
        return False

    def work(self,task,done):
        def finish(job):
            if self.live:
                done(None if job.exception() else job.result())
            return False
        pool.submit(task).add_done_callback(lambda j:GLib.idle_add(finish,j))

    def action(self,title,icon,fn):
        b = Gtk.Button(label=title)
        if icon:
            b.set_image(Gtk.Image.new_from_icon_name(icon,Gtk.IconSize.LARGE_TOOLBAR))
            b.set_always_show_image(True)
        def go(*_):
            self.destroy()
            fn()
        b.connect("clicked",go)
        return b

    def notes(self):
        pane = Gtk.ScrolledWindow()
        pane.set_policy(Gtk.PolicyType.NEVER,Gtk.PolicyType.AUTOMATIC)
        pane.set_min_content_height(68)
        pane.set_max_content_height(max(70,min(402,self.get_screen().get_height()-410)))
        pane.set_propagate_natural_height(True)
        entries = box()
        pane.add(entries)
        self.inner.add(pane)
        remove = Gtk.Button(label="Temizle")
        remove.set_halign(Gtk.Align.CENTER)
        remove.set_sensitive(False)
        self.inner.add(remove)
        def show(items):
            for child in entries.get_children():
                child.destroy()
            if not items:
                entries.add(label("Yeni bildirim yok" if items==[] else "Bildirim geçmişi kullanılamıyor"))
            for name,title,body in items or []:
                row = card()
                row.add(label(title or name,"strong"))
                if body:
                    row.add(label(body.replace("\n"," ")))
                row.add(label(name,"sub"))
                entries.add(row)
            remove.set_sensitive(bool(items))
            entries.show_all()
        def clear(*_):
            remove.set_sensitive(False)
            self.work(lambda:(output("dunstctl","history-clear"),history())[1],show)
        remove.connect("clicked",clear)
        self.work(history,show)
        widgets = Gtk.Box(spacing=px(7),homogeneous=True)
        date = card()
        day = label("","red")
        digit = label("","digit")
        event = label("","sub")
        event.set_max_width_chars(15)
        for w in (day,digit,event):
            date.add(w)
        clock = Gtk.DrawingArea()
        clock.set_size_request(-1,px(6)-26)
        clock.connect("draw",clock_face)
        face = card()
        face.add(clock)
        widgets.add(date)
        widgets.add(face)
        self.inner.add(widgets)
        def tick():
            now = datetime.now()
            day.set_text(now.strftime("%A").upper())
            digit.set_text(str(now.day))
            path = docs.HOME/".local/share/biz/agenda"/(now.date().isoformat()+".txt")
            try:
                with path.open() as f:
                    text = f.read(120).strip()
            except (OSError,UnicodeError):
                text = ""
            event.set_text(text or "Bugün etkinlik yok")
            clock.queue_draw()
            return True
        tick()
        self.timer = GLib.timeout_add_seconds(1,tick)
        tools = Gtk.Box(spacing=6)
        tools.set_halign(Gtk.Align.CENTER)
        tools.add(self.action("Takvim",None,lambda:docs.launch("calendar")))
        tools.add(self.action("Widget’ları Düzenle…",None,lambda:docs.launch("settings","Widget’lar")))
        tools.add(self.action("","preferences-system-symbolic",lambda:docs.launch("settings","Bildirimler")))
        self.inner.add(tools)

    def media(self,expanded=False):
        from viewers import playback
        row = box(6)
        if not expanded:
            row.get_style_context().add_class("tile")
        header = Gtk.Box(spacing=12)
        header.add(self.action("","audio-x-generic-symbolic",lambda:docs.launch("media")))
        title = label("Çalmıyor" if expanded else "Müzik","strong")
        title.set_max_width_chars(24 if expanded else 14)
        header.pack_start(title,True,True,0)
        row.add(header)
        bar = Gtk.ProgressBar()
        actions = Gtk.Box(spacing=14,halign=Gtk.Align.CENTER) if expanded else header
        if expanded:
            row.add(bar)
            row.add(actions)
        buttons = {}
        def show(data):
            name,paused,progress = data or (None,None,None)
            title.set_text(name or ("Çalmıyor" if expanded else "Müzik"))
            bar.set_fraction(max(0.,min(1.,(progress or 0)/100)))
            buttons["play"].set_label("Ⅱ" if paused is False else "▶")
            for key,b in buttons.items():
                b.set_sensitive(key=="play" or bool(data))
        def update(action=None):
            def finish(data):
                show(data)
                if not data and action=="play":
                    self.destroy()
                    docs.launch("media")
            self.work(lambda:playback(action),finish)
            return True
        for k,mark,tip in (("back","◀◀","10 saniye geri"),("play","▶","Oynat / Duraklat"),("next","▶▶","10 saniye ileri")):
            if not expanded and k=="back":
                continue
            b = Gtk.Button(label=mark)
            b.set_tooltip_text(tip)
            b.connect("clicked",lambda _,key=k:update(key))
            actions.add(b)
            buttons[k] = b
        if expanded:
            actions.add(self.action("","audio-volume-high-symbolic",lambda:docs.launch("settings","Ses")))
        self.inner.add(row)
        update()
        self.timer = GLib.timeout_add_seconds(1,update)

    def island(self):
        self.inner.set_spacing(10)
        self.inner.set_border_width(10)
        self.set_size_request(self.width,154)
        tabs = Gtk.Box(spacing=5)
        self.inner.add(tabs)
        for icon,title,mode in (("audio-x-generic","Müzik","media"),("alarm","Saat","clock"),
                                ("folder","Dosyalar","files"),("utilities-system-monitor","Görevler","monitor"),
                                ("audio-input-microphone","Sentez AI","sentez"),
                                ("preferences-system","Dinamik Ada","settings")):
            def launch(key=mode):
                if key=="settings":
                    docs.launch(key,"Dinamik Ada")
                else:
                    docs.launch(key)
            b = self.action("",icon+"-symbolic",launch)
            b.set_tooltip_text(title)
            if mode=="settings":
                tabs.pack_end(b,False,False,0)
            else:
                tabs.add(b)
        self.media(True)

    def center(self):
        def settings(name):
            return lambda:docs.launch("settings",name)
        grid = Gtk.Box(spacing=12,homogeneous=True)
        left = card()
        left.set_size_request(-1,px(13))
        for name,icon in (("Ağ","network-wired"),("Bluetooth","bluetooth"),("Bildirimler","preferences-system-notifications")):
            b = self.action("",None,settings(name))
            if b.get_child():
                b.remove(b.get_child())
            item = Gtk.Box(spacing=8)
            from preferences import badge
            item.add(badge(icon,0x0a84ff,34))
            words = box(0)
            words.add(label(name,"strong"))
            info = label("","sub")
            info.set_max_width_chars(13)
            words.add(info)
            item.add(words)
            b.add(item)
            if name=="Ağ":
                devices = [p.name for p in Path("/sys/class/net").glob("*") if p.name!="lo" and (p/"operstate").read_text().strip()=="up"]
                info.set_text(", ".join(devices) or "Çevrimdışı")
            elif name=="Bluetooth":
                info.set_text("Aygıt var" if any(Path("/sys/class/bluetooth").glob("hci*")) else "Aygıt yok")
            else:
                self.work(lambda:output("dunstctl","is-paused"),lambda value:info.set_text(
                    {"false":"Açık","true":"Kapalı"}.get(value,"—")))
            left.pack_start(b,True,True,0)
        grid.add(left)
        right = box(12)
        focus = Gtk.ToggleButton(label="Odak")
        focus.set_sensitive(False)
        focus.set_size_request(-1,px(3))
        def init(value):
            if value in ("true","false"):
                focus.set_active(value=="true")
                focus.connect("toggled",lambda b:run("dunstctl","set-paused",str(b.get_active()).lower()))
                focus.set_sensitive(True)
        self.work(lambda:output("dunstctl","is-paused"),init)
        right.add(focus)
        pair = Gtk.Box(spacing=10,homogeneous=True)
        for title,icon,action in (("Pencereler","view-grid-symbolic",lambda:run("python3",docs.ROOT/"shell.py","--overview")),
                                  ("Ekranlar","video-display-symbolic",settings("Ekranlar"))):
            b = self.action(title,icon,action)
            b.set_image_position(Gtk.PositionType.TOP)
            pair.add(b)
        right.pack_start(pair,True,True,0)
        grid.add(right)
        self.inner.add(grid)
        def slider(title,lo,hi,read,write):
            tile = card()
            name = label(title,"strong")
            tile.add(name)
            scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,lo,hi,1)
            scale.set_draw_value(False)
            scale.set_sensitive(False)
            def update(value):
                if value is None:
                    name.set_text(title+" · Kullanılamıyor")
                    return
                scale.set_value(value)
                scale.set_sensitive(True)
                pending = [None]
                def commit():
                    pending[0] = None
                    write(round(scale.get_value()))
                    return False
                def changed(_):
                    if pending[0]:
                        GLib.source_remove(pending[0])
                    pending[0] = GLib.timeout_add(90,commit)
                scale.connect("value-changed",changed)
            self.work(read,update)
            tile.add(scale)
            self.inner.add(tile)
        display = []
        def brightness():
            reply = output("xrandr","--verbose")
            found = re.search(r"^(\S+) connected (?:primary )?\d+x\d+",reply,re.M)
            if found:
                display.append(found[1])
                return round(float(reply[found.end():].split("Brightness:")[1].split()[0])*100)
        slider("Ekran",35,100,brightness,lambda v:run("xrandr","--output",display[0],"--brightness",str(v/100)))
        def volume():
            if output("pactl","get-default-sink")!="auto_null":
                return int(re.search(r"(\d+)%",output("pactl","get-sink-volume","@DEFAULT_SINK@"))[1])
        slider("Ses",0,100,volume,lambda v:run("pactl","set-sink-volume","@DEFAULT_SINK@",str(v)+"%"))
        self.media()
        tools = Gtk.Box(spacing=10)
        tools.add(self.action("","preferences-system-symbolic",settings("Genel")))
        tools.add(self.action("","camera-photo-symbolic",lambda:run("scrot","-d","1",docs.HOME/"Bız-%Y%m%d-%H%M%S.png")))
        tools.add(self.action("","audio-input-microphone-symbolic",settings("Ses")))
        for b,title in zip(tools.get_children(),("Ayarlar","Ekran görüntüsü","Mikrofon ve hoparlör")):
            b.set_tooltip_text(title)
            b.set_size_request(48,48)
        self.inner.add(tools)

    def search(self):
        import apps  # initialise GTK types on the UI thread
        entry = Gtk.Entry()
        entry.set_icon_from_icon_name(Gtk.EntryIconPosition.PRIMARY,"system-search-symbolic")
        entry.set_placeholder_text("Spotlight Araması")
        entry.set_size_request(-1,52)
        self.inner.add(entry)
        pane = Gtk.ScrolledWindow()
        pane.set_policy(Gtk.PolicyType.NEVER,Gtk.PolicyType.AUTOMATIC)
        pane.set_propagate_natural_height(True)
        pane.set_max_content_height(min(535,self.get_screen().get_height()//2))
        pane.set_no_show_all(True)
        results = Gtk.ListBox()
        results.set_selection_mode(Gtk.SelectionMode.SINGLE)
        pane.add(results)
        self.inner.add(pane)
        self.actions = []
        def choose(*_):
            row = results.get_selected_row()
            if row and 0<=row.get_index()<len(self.actions):
                action = self.actions[row.get_index()]
                self.destroy()
                action()
        def changed(_):
            self.version += 1
            current = self.version
            query = entry.get_text().strip()
            self.actions.clear()
            pane.hide()
            if not query:
                return
            def show(rows):
                if current!=self.version:
                    return
                for row in results.get_children():
                    row.destroy()
                for title,kind,action in rows or []:
                    line = Gtk.Box(spacing=15)
                    line.set_size_request(-1,px(9))
                    line.pack_start(label(title,"strong"),True,True,8)
                    line.pack_end(label(kind,"sub"),False,False,8)
                    results.add(line)
                    self.actions.append(action)
                if not rows:
                    results.add(label("Sonuç bulunamadı"))
                results.select_row(results.get_row_at_index(0))
                pane.get_child().show_all()
                pane.show()
            def submit():
                if self.live and self.version==current:
                    self.work(lambda:matches(query),show)
                return False
            GLib.timeout_add(150,submit)
        def arrows(_,event):
            if event.keyval not in (Gdk.KEY_Down,Gdk.KEY_Up) or not self.actions:
                return False
            i = results.get_selected_row().get_index()+(1 if event.keyval==Gdk.KEY_Down else -1)
            row = results.get_row_at_index(i%len(self.actions))
            results.select_row(row)
            pane.get_vadjustment().clamp_page(row.get_allocation().y,row.get_allocation().y+row.get_allocated_height())
            return True
        entry.connect("changed",changed)
        entry.connect("key-press-event",arrows)
        entry.connect("activate",choose)
        results.connect("row-activated",choose)
        entry.grab_focus()
