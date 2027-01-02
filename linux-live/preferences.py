"""Golden Gate sidebar and grouped preference pages backed by the live guest."""
import grp
import os
import platform
import pwd
import re
import subprocess
from pathlib import Path
from gi.repository import Gtk, Gdk, GdkPixbuf, GLib
import content
import documents as docs
import operations as ops
from services import output, lock
from viewers import pool


def color(icon):
    return next((v[2] for v in content.STYLES.values() if v[0]==icon),
                {"starred":0xff9500,"view-grid-symbolic":0x0a84ff,
                 "preferences-desktop-locale":0x0a84ff}.get(icon,0x8e8e93))


def badge(icon,rgb,size=25):
    name = icon.removesuffix("-symbolic")
    theme = Gtk.IconTheme.get_default()
    symbol = next((n+"-symbolic" for n in (name,"emblem-system","application-x-executable")
                   if theme.has_icon(n+"-symbolic")),name)
    image = Gtk.Image.new_from_icon_name(symbol,Gtk.IconSize.MENU)
    image.set_pixel_size(round(size*.66))
    image.set_size_request(size,size)
    image.set_valign(Gtk.Align.CENTER)
    image.set_halign(Gtk.Align.CENTER)
    css = Gtk.CssProvider()
    text = "#373739" if size>30 else "white"
    css.load_from_data((f"* {{background:#{rgb:06x};color:{text};"
                        f"border-radius:{size//2 if size>30 else 6}px;margin:0;}}").encode())
    image.get_style_context().add_provider(css,Gtk.STYLE_PROVIDER_PRIORITY_USER+2)
    return image


def run(*args):
    subprocess.Popen(list(map(str,args)))


def async_read(widget,work,apply):
    alive = True
    def stop(*_):
        nonlocal alive
        alive = False
    widget.connect("destroy",stop)
    def done(job):
        if alive:
            apply(None if job.exception() else job.result())
        return False
    pool.submit(work).add_done_callback(lambda job:GLib.idle_add(done,job))


def pick_wallpaper(app,apply):
    from PIL import Image, ImageOps
    dialog = Gtk.FileChooserDialog(title="Fotoğraf ekle",transient_for=app,action=Gtk.FileChooserAction.OPEN)
    dialog.add_buttons("Vazgeç",Gtk.ResponseType.CANCEL,"Seç",Gtk.ResponseType.OK)
    path = dialog.get_filename() if dialog.run()==Gtk.ResponseType.OK else None
    dialog.destroy()
    if not path:
        return
    def prepare():
        with Image.open(path,formats=["PNG","JPEG","WEBP"]) as pic:
            if pic.width*pic.height>32000000:
                raise ValueError("Görsel çok büyük")
            pic.thumbnail((3840,2160))
            target = docs.HOME/".config"/"biz-photo.jpg"
            tmp = target.with_suffix(".tmp")
            ImageOps.exif_transpose(pic).convert("RGB").save(tmp,"JPEG",quality=93)
            tmp.replace(target)
            return str(target)
    async_read(app,prepare,lambda file:apply(file) if file else app.status.set_text("Fotoğraf yüklenemedi."))


def adapters(section,line,label,navigate):
    group = section()
    line(group,"Wi-Fi",action=lambda:navigate("Wi-Fi"),icon="network-wireless")
    for p in sorted(Path("/sys/class/net").glob("*")):
        if p.name!="lo" and not (p/"wireless").exists():
            line(group,"Ethernet",label("Bağlı" if (p/"operstate").read_text().strip()=="up" else "Bağlı değil"),
                 icon="network-wired",detail=p.name)


def usage(section,line,label):
    line(section(),"Uygulama kullanımını ölç",content.switch("usage",False),
         detail="Yalnızca bu oturumdaki ön plan süreleri tutulur. Pencere başlıkları kaydedilmez.")
    group = section("En çok kullanılan uygulamalar")
    records = sorted(ops.load("usage").items(),key=lambda row:-row[1])
    if not records:
        line(group,"Henüz ölçüm yok")
    for app,seconds in records[:15]:
        row = Gtk.Box(spacing=12)
        bar = Gtk.ProgressBar(fraction=seconds/max(1,records[0][1]),valign=Gtk.Align.CENTER)
        bar.set_size_request(230,-1)
        row.add(bar)
        row.add(label(f"{seconds//60} dk {seconds%60} sn"))
        line(group,app,row)
    def reset():
        ops.save("usage",{})
        for child in group.get_children():
            child.destroy()
        line(group,"Henüz ölçüm yok")
        group.show_all()
    line(section(),"Ölçümleri sil",action=reset)


def display(panel,section,line,label):
    screen = panel.get_screen()
    monitor = panel.get_display().get_primary_monitor() or panel.get_display().get_monitor(0)
    from glass import background
    img = background(panel).copy()
    img.thumbnail((168,96))
    pic = GdkPixbuf.Pixbuf.new_from_bytes(GLib.Bytes.new(img.tobytes()),GdkPixbuf.Colorspace.RGB,
                                          False,8,img.width,img.height,img.width*3)
    panel.add(Gtk.Image.new_from_pixbuf(pic))
    panel.add(Gtk.Label(label=monitor.get_model() or "Ekran"))
    group = section()
    line(group,f"{screen.get_width()} × {screen.get_height()}",label("Geçerli çözünürlük"))
    rate = monitor.get_refresh_rate()
    if rate:
        line(group,"Yenileme hızı",label(f"{rate/1000:g} Hertz"))
    line(group,"Ölçek",label(f"%{monitor.get_scale_factor()*100}"))
    line(group,"Çözünürlük ve yerleşim",action=lambda:run("arandr"),icon="video-display")
    group = section("Gelişmiş")
    line(group,"Firefox çizim testi · Super + F10",action=lambda:run("/usr/local/bin/biz-web-check"))
    line(group,"OpenGL bilgileri",action=lambda:run("xterm","-hold","-e","glxinfo","-B"))


def audio(section,line,label):
    group = section("Çıkış ve Giriş")
    device = label("Aygıtlar aranıyor…")
    line(group,"Ses çıkışı",device,icon="audio-volume-high")
    slide = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,0,100,1)
    slide.set_size_request(270,-1)
    slide.set_draw_value(False)
    mute = Gtk.Switch()
    for control in (slide,mute):
        control.set_sensitive(False)
    line(group,"Çıkış ses düzeyi",slide)
    line(group,"Sessiz",mute)
    def read():
        sink = output("pactl","get-default-sink")
        if sink!="auto_null":
            volume = re.search(r"(\d+)%",output("pactl","get-sink-volume","@DEFAULT_SINK@"))
            return sink,int(volume[1]),output("pactl","get-sink-mute","@DEFAULT_SINK@").endswith("yes")
    def apply(data):
        if not data:
            device.set_text("Ses aygıtı bulunamadı")
            return
        device.set_text(data[0])
        slide.set_value(data[1])
        mute.set_active(data[2])
        pending = None
        def commit():
            nonlocal pending
            pending = None
            run("pactl","set-sink-volume","@DEFAULT_SINK@",f"{round(slide.get_value())}%")
            return False
        def change(*_):
            nonlocal pending
            if pending:
                GLib.source_remove(pending)
            pending = GLib.timeout_add(105,commit)
        slide.connect("value-changed",change)
        mute.connect("notify::active",lambda w,*_:run("pactl","set-sink-mute","@DEFAULT_SINK@",int(w.get_active())))
        for control in (slide,mute):
            control.set_sensitive(True)
    async_read(device,read,apply)
    line(section(),"Ses düzeyi ve çıkışlar",action=lambda:run("pavucontrol"))


def page(name,panel,section,line,label,navigate):
    def jump(group,title,destination=None,detail=None):
        key = destination or title
        line(group,title,icon=content.STYLES[key][0],action=lambda:navigate(key),detail=detail)
    if name=="Hesabım":
        panel.add(badge("avatar-default",0xe7e7e8,124))
        panel.add(Gtk.Label(label=pwd.getpwuid(os.getuid()).pw_name))
        panel.add(Gtk.Label(label=platform.node()))
        group = section()
        jump(group,"Kişisel Bilgiler","Kullanıcılar ve Gruplar")
        jump(group,"Oturum Açma ve Güvenlik","Parola")
        jump(group,"Yedekleme ve tercihler","Oturum")
        jump(section("Aygıtlar"),platform.node(),"Sistem","Bu bilgisayar")
    elif name in ("Wi-Fi","Bluetooth","Pil"):
        folder = {"Wi-Fi":"net/*/wireless","Bluetooth":"bluetooth/hci*","Pil":"power_supply/BAT*"}[name]
        devices = list(Path("/sys/class").glob(folder))
        group = section()
        line(group,name,label(str(len(devices))+" aygıt" if devices else "Aygıt bulunamadı"),
             icon=content.STYLES[name][0],detail={"Wi-Fi":"Sanal makine internete Ethernet üzerinden bağlanır.",
             "Bluetooth":"Yalnızca bu oturumun görebildiği bağdaştırıcılar listelenir.",
             "Pil":"Sanal makinede ana bilgisayarın pil düzeyi okunmaz."}[name])
        for p in devices:
            if name=="Pil":
                line(group,p.name,label("%"+(p/"capacity").read_text().strip()))
            else:
                line(group,p.parent.name if name=="Wi-Fi" else p.name)
        if name=="Wi-Fi":
            jump(section(),"Ağ")
            if devices:
                line(section(),"Kablosuz ağları yönet",action=lambda:run("xterm","-e","nmtui"))
        if name=="Pil":
            jump(section("Enerji"),"Ekran Koruyucu")
    elif name=="Erişilebilirlik":
        group = section("Görme")
        jump(group,"Ekranlar")
        line(group,"Metin ve tema",action=lambda:run("lxappearance"),icon="preferences-desktop-theme")
        line(group,"Hareketi azalt",content.switch("reduce",False),detail="Dock pencere geçişlerini kapatır.")
        jump(section("İşitme"),"Ses")
        group = section("Motor beceriler")
        jump(group,"Klavye")
        jump(group,"Fare")
    elif name=="Denetim Merkezi":
        group = section("Denetim Merkezi Modülleri")
        for title,key,icon in [("Ağ","network","network-wireless"),("Spotlight","search","system-search"),
                                ("Odak","focus","weather-clear-night"),("Klavye","keyboard","input-keyboard")]:
            line(group,title,content.switch("bar-"+key,True),icon=icon,detail="Menü çubuğunda göster")
        group = section("Menü Çubuğu")
        for title,key,default in [("Gün ve tarih","date",True),("24 saat biçimi","clock24",True),
                                  ("Saniyeleri göster","seconds",False)]:
            line(group,title,content.switch(key,default))
        group = section("Sistem Kullanımı")
        for key,title in [("cpu","CPU"),("ram","Bellek")]:
            line(group,title,content.switch(key,False),icon="computer")
        group = section()
        for title,mode in [("Denetim Merkezi","center"),("Bildirim Merkezi","notes"),("Spotlight","search")]:
            line(group,title,action=lambda m=mode:run("python3",docs.ROOT/"shell.py",m))
    elif name=="Dinamik Ada":
        group = section(name)
        line(group,name,content.switch("island",True),detail="Üst çubukta medya, saat, dosyalar ve sistem kullanımına erişin.")
        line(group,"Üzerine gelince aç",content.switch("hover-island",False))
        size = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,110,240,2)
        size.set_size_request(290,-1)
        size.set_draw_value(False)
        size.set_value(ops.load("general").get("island-width",160))
        def resize(w):
            prefs = ops.load("general")
            prefs["island-width"] = round(w.get_value())
            ops.save("general",prefs)
        size.connect("value-changed",resize)
        line(group,"Ada boyutu",size)
        line(group,"Müzik denetimlerini aç",action=lambda:run("python3",docs.ROOT/"shell.py","island"))
    elif name=="Spotlight":
        group = section("Arama Sonuçları")
        for title,key in [("Birimleri dönüştür","units"),("Dosyalar ve klasörler","files"),("Sistem Ayarları","prefs")]:
            line(group,title,content.switch("search-"+key,True))
        line(section(),"Spotlight Araması",action=lambda:run("python3",docs.ROOT/"shell.py","search"),
             detail="Arama sorguları bu bilgisayarda kalır.")
    elif name=="Ekranlar":
        display(panel,section,line,label)
    elif name=="Ses":
        audio(section,line,label)
    elif name in ("Odak","Bildirimler"):
        toggle = Gtk.Switch()
        toggle.set_sensitive(False)
        def ready(value):
            if value in ("true","false"):
                toggle.set_active((value=="true")==(name=="Odak"))
                toggle.set_sensitive(True)
                toggle.connect("notify::active",lambda w,*_:run("dunstctl","set-paused",
                               str(w.get_active()==(name=="Odak")).lower()))
        async_read(toggle,lambda:output("dunstctl","is-paused"),ready)
        line(section(),"Rahatsız Etme" if name=="Odak" else "Bildirimlere izin ver",toggle)
        group = section("Bildirim Merkezi")
        line(group,"Geçmişi aç",action=lambda:run("python3",docs.ROOT/"shell.py","notes"))
        line(group,"Son bildirimi tekrar göster",action=lambda:run("dunstctl","history-pop"))
        line(group,"Deneme bildirimi",action=lambda:run("notify-send","Bız OS","Bildirim merkezi"))
    elif name=="Ekran Süresi":
        usage(section,line,label)
    elif name=="Kilitli Ekran" or name=="Parola":
        if name=="Parola":
            panel.add(badge("dialog-password",0xff2d55,60))
        group = section()
        line(group,"Oturum parolası belirle…",action=lambda:run("xterm","-e","passwd"),
             icon="dialog-password",detail="Parola yalnızca bu canlı oturum için geçerlidir.")
        line(group,"Ekranı kilitle",action=lock,icon="system-lock-screen")
        jump(section(),"Ekran Koruyucu")
    elif name=="Ekran Koruyucu":
        group = section()
        line(group,"Ekranı karart",action=lambda:run("xset","s","activate"),detail="Karartma oturumu kilitlemez.")
        choices = Gtk.ComboBoxText()
        for v in (0,60,300,600,900,1800):
            choices.append(str(v),f"{v//60} dakika" if v else "Hiçbir zaman")
        def ready(value):
            match = re.search(r"timeout:\s+(\d+)",value or "")
            if match:
                choices.set_active_id(match[1])
                choices.connect("changed",lambda w:run("xset","s",w.get_active_id()))
        async_read(choices,lambda:output("xset","q"),ready)
        line(group,"Etkin değilken başlat",choices)
    elif name=="Gizlilik ve Güvenlik":
        group = section("Gizlilik")
        for title in ("Bildirimler","Spotlight","Ekran Süresi"):
            jump(group,title)
        group = section("Güvenlik")
        for title in ("Kilitli Ekran","Parola","Kullanıcılar ve Gruplar"):
            jump(group,title)
    elif name=="Kullanıcılar ve Gruplar":
        group = section()
        for u in pwd.getpwall():
            if u.pw_uid==os.getuid() or 1000<=u.pw_uid<65534:
                line(group,u.pw_name,label("Siz" if u.pw_uid==os.getuid() else "Yerel"),icon="avatar-default")
        group = section("Gruplarım")
        for g in grp.getgrall():
            if g.gr_gid in os.getgroups():
                line(group,g.gr_name,icon="system-users")
    elif name=="Fare":
        group = section("İzleme hızı")
        for speed in (1,2,3,4):
            line(group,f"{speed}×",action=lambda n=speed:run("xset","m",n,4))
