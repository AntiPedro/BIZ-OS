"""Guest PulseAudio endpoints. No automatic microphone stream or volume change."""
from array import array
from dataclasses import dataclass
import json
import math
import subprocess
from gi.repository import Gtk, GLib
from services import output
from viewers import pool


@dataclass(frozen=True)
class Device:
    name: str
    description: str
    level: int
    muted: bool


def endpoints(kind,rows):
    result = {}
    for dev in rows:
        name = dev["name"]
        if (name=="auto_null" or name.endswith(".monitor") or
            dev.get("properties",{}).get("device.class") in ("monitor","abstract")):
            continue
        if kind=="source" and dev.get("monitor_of_sink") not in (None,4294967295,"4294967295","n/a"):
            continue
        channels = [int(c["value"]) for c in dev["volume"].values()]
        if not channels:
            continue
        level = round(100*max(channels)/65536)
        result[name] = Device(name,dev.get("description") or name,level,dev["mute"])
    return result


def read(kind):
    rows = json.loads(output("pactl","--format=json","list",kind+"s"))
    items = endpoints(kind,rows)
    current = output("pactl","get-default-"+kind) if items else ""
    return items,current


def speaker_test(name):
    # A short low-amplitude diagnostic pulse in each channel.
    pcm = array("h")
    for side in (0,1):
        for i in range(16800):
            envelope = min(1,i/480,max(0,(12000-i)/480))
            value = round(3000*envelope*math.sin(math.tau*440*i/48000))
            pcm.extend((0,value) if side else (value,0))
    subprocess.run(["paplay","--device="+name,"--raw","--format=s16le",
                    "--rate=48000","--channels=2","--channel-map=front-left,front-right"],
                   input=pcm.tobytes(),timeout=6,check=True,stderr=subprocess.DEVNULL)


def microphone_test(name):
    # Only on a click. Bound the sample to one second, return just a peak.
    proc = subprocess.Popen(["timeout","4","parec","--device="+name,"--raw",
        "--format=s16le","--rate=16000","--channels=1","--latency-msec=40"],
        stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
    try:
        with proc.stdout:
            data = proc.stdout.read(32000)
        if len(data)!=32000:
            raise OSError("Mikrofondan veri alınamadı.")
        return max(map(abs,array("h",data)))/32768
    finally:
        proc.terminate()
        proc.wait(timeout=2)


def settings(section,line,label,run):
    for kind in ("sink","source"):
        channel(kind,section,line,label)
    line(section(),"Ses karıştırıcısı ve aygıt profilleri",action=lambda:run("pavucontrol"))


def channel(kind,section,line,label):
    mic = kind=="source"
    group = section("Giriş" if mic else "Çıkış")
    pick = Gtk.ComboBoxText()
    pick.set_size_request(270,-1)
    for cell in pick.get_cells():
        if isinstance(cell,Gtk.CellRendererText):
            from gi.repository import Pango
            cell.set_property("ellipsize",Pango.EllipsizeMode.END)
            cell.set_property("max-width-chars",32)
    line(group,"Mikrofon" if mic else "Hoparlör",pick,icon="audio-input-microphone" if mic else "audio-volume-high")
    level = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,0,100,1)
    level.set_size_request(270,-1)
    level.set_draw_value(False)
    mute = Gtk.Switch()
    line(group,"Giriş ses düzeyi" if mic else "Çıkış ses düzeyi",level)
    line(group,"Mikrofonu sessize al" if mic else "Sessiz",mute)
    test = Gtk.Button(label="Giriş düzeyini ölç" if mic else "Hoparlörleri sına")
    line(group,"Mikrofon testi" if mic else "Stereo testi",test,
         detail="Bir saniye ölçer. Ses dosyası kaydedilmez." if mic else "Önce sol, sonra sağ kanaldan kısa bir ses çalar.")
    note = label("Aygıtlar aranıyor…")
    refresh = Gtk.Button(label="Yenile")
    bottom = Gtk.Box(spacing=10,margin=10)
    bottom.pack_start(note,True,True,0)
    bottom.add(refresh)
    group.add(bottom)
    devices = {}
    busy = False
    updating = False
    closed = False
    pending = None

    def enable():
        active = not busy and pick.get_active_id() in devices
        pick.set_sensitive(not busy and bool(devices))
        refresh.set_sensitive(not busy)
        for w in (level,mute):
            w.set_sensitive(active)
        test.set_sensitive(active and not mute.get_active())

    def submit(work,apply):
        nonlocal busy
        busy = True
        enable()
        def finish(job):
            nonlocal busy
            if closed:
                return False
            busy = False
            if job.exception():
                note.set_text("Ses işlemi tamamlanamadı. Aygıtı yenileyin.")
            else:
                apply(job.result())
            enable()
            return False
        pool.submit(work).add_done_callback(lambda job:GLib.idle_add(finish,job))

    def display(data):
        nonlocal updating,devices
        updating = True
        devices,current = data
        pick.remove_all()
        for item in devices.values():
            pick.append(item.name,item.description)
        if current in devices:
            pick.set_active_id(current)
            item = devices[current]
            level.set_value(min(100,item.level))
            mute.set_active(item.muted)
            note.set_text(("Sessiz  ·  " if item.muted else "")+f"%{item.level}")
        else:
            note.set_text("Varsayılan aygıtı seçin." if devices else
                          "Mikrofon bulunamadı." if mic else "Hoparlör bulunamadı.")
        updating = False

    def reload(*_):
        submit(lambda:read(kind),display)

    def write(*args):
        def work():
            output("pactl",*args)
            return read(kind)
        submit(work,display)

    def choose(*_):
        if not updating and pick.get_active_id():
            write("set-default-"+kind,pick.get_active_id())

    def change(*_):
        nonlocal pending
        if updating:
            return
        if pending:
            GLib.source_remove(pending)
        name = pick.get_active_id()
        value = round(level.get_value())
        note.set_text(f"%{value}")
        def commit():
            nonlocal pending
            pending = None
            if not busy and not closed and pick.get_active_id()==name:
                write("set-"+kind+"-volume",name,f"{value}%")
            return False
        pending = GLib.timeout_add(180,commit)

    def toggle(*_):
        if not updating and pick.get_active_id():
            write("set-"+kind+"-mute",pick.get_active_id(),"1" if mute.get_active() else "0")

    def check(*_):
        name = pick.get_active_id()
        if name not in devices:
            return
        if mic:
            note.set_text("Bir saniye konuşun…")
            submit(lambda:microphone_test(name),lambda peak:note.set_text(
                f"Tepe düzeyi %{peak*100:.1f}" if peak else "Sinyal algılanmadı."))
        else:
            note.set_text("Sol  →  Sağ")
            submit(lambda:speaker_test(name),lambda _:note.set_text("Test sesi gönderildi."))

    def close(*_):
        nonlocal closed
        closed = True
        if pending:
            GLib.source_remove(pending)

    group.connect("destroy",close)
    refresh.connect("clicked",reload)
    pick.connect("changed",choose)
    level.connect("value-changed",change)
    mute.connect("notify::active",toggle)
    test.connect("clicked",check)
    reload()
