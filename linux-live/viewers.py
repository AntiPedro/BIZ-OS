"""Guest process adapters and bounded image decoding for the live desktop."""
from concurrent.futures import ThreadPoolExecutor
from functools import lru_cache
from pathlib import Path
from gi.repository import GdkPixbuf, GLib, Gtk
import gi
import subprocess

pool = ThreadPoolExecutor(max_workers=2)


@lru_cache(maxsize=12)
def folder_icon(name):
    return GdkPixbuf.Pixbuf.new_from_file_at_scale("/usr/share/biz/tahoe/"+name+".png",68,68,True)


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
    from gi.repository import Gdk
    pages = Gtk.Notebook(scrollable=True,show_border=False)
    app.add(pages)
    def current():
        return pages.get_nth_page(pages.get_current_page())
    def show():
        pages.set_show_tabs(pages.get_n_pages()>1)
        if current():
            current().grab_focus()
    def close(term):
        n = pages.page_num(term)
        if n>=0:
            pages.remove_page(n)
        if not pages.get_n_pages():
            app.destroy()
        else:
            show()
    def new():
        term = make_term(colors,new,close)
        pages.append_page(term,Gtk.Label(label="Terminal "+str(pages.get_n_pages()+1)))
        term.show()
        pages.set_current_page(-1)
        show()
    def shortcut(_,event):
        if event.state & Gdk.ModifierType.CONTROL_MASK and event.state & Gdk.ModifierType.SHIFT_MASK:
            if event.keyval==Gdk.KEY_T:
                new()
                return True
            if event.keyval==Gdk.KEY_W:
                close(current())
                return True
        return False
    app.connect("key-press-event",shortcut)
    new()


def make_term(colors,new,close):
    gi.require_version("Vte","2.91")
    from gi.repository import Vte, Gdk
    term = Vte.Terminal()
    def color(n):
        c = Gdk.RGBA()
        c.parse(f"#{n:06x}")
        return c
    term.set_colors(color(colors[1]),color(colors[0]),[])
    term.set_scrollback_lines(8000)
    term.connect("child-exited",lambda *_:close(term))
    def start(*_):
        if getattr(term,"started",False):
            return
        term.started = True
        term.grab_focus()
        args = (Vte.PtyFlags.DEFAULT,str(Path.home()),["/bin/bash","-i"],
                None,GLib.SpawnFlags.DEFAULT,None,None)
        try:
            term.spawn_sync(*args)
        except TypeError:
            term.spawn_sync(*args,None)
    term.connect("map",start)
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
    def context(_,e):
        if e.button!=3:
            return False
        import menus
        def palette(fg,bg):
            term.set_colors(color(fg),color(bg),[])
        return menus.popup(term,e,[("Yeni Sekme",new,"Ctrl+Shift+T"),None,
            ("Kopyala",(lambda:term.copy_clipboard_format(Vte.Format.TEXT)) if term.get_has_selection() else None,"Ctrl+Shift+C"),
            ("Yapıştır",term.paste_clipboard,"Ctrl+Shift+V"),("Tümünü Seç",term.select_all),
            ("Tema",[("Gece",lambda:palette(0xededf0,0x15151b)),("Açık",lambda:palette(0x202027,0xf7f7fa)),
                     ("Varsayılan",lambda:palette(colors[1],colors[0]))]),
            ("Yazıyı Büyüt",lambda:term.set_font_scale(min(3,term.get_font_scale()+.1))),
            ("Yazıyı Küçült",lambda:term.set_font_scale(max(.6,term.get_font_scale()-.1))),
            None,("Sekmeyi Kapat",lambda:close(term),"Ctrl+Shift+W")])
    term.connect("button-press-event",context)
    return term


def media_socket():
    return Path(GLib.get_user_runtime_dir())/"biz-mpv.sock"


def playback(action=None,details=False):
    """Commands for the embedded, local mpv session only."""
    import json, socket
    commands = {"back":["seek",-10],"play":["cycle","pause"],"next":["seek",10]}
    with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as sock:
        sock.settimeout(.35)
        sock.connect(str(media_socket()))
        with sock.makefile("rb") as stream:
            def request(cmd):
                sock.sendall(json.dumps({"command":cmd}).encode()+b"\n")
                for _ in range(12):
                    reply = json.loads(stream.readline(65536))
                    if "error" in reply:
                        return reply.get("data")
            if action:
                request(commands[action])
            keys = ("media-title","pause","percent-pos")
            if details:
                keys += ("time-pos","duration")
            return [request(["get_property",key]) for key in keys]


def player(app,button):
    from gi.repository import GdkX11
    from content import query
    import operations as ops
    area = Gtk.DrawingArea()
    app.main.pack_start(area,True,True,0)
    bar = Gtk.ProgressBar(show_text=True)
    app.main.add(bar)
    current = None
    pending = None
    reading = False
    closed = False
    def stop(*_):
        nonlocal pending
        pending = None
        if current and current.poll() is None:
            current.terminate()
        bar.set_fraction(0)
        bar.set_text("")
        app.status.set_text("Durduruldu")
    def play(path):
        nonlocal pending
        path = Path(path)
        if not ops.accessible(path) or not path.is_file():
            app.status.set_text("Oturumun ev dizininden bir dosya seçin.")
            return
        stop()
        pending = path
        app.status.set_text(path.name[:64])
        tick()

    def update(action=None):
        nonlocal reading
        if not current or (reading and not action):
            return
        proc = current
        reading = True
        def done(job):
            nonlocal reading
            reading = False
            if closed or current is not proc or job.exception():
                return False
            _,paused,progress,pos,length = job.result()
            pause.set_label("Oynat" if paused else "Duraklat")
            bar.set_fraction(min(1,max(0,(progress or 0)/100)))
            fmt = 20 if query(18,str(proc.args[-1]))=="music" else 19
            bar.set_text(query(fmt,str(pos or 0))+"    /    "+query(fmt,str(length or 0)))
            return False
        pool.submit(playback,action,True).add_done_callback(lambda j:GLib.idle_add(done,j))

    def tick():
        nonlocal current,pending
        if current and current.poll() is not None:
            if current.returncode and current.returncode>0 and not pending:
                app.status.set_text("Medya açılamadı.")
            current = None
        # Let the previous process release its IPC socket before reusing it.
        if pending and not current and area.get_realized():
            current = subprocess.Popen(["mpv","--no-config","--no-ytdl","--force-window=yes",
                "--input-ipc-server="+str(media_socket()),"--vo=x11","--wid="+str(area.get_window().get_xid()),"--",str(pending)])
            pending = None
        if current and not pending:
            update()
        return True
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
    button(app.tools,"−10 sn",lambda:update("back"))
    pause = button(app.tools,"Oynat",lambda:update("play"))
    button(app.tools,"+10 sn",lambda:update("next"))
    button(app.tools,"Durdur",stop)
    app.open_path = play
    app.status.set_text("Yerel müzik veya video dosyası seçin.")
    source = GLib.timeout_add(650,tick)
    def finish(*_):
        nonlocal closed
        closed = True
        GLib.source_remove(source)
        stop()
    app.connect("destroy",finish)
