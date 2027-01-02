"""Sentez's local actions. Only explicit human input enters this dispatcher."""
from datetime import datetime
import re
import time
import subprocess

import documents as docs
import operations as ops
from services import output

MODES = {
    "oyun": ("Oyun",True,1,()),
    "yazılım": ("Yazılım",False,2,("editor","terminal")),
    "ders": ("Ders",False,1,("notes","calc")),
    "sinema": ("Sinema",True,1,("media",)),
    "tasarruf": ("Tasarruf",True,2,()),
}
APPS = {"ses ayarları":("settings","Ses"),"ayarlar":("settings",),
        "mikrofon":("settings","Ses"),"görev yöneticisi":("monitor",),
        "dosyalar":("files",),"saat":("clock",),"takvim":("calendar",),
        "notlar":("notes",),"terminal":("terminal",),"hesap makinesi":("calc",),
        "ağ ayarları":("settings","Ağ"),"müzik":("music",)}
PREFS = {"general":("reduce","cpu","ram"), "dock-options":("magnify","bounce","hide","genie")}


def snapshot():
    result = {}
    for group,keys in PREFS.items():
        data = ops.load(group)
        result[group] = {k:data.get(k) for k in keys}
    return result


def apply(state):
    for group,keys in PREFS.items():
        data = ops.load(group)
        for k in keys:
            value = state[group][k]
            if value is None:
                data.pop(k,None)
            elif isinstance(value,bool) or (k=="hide" and value in (0,1,2,3)):
                data[k] = value
            else:
                raise ValueError("Geçersiz tercih")
        ops.save(group,data)


def save_point(title):
    entry = {"name":title,"time":datetime.now().strftime("%d.%m · %H:%M"),"state":snapshot()}
    old = ops.load("sentez-history").get("items",[])
    ops.save("sentez-history",{"items":[entry,*old[:9]]})


def restore(index=0):
    history = ops.load("sentez-history").get("items",[])
    if not 0<=index<len(history):
        return "Henüz kayıtlı bir geri dönüş noktası yok."
    item = history[index]
    save_point("Geri yüklemeden önce")
    apply(item["state"])
    return "Dock, hareket ve sistem göstergeleri geri yüklendi. Açık uygulamaların korunuyor."


def activate(key):
    title,reduce,hide,apps = MODES[key]
    save_point(title+" öncesi")
    apply({"general":dict(reduce=reduce,cpu=key=="yazılım",ram=key=="yazılım"),
           "dock-options":dict(magnify=not reduce,bounce=not reduce,hide=hide,genie=not reduce)})
    for app in apps:
        docs.launch(app)
    return title+" modu uygulandı. Önceki tercihlerin kaydedildi."


def diagnose():
    from organizer import Resources,processes
    from health import pressure
    stats = Resources()
    stats.sample()
    samples = {}
    list(processes(samples))
    time.sleep(.45)
    cpu,total,free,oom = stats.sample()
    tasks = list(processes(samples))
    lines = [f"Kullanılabilir bellek {free} / {total} MiB   ·   İşlemci %{cpu if cpu is not None else '—'}"]
    if tasks:
        ram = max(tasks,key=lambda task:task[2])
        busy = max(tasks,key=lambda task:task[4])
        lines.append(f"En fazla bellek kullanan süreç {ram[1]} ({ram[2]:.0f} MiB).")
        if busy[4]>=5:
            lines.append(f"Bu örnekte en yoğun süreç {busy[1]} (tek çekirdeğe göre %{busy[4]:.0f}).")
    if oom:
        lines.append(f"Açılıştan beri bellek yetersizliği nedeniyle sonlandırılan süreç sayısı {oom}.")
    if pressure(total,free,False):
        lines.append("Bellek azaldı. Kullanmadığın sekmeleri kapatabilir veya tasarruf modunu açabilirsin.")
    elif cpu is not None and cpu>=85:
        lines.append("İşlemci yükü yüksek. Görevler’den uzun süren işlemleri kontrol edebilirsin.")
    else:
        lines.append("Şu an belirgin bir işlemci veya bellek baskısı görünmüyor.")
    return "\n".join(lines)


def volume(percent):
    output("pactl","set-sink-volume","@DEFAULT_SINK@",str(percent)+"%")
    return f"Çıkış sesi %{percent} olarak ayarlandı."


def plan(text):
    """Return (preview, action), never a shell command or model-proposed tool."""
    q = " ".join(text.strip(" .?!").replace("İ","i").lower().split())
    if q in ("neden kasıyor","neden kasıyo","bilgisayar neden kasıyor","sistem durumu","bellek","ram","performans"):
        return "Sistem ölçülüyor…",diagnose
    if q in ("saat kaç","bugün günlerden ne","tarih"):
        return datetime.now().strftime("%d %B %Y · %H:%M"),None
    if q in ("merhaba","selam","yardım","neler yapabilirsin"):
        return "Merhaba! Performansı ölçebilir, uygulama açabilir ve çalışma modunu değiştirebilirim.",None
    if q in ("geri al","son değişikliği geri al","eski ayarlara dön"):
        return "Son kayıtlı Dock, hareket ve gösterge ayarları geri yüklensin mi?",restore
    if q in ("ayarları kaydet","geri dönüş noktası oluştur"):
        return "Dock, hareket ve gösterge tercihlerin kaydedilsin mi?",checkpoint
    for key,(title,reduce,hide,apps) in MODES.items():
        if q in (key+" modu",key+" moduna geç",key+" modunu aç",key+" moduna geçelim"):
            detail = "Hareketler azalacak." if reduce else "Pencere animasyonları açılacak."
            extra = {"ders":" Notlar ve Hesap Makinesi açılacak.","yazılım":" Editör ve Terminal açılacak.",
                     "sinema":" Medya açılacak."}.get(key,"")
            return f"{title} modu · {detail} Dock ve göstergeler değişecek.{extra}",lambda:activate(key)
    found = re.fullmatch(r"ses(?:i| düzeyini)?\s*%?\s*(\d{1,3})(?: yap| ayarla)?",q)
    if found:
        percent = int(found[1])
        if percent>100:
            return "0 ile 100 arasında bir ses düzeyi seç.",None
        return f"Çıkış sesi %{percent} olsun mu?",lambda:volume(percent)
    app = q.removeprefix("aç ").removesuffix(" aç")
    if app in APPS:
        def launch():
            docs.launch(*APPS[app])
            return "Uygulama açma isteği gönderildi."
        return app.capitalize()+" açılsın mı?",launch
    return "Bu yerel komutu tanımadım. “Neden kasıyor?” veya “Ses ayarları aç” yazabilirsin.",None


def checkpoint():
    save_point("Elle kaydedildi")
    return "Tercihler kaydedildi."
