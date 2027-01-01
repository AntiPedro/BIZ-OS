"""Read the guest's network state. External HTTPS probe only on explicit request."""
import socket
import ssl
from pathlib import Path
from http.client import HTTPSConnection, HTTPException
from threading import Thread
import subprocess

HOST = "example.com"


def online():
    # A default route alone cannot verify DNS, TLS or a captive portal.
    conn = HTTPSConnection(HOST,timeout=6,context=ssl.create_default_context())
    try:
        conn.request("GET","/")
        response = conn.getresponse()
        return response.status==200 and b"Example Domain" in response.read(32768)
    except (OSError,ValueError,HTTPException):
        return False
    finally:
        conn.close()


def status():
    names = [name for _,name in socket.if_nameindex() if name!="lo"]
    if not names:
        return "Ağ bağdaştırıcısı yok · Çevrimdışı"
    try:
        info = subprocess.run(["ip","-br","addr","show","up"],capture_output=True,
                              text=True,timeout=3,check=True)
        addresses = [s for s in info.stdout.splitlines() if s.split() and s.split()[0] in names]
        return "\n".join(addresses) or "Bağlantı yok"
    except (OSError,subprocess.SubprocessError):
        return "Bağdaştırıcılar · "+", ".join(names)


def page(panel,button,label):
    from gi.repository import GLib
    report = label("")
    report.set_selectable(True)
    panel.add(report)
    panel.add(label("Sanal Ethernet · Otomatik IP ve DNS"))
    if not any(name!="lo" for _,name in socket.if_nameindex()):
        panel.add(label("Bağlantı için oturumu kapatıp İnternetli Başlat seçeneğiyle yeniden açın."))
    panel.add(label("İnternet denetimi yalnızca düğmeye basınca https://example.com adresine bağlanır."))
    result = label("")
    panel.add(result)
    active = True
    def dispose(*_):
        nonlocal active
        active = False
    report.connect("destroy",dispose)
    def refresh(probe):
        def done(text,test):
            if active:
                report.set_text(text)
                result.set_text(test)
                for b in buttons:
                    b.set_sensitive(True)
            return False
        def worker():
            text = status()
            test = ""
            if probe:
                test = "HTTPS bağlantısı doğrulandı" if online() else "İnternet erişimi doğrulanamadı"
            GLib.idle_add(done,text,test)
        result.set_text("Denetleniyor…" if probe else "")
        for b in buttons:
            b.set_sensitive(False)
        Thread(target=worker,daemon=True).start()
    buttons = [button(panel,"Durumu Yenile",lambda:refresh(False)),
               button(panel,"İnterneti Denetle",lambda:refresh(True))]
    button(panel,"Firefox’u Aç",lambda:subprocess.Popen(["firefox-esr","-profile",
                                                       str(Path.home()/".config/biz-browser")]))
    refresh(False)


if __name__=="__main__":
    print(status())
    ok = online()
    print("HTTPS OK" if ok else "HTTPS failed")
    raise SystemExit(0 if ok else 1)
