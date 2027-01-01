"""Live guest controls. No host device configuration or stored passwords."""
import json
import os
from pathlib import Path
import subprocess
from gi.repository import GLib


def output(*args):
    return subprocess.check_output(args,text=True,timeout=5,stderr=subprocess.DEVNULL,
                                   env=dict(os.environ,LC_ALL="C")).strip()


def lock():
    try:
        state = output("passwd","-S").split()[1]
    except (OSError,subprocess.SubprocessError,IndexError):
        state = ""
    if state!="P":
        subprocess.Popen(["zenity","--info","--title=Bız OS",
            "--text=Kilitlemeden önce Ayarlar → Oturum üzerinden canlı kullanıcı için parola belirleyin."])
        return
    subprocess.Popen(["i3lock","-c","182134"])


def page(name,panel,button,label):
    if name=="Oturum":
        panel.add(label("Canlı oturum sona erdiğinde parola ve dosyalar silinir."))
        button(panel,"Oturum parolası belirle…",lambda:subprocess.Popen(["xterm","-e","passwd"]))
        button(panel,"Ekranı Kilitle",lock)
        button(panel,"Uygulama Mağazası",lambda:subprocess.Popen(["gnome-software"]))
        panel.add(label("Görünüm, Dock ve masaüstü tercihlerini bir JSON dosyasına aktarabilirsin."))
        from operations import load,unique
        state = label("")
        def export():
            target = unique(Path.home()/"Bız OS Tercihler.json")
            config = Path.home()/".config"
            data = {key:load(key) for key in ("desktop","widgets","tags")}
            for key in ("biz-wallpaper","biz-appearance","biz-zoom","biz-dock.json"):
                if (config/key).is_file():
                    data[key]=(config/key).read_text()
            data["autohide"] = (config/"biz-dock-hide").exists()
            with target.open("x") as out:
                json.dump(data,out,ensure_ascii=False,indent=2)
            state.set_text(str(target))
        button(panel,"Tercihleri Dışa Aktar",export)
        panel.add(state)
        return
    from viewers import pool
    report = label("")
    report.set_selectable(True)
    panel.add(report)
    live = True
    def stop(*_):
        nonlocal live
        live = False
    report.connect("destroy",stop)
    def query():
        if name=="Ses":
            sinks = output("pactl","list","short","sinks")
            if not sinks or all("auto_null" in line for line in sinks.splitlines()):
                return "Kullanılabilir ses çıkışı bulunamadı."
            return output("pactl","get-default-sink")+"\n"+output("pactl","get-sink-volume","@DEFAULT_SINK@")
        history = json.loads(output("dunstctl","history"))["data"][0]
        paused = output("dunstctl","is-paused")=="true"
        lines = ["Bildirimler duraklatıldı" if paused else "Bildirimler açık"]
        for item in history[:12]:
            lines.append(str(item["summary"]["data"])[:96])
        return "\n".join(lines) if history else lines[0]+"\nGeçmiş boş"
    def refresh():
        def done(job):
            if live:
                report.set_text(job.result() if not job.exception() else "Hizmet kullanılamıyor.")
            return False
        pool.submit(query).add_done_callback(lambda job:GLib.idle_add(done,job))
    def command(*args):
        subprocess.Popen(args)
        GLib.timeout_add(300,refresh)
    if name=="Ses":
        button(panel,"Ses düzeyi ve çıkışlar",lambda:command("pavucontrol"))
        button(panel,"Sessiz modu değiştir",lambda:command("pactl","set-sink-mute","@DEFAULT_SINK@","toggle"))
    else:
        button(panel,"Rahatsız Etme modunu değiştir",lambda:command("dunstctl","set-paused","toggle"))
        button(panel,"Son bildirimi tekrar göster",lambda:command("dunstctl","history-pop"))
        button(panel,"Deneme bildirimi",lambda:command("notify-send","Bız OS","Bildirim merkezi"))
    button(panel,"Yenile",refresh)
    refresh()


if __name__=="__main__":
    lock()
