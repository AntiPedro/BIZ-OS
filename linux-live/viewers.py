"""Guest process adapters and bounded image decoding for the live desktop."""
from concurrent.futures import ThreadPoolExecutor
from functools import lru_cache
from pathlib import Path
from gi.repository import GdkPixbuf, GLib, Gtk
import gi
import subprocess

pool = ThreadPoolExecutor(max_workers=2)


@lru_cache(maxsize=64)
def thumbnail(path, size, mtime):
    if path.parent==Path("/usr/share/biz") and path.name in ("strait.png","baker-beach.jpg") and size<=420:
        path = path.parent/"previews"/(path.name+".png")
    return GdkPixbuf.Pixbuf.new_from_file_at_scale(str(path), size, size, True)


def decode(app, widget, path, size, height=None):
    def work():
        try:
            if height is not None:
                # Large previews must not evict icons or retain full-size photos.
                return GdkPixbuf.Pixbuf.new_from_file_at_scale(str(path),size,height,True)
            return thumbnail(path,size,path.stat().st_mtime_ns)
        except (GLib.Error,OSError):
            return None
    job = pool.submit(work)
    app.jobs.add(job)
    def finish():
        if job in app.jobs:
            app.jobs.discard(job)
            if not job.cancelled() and job.result():
                widget.set_from_pixbuf(job.result())
            elif not job.cancelled():
                widget.set_from_icon_name("image-missing",Gtk.IconSize.DIALOG)
        return False
    job.add_done_callback(lambda _:GLib.idle_add(finish))


def cancel(app):
    for job in app.jobs:
        job.cancel()
    app.jobs.clear()


def terminal(app, colors):
    gi.require_version("Vte","2.91")
    from gi.repository import Vte, Gdk
    term = Vte.Terminal()
    def color(n):
        c = Gdk.RGBA()
        c.parse(f"#{n:06x}")
        return c
    term.set_colors(color(colors[1]),color(colors[0]),[])
    term.set_scrollback_lines(8000)
    app.add(term)
    term.connect("child-exited",lambda *_:app.destroy())
    def start(*_):
        if getattr(app,"started",False):
            return
        app.started = True
        term.grab_focus()
        args = (Vte.PtyFlags.DEFAULT,str(Path.home()),["/bin/bash","-i"],
                None,GLib.SpawnFlags.DEFAULT,None,None)
        try:
            term.spawn_sync(*args)
        except TypeError:
            term.spawn_sync(*args,None)
    app.connect("map",start)
    def shortcuts(_,event):
        if event.state & Gdk.ModifierType.CONTROL_MASK and event.state & Gdk.ModifierType.SHIFT_MASK:
            if event.keyval==Gdk.KEY_C:
                term.copy_clipboard_format(Vte.Format.TEXT)
                return True
            if event.keyval==Gdk.KEY_V:
                term.paste_clipboard()
                return True
        return False
    term.connect("key-press-event",shortcuts)


def player(app,button):
    from gi.repository import GdkX11
    area = Gtk.DrawingArea()
    app.main.pack_start(area,True,True,0)
    current = None
    def stop(*_):
        nonlocal current
        if current and current.poll() is None:
            current.terminate()
        current = None
    def play(path):
        nonlocal current
        stop()
        app.status.set_text(Path(path).name)
        current = subprocess.Popen(["mpv","--no-config","--no-ytdl","--force-window=yes",
            "--vo=x11","--wid="+str(area.get_window().get_xid()),"--",path])
    def choose():
        dialog = Gtk.FileChooserDialog(title="Medya aç",transient_for=app,action=Gtk.FileChooserAction.OPEN)
        dialog.add_buttons("Vazgeç",Gtk.ResponseType.CANCEL,"Oynat",Gtk.ResponseType.OK)
        if dialog.run()==Gtk.ResponseType.OK:
            path = dialog.get_filename()
            button(app.side,Path(path).name[:16],lambda:play(path))
            app.side.show_all()
            play(path)
        dialog.destroy()
    button(app.tools,"Dosya aç",choose)
    button(app.tools,"Durdur",stop)
    app.status.set_text("Yerel müzik veya video dosyası seçin.")
    app.connect("destroy",stop)
