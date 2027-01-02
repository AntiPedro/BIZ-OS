"""CI only. A temporary home in the image-building chroot, without a real display."""
from pathlib import Path
import subprocess
import sys
import time
from apps import App, NAMES, ROOT
from utilities import Calculator, Editor, Gtk
from organizer import processes
from apps import DATA
import os
from desktop import Desktop, intersects
import documents
import menus
from pins import Pins, preview
from glass import Motion,lib,Contact
touch = Contact()
touch.down(12,8,52,30)
assert touch.send(4,.016) and touch.frame.glow>.9 and touch.frame.sx>1
touch.send(3)
for _ in range(200):
    if not touch.send(4,.016):
        break
assert not touch.frame.moving and touch.frame.glow<.001
touch.cancel()
print("Clisse press, jelly and release settled",flush=True)

pins = Pins([("Finder",),("A",),("B",),("C",),("Trash",)],[0,1,2,4],Path.home()/"pins.json")
assert pins.change(1,False)==[0,2,4]
assert pins.change(3,True,1)==[0,3,2,4]
assert pins.change(0,False)==pins.change(4,False)==[0,3,2,4]
assert pins.change(2,True,1)==[0,2,3,4]
assert preview(pins.read(),3,1,800,60,False)==[0,3,2,4]
assert preview(pins.read(),2,799,800,60,True)==[0,3,4]
assert preview(pins.read(),-1,799,800,60,False)==[0,2,3,-1,4]
pins.path.write_text('["bad","Finder","B","B","Trash"]')
assert pins.read()==[0,2,4]
motion = Motion(200)
assert motion.step(300,.016) and 200<motion.value<300
assert lib.slide(90,28,200,0,0).center==90
assert lib.slide(140,28,200,.016,1).lift>0
print("Dock pins, reorder, drag-out, spring and liquid selection passed",flush=True)

desk = Desktop(None)
edge = 0 if desk.w>=1600 else desk.w-120
assert (desk.cell(0)[0]==10 if desk.w>=1600 else desk.cell(0)[2]==desk.w-10)
assert desk.hit(edge+60,70)=="home"
assert intersects(desk.cell(1),(edge,35,edge+120,270))
assert not intersects(desk.cell(2),(0,0,60,20))
from unittest.mock import patch
with patch.object(documents,"prompt",side_effect=["Test klasörü","İlk.txt","Yeni.txt"]):
    documents.change(desk,desk.folder,desk.refresh,"folder")
    documents.change(desk,desk.folder,desk.refresh,"file")
    documents.change(desk,desk.folder,desk.refresh,"rename",[desk.folder/"İlk.txt"])
assert (desk.folder/"Test klasörü").is_dir() and (desk.folder/"Yeni.txt").is_file()
assert len(menus.make(desk,desk.context()).get_children())>=5
print("Desktop grid, context menu, folder, text file and rename passed",flush=True)
import operations as ops
import zipfile
from browser import edit_photo
from pins import pin_path,files as pinned_files
source = desk.folder/"Yeni.txt"
source.write_text("Bız OS")
desk.option("stacks",True)
assert "Belgeler" in desk.items and source not in desk.items
desk.open("Belgeler")
assert source in desk.items
desk.option("stacks",False)
from panels import matches
import content
assert content.query(1,"5 ft → cm")=="152,4 cm"
assert content.query(1,"-1 K to C")==""
assert content.query(8,"2028-01-31")=="2028-02-29"
assert content.query(4,"00:45").startswith("run ")
assert content.query(5).startswith("pause ")
assert content.query(6)==""
assert any(name=="152,4 cm" for name,*_ in matches("5 ft in cm"))
assert any(name=="Takvim" for name,group,action in matches("takv"))
print("Desktop stacks, expansion and local Spotlight passed",flush=True)
dest = desk.folder/"Test klasörü"
ops.transfer([source],dest)
ops.transfer([source],dest)
assert (dest/"Yeni (1).txt").read_text()=="Bız OS"
folder = dest/"İç"
folder.mkdir()
ops.transfer([dest/"Yeni.txt"],folder,True)
assert not (dest/"Yeni.txt").exists() and (folder/"Yeni.txt").read_text()=="Bız OS"
try:
    ops.transfer([dest],folder)
    raise AssertionError("recursive copy")
except ValueError:
    pass
archive = ops.compress([dest,source])
assert (ops.extract(archive)/dest.name/"İç"/"Yeni.txt").read_text()=="Bız OS"
bad = desk.folder/"bad.zip"
with zipfile.ZipFile(bad,"x") as z:
    z.writestr("../outside.txt","invalid")
try:
    ops.extract(bad)
    raise AssertionError("unsafe archive accepted")
except ValueError:
    assert not (desk.folder/"outside.txt").exists()
pin_path(dest)
pin_path(dest)
assert pinned_files()==["path:"+str(dest)]
ops.tag(dest,"Yeşil",desk.refresh)
assert desk.tags[str(dest)]=="Yeşil"
desk.option("hide_icons",True)
assert not desk.items
desk.option("hide_icons",False)
desk.cards.toggle("Bellek")
desk.cards.toggle("Bellek")
assert lib.popup_frame(200,300,1,11).h>299
print("File copy, collision, move, archive, traversal guards, tags, pin and widgets passed",flush=True)
desk.select({source})
actions = {row[0]:row[1] for row in desk.context(source) if row}
assert {"Kes","Yolu Kopyala","Hızlı Bak","ZIP Olarak Sıkıştır","Dock’a Ekle","Kopyala"} <= actions.keys()
actions["Kopyala"]()
completed = []
ops.paste(desk,folder,lambda:completed.append(True))
deadline = time.monotonic()+6
while not completed and time.monotonic()<deadline:
    Gtk.main_iteration_do(False)
    time.sleep(.01)
assert completed and (folder/"Yeni (1).txt").read_text()=="Bız OS"
print("Actual Copy menu and clipboard Paste passed",flush=True)

calendar = App("calendar")
calendar.entry.set_text("Deneme")
calendar.entry.emit("activate")
assert (DATA/"agenda"/(calendar.date.isoformat()+".txt")).read_text()=="Deneme"
assert any(pid==os.getpid() for pid,*_ in processes())

calc = Calculator()
for key in ["1", "2", "÷", "4", "="]:
    calc.press(key)
assert calc.display.get_text() == "3"
for key in ["÷", "0", "="]:
    calc.press(key)
assert calc.display.get_text() == "Hata"

text = "Bız OS · çğıöşü İ"
editor = Editor(Gtk.Window())
editor.path = Path.home()/"örnek.txt"
editor.buf.set_text(text)
assert editor.save()
assert editor.path.read_text() == text and not editor.buf.get_modified()
editor.new()
editor.load(Path.home()/"örnek.txt")
assert editor.buf.get_text(*editor.buf.get_bounds(),True)==text

for mode in ("notes", "reminders"):
    note = App(mode)
    note.buffer.set_text(text)
    assert note.current.path.read_text() == text
    if mode=="notes":
        note.buffer.set_text("genislik = 1.500\n2 genislik =")
        assert note.result.get_label()=="= 3.000"
    if mode == "reminders":
        note.toggle()
        assert note.current.path.read_text() == "✓ "+text
        assert note.counts["done"][0].get_label().endswith("1")
        note.toggle()
        assert note.current.path.read_text() == text

files = App("files")
files.request(str(desk.folder))
assert files.path==desk.folder
files.request(str(Path.home()))
files.visit(Path("/usr/share/biz"))
files.back(-1)
assert files.path == Path.home()
files.back(1)
assert files.path == Path("/usr/share/biz")
tabs = files.browser_ui
tabs.new(desk.folder)
assert files.path==desk.folder
tabs.remove()
assert files.path==ROOT
tabs.panel(True)
assert tabs.columns and tabs.preview
tabs.toggle()
assert tabs.hidden
assert edit_photo(ROOT/"previews/strait.png.png","rotate").is_file()
print("Tabs, columns, hidden items and photo rotation passed",flush=True)
photos = App("photos")
for _ in range(100):
    if not Gtk.events_pending():
        break
    Gtk.main_iteration_do(False)
assert len(photos.grid.get_children()) >= 2
deadline = time.monotonic()+8
while photos.jobs and time.monotonic()<deadline:
    Gtk.main_iteration_do(False)
    time.sleep(.005)
assert not photos.jobs
for child in photos.grid.get_children():
    picture = child.get_child().get_children()[0]
    assert picture.get_storage_type()==Gtk.ImageType.PIXBUF
settings = App("settings")
assert len(settings.side.get_children())>=6
settings.search.set_text("dock buyutme")
settings.search.emit("activate")
assert settings.heading.get_text()=="Masaüstü ve Dock"
assert any(hit[1]=="Masaüstü ve Dock" for hit in content.find("gizlyiken"))
for title in ("Tarih ve Saat","Dil ve Bölge","Bu Sürümdeki Yenilikler","Giriş Öğeleri"):
    settings.show_settings_page(title)
    assert settings.heading.get_text()==title
print("Golden Gate settings search, pages, units, notes and timer passed",flush=True)
for page in ("Masaüstü ve Dock","Ağ","Görünüm","Widget’lar","Ekranlar","Genel"):
    settings.request(page)
    assert settings.heading.get_text()==page
# Exercise the installed entry point, not just the embedded widget.
from suite import CATALOG
for mode in ("calc", "editor", "clock", "calendar", "monitor", "media", "terminal", *CATALOG):
    process = subprocess.Popen([sys.executable, str(ROOT/"apps.py"), mode])
    try:
        for _ in range(60):
            if process.poll() is not None:
                raise RuntimeError(f"{mode} exited with {process.returncode}")
            result = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid",
                                     str(process.pid)], capture_output=True, text=True)
            if any(subprocess.check_output(["xdotool", "getwindowname", xid], text=True).strip()
                   == "Bız OS · "+NAMES[mode] for xid in result.stdout.split()):
                print("Mapped:", mode, flush=True)
                if mode=="calc":
                    repeat = subprocess.Popen([sys.executable,str(ROOT/"apps.py"),mode])
                    assert repeat.wait(timeout=5)==0 and process.poll() is None
                    assert len(subprocess.check_output(["xdotool","search","--onlyvisible","--name",
                        "^Bız OS · "+NAMES[mode]+"$"],text=True).splitlines())==1
                    print("Repeated activation kept one calculator",flush=True)
                break
            time.sleep(.1)
        else:
            raise RuntimeError(f"{mode} did not map its window")
    finally:
        if process.poll() is None:
            process.terminate()
        process.wait(timeout=5)
print("Bız OS GTK checks passed", flush=True)
