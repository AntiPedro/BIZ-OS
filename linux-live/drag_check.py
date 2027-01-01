"""CI-only GTK/X11 inter-process check, run with a disposable home and display."""
import json
import runpy
import subprocess
import sys
import time
from pathlib import Path
import gi
gi.require_version("Gtk","3.0")
from gi.repository import GLib,Gtk
from pins import PATH,DEFAULTS


def find(widget):
    if isinstance(widget,Gtk.Button) and widget.get_label()=="Takvim":
        return widget
    if isinstance(widget,Gtk.Container):
        for child in widget.get_children():
            result = find(child)
            if result:
                return result


def drag():
    global driver
    for window in Gtk.Window.list_toplevels():
        button = find(window)
        if not button or not button.get_mapped():
            continue
        _,x,y = window.get_window().get_origin()
        layer = button.get_ancestor(Gtk.EventBox)
        layer.connect("event",lambda w,e:print("Launcher event",e.type,flush=True))
        dx,dy = button.translate_coordinates(window,button.get_allocated_width()//2,40)
        print("Launcher test at",x+dx,y+dy,flush=True)
        driver = subprocess.Popen(["xdotool","mousemove",str(x+dx),str(y+dy),"sleep","0.3",
            "mousedown","1","sleep","0.15","mousemove","1000","690","sleep","0.3",
            "mousemove","936","1044","sleep","0.4","mouseup","1"])
        return False
    return True


def check():
    if driver and driver.poll()==0 and "Calendar" in json.loads(PATH.read_text()):
        Gtk.main_quit()
        return False
    return True


if __name__=="__main__":
    assert not PATH.exists()
    PATH.parent.mkdir(exist_ok=True,parents=True)
    PATH.write_text(json.dumps([k for k in DEFAULTS if k!="Calendar"]))
    processes = []
    driver = None
    script = str(Path(__file__).with_name("dock.py"))
    try:
        for cmd in (["openbox"],["picom","--backend","xrender"],[sys.executable,script]):
            processes.append(subprocess.Popen(cmd))
            time.sleep(.8)
            assert processes[-1].poll() is None,cmd
        sys.argv = [script,"--apps"]
        GLib.timeout_add(1000,drag)
        GLib.timeout_add(200,check)
        GLib.timeout_add_seconds(12,Gtk.main_quit)
        runpy.run_path(script,run_name="__main__")
        assert driver and driver.wait(timeout=3)==0
        assert sorted(json.loads(PATH.read_text()))==sorted(DEFAULTS),PATH.read_text()
        print("X11 Launchpad drag and Dock pin write passed")
        from operations import save
        from gi.repository import Gdk
        def read_dock(y):
            subprocess.run(["xdotool","mousemove","960",str(y)],check=True)
            time.sleep(1.3)
            img = Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),650,1020,620,40)
            return sum(img.get_pixels())/len(img.get_pixels())
        before = read_dock(500)
        save("dock-options",{"hide":1})
        hidden = read_dock(500)
        shown = read_dock(1079)
        hidden_again = read_dock(460)
        print("Edge reveal brightness",before,hidden,shown,hidden_again,flush=True)
        assert min(before,shown)>max(hidden,hidden_again)+15
        print("Dock auto-hide, bottom edge and dismissal passed")
    finally:
        for p in reversed(processes):
            p.terminate()
            p.wait(timeout=4)
