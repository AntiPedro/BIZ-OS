"""Actions only, run under Xvfb with a disposable guest home."""
import sys
import time
from pathlib import Path
from unittest.mock import patch

from apps import App, NAMES, Gtk
from suite import CATALOG, COMMANDS, BUILDERS, cards, encode_card
from utilities import stopwatch
import documents as docs
import operations as ops
import content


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
