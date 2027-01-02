"""Actions only, run under Xvfb with a disposable guest home."""
import sys
import time
from pathlib import Path
from unittest.mock import patch

from apps import App, NAMES, Gtk
from suite import CATALOG, COMMANDS, BUILDERS, cards, encode_card
from utilities import stopwatch
from datetime import datetime
from organizer import advance,alerts,processes
import documents as docs
import operations as ops
import content
import sound
import health
import sentez
import conversation


def children(widget):
    yield widget
    if isinstance(widget,Gtk.Container):
        for child in widget.get_children():
            yield from children(child)


def wait(predicate):
    deadline = time.monotonic()+4
    while not predicate() and time.monotonic()<deadline:
        Gtk.main_iteration_do(False)
        time.sleep(.002)
    assert predicate()


def click(widget,label):
    next(b for b in children(widget) if isinstance(b,Gtk.Button) and b.get_label()==label).clicked()


errors = []
def fail(kind,exc,tb):
    sys.__excepthook__(kind,exc,tb)
    errors.append(exc)
sys.excepthook = fail
assert health.pressure(1967,153,False)
assert health.pressure(1967,300,True) and not health.pressure(1967,300,False)
assert not health.pressure(1967,650,True)
assert sentez.plan("Neden kasıyor?")[1] is sentez.diagnose
assert "MiB" in sentez.diagnose()
for bad in ("sesi 101 yap","terminal aç; çık","dosyaları sil","oyun modu && başka komut"):
    assert sentez.plan(bad)[1] is None
for bad in ("http://example.com","file:///tmp/test","https://key@example.com"):
    try:
        conversation.service(bad)
    except ValueError:
        continue
    raise AssertionError(bad)
with patch.object(conversation,"request") as request:
    config = ("https://example.com/v1","","text","speech")
    request.return_value = {"text":"Saat kaç?"}
    assert conversation.transcribe(config,b"test")=="Saat kaç?"
    request.return_value = {"choices":[{"message":{"content":"Sesi 90 yap"}}]}
    with patch.object(sentez,"output") as command:
        assert conversation.chat(config,[])=="Sesi 90 yap" and not command.called
print("Sentez command bounds, simulated speech, conversation and pressure checks passed",flush=True)
row = dict(name="mic",mute=False,volume={"mono":{"value":32768}})
inputs = sound.endpoints("source",[row,dict(row,name="auto_null"),
    dict(row,name="out.monitor"),dict(row,name="loopback",monitor_of_sink=0)])
assert list(inputs)==["mic"] and inputs["mic"].level==50
outputs = sound.endpoints("sink",[dict(row,name="out",mute=True)])
assert outputs["out"].muted
def simulated(kind):
    return (inputs,"mic") if kind=="source" else (outputs,"out")
with patch.object(sound,"read",side_effect=simulated), patch.object(sound,"output") as write, \
     patch.object(sound,"microphone_test",return_value=.25) as measure, patch.object(sound,"speaker_test") as play:
    prefs = App("settings")
    prefs.request("Ses")
    def controls(cls):
        return [w for w in children(prefs.main) if isinstance(w,cls)]
    wait(lambda:all(w.get_sensitive() for w in controls(Gtk.Scale)) and len(controls(Gtk.Scale))==2)
    assert not write.called and not measure.called and not play.called
    tests = {b.get_label():b for b in controls(Gtk.Button)}
    assert not tests["Hoparlörleri sına"].get_sensitive()
    controls(Gtk.Switch)[0].set_active(False)
    wait(lambda:write.called and controls(Gtk.Switch)[0].get_sensitive())
    write.assert_called_once_with("pactl","set-sink-mute","out","0")
    controls(Gtk.Scale)[1].set_value(37)
    wait(lambda:write.call_count==2 and controls(Gtk.Scale)[1].get_sensitive())
    write.assert_called_with("pactl","set-source-volume","mic","37%")
    tests["Giriş düzeyini ölç"].clicked()
    wait(lambda:any("Tepe düzeyi %25" in w.get_text() for w in controls(Gtk.Label)))
    measure.assert_called_once_with("mic")
    prefs.hide()
print("Audio device filtering, levels, mute and opt-in input checks passed",flush=True)
assert CATALOG.keys()==BUILDERS.keys()
person = ["Ada Şen","Şirket; Ar-Ge","+90 000 000 0000","ada@example.com","A, B","2000-01-01",r"a\b"]
assert list(cards(encode_card(person)))==[person]
assert content.query(10,"! 5 deg")=="120"
assert abs(float(content.query(10,"log 8 2"))-3)<1e-10
watch = stopwatch()
click(watch,"Başlat")
click(watch,"Tur")
click(watch,"Durdur")
assert any(isinstance(w,Gtk.Label) and "Tur 1" in w.get_text() for w in children(watch))
click(watch,"Sıfırla")
assert not any(isinstance(w,Gtk.Label) and "Tur 1" in w.get_text() for w in children(watch))
source = Path.home()/"Örnek"
source.mkdir()
from utilities import Editor
editor = Editor(Gtk.Window())
for enc in ("utf-8","utf-8-sig","utf-16"):
    path = source/"metin.txt"
    raw = "Değişiklik\r\nİstanbul".encode(enc)
    path.write_bytes(raw)
    editor.load(path)
    assert editor.buf.get_text(*editor.buf.get_bounds(),True)=="Değişiklik\nİstanbul"
    assert editor.save() and path.read_bytes()==raw
samples = {}
assert list(processes(samples)) and samples
assert all(cpu>=0 and seconds>=0 and threads>0 for *_,cpu,seconds,threads in processes(samples))
now = datetime(2028,1,31,10,0)
monthly = dict(when="2028-01-31T10:00",day=31,repeat=4)
feb = advance(monthly,now)
assert feb["when"]=="2028-02-29T10:00"
assert advance(feb,now)["when"]=="2028-03-31T10:00"
assert advance(dict(feb,day=29,repeat=5),now)["when"]=="2029-02-28T10:00"
assert advance(dict(monthly,when="2028-02-04T10:00",repeat=2),now)["when"]=="2028-02-07T10:00"
reminder = App("reminders")
reminder.buffer.set_text("Toplantı")
name = reminder.current.path.name
ops.save("schedule",{name:monthly})
seen = set()
assert list(alerts(now,seen))==["Toplantı"] and not list(alerts(now,seen))
with patch("organizer.datetime",wraps=datetime) as clock:
    clock.now.return_value = now
    reminder.toggle()
assert ops.load("schedule")[name]==feb and not list(alerts(now,seen))
assert reminder.current.path.read_text()=="Toplantı"
print("Encoding, process accounting, repeat dates and guest reminder delivery passed",flush=True)
(source/"dosya.txt").write_text("test")
zip_path = ops.compress([source],Path.home()/"Yedek.zip")
assert (ops.extract(zip_path)/"Örnek/dosya.txt").read_text()=="test"
sample = source/"foto.png"
from PIL import Image
Image.new("RGB",(128,64),"blue").save(sample)
with patch.object(docs,"launch") as launch:
    for path,mode in ((zip_path,"archive"),(sample,"preview"),(source/"ses.FLAC","media"),(source/"Ada.vcf","contacts")):
        path.touch()
        docs.open_item(path)
        launch.assert_called_with(mode,path)

windows = {}
for mode in CATALOG:
    app = windows[mode] = App(mode)
    app.show_all()
    assert app.get_mapped() and app.get_title()=="Bız OS · "+NAMES[mode]
    assert hasattr(app,"genie")
    assert all(cmd in app.commands for cmd,_ in COMMANDS.get(mode,()))
    if mode=="sentez":
        from panels import matches
        assert any(title=="Sentez AI" for title,*_ in matches("sentez"))
        original = sentez.snapshot()
        with patch.object(conversation,"listen") as listen, patch.object(conversation,"request") as cloud:
            click(app.side,"Tasarruf")
            assert sentez.snapshot()==original
            click(app.main,"Vazgeç")
            assert sentez.snapshot()==original
            click(app.side,"Tasarruf")
            click(app.main,"Uygula")
            wait(lambda:app.side.get_sensitive() and ops.load("general").get("reduce"))
            assert ops.load("dock-options")["genie"] is False
            sentez.restore()
            assert sentez.snapshot()==original
            assert not listen.called and not cloud.called
        print("Sentez consent, mode switch, preference restore and Spotlight passed",flush=True)
    if mode=="contacts":
        entries = [e for e in children(app.main) if isinstance(e,Gtk.Entry)]
        assert len(entries)==7
        for entry,value in zip(entries,person):
            entry.set_text(value)
        app.request("save")
        assert list(ops.load("contacts").values())==[person]
        click(app.side,"vCard aktar")
        assert list(cards((Path.home()/"Kişi.vcf").read_text()))==[person]
        app.request("new")
        assert not entries[0].get_text()
    if mode=="preview":
        app.request(str(sample))
        wait(lambda:"128 × 64" in app.status.get_text())
        click(app.tools,"↷")
        click(app.side,"PNG kopyası")
        wait(lambda:app.status.get_text().endswith(".png"))
        with Image.open(app.status.get_text()) as img:
            assert img.size==(64,128)
    if mode in ("archive","backup"):
        app.request(str(zip_path))
        wait(lambda:"öğe" in app.status.get_text())
    if mode=="music":
        with patch.object(docs,"launch") as launch:
            app.request(str(source/"ses.FLAC"))
            launch.assert_called_once_with("media",source/"ses.FLAC")
    app.hide()
    print("Application window passed",mode,flush=True)
assert not errors,errors
print("Golden Gate suite passed",len(windows),flush=True)
