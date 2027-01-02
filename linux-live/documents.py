"""Shared, non-overwriting file actions in the live user's home."""
from pathlib import Path
import subprocess
from gi.repository import Gtk, Gio, GLib, Gdk

ROOT = Path("/usr/share/biz")
HOME = Path.home()
TEXT = (".txt",".md",".ini",".log",".py",".css",".json",".rs",".csv")


def desktop_dir():
    folder = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_DESKTOP)
    path = Path(folder) if folder else HOME/"Masaüstü"
    if path==HOME or not path.resolve().is_relative_to(HOME):
        path = HOME/"Masaüstü"
    path.mkdir(exist_ok=True)
    return path


def launch(mode,path=None):
    args = ["python3",str(ROOT/"apps.py"),mode]
    if path is not None:
        args.append(str(path))
    subprocess.Popen(args)


def open_item(path):
    from content import query
    from operations import accessible
    kind = query(18,path.name)
    mode = {".vcf":"contacts",".zip":"archive",".mp4":"media",".webm":"media",
            ".mkv":"media",".mov":"media",".avi":"media"}.get(path.suffix.lower())
    if kind in ("music","preview"):
        mode = "media" if kind=="music" else "preview"
    if path.is_dir():
        launch("files",path)
    elif mode and accessible(path):
        launch(mode,path)
    elif path.suffix.lower() in TEXT:
        launch("editor",path)
    else:
        Gio.AppInfo.launch_default_for_uri(path.as_uri(),None)


def prompt(owner,title,value):
    win = Gtk.Dialog(title=title,transient_for=owner,modal=True)
    win.add_buttons("Vazgeç",Gtk.ResponseType.CANCEL,"Tamam",Gtk.ResponseType.OK)
    win.set_default_response(Gtk.ResponseType.OK)
    win.get_style_context().add_class("gate")
    entry = Gtk.Entry(text=value,activates_default=True,width_chars=34)
    area = win.get_content_area()
    area.set_border_width(18)
    area.add(entry)
    from glass import dialog_surface
    dialog_surface(win)
    win.show_all()
    entry.grab_focus()
    entry.select_region(0,len(Path(value).stem))
    answer = entry.get_text().strip() if win.run()==Gtk.ResponseType.OK else ""
    win.destroy()
    if "/" in answer or answer.startswith("."):
        raise ValueError("Ad noktayla başlayamaz ve / içeremez.")
    return answer


def notice(owner,title,text):
    dialog = Gtk.MessageDialog(transient_for=owner,modal=True,text=title,buttons=Gtk.ButtonsType.CLOSE)
    dialog.format_secondary_text(text)
    from glass import dialog_surface
    dialog_surface(dialog)
    dialog.run()
    dialog.destroy()


def guard(owner,op):
    try:
        return op()
    except (OSError,GLib.Error,ValueError) as exc:
        notice(owner,"İşlem yapılamadı",str(exc))


def editable(folder):
    return folder.resolve().is_relative_to(HOME) and folder.is_dir()


def change(owner,folder,refresh,action,items=(),suffix=".txt"):
    def perform():
        if not editable(folder) or any(p.parent!=folder for p in items):
            raise ValueError("Yalnızca canlı oturumun ev klasöründe değişiklik yapılabilir.")
        if action in ("trash","rename") and any(not p.is_symlink() and
                any(folder.resolve().is_relative_to(p.resolve()) for folder in
                    (desktop_dir(), HOME/".config", HOME/".local/share/biz")) for p in items):
            raise ValueError("Oturumun kullandığı klasör değiştirilemez.")
        if action=="trash":
            for p in items:
                Gio.File.new_for_path(str(p)).trash(None)
        elif action=="duplicate":
            p, = items
            if not p.is_file() or p.is_symlink():
                raise ValueError("Bu öğe çoğaltılamıyor.")
            target = p.with_name(p.stem+" kopyası"+p.suffix)
            src = Gio.File.new_for_path(str(p))
            from viewers import pool
            def done(job):
                guard(owner,job.result)
                refresh()
            job = pool.submit(src.copy,Gio.File.new_for_path(str(target)),Gio.FileCopyFlags.NONE)
            job.add_done_callback(lambda j:GLib.idle_add(done,j))
            return
        else:
            title = {"folder":"Yeni klasör","file":"Yeni dosya","rename":"Yeniden adlandır"}[action]
            old = items[0].name if items else ("Adsız klasör" if action=="folder" else "Adsız"+suffix)
            name = prompt(owner,title,old)
            if not name or (action=="rename" and name==old):
                return
            target = folder/name
            if action=="folder":
                target.mkdir()
            elif action=="file":
                target.touch(exist_ok=False)
            else:
                Gio.File.new_for_path(str(items[0])).set_display_name(name,None)
        refresh()
    guard(owner,perform)


def actions(owner,folder,items,refresh,opener):
    from operations import menu
    more = menu(owner,folder,items,refresh)
    def edit(action):
        return lambda:change(owner,folder,refresh,action,items)
    if not items:
        choices = []
        if editable(folder):
            choices += [("Yeni Klasör…",edit("folder"),"Ctrl+Shift+N","folder-new-symbolic"),
                        ("Yeni Metin Belgesi…",edit("file"),"","document-new-symbolic"),None]
        return choices+more+[None,("Yenile",refresh,"F5","view-refresh-symbolic")]
    item = items[0]
    def info():
        stat = item.lstat()
        desc = "Klasör" if item.is_dir() else GLib.format_size(stat.st_size)
        notice(owner,item.name,f"{desc}\n{item.parent}\n"+
               GLib.DateTime.new_from_unix_local(int(stat.st_mtime)).format("%d %B %Y  %H:%M"))
    def copy_path():
        Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).set_text("\n".join(map(str,items)),-1)
    rows = [("Aç",lambda:guard(owner,lambda:opener(item)),"Enter","document-open-symbolic")] if len(items)==1 else []
    if len(items)==1:
        rows += [("Bilgi Ver",lambda:guard(owner,info),"","dialog-information-symbolic")]
    rows += more+[("Yolu Kopyala",copy_path,"","edit-copy-symbolic")]
    if editable(folder):
        if len(items)==1:
            rows += [None,("Yeniden Adlandır…",edit("rename"),"F2","document-edit-symbolic")]
            if item.is_file() and not item.is_symlink():
                rows.append(("Çoğalt",edit("duplicate"),"","edit-copy-symbolic"))
        rows += [None,("Çöp Sepetine Taşı",edit("trash"),"Del","user-trash-symbolic")]
    return rows
