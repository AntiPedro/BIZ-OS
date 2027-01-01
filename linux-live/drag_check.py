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
        save("dock-options",{"hide":2})
        assert read_dock(500)>hidden+15
        # A real foreground window occupies the entire Openbox work area.
        cover = subprocess.Popen([sys.executable,"-c","""
import gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk
win=Gtk.Window(title="Dock overlap")
win.set_decorated(False)
win.set_app_paintable(True)
def black(_,cr):
    cr.set_source_rgb(.025,.025,.025)
    cr.paint()
    return True
win.connect("draw",black)
win.maximize()
win.show_all()
win.present()
Gtk.main()
"""])
        processes.append(cover)
        time.sleep(.8)
        overlap = read_dock(500)
        peek = read_dock(1079)
        away = read_dock(500)
        cover.terminate()
        cover.wait(timeout=4)
        free = read_dock(500)
        print("Smart reveal brightness",overlap,peek,away,free,flush=True)
        assert min(peek,free)>max(overlap,away)+15
        print("Smart Dock overlap, reveal, hide and window close passed")
        from panels import Flyout
        from apps import App
        def pump(seconds):
            end = time.monotonic()+seconds
            while time.monotonic()<end:
                Gtk.main_iteration_do(False)
                time.sleep(.005)
        for mode in ("notes","center","search"):
            popup = Flyout(mode)
            popup.show_all()
            popup.present()
            pump(1)
            print("Glass panel",mode,popup.get_position(),popup.get_size(),flush=True)
            assert popup.get_mapped() and popup.surface is not None
            if mode=="search":
                popup.inner.get_children()[0].set_text("tak")
                pump(.8)
                assert popup.actions
            popup.destroy()
        prefs = App("settings")
        prefs.show_all()
        prefs.request("Masaüstü ve Dock")
        pump(.7)
        assert prefs.heading.get_text()=="Masaüstü ve Dock"
        print("Flyouts, local search and Dock preferences mapped",flush=True)
    finally:
        for p in reversed(processes):
            p.terminate()
            p.wait(timeout=4)
