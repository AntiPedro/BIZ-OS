"""Live home file operations. No shell expansion or automatic replacement."""
import json
import os
import shutil
import tempfile
import zipfile
from pathlib import Path
from gi.repository import Gdk,Gio,GLib,Gtk
import documents as docs
from viewers import pool

STATE = docs.HOME/".local/share/biz"
COLORS = {"Mavi":"#459ae8","Yeşil":"#409f78","Sarı":"#dfaa30","Mor":"#9759c8","Kırmızı":"#dc5955"}
LIMIT = 256*1024*1024


def load(name):
    try:
        data = json.loads((STATE/name).read_text())
        return data if isinstance(data,dict) else {}
    except (OSError,ValueError):
        return {}


def save(name,values):
    STATE.mkdir(parents=True,exist_ok=True)
    with tempfile.NamedTemporaryFile("w",dir=STATE,delete=False) as f:
        json.dump(values,f)
    os.replace(f.name,STATE/name)


def tag(p,color,refresh):
    entries = load("tags")
    if color:
        entries[str(p)] = color
    else:
        entries.pop(str(p),None)
    save("tags",entries)
    refresh()


def icon(p,tags):
    name = tags.get(str(p))
    if name in COLORS:
        return "folder-"+{"Mavi":"blue","Yeşil":"green","Sarı":"yellow","Mor":"violet","Kırmızı":"red"}[name]
    return "folder"


def accessible(p):
    return (p.is_absolute() and p.resolve()!=docs.HOME and p.resolve().is_relative_to(docs.HOME)
            and not p.is_symlink() and (p.is_file() or p.is_dir()))


def unique(p):
    if not os.path.lexists(p):
        return p
    for n in range(1,10000):
        candidate = p.with_name(f"{p.stem} ({n}){p.suffix}")
        if not os.path.lexists(candidate):
            return candidate
    raise ValueError("Boş ad bulunamadı")


def transfer(items,folder,move=False):
    if not docs.editable(folder) or not items or not all(map(accessible,items)):
        raise ValueError("Canlı ev klasöründen dosya veya klasör seçin.")
    for p in items:
        if folder.resolve().is_relative_to(p.resolve()):
            raise ValueError("Klasör kendi içine taşınamaz.")
        if move and any(q.resolve().is_relative_to(p.resolve()) for q in (STATE,docs.HOME/".config",docs.desktop_dir())):
            raise ValueError("Oturumun kullandığı klasör taşınamaz.")
    for p in items:
        if move and folder.samefile(p.parent):
            continue
        dst = unique(folder/p.name)
        if move:
            source = Gio.File.new_for_path(str(p))
            source.move(Gio.File.new_for_path(str(dst)),Gio.FileCopyFlags.NO_FALLBACK_FOR_MOVE)
        elif p.is_dir():
            shutil.copytree(p,dst,symlinks=True)
        else:
            with p.open("rb") as src, dst.open("xb") as dest:
                shutil.copyfileobj(src,dest)


def work(owner,refresh,func):
    def done(job):
        try:
            job.result()
        except Exception as exc:
            docs.notice(owner,"İşlem tamamlanamadı",str(exc))
        refresh()
        return False
    pool.submit(func).add_done_callback(lambda j:GLib.idle_add(done,j))


def copy(items,move=False):
    # Bind the cut flag to our clipboard contents. Foreign text never requests a move.
    text = "\n".join(p.as_uri() for p in items)
    save("clipboard",dict(text=text,items=[str(p) for p in items],move=move))
    Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).set_text(text,-1)


def paste(owner,folder,refresh):
    def received(_,text,data):
        clip = load("clipboard")
        if not text or text!=clip.get("text"):
            docs.notice(owner,"Yapıştır","Önce Dosyalar veya Masaüstü üzerinden bir öğe kopyalayın.")
            return
        items = [Path(p) for p in clip["items"]]
        def complete():
            transfer(items,folder,clip["move"])
            if clip["move"] and load("clipboard")==clip:
                save("clipboard",{})
        work(owner,refresh,complete)
    Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).request_text(received,None)


def compress(items,destination=None):
    if not items or not all(map(accessible,items)):
        raise ValueError("Geçersiz seçim")
    base = items[0].parent
    if destination is None:
        destination = base/((items[0].name if len(items)==1 else "Arşiv")+".zip")
    if not docs.editable(destination.parent) or any(destination.parent.resolve().is_relative_to(p.resolve()) for p in items):
        raise ValueError("Yedek hedefi kaynak klasörün dışında olmalı.")
    dest = unique(destination)
    with tempfile.TemporaryDirectory(dir=dest.parent) as stage:
        tmp = Path(stage)/"archive.zip"
        with zipfile.ZipFile(tmp,"x",zipfile.ZIP_DEFLATED) as z:
            count = total = 0
            for p in items:
                if p.parent!=base:
                    raise ValueError("Öğeler aynı klasörde olmalı")
                def add(q):
                    nonlocal count,total
                    if not accessible(q):
                        raise ValueError("Bağlantılar arşivlenemez")
                    count += 1
                    total += q.stat().st_size if q.is_file() else 0
                    if count>4096 or total>LIMIT or len(q.relative_to(base).parts)>48:
                        raise ValueError("Canlı oturum sınırı 256 MiB, 4096 öğe ve 48 klasör düzeyi")
                    z.write(q,str(q.relative_to(base)))
                add(p)
                if p.is_dir():
                    for child in p.rglob("*"):
                        add(child)
        os.link(tmp,dest)
    return dest


def extract(path):
    if not accessible(path):
        raise ValueError("Geçersiz arşiv")
    with zipfile.ZipFile(path) as z:
        if len(z.infolist())>4096 or sum(i.file_size for i in z.infolist())>LIMIT:
            raise ValueError("Canlı oturum sınırı 256 MiB ve 4096 öğe")
        for item in z.infolist():
            parts = Path(item.filename)
            if parts.is_absolute() or ".." in parts.parts or not parts.parts or len(parts.parts)>48:
                raise ValueError("Güvenli olmayan arşiv yolu")
        dst = unique(path.with_suffix(""))
        dst.mkdir()
        for item in z.infolist():
            target = dst/item.filename
            if item.is_dir():
                target.mkdir(parents=True,exist_ok=True)
            else:
                target.parent.mkdir(parents=True,exist_ok=True)
                with z.open(item) as src,target.open("xb") as out:
                    shutil.copyfileobj(src,out)
    return dst


def info(owner,p):
    stat = p.lstat()
    desc = "Klasör" if p.is_dir() else GLib.format_size(stat.st_size)
    docs.notice(owner,p.name,f"{desc}\n{p}\n"+
                GLib.DateTime.new_from_unix_local(int(stat.st_mtime)).format("%d %B %Y  %H:%M"))


def open_with(owner,p):
    file = Gio.File.new_for_path(str(p))
    chooser = Gtk.AppChooserDialog.new(owner,Gtk.DialogFlags.MODAL,file)
    from glass import dialog_surface
    dialog_surface(chooser)
    try:
        if chooser.run()==Gtk.ResponseType.OK:
            chooser.get_app_info().launch([file],None)
    finally:
        chooser.destroy()


def menu(owner,folder,items,refresh):
    import subprocess
    def terminal(p):
        subprocess.Popen(["xfce4-terminal","--working-directory="+str(p)])
    if not items:
        result = [("Bilgi Ver",lambda:docs.guard(owner,lambda:info(owner,folder)),"Ctrl+I"),
                  ("Burada Terminal Aç",lambda:terminal(folder))]
        if docs.editable(folder):
            action = (lambda:paste(owner,folder,refresh)) if load("clipboard") else None
            result.insert(0,("Yapıştır",action,"Ctrl+V","edit-paste-symbolic"))
        return result
    p = items[0]
    rows = []
    if len(items)==1:
        if p.is_dir():
            rows.append(("Klasörde Terminal Aç",lambda:terminal(p)))
        elif p.is_file():
            rows.append(("Birlikte Aç…",lambda:docs.guard(owner,lambda:open_with(owner,p))))
    if not docs.editable(folder) or not all(map(accessible,items)):
        return rows
    if len(items)==1:
        import pins
        rows.append(("Dock’a Ekle",lambda:docs.guard(owner,lambda:pins.pin_path(p))))
        rows.append(("Klasör Rengi" if p.is_dir() else "Etiket",
            [(name,lambda c=name:tag(p,c,refresh)) for name in COLORS]+[None,("Kaldır",lambda:tag(p,None,refresh))]))
        if p.is_file() and p.suffix.lower()==".zip":
            rows.append(("Buraya Çıkart",lambda:work(owner,refresh,lambda:extract(p))))
    return rows+[None,("Kopyala",lambda:copy(items),"Ctrl+C","edit-copy-symbolic"),
            ("Kes",lambda:copy(items,True),"Ctrl+X","edit-cut-symbolic"),
            ("ZIP Olarak Sıkıştır",lambda:work(owner,refresh,lambda:compress(items)))]


def shortcut(owner,event,folder,items,refresh):
    if not event.state & Gdk.ModifierType.CONTROL_MASK:
        return False
    key = Gdk.keyval_name(event.keyval).lower()
    if key=="v":
        paste(owner,folder,refresh)
    elif key in ("x","c") and items and all(map(accessible,items)):
        copy(items,key=="x")
    elif key=="i":
        docs.guard(owner,lambda:info(owner,items[0] if items else folder))
    else:
        return False
    return True
