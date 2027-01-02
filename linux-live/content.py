"""Portable Golden Gate models with Linux Live data sources."""
import ctypes as c
from datetime import datetime
from pathlib import Path
import os
import platform
import subprocess
from gi.repository import Gtk, GLib, Gdk
from glass import lib
import operations as ops

lib.app_query.argtypes = [c.c_uint,c.c_char_p,c.c_size_t,c.c_uint64,c.c_void_p,c.c_size_t]
lib.app_query.restype = c.c_size_t


def query(action,text=""):
    raw = text.encode("utf-8","replace")
    output = c.create_string_buffer(32768 if action in (11,13,14,15) else 1024)
    n = lib.app_query(action,raw,len(raw),GLib.get_monotonic_time()//1000,output,len(output))
    return output.raw[:n].decode()


def score(text,page,field=""):
    key = " ".join(text.split())[:120]
    return int(query(0,"\n".join((key,page,field))) or 0)


def copy(text):
    Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).set_text(text,-1)


# Paths mirror the rows actually handled in this guest.
def categories():
    labels = {
        "conta":("Hesabım","avatar-default"), "wifi":("Wi-Fi","network-wireless"),
        "bluetooth":("Bluetooth","bluetooth"), "rede":("Ağ","network-wired"),
        "energia":("Pil","battery-full"), "geral":("Genel","preferences-system"),
        "acessibilidade":("Erişilebilirlik","preferences-desktop-accessibility"),
        "aparencia":("Görünüm","preferences-desktop-theme"), "dock":("Masaüstü ve Dock","view-restore"),
        "telas":("Ekranlar","video-display"), "central":("Denetim Merkezi","preferences-system"),
        "ilha":("Dinamik Ada","view-fullscreen"), "spotlight":("Spotlight","system-search"),
        "fundo":("Duvar kâğıdı","image-x-generic"), "protetor":("Ekran Koruyucu","video-display"),
        "notificacoes":("Bildirimler","preferences-system-notifications"), "som":("Ses","audio-volume-high"),
        "foco":("Odak","weather-clear-night"), "tempo":("Ekran Süresi","alarm"),
        "bloqueio":("Kilitli Ekran","system-lock-screen"), "privacidade":("Gizlilik ve Güvenlik","security-high"),
        "senha":("Parola","dialog-password"), "usuarios":("Kullanıcılar ve Gruplar","system-users"),
        "teclado":("Klavye","input-keyboard"), "mouse":("Fare","input-mouse"),
    }
    lib.category.argtypes = [c.c_size_t,c.c_void_p,c.c_size_t]
    lib.category.restype = c.c_uint32
    buf = c.create_string_buffer(64)
    rows = {}
    for i in range(100):
        value = lib.category(i,buf,len(buf))
        if not value:
            break
        key = buf.value.decode()
        if key in labels:
            name,icon = labels[key]
            rows[name] = (icon,value>>24,value & 0xffffff)
    rows.update({"Widget’lar":("view-grid",6,0x0a84ff),"Oturum":("system-lock-screen",6,0x636366),
                 "Sistem":("computer",6,0x8e8e93)})
    return rows


STYLES = categories()
PAGES = [(n,v[0]) for n,v in STYLES.items()]
FIELDS = {
    "Genel": ["Hakkında","Yazılım Güncelleme","Bu Sürümdeki Yenilikler","Depolama",
              "Uygulamalar","Giriş Öğeleri","Tek tek ayarlarda ara","Dil ve Bölge",
              "Tarih ve Saat","Klavye Kısayolları"],
    "Masaüstü ve Dock": ["Boyut","Büyütme","Büyütme boyutu","Dock’u gizle",
        "Dock gizliyken çubuk göster","Cin efektiyle küçült","Simgesine tıklayınca uygulamayı gizle",
        "Dock simgelerini kilitle","Uygulamaları açarken canlandır"],
    "Ekranlar": ["Çözünürlük ve yerleşim"],
    "Ses": ["Hoparlör","Çıkış ses düzeyi","Sessiz","Stereo testi","Mikrofon","Giriş ses düzeyi",
            "Mikrofonu sessize al","Mikrofon testi","Ses karıştırıcısı ve aygıt profilleri"],
    "Denetim Merkezi": ["Spotlight","Bildirim Merkezi","CPU","Bellek","Saniyeleri göster"],
    "Dinamik Ada": ["Ada boyutu","Üzerine gelince aç"],
    "Spotlight": ["Birimleri dönüştür","Dosyalar ve klasörler"],
    "Erişilebilirlik": ["Hareketi azalt","Metin ve tema"],
    "Kilitli Ekran": ["Ekranı kilitle"],
    "Ekran Süresi": ["Uygulama kullanımını ölç"],
    "Görünüm": ["Vurgu rengi","Pencere camı yoğunluğu","Tema ve yazı tipi"],
    "Ağ": ["İnterneti Denetle","Firefox’u Aç","Durumu Yenile"],
    "Oturum": ["Tercihleri Dışa Aktar"],
    "Sistem": ["İşlemci","Bellek","Mimari","Çekirdek","Ekran"],
}


def find(text,individual=True):
    hits = []
    for name,_ in PAGES:
        rank = score(text,name)
        if rank:
            hits.append((rank,name,""))
            continue
        if individual:
            for field in FIELDS.get(name,()):
                rank = score(text,name,field)
                if rank:
                    hits.append((rank,name,field))
    return sorted(hits,key=lambda hit:-hit[0])


def system_info():
    cpu = next((s.split(":",1)[1].strip() for s in Path("/proc/cpuinfo").read_text().splitlines()
                if s.startswith("model name") and ":" in s),platform.machine())
    mem = next((int(s.split()[1]) for s in Path("/proc/meminfo").read_text().splitlines()
                if s.startswith("MemTotal:")),None)
    screen = Gdk.Screen.get_default()
    return [("İşletim sistemi","Bız OS Linux Live"),("Mimari",platform.machine()),
            ("İşlemci",cpu),("Mantıksal işlemci",str(os.cpu_count() or "—")),
            ("Bellek",f"{mem//1024} MiB" if mem else "—"),("Çekirdek",platform.release()),
            ("Ekran",f"{screen.get_width()} × {screen.get_height()}")]


def session_page(name,panel,section,line,label):
    if name=="Tarih ve Saat":
        group = section()
        value = Gtk.Label()
        line(group,"Yerel saat",value)
        def tick():
            value.set_text(datetime.now().astimezone().strftime("%d %B %Y   %H:%M:%S  %Z"))
            return True
        tick()
        timer = GLib.timeout_add_seconds(1,tick)
        value.connect("destroy",lambda *_:GLib.source_remove(timer))
        line(group,"24 saat biçimi",switch("clock24",True))
        line(group,"Menü çubuğunda saniyeleri göster",switch("seconds",False))
    elif name=="Dil ve Bölge":
        group = section()
        line(group,"Bız OS dili",label("Türkçe"))
        line(group,"Oturum yereli",label(os.environ.get("LANG","C")))
        line(group,"Klavye",action=lambda:panel.get_toplevel().request("Klavye"),icon="input-keyboard")
    elif name=="Giriş Öğeleri":
        group = section("Oturum açıldığında başlatılan bileşenler")
        auto = Path.home()/".config/openbox/autostart"
        commands = auto.read_text() if auto.is_file() else ""
        for key,title in (("dunst","Bildirimler"),("picom","Pencere efektleri"),
                          ("shell.py","Masaüstü ve menü çubuğu"),("dock.py","Dock")):
            if key in commands:
                line(group,title,label("Otomatik"))
        panel.add(label("Bu liste canlı oturumun başlangıç yapılandırmasından okunur."))
    elif name=="Bu Sürümdeki Yenilikler":
        group = section("Golden Gate")
        for title,detail in (("Clisse","Cam yüzeyler ve basma animasyonları"),
                             ("Ayarlar","Denetimlere göre arama"),
                             ("Saat","Duraklatılabilen geri sayım"),
                             ("Spotlight","Yerel birim dönüşümleri"),
                             ("Notlar","Satır içi hesaplamalar")):
            line(group,title,label(detail))


def switch(key,default):
    control = Gtk.Switch(valign=Gtk.Align.CENTER)
    control.set_active(ops.load("general").get(key,default))
    def change(w,*_):
        prefs = ops.load("general")
        prefs[key] = w.get_active()
        ops.save("general",prefs)
    control.connect("notify::active",change)
    return control


def timer_page():
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=12)
    box.set_border_width(18)
    display = Gtk.Label()
    box.add(display)
    entry = Gtk.Entry(text="05:00",placeholder_text="SS:DD:SS",xalign=.5)
    box.add(entry)
    presets = Gtk.Grid(column_spacing=5,row_spacing=6,column_homogeneous=True)
    box.add(presets)
    for i,minutes in enumerate(map(int,query(3).split())):
        b = Gtk.Button(label=f"{minutes} dk")
        b.connect("clicked",lambda _,m=minutes:entry.set_text(f"{m//60:02}:{m%60:02}:00"))
        presets.attach(b,i%4,i//4,1,1)
    actions = Gtk.Box(spacing=8,homogeneous=True)
    start,reset = Gtk.Button(),Gtk.Button(label="İptal")
    actions.add(start)
    actions.add(reset)
    box.add(actions)
    note = Gtk.Label(label="Pencere açıkken çalışır.")
    box.add(note)
    state = ""
    source = None
    def update(result):
        nonlocal state
        previous = state
        state,seconds = (result or "idle 0").split()
        sec = int(seconds)
        clock = query(21,str(sec))
        display.set_markup('<span font="Inter Bold 33">'+clock+'</span>')
        start.set_label({"run":"Duraklat","pause":"Sürdür"}.get(state,"Başlat"))
        edit = state in ("idle","done")
        entry.set_sensitive(edit)
        presets.set_sensitive(edit)
        reset.set_sensitive(state!="idle")
        if state=="done" and previous=="run":
            note.set_text("Süre doldu")
            subprocess.Popen(["notify-send","Bız OS · Saat","Süre doldu"])
    def tick():
        nonlocal source
        update(query(7))
        if state!="run":
            source = None
            return False
        return True
    def stop(*_):
        nonlocal source
        if source:
            GLib.source_remove(source)
            source = None
        query(6)
    def press(*_):
        nonlocal source
        result = query(5) if state in ("run","pause") else query(4,entry.get_text())
        if not result:
            note.set_text("00:01 ile 24:00:00 arasında bir süre gir.")
            return
        note.set_text("Pencere açıkken çalışır.")
        update(result)
        if state=="run" and source is None:
            source = GLib.timeout_add(250,tick)
    start.connect("clicked",press)
    entry.connect("activate",press)
    reset.connect("clicked",lambda *_:(stop(),update("")))
    box.connect("destroy",stop)
    update("")
    return box
