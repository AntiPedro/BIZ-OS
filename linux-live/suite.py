"""Golden Gate application windows. Only the guest home is used for documents."""
from datetime import datetime, timezone, timedelta
from pathlib import Path
import os
import subprocess
import time
from urllib.parse import urlencode, urlsplit
import uuid
import zipfile

from gi.repository import Gtk, Gio, GLib, GdkPixbuf, Pango
from content import query
import documents as docs
import operations as ops
from viewers import pool


CATALOG = {
    "archive": ("package-x-generic","Arşiv"),
    "contacts": ("x-office-address-book","Kişiler"),
    "preview": ("image-x-generic","Önizleme"),
    "camera": ("camera-web","Kamera"),
    "maps": ("map","Haritalar"),
    "weather": ("weather-clear","Hava Durumu"),
    "backup": ("document-save","Yedekleme"),
    "store": ("system-software-install","Uygulama Mağazası"),
    "music": ("audio-x-generic","Müzik"),
    "capture": ("camera-photo","Ekran Görüntüsü"),
    "quit": ("application-exit","Çıkmaya Zorla"),
    "reading": ("user-bookmarks","Okuma Listesi"),
    "welcome": ("start-here","Hoş Geldiniz"),
    "gallery": ("applications-graphics","Bileşen Galerisi"),
    "sentez": ("audio-input-microphone","Sentez AI"),
}


# Keep the stored Dock keys unchanged when changing artwork.
ARTWORK = {"x-office-address-book":"Contacts","image-x-generic":"Preview",
           "map":"Maps","weather-clear":"Weather","system-software-install":"App Store",
           "camera-photo":"Screenshot","audio-x-generic":"Music"}


COMMANDS = {
    "contacts":(("new","Yeni Kişi"),("save","Kaydet")),
    "reading":(("save","Kaydet"),),"maps":(("save","Kaydet"),),
    **{m:(("load","Aç…"),) for m in ("archive","backup","preview","music")},
}


def choose(app,action,title,callback):
    dialog = Gtk.FileChooserDialog(title=title,transient_for=app,action=action)
    dialog.add_buttons("Vazgeç",Gtk.ResponseType.CANCEL,"Seç",Gtk.ResponseType.OK)
    dialog.set_current_folder(str(docs.HOME))
    name = dialog.get_filename() if dialog.run()==Gtk.ResponseType.OK else None
    dialog.destroy()
    if name:
        path = Path(name)
        if not ops.accessible(path):
            raise ValueError("Oturumun ev dizininden bir öğe seçin.")
        callback(path)


def confirm(app,message):
    dialog = Gtk.MessageDialog(transient_for=app,modal=True,text=message,buttons=Gtk.ButtonsType.YES_NO)
    answer = dialog.run()
    dialog.destroy()
    return answer==Gtk.ResponseType.YES


def build(app,button,column,label,clear,scroll):
    class Window:
        def __init__(self):
            self.app = app
            app.get_style_context().add_class("suite")
            icon = CATALOG[app.mode][0]
            if icon in ARTWORK:
                app.set_icon_from_file(str(docs.ROOT/"tahoe"/(ARTWORK[icon]+".png")))
            else:
                app.set_icon_name(icon)
            self.generation = 0
            self.closed = False
            self.list = column()
            self.body = column()
            self.body.set_border_width(12)
            scroll(app.main,self.body)
            app.connect("destroy",self.close)
            app.status.set_ellipsize(Pango.EllipsizeMode.MIDDLE)
            app.status.set_line_wrap(False)
            app.status.set_max_width_chars(68)
            app.commands = {}

        def close(self,*_):
            self.closed = True

        def status(self,text):
            app.status.set_text(str(text))

        def action(self,box,title,fn):
            b = button(box,title,lambda:docs.guard(app,fn))
            b.get_child().set_ellipsize(Pango.EllipsizeMode.END)
            if box==self.body:
                b.get_style_context().add_class("suite-row")
                b.get_child().set_xalign(0)
            return b

        def tool(self,title,fn,command=None):
            if command:
                app.commands[command] = fn
            return self.action(app.tools,title,fn)

        def side(self,title,fn):
            return self.action(app.side,title,fn)

        def search(self,placeholder,callback):
            field = Gtk.SearchEntry(placeholder_text=placeholder,width_chars=14)
            field.connect("search-changed",lambda w:callback(w.get_text()))
            app.side.add(field)
            return field

        def sidebar(self):
            self.list.get_style_context().add_class("side")
            scroll(app.side,self.list)

        def reset(self):
            self.generation += 1
            clear(self.body)
            self.status("")

        def title(self,text):
            heading = label(text)
            heading.get_style_context().add_class("heading")
            self.body.add(heading)
            return heading

        def row(self,*widgets):
            box = Gtk.Box(spacing=9)
            for w in widgets:
                box.add(w)
            self.body.add(box)
            return box

        def read(self,work,apply):
            self.generation += 1
            ticket = self.generation
            self.status("Yükleniyor…")
            def done(job):
                if not self.closed and ticket==self.generation:
                    try:
                        self.status("")
                        apply(job.result())
                    except Exception as exc:
                        self.status(str(exc))
                return False
            pool.submit(work).add_done_callback(lambda job:GLib.idle_add(done,job))

        def file(self,title,fn,folder=False):
            kind = Gtk.FileChooserAction.SELECT_FOLDER if folder else Gtk.FileChooserAction.OPEN
            return lambda:choose(app,kind,title,fn)

        def external(self,title,*cmd):
            self.side(title,lambda:subprocess.Popen(cmd))

    BUILDERS[app.mode](Window())


VCARD = ("FN","ORG","TEL;TYPE=CELL","EMAIL","ADR","BDAY","NOTE")


def cards(text):
    keys = [key.split(";")[0] for key in VCARD]
    fields = None
    for line in text.replace("\r\n","\n").replace("\n ","").replace("\n\t","").splitlines():
        attr,sep,value = line.partition(":")
        key = attr.split(";")[0].upper().split(".")[-1]
        if key=="BEGIN" and value.upper()=="VCARD":
            fields = [""]*len(keys)
        elif fields is not None and key=="END" and value.upper()=="VCARD":
            if fields[0]:
                yield fields
            fields = None
        elif fields is not None and sep and key in keys:
            i = keys.index(key)
            if key=="ADR":
                value = value.removeprefix(";;").removesuffix(";;;;")
            if len(value.encode())>16384:
                raise ValueError("Kişi alanı çok uzun.")
            fields[i] = query(15 if key=="ORG" else 14,value)[:1500]


def encode_card(values):
    lines = ["BEGIN:VCARD","VERSION:3.0"]
    for key,value in zip(VCARD,values):
        if value:
            escaped = query(13,value)
            lines.append(key+":"+(";;"+escaped+";;;;" if key=="ADR" else escaped))
    return "\r\n".join(lines+["END:VCARD",""])


def contacts(ui):
    people = ops.load("contacts")
    current = None
    entries = []
    avatar = Gtk.Label(halign=Gtk.Align.CENTER)
    avatar.get_style_context().add_class("initials")
    ui.body.add(avatar)
    name = ui.title("")
    name.set_xalign(.5)
    name.set_ellipsize(Pango.EllipsizeMode.END)
    name.set_line_wrap(False)
    for key in ("Ad Soyad","Şirket","Cep telefonu","E-posta","Adres","Doğum günü","Notlar"):
        field = Gtk.Entry(hexpand=True,max_length=1500)
        entries.append(field)
        ui.row(Gtk.Label(label=key,xalign=0,width_chars=15),field)

    def select(key=None):
        nonlocal current
        current = key
        values = people.get(key,[""]*len(entries))
        for field,value in zip(entries,values):
            field.set_text(value)
        avatar.set_text(query(12,values[0]) if key else "+")
        name.set_text(values[0] if key else "Yeni Kişi")
        ui.status("")
        entries[0].grab_focus()

    def render(text=""):
        for child in ui.list.get_children():
            child.destroy()
        q = query(11,text)
        for k in sorted(people,key=lambda k:query(11,people[k][0])):
            if q in query(11," ".join(people[k])):
                ui.action(ui.list,people[k][0],lambda k=k:select(k))
        ui.list.show_all()

    def save():
        values = [field.get_text().strip() for field in entries]
        if not values[0]:
            raise ValueError("Kişinin adını yazın.")
        key = current or uuid.uuid4().hex
        people[key] = values
        ops.save("contacts",people)
        render(search.get_text())
        select(key)
        ui.status("Kaydedildi")

    def remove():
        if current and confirm(ui.app,people[current][0]+" silinsin mi?"):
            del people[current]
            ops.save("contacts",people)
            render(search.get_text())
            select()

    def load(path):
        if path.stat().st_size>2**20:
            raise ValueError("vCard dosyası 1 MiB sınırını aşıyor.")
        incoming = list(cards(path.read_text(encoding="utf-8-sig")))
        if not incoming or len(incoming)>1000:
            raise ValueError("1–1000 ad içeren bir vCard seçin.")
        if confirm(ui.app,f"{len(incoming)} kişi eklensin mi?"):
            people.update({uuid.uuid4().hex:p for p in incoming})
            ops.save("contacts",people)
            render(search.get_text())
            select(next(reversed(people)))

    def export():
        if current:
            path = ops.unique(docs.HOME/"Kişi.vcf")
            with path.open("x",encoding="utf-8",newline="") as f:
                f.write(encode_card(people[current]))
            ui.status(path)
        else:
            ui.status("Önce bir kişiyi kaydedin veya seçin.")

    ui.tool("Yeni",select,"new")
    ui.tool("Kaydet",save,"save")
    ui.tool("Sil",remove)
    ui.side("vCard al…",ui.file("Kişileri al",load))
    ui.side("vCard aktar",export)
    search = ui.search("Kişilerde ara",render)
    ui.sidebar()
    ui.app.open_path = load
    render()
    select(next(iter(people),None))


def archives(ui):
    backup = ui.app.mode=="backup"
    folder = docs.HOME/"Yedekler"
    def refresh():
        for child in ui.list.get_children():
            child.destroy()
        if folder.is_dir() and ops.accessible(folder):
            for path in sorted(folder.glob("*.zip"),reverse=True):
                ui.action(ui.list,path.name,lambda p=path:inspect(p))
        ui.list.show_all()

    def inspect(path):
        ui.reset()
        def listing():
            if not ops.accessible(path) or path.suffix.lower()!=".zip":
                raise ValueError("Bir ZIP dosyası seçin.")
            with zipfile.ZipFile(path) as z:
                return [(i.filename,i.file_size) for i in z.infolist()]
        def render(items):
            ui.title(path.name)
            ui.action(ui.body,"Yeni klasöre geri yükle" if backup else "Yeni klasöre çıkar",
                      lambda:ui.read(lambda:ops.extract(path),lambda dst:docs.launch("files",dst)))
            rows = "\n".join(f"{size:>10,}   {name}" for name,size in items[:500])
            ui.body.add(Gtk.Label(label=rows,xalign=0,selectable=True,wrap=True,wrap_mode=Pango.WrapMode.CHAR))
            ui.status(f"{len(items)} öğe   ·   {sum(i[1] for i in items):,} bayt   ·   İlk 500 öğe")
            ui.body.show_all()
        ui.read(listing,render)

    def create(path):
        def work():
            if not backup:
                return ops.compress([path])
            folder.mkdir(exist_ok=True)
            if not ops.accessible(folder) or path.resolve().is_relative_to(folder.resolve()):
                raise ValueError("Yedekler dışında bir klasör seçin.")
            target = folder/(datetime.now().strftime("%Y-%m-%d %H.%M.%S ")+path.name+".zip")
            return ops.compress([path],target)
        ui.read(work,lambda dest:(refresh(),inspect(dest)))

    ui.tool("Klasör seç…",ui.file("Klasör seç",create,True))
    ui.tool("ZIP aç…",ui.file("Arşiv aç",inspect),"load")
    if backup:
        ui.external("Déjà Dup…","deja-dup")
        ui.title("Oturum yedekleri")
        from health import session_note
        ui.body.add(Gtk.Label(label=session_note()+" Geri yükleme ayrı bir klasör oluşturur.",wrap=True))
        ui.sidebar()
        refresh()
    else:
        ui.side("Dosyayı sıkıştır",ui.file("Sıkıştır",create))
        ui.external("Diğer biçimler…","file-roller")
        ui.title("ZIP arşivi")
        ui.body.add(Gtk.Label(label="Bir dosyayı veya klasörü sıkıştırın ya da bir arşivin içeriğini inceleyin.",wrap=True))
    ui.app.open_path = inspect


def preview(ui):
    from PIL import Image, ImageOps
    image = path = None
    angle = 0
    scale = 1.
    picture = Gtk.Image()
    ui.body.add(picture)

    def draw():
        if image is None:
            return
        frame = image.rotate(angle,expand=True)
        frame.thumbnail((int(540*scale),int(390*scale)))
        raw = GLib.Bytes.new(frame.tobytes())
        picture.set_from_pixbuf(GdkPixbuf.Pixbuf.new_from_bytes(raw,GdkPixbuf.Colorspace.RGB,
                                True,8,frame.width,frame.height,frame.width*4))
        ui.status(f"{path.name}   ·   {image.width} × {image.height}   ·   {angle}°")

    def load(p):
        def decode():
            with Image.open(p) as src:
                if src.width*src.height>16000000:
                    raise ValueError("16 MP sınırı aşıldı. Harici görüntüleyiciyi kullanın.")
                return ImageOps.exif_transpose(src).convert("RGBA")
        def show(data):
            nonlocal path,image,angle,scale
            path,image,angle,scale = p,data,0,1.
            draw()
        if query(18,str(p))=="pdf":
            subprocess.Popen(["evince",str(p)])
        else:
            ui.read(decode,show)

    def change(delta,zoom):
        nonlocal angle,scale
        angle = (angle+delta)%360
        scale = min(2,max(.25,scale*zoom))
        draw()

    def export():
        if image:
            dest = ops.unique(path.with_suffix(".png"))
            source,rotation = image,angle
            def write():
                with dest.open("xb") as f:
                    source.rotate(rotation,expand=True).save(f,"PNG")
                return dest
            ui.read(write,ui.status)

    ui.tool("Aç…",ui.file("Önizle",load),"load")
    ui.tool("↶",lambda:change(90,1))
    ui.tool("↷",lambda:change(-90,1))
    ui.tool("−",lambda:change(0,.8))
    ui.tool("+",lambda:change(0,1.25))
    ui.side("PNG kopyası",export)
    ui.side("Fotoğraflar",lambda:docs.launch("photos"))
    ui.external("Görüntüleyici…","ristretto")
    ui.app.open_path = load
    ui.status("Resim veya PDF seçin.")


def weather(ui):
    from widgets import forecast
    places = ops.load("weather-places") or {"İstanbul":"41.0082,28.9784","Ankara":"39.9334,32.8597"}
    field = Gtk.Entry(placeholder_text="Şehir: enlem, boylam",width_chars=24,max_length=120)
    ui.app.tools.add(field)
    ui.sidebar()

    def render(data):
        if not data:
            ui.status("Tahmin alınamadı. Ağ bağlantısını denetleyin.")
            return
        local = timezone(timedelta(seconds=data["utc_offset_seconds"]))
        def date(ts,fmt="%H:%M"):
            return datetime.fromtimestamp(ts,local).strftime(fmt)
        def conditions(d):
            return query(22,f"{d['weather_code']} {d['is_day']}")+f"   {round(d['temperature_2m'])}°"
        now,hours,days = (data[key] for key in ("current","hourly","daily"))
        hero = Gtk.Label()
        hero.set_markup('<span size="36000">'+conditions(now)+'</span>')
        ui.body.add(hero)
        ui.title("Saatlik tahmin")
        row = ui.row()
        row.set_homogeneous(True)
        for i in [i for i,t in enumerate(hours["time"]) if t>time.time()][:6]:
            row.add(Gtk.Label(label=date(hours["time"][i])+"\n"+conditions({k:v[i] for k,v in hours.items()})))
        ui.title("Günlük tahmin")
        for i,t in enumerate(days["time"]):
            ui.row(Gtk.Label(label=date(t,"%d.%m")+"     "+
                f"{round(days['temperature_2m_min'][i])}° – {round(days['temperature_2m_max'][i])}°     "+
                "Gün doğumu "+date(days["sunrise"][i])+"     Gün batımı "+date(days["sunset"][i])))
        ui.body.show_all()
        ui.status("Open-Meteo   ·   "+data["timezone"]+"   ·   "+date(now["time"]))

    def fetch():
        result = query(16,field.get_text())
        if not result:
            ui.status("Örnek   İzmir: 38.42, 27.14")
            return
        lat,lon,name = result.split("\t",2)
        places[name] = lat+","+lon
        ops.save("weather-places",places)
        refresh()
        ui.reset()
        ui.title(name)
        ui.body.show_all()
        ui.read(lambda:forecast(lat,lon,True),render)

    def refresh():
        for child in ui.list.get_children():
            child.destroy()
        for name,coords in places.items():
            ui.action(ui.list,name,lambda s=name+": "+coords:(field.set_text(s),fetch()))
        ui.list.show_all()

    ui.tool("Tahmini al",fetch)
    field.connect("activate",lambda *_:docs.guard(ui.app,fetch))
    ui.title("Şehirlerim")
    ui.body.add(Gtk.Label(label="Bir şehir seçin veya koordinat girin. Tahmin için koordinatlar Open-Meteo’ya gönderilir.",wrap=True))
    refresh()


def links(ui):
    maps = ui.app.mode=="maps"
    key = "places" if maps else "bookmarks"
    saved = ops.load(key)
    field = Gtk.Entry(placeholder_text="Yer veya adres" if maps else "https://…",max_length=2000,hexpand=True)
    ui.row(field)
    ui.title("Kayıtlı yerler" if maps else "Daha sonra oku")
    rows = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=5)
    ui.body.add(rows)

    def target():
        value = field.get_text().strip()
        if not value:
            raise ValueError("Adres girin.")
        url = "https://maps.apple.com/?"+urlencode({"q":value}) if maps else value
        if urlsplit(url).scheme not in ("http","https") or not urlsplit(url).hostname:
            raise ValueError("http veya https adresi girin.")
        return value,url

    def visit(url):
        if urlsplit(url).scheme in ("http","https"):
            subprocess.Popen(["firefox-esr","-profile",str(docs.HOME/".config/biz-browser"),url])

    def update(remove=None):
        if remove is None:
            name,url = target()
            saved[name] = url
        else:
            saved.pop(remove,None)
        ops.save(key,saved)
        refresh()

    def refresh():
        for child in rows.get_children():
            child.destroy()
        for name,url in saved.items():
            row = Gtk.Box(spacing=6)
            rows.add(row)
            ui.action(row,name,lambda u=url:visit(u)).set_hexpand(True)
            ui.action(row,"Kaldır",lambda n=name:update(n))
        rows.show_all()

    ui.tool("Haritada ara" if maps else "Aç",lambda:visit(target()[1]))
    ui.tool("Kaydet",update,"save")
    field.connect("activate",lambda *_:docs.guard(ui.app,lambda:visit(target()[1])))
    if maps:
        ui.external("GNOME Haritalar","gnome-maps")
        ui.status("Arama Apple Maps’i Firefox’ta açar.")
    else:
        ui.side("Haritalar",lambda:docs.launch("maps"))
    refresh()


def music(ui):
    songs = []
    def render(text=""):
        ui.reset()
        ui.title("Parçalar")
        selected = [p for p in songs if text.casefold() in p.name.casefold()]
        for path in selected[:200]:
            ui.action(ui.body,"▶    "+path.stem,lambda p=path:docs.launch("media",p))
        ui.status(f"{len(selected)} parça   ·   İlk 200 sonuç   ·   Medya ile çalınır")
        ui.body.show_all()

    def scan(path):
        if path.is_file():
            docs.launch("media",path)
            return
        def collect():
            from itertools import islice
            return sorted((p for p in islice(path.rglob("*"),5000)
                if query(18,p.name)=="music" and ops.accessible(p) and p.is_file()),key=lambda p:p.name.casefold())
        def show(items):
            songs[:] = items
            render(field.get_text())
        ui.read(collect,show)

    ui.tool("Klasör seç…",ui.file("Müzik klasörü",scan,True))
    ui.tool("Dosya aç…",ui.file("Müzik aç",scan),"load")
    ui.side("Oynatıcı",lambda:docs.launch("media"))
    field = ui.search("Parça ara",render)
    ui.app.open_path = scan
    name = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_MUSIC)
    if name and ops.accessible(Path(name)):
        scan(Path(name))
    else:
        render()


def store(ui):
    from apps import NAMES
    programs = sorted((a for a in Gio.AppInfo.get_all() if a.should_show()),key=lambda a:a.get_display_name().casefold())
    section = "Bız OS"
    field = ui.search("Uygulama ara",lambda text:show(text))
    def change(name):
        nonlocal section
        section = name
        show(field.get_text())
    def show(q=""):
        ui.reset()
        ui.title(section)
        if section=="Bız OS":
            for mode,title in sorted(NAMES.items(),key=lambda pair:pair[1].casefold()):
                if q.casefold() not in title.casefold() or mode=="store":
                    continue
                b = ui.action(ui.body,title,lambda m=mode:docs.launch(m))
                icon = CATALOG.get(mode,("application-x-executable",))[0]
                art = ARTWORK.get(icon) or {"photos":"Photos","files":"Finder","clock":"Clock",
                    "calendar":"Calendar","settings":"Settings","terminal":"Terminal","editor":"TextEdit",
                    "notes":"Notes","calc":"Calculator","monitor":"Activity Monitor","media":"Music"}.get(mode)
                if art:
                    img = GdkPixbuf.Pixbuf.new_from_file_at_scale(str(docs.ROOT/"tahoe"/(art+".png")),34,34,True)
                    b.set_image(Gtk.Image.new_from_pixbuf(img))
                else:
                    b.set_image(Gtk.Image.new_from_icon_name(icon,Gtk.IconSize.LARGE_TOOLBAR))
                b.set_always_show_image(True)
            ui.body.show_all()
            return
        for program in programs:
            title = program.get_display_name()
            if q.casefold() in title.casefold():
                b = ui.action(ui.body,title,lambda a=program:a.launch([],None))
                if program.get_icon():
                    b.set_image(Gtk.Image.new_from_gicon(program.get_icon(),Gtk.IconSize.LARGE_TOOLBAR))
                    b.set_always_show_image(True)
                b.set_tooltip_text(program.get_description())
        ui.body.show_all()
    for name in ("Bız OS","Yüklü uygulamalar"):
        ui.side(name,lambda n=name:change(n))
    ui.external("Keşfet…","gnome-software","--mode=overview")
    ui.external("Güncellemeler…","gnome-software","--mode=updates")
    show()


def camera(ui):
    def refresh():
        ui.reset()
        ui.title("Kamera")
        devices = list(Path("/dev").glob("video[0-9]*"))
        if devices:
            for device in devices:
                name = Path("/sys/class/video4linux")/device.name/"name"
                title = name.read_text().strip() if name.exists() else device.name
                ui.action(ui.body,title+"    •    Fotoğraf veya video çek",lambda d=device:subprocess.Popen(["cheese","--device="+str(d)]))
        else:
            ui.status("Oturumda kamera bulunamadı.")
        ui.body.show_all()
    ui.side("Fotoğraflar",lambda:docs.launch("photos"))
    ui.side("Video oynat",lambda:docs.launch("media"))
    ui.tool("Yenile",refresh)
    refresh()


def capture(ui):
    delay = Gtk.ComboBoxText()
    for value in ("0","3","5","10"):
        delay.append(value,value+" sn")
    delay.set_active(0)
    ui.row(Gtk.Label(label="Gecikme"),delay)
    clipboard = Gtk.CheckButton(label="Görüntüyü panoya da kopyala")
    pointer = Gtk.CheckButton(label="Fare imlecini göster")
    ui.body.add(clipboard)
    ui.body.add(pointer)
    def shoot(options):
        path = ops.unique(docs.desktop_dir()/datetime.now().strftime("Ekran %Y-%m-%d %H.%M.%S.png"))
        seconds = int(delay.get_active_id())
        options = options+(["-p"] if pointer.get_active() else [])
        ui.app.hide()
        def take():
            try:
                subprocess.run(["scrot",*options,str(path)],check=True,timeout=90)
                return path
            except (OSError,subprocess.SubprocessError):
                return None
        def show(result):
            ui.app.show_all()
            ui.app.present()
            if result:
                ui.status(result)
                if clipboard.get_active():
                    from gi.repository import Gdk
                    clip = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
                    clip.set_image(GdkPixbuf.Pixbuf.new_from_file(str(result)))
                    clip.store()
                ui.action(ui.body,result.name,lambda:docs.launch("preview",result)).show_all()
            else:
                ui.status("Çekim iptal edildi veya tamamlanamadı.")
        def start():
            if not ui.closed:
                ui.read(take,show)
            return False
        GLib.timeout_add(350+seconds*1000,start)
    ui.title("Masaüstüne kaydet")
    for name,args in (("Tüm ekran",[]),("Etkin pencere",["-u"]),("Seçilen alan",["-s"])):
        ui.action(ui.body,name,lambda a=args:shoot(a))
    ui.side("Masaüstü",lambda:docs.launch("files",docs.desktop_dir()))


def force_quit(ui):
    import gi
    gi.require_version("Wnck","3.0")
    from gi.repository import Wnck
    screen = Wnck.Screen.get_default()
    def close(win,force):
        screen.force_update()
        if win not in screen.get_windows():
            refresh()
            return
        if force:
            if not confirm(ui.app,win.get_name()+" istemcisinin tüm pencereleri kapansın mı? Kaydedilmemiş değişiklikler kaybolabilir."):
                return
            screen.force_update()
            if win in screen.get_windows():
                subprocess.Popen(["xkill","-id",str(win.get_xid())])
        else:
            win.close(Gtk.get_current_event_time())
        GLib.timeout_add(600,lambda:None if ui.closed else refresh())

    def refresh():
        ui.reset()
        screen.force_update()
        ui.title("Açık pencereler")
        for w in screen.get_windows():
            if w.get_window_type()!=Wnck.WindowType.NORMAL or w.is_skip_tasklist() or w.get_pid()==os.getpid():
                continue
            row = ui.row(Gtk.Label(label=w.get_name(),hexpand=True,xalign=0,ellipsize=Pango.EllipsizeMode.END))
            ui.action(row,"Kapat",lambda win=w:close(win,False))
            ui.action(row,"Zorla…",lambda win=w:close(win,True))
        ui.body.show_all()
    ui.tool("Yenile",refresh)
    ui.side("Görevler",lambda:docs.launch("monitor"))
    refresh()


def welcome(ui):
    ui.title("Bız OS   ·   Golden Gate")
    from health import session_note
    ui.body.add(Gtk.Label(label=session_note(),wrap=True))
    for title in ("Görünüm","Klavye","Ağ","Masaüstü ve Dock","Ekranlar","Tarih ve Saat"):
        ui.action(ui.body,title,lambda name=title:docs.launch("settings",name))
    ui.side("Kısayollar",lambda:docs.launch("help"))
    ui.side("Uygulamalar",lambda:subprocess.Popen(["python3",str(docs.ROOT/"dock.py"),"--apps"]))


def gallery(ui):
    ui.title("Düğmeler ve seçimler")
    sample = Gtk.Switch(active=True)
    level = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,0,100,1)
    level.set_value(65)
    level.set_hexpand(True)
    sample.connect("notify::active",lambda w,*_:level.set_sensitive(w.get_active()))
    ui.row(sample,level)
    ui.row(Gtk.Entry(placeholder_text="Metin alanı"),Gtk.CheckButton(label="Seçim"))
    ui.action(ui.body,"Örnek iletişim kutusu",lambda:docs.notice(ui.app,"Golden Gate","Bız OS"))
    ui.side("Görünüm",lambda:docs.launch("settings","Görünüm"))


def assistant_window(ui):
    from assistant import build
    build(ui)


BUILDERS = {"sentez":assistant_window,"archive":archives,"contacts":contacts,"preview":preview,"camera":camera,"maps":links,
            "weather":weather,"backup":archives,"store":store,"music":music,"capture":capture,
            "quit":force_quit,"reading":links,"welcome":welcome,"gallery":gallery}
