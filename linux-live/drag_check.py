"""CI-only GTK/X11 inter-process check, run with a disposable home and display."""
import json
import os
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
            "click","3","sleep","0.6","key","Escape","sleep","0.5",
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
        timeout = GLib.timeout_add_seconds(12,Gtk.main_quit)
        runpy.run_path(script,run_name="__main__")
        if GLib.MainContext.default().find_source_by_id(timeout):
            GLib.source_remove(timeout)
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
        from panels import Flyout,history
        processes.append(subprocess.Popen(["dunst"]))
        time.sleep(.65)
        subprocess.run(["notify-send","-a","Bız OS","Bildirim testi","GitHub Actions · X11"],check=True)
        time.sleep(.4)
        subprocess.run(["dunstctl","close-all"],check=True)
        time.sleep(.35)
        assert any(row[1]=="Bildirim testi" for row in history())
        from apps import App
        def pump(seconds):
            end = time.monotonic()+seconds
            while time.monotonic()<end:
                Gtk.main_iteration_do(False)
                time.sleep(.005)
        def intermediate(name,ready):
            end = time.monotonic()+4
            while time.monotonic()<end:
                Gtk.main_iteration_do(False)
                if ready():
                    pump(.025)
                    shot = Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),0,0,1920,1080)
                    shot.savev("/frames/x11-"+name+".png","png",[],[])
                    return
                time.sleep(.001)
            raise AssertionError("No intermediate frame: "+name)

        # Use real X11 input, including the native GTK event handlers. Running
        # the contact model alone cannot detect swallowed or duplicate clicks.
        from glass import controls
        import menus
        probe = Gtk.Window(title="Clisse")
        probe.set_position(Gtk.WindowPosition.CENTER)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=16)
        box.set_border_width(24)
        probe.add(box)
        action = Gtk.Button(label="Bız OS")
        flips = []
        action.connect("clicked",lambda *_:flips.append(True))
        toggle = Gtk.Switch(halign=Gtk.Align.CENTER)
        slider = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,0,100,1)
        slider.set_draw_value(False)
        slider.set_size_request(320,44)
        for widget in (action,toggle,slider):
            box.add(widget)
        controls(probe)
        def external(direction):
            return subprocess.run(["xdotool","search","--onlyvisible","--name","^Biz Genie "+direction+"$"],
                                  stdout=subprocess.DEVNULL).returncode==0
        probe.show_all()
        probe.present()
        intermediate("external-open",lambda:external("Restore"))
        pump(.85)
        probe.iconify()
        intermediate("external-minimize",lambda:external("Minimize"))
        pump(.85)
        assert probe.get_window().get_state() & Gdk.WindowState.ICONIFIED
        from backdrop import thumbnail
        import shell
        shell.screen.force_update()
        client = next(w for w in shell.windows() if w.get_xid()==probe.get_window().get_xid())
        assert thumbnail(client,180,110) is not None
        probe.deiconify()
        probe.present()
        intermediate("external-restore",lambda:external("Restore"))
        pump(.85)
        assert not external("Restore") and not probe.get_window().get_state() & Gdk.WindowState.ICONIFIED
        print("External X11 open, minimize and restore passed",flush=True)
        def drive(*args):
            subprocess.run(["xdotool",*map(str,args)],check=True)
            pump(.22)
        def hover(widget,part=.5):
            _,x,y = probe.get_window().get_origin()
            dx,dy = widget.translate_coordinates(probe,int(widget.get_allocated_width()*part),
                                                   widget.get_allocated_height()//2)
            drive("mousemove",x+dx,y+dy)
        hover(action)
        assert action._contact.hover.value>.5
        drive("mousedown",1)
        assert action._contact.held and action._contact.frame.glow>.9
        drive("mouseup",1)
        assert flips==[True]
        action.grab_focus()
        drive("keydown","space")
        assert action._contact.key and action._contact.frame.glow>.9
        drive("keyup","space")
        pump(.7)
        assert flips==[True,True] and action._contact.tick is None
        hover(toggle)
        drive("mousedown",1)
        assert toggle._contact.lens.lift>.7
        drive("mouseup",1)
        pump(.45)
        assert toggle.get_active() and toggle._contact.lens.fill>.95
        hover(slider,.2)
        drive("mousedown",1)
        hover(slider,.8)
        assert slider._contact.lens.lift>.7 and slider.get_value()>60
        drive("mouseup",1)
        pump(.6)
        assert slider._contact.tick is None and slider._contact.lens.lift<.01
        menu = menus.make(probe,[("Aç",lambda:None)])
        assert hasattr(menu.get_children()[0],"_contact")
        menu.destroy()
        probe.destroy()
        assert toggle._contact.lens is None and slider._contact.lens is None
        print("Clisse pointer, keyboard, toggle, slider, menu binding and cleanup passed",flush=True)

        for key in ("alt+F4","Escape"):
            overview = subprocess.Popen([sys.executable,str(Path(script).with_name("shell.py")),"--overview"])
            processes.append(overview)
            pump(1.4)
            active = subprocess.check_output(["xdotool","getactivewindow","getwindowname"],text=True)
            assert active.strip()=="Pencereler",active
            drive("key",key)
            assert overview.wait(timeout=4)==0
        print("Overview received focus and dismissed via Alt+F4 and Escape",flush=True)

        for mode in ("notes","center","island","search"):
            popup = Flyout(mode)
            popup.show_all()
            popup.present()
            if mode=="notes":
                intermediate("notes-open",lambda:.15<popup.slide<.75)
            pump(1)
            print("Glass panel",mode,popup.get_position(),popup.get_size(),flush=True)
            Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),0,0,1920,1080).savev(
                "/frames/x11-panel-"+mode+".png","png",[],[])
            assert popup.get_mapped() and popup.surface is not None
            if mode=="notes":
                remove = popup.inner.get_children()[1]
                assert remove.get_sensitive()
                remove.clicked()
                pump(.7)
                assert history()==[] and not remove.get_sensitive()
                print("Dunst notification history and clear action passed")
            if mode=="search":
                popup.inner.get_children()[0].set_text("tak")
                pump(.8)
                assert popup.actions
            popup.dismiss()
            if mode=="notes":
                intermediate("notes-close",lambda:.2<popup.slide<.85)
                pump(.45)
                assert not popup.live
                print("Notification slide in and out passed",flush=True)
        prefs = App("settings")
        prefs.show_all()
        def expanding():
            anim = prefs.genie
            return anim and anim.reverse and anim.get_mapped() and .24<anim.progress<.65
        intermediate("open",expanding)
        pump(.85)
        assert prefs.genie is None and prefs.get_mapped()
        prefs.search.set_text("dock buyutme")
        pump(.35)
        prefs.search.emit("activate")
        pump(.7)
        assert prefs.heading.get_text()=="Masaüstü ve Dock"
        pump(.5)
        Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),0,0,1920,1080).savev(
            "/frames/x11-clisse-settings.png","png",[],[])
        assert all(w in prefs.panels.images for w in (prefs.side,prefs.main,prefs.get_titlebar()))
        # Frozen geometry and repeated repaints reuse the same background.
        surfaces = dict(prefs.panels.images)
        for _ in range(8):
            prefs.queue_draw()
            pump(.025)
        assert all(prefs.panels.images[w] is surface for w,surface in surfaces.items())
        print("Clisse header, sidebar and content cached across repaints",flush=True)
        print("Flyouts, local search and Dock preferences mapped",flush=True)
        prefs.maximize()
        pump(1.2)
        import content
        assert len(content.PAGES)>=25
        for name,_ in content.PAGES:
            prefs.request(name)
            assert prefs.heading.get_text()==name and prefs.pages[name].get_style_context().has_class("chosen"),name
            if name in ("Genel","Denetim Merkezi","Masaüstü ve Dock","Hesabım"):
                pump(.48)
                fn = {"Genel":"general","Denetim Merkezi":"modules","Masaüstü ve Dock":"dock","Hesabım":"account"}[name]
                Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),0,0,1920,1080).savev(
                    "/frames/x11-settings-"+fn+".png","png",[],[])
        print("Settings categories passed",len(content.PAGES),flush=True)
        prefs.request("Masaüstü ve Dock")
        pump(.6)
        def find_light(widget):
            if widget.get_name()=="light-minimize":
                return widget
            if isinstance(widget,Gtk.Container):
                for child in widget.get_children():
                    result = find_light(child)
                    if result is not None:
                        return result
        light = find_light(prefs.get_titlebar())
        assert light and light.get_mapped()
        assert hasattr(light,"_contact")
        _,x,y = prefs.get_window().get_origin()
        dx,dy = light.translate_coordinates(prefs,light.get_allocated_width()//2,light.get_allocated_height()//2)
        subprocess.Popen(["xdotool","mousemove",str(x+dx),str(y+dy),"sleep","0.2","click","1"])
        deadline = time.monotonic()+4
        shot = None
        while time.monotonic()<deadline:
            Gtk.main_iteration_do(False)
            anim = getattr(prefs,"genie",None)
            if anim and anim.get_mapped() and .28<=anim.progress<.72:
                pump(.04)
                shot = Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),0,0,1920,1080)
                print("Genie capture",anim.progress,anim.count,flush=True)
                break
            time.sleep(.001)
        assert shot is not None,"No intermediate frame after yellow button press"
        shot.savev("/frames/x11-genie.png","png",[],[])
        pump(1)
        assert prefs.get_window().get_state() & Gdk.WindowState.ICONIFIED
        print("Yellow button, intermediate Genie frame and iconification passed",flush=True)
        prefs.deiconify()
        prefs.present()
        intermediate("restore",expanding)
        pump(.85)
        assert prefs.genie is None and not prefs.get_window().get_state() & Gdk.WindowState.ICONIFIED
        assert prefs.heading.get_text()=="Masaüstü ve Dock"
        print("Dock open and reverse Genie restore retained settings state",flush=True)
        prefs.hide()
        import windows
        from unittest.mock import patch
        from suite import CATALOG
        def until(condition):
            deadline = time.monotonic()+4
            while not condition() and time.monotonic()<deadline:
                pump(.02)
            assert condition(),(mode,events)
        animate = windows.animate
        def record(window,reverse):
            started = animate(window,reverse)
            if started and window is client:
                events.append(reverse)
            return started
        with patch.object(windows,"animate",record):
            for mode in CATALOG:
                events = []
                client = App(mode)
                client.show_all()
                until(lambda:events and client.genie is None)
                if mode in ("contacts","store","capture","sentez"):
                    pump(.25)
                    Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(),0,0,1920,1080).savev(
                        "/frames/x11-suite-"+mode+".png","png",[],[])
                windows.shrink(client)
                until(lambda:client.genie is None and client.get_window().get_state() & Gdk.WindowState.ICONIFIED)
                client.deiconify()
                client.present()
                until(lambda:len(events)>=3 and client.genie is None)
                assert events==[True,False,True] and client.get_mapped(),(mode,events)
                client.hide()
                print("Guest Genie open, minimize, restore passed",mode,flush=True)
    finally:
        for p in reversed(processes):
            p.terminate()
            p.wait(timeout=4)
