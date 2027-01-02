"""Golden Gate calendar and process views for a live Linux session."""
import calendar
import os
import subprocess
from collections import deque
from datetime import date, datetime, timedelta
from pathlib import Path
from gi.repository import Gtk, GLib
from glass import lib
import menus
import operations as ops
import documents as docs


REPEAT = ("Bir kez","Her gün","Hafta içi","Her hafta","Her ay","Her yıl")


def advance(item,now):
    # lembretes::advance keeps the original day across short months.
    from content import query
    due = datetime.fromisoformat(item["when"])
    anchor = item["day"]
    mode = item["repeat"]
    if mode not in range(1,6):
        return None
    while True:
        if mode in (4,5):
            if mode==4:
                next_day = date.fromisoformat(query(8,f"{due.year}-{due.month}-{anchor}"))
            else:
                year = due.year+1
                next_day = date(year,due.month,min(anchor,calendar.monthrange(year,due.month)[1]))
            due = datetime.combine(next_day,due.time())
        else:
            due += timedelta(days=7 if mode==3 else 1)
            while mode==2 and due.weekday()>4:
                due += timedelta(days=1)
        if due>=now:
            return dict(item,when=due.isoformat(timespec="minutes"))


def schedule(app):
    from glass import dialog_surface
    if app.current is None:
        return
    key = app.current.path.name
    values = ops.load("schedule")
    item = values.get(key,{})
    due = datetime.fromisoformat(item["when"]) if item else datetime.now()+timedelta(minutes=5)
    dialog = Gtk.Dialog(title="Tarih ve Saat",transient_for=app,modal=True)
    dialog.add_buttons("Vazgeç",Gtk.ResponseType.CANCEL,"Zamanı kaldır",Gtk.ResponseType.REJECT,
                       "Kaydet",Gtk.ResponseType.OK)
    box = dialog.get_content_area()
    box.set_border_width(12)
    box.set_spacing(8)
    day = Gtk.Calendar()
    day.select_month(due.month-1,due.year)
    day.select_day(due.day)
    box.add(day)
    row = Gtk.Box(spacing=8)
    hour = Gtk.SpinButton.new_with_range(0,23,1)
    minute = Gtk.SpinButton.new_with_range(0,59,1)
    hour.set_value(due.hour)
    minute.set_value(due.minute)
    repeat = Gtk.ComboBoxText()
    for name in REPEAT:
        repeat.append_text(name)
    repeat.set_active(item.get("repeat",0))
    for control in (hour,Gtk.Label(label=":"),minute,repeat):
        row.add(control)
    box.add(row)
    dialog_surface(dialog)
    dialog.show_all()
    try:
        result = dialog.run()
        if result==Gtk.ResponseType.OK:
            y,m,d = day.get_date()
            when = datetime(y,m+1,d,hour.get_value_as_int(),minute.get_value_as_int())
            if not 1900<=y<=9998:
                raise ValueError("1900 ile 9998 arasında bir yıl seçin.")
            anchor = item["day"] if (when.date()==due.date() and item.get("repeat")==repeat.get_active()) else d
            values[key] = dict(when=when.isoformat(timespec="minutes"),repeat=repeat.get_active(),day=anchor)
        elif result==Gtk.ResponseType.REJECT:
            values.pop(key,None)
        else:
            return
        ops.save("schedule",values)
        if app.current and app.current.path.name==key:
            app.summary(app.current,app.current.content)
            app.select(app.current)
    finally:
        dialog.destroy()


def scheduled(path):
    item = ops.load("schedule").get(path.name)
    if item:
        return datetime.fromisoformat(item["when"]).strftime("%d.%m.%Y  %H:%M")+"   ·   "+REPEAT[item["repeat"]]
    return ""


def alerts(now,seen):
    active = set()
    for key,item in ops.load("schedule").items():
        if not key.endswith(".txt") or not key[:-4].isdigit():
            continue
        path = ops.STATE/"reminders"/key
        try:
            due = datetime.fromisoformat(item["when"])
            if due>now or not ops.accessible(path):
                continue
            with path.open() as f:
                title = f.readline(200).strip()
            if not title or title.startswith("✓ "):
                continue
            token = (key,due)
            active.add(token)
            if token not in seen:
                yield title
        except (OSError,ValueError,KeyError,TypeError):
            continue
    seen.clear()
    seen.update(active)


def deliver_reminders(seen):
    import subprocess
    for title in alerts(datetime.now(),seen):
        subprocess.Popen(["notify-send","--app-name=Bız OS","--","Hatırlatıcılar",GLib.markup_escape_text(title)])
    return True


def agenda(app, data, button, label, clear, scroll):
    folder = data/"agenda"
    folder.mkdir(exist_ok=True)
    app.date = date.today()
    app.side.set_size_request(220,-1)
    selected = label("")
    app.side.add(selected)
    entry = Gtk.Entry(placeholder_text="Etkinlik ekle")
    app.side.add(entry)
    events = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5)
    scroll(app.side,events)
    month = Gtk.Box(spacing=6)
    heading = label("")
    heading.get_style_context().add_class("month")
    month.pack_start(heading,True,True,8)
    app.main.add(month)
    grid = Gtk.Grid(column_homogeneous=True,row_homogeneous=False,column_spacing=1,row_spacing=1)
    app.main.pack_start(grid,True,True,0)

    def path(day):
        return folder/(day.isoformat()+".txt")

    def save(lines):
        dest = path(app.date)
        tmp = dest.with_suffix(".tmp")
        try:
            tmp.write_text("\n".join(lines))
            tmp.replace(dest)
        except OSError as e:
            app.status.set_text(str(e))
            return
        entry.set_text("")
        show(app.date)

    def lines():
        p = path(app.date)
        return p.read_text().splitlines() if p.exists() else []

    def show(day):
        app.date = day
        heading.set_markup("<b>"+day.strftime("%B")+"</b> "+day.strftime("%Y"))
        selected.set_text(day.strftime("%d %B · %A"))
        clear(grid)
        clear(events)
        items = lines()
        for i,text in enumerate(items):
            row = Gtk.Box()
            row.pack_start(label(text),True,True,0)
            button(row,"×",lambda j=i: save(items[:j]+items[j+1:]))
            events.add(row)
        app.status.set_text(f"{len(items)} etkinlik · Canlı oturum")
        for i,title in enumerate(("Pzt","Sal","Çar","Per","Cum","Cmt","Paz")):
            head = label(title)
            head.set_xalign(.94)
            head.set_size_request(-1,int(lib.metric(15,64)))
            grid.attach(head,i,0,1,1)
        for y,week in enumerate(calendar.Calendar().monthdatescalendar(day.year,day.month),1):
            for x,d in enumerate(week):
                p = path(d)
                cell = Gtk.Button()
                cell.set_vexpand(True)
                content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=5)
                number = Gtk.Label(label=str(d.day))
                number.set_halign(Gtk.Align.END)
                if d==date.today():
                    number.get_style_context().add_class("today")
                content.add(number)
                if p.exists() and p.stat().st_size:
                    note = Gtk.Label(label=p.read_text().splitlines()[0][:12],xalign=0)
                    note.get_style_context().add_class("event")
                    content.add(note)
                cell.add(content)
                cell.get_style_context().add_class("day")
                if d == day:
                    cell.get_style_context().add_class("chosen")
                elif d.month != day.month:
                    cell.set_opacity(.45)
                cell.connect("clicked",lambda _,v=d: show(v))
                def context(widget,event,v=d):
                    if event.button!=3:
                        return False
                    def create():
                        show(v)
                        entry.grab_focus()
                    return menus.popup(app,event,[("Etkinlik Ekle…",create),("Bugün",lambda:show(date.today()))])
                cell.connect("button-press-event",context)
                grid.attach(cell,x,y,1,1)
        events.show_all()
        grid.show_all()

    def move(delta):
        y,m = divmod(app.date.year*12+app.date.month-1+delta,12)
        if 1<y<9999:
            if delta==1:
                from content import query
                show(date.fromisoformat(query(8,app.date.isoformat())))
            else:
                show(date(y,m+1,min(app.date.day,calendar.monthrange(y,m+1)[1])))

    def add(*_):
        if entry.get_text().strip():
            save(lines()+[entry.get_text().strip()])

    entry.connect("activate",add)
    button(app.tools,"+",entry.grab_focus)
    button(month,"‹",lambda:move(-1))
    button(month,"Bugün",lambda:show(date.today()))
    button(month,"›",lambda:move(1))
    app.entry = entry
    show(app.date)


def processes(samples=None):
    page = os.sysconf("SC_PAGE_SIZE")
    hz = os.sysconf("SC_CLK_TCK")
    now = GLib.get_monotonic_time()
    fresh = {}
    for p in Path("/proc").iterdir():
        if not p.name.isdigit():
            continue
        try:
            line = (p/"stat").read_text(errors="replace")
            name,_,tail = line.rpartition(")")
            fields = tail.split()
            # /proc/PID/stat fields 14+15, 20, 22 and 24. Include start time
            # in the sample key so a recycled PID never inherits CPU history.
            key = (p.name,fields[19])
            ticks = int(fields[11])+int(fields[12])
            fresh[key] = (now,ticks)
            cpu = 0.
            if samples and key in samples:
                before,prev = samples[key]
                if now>before:
                    cpu = max(0,ticks-prev)*100_000_000/(hz*(now-before))
            yield (int(p.name),name.partition("(")[2],int(fields[21])*page/1048576,fields[0],
                   cpu,ticks/hz,int(fields[17]))
        except (OSError,ValueError,IndexError):
            continue
    if samples is not None:
        samples.clear()
        samples.update(fresh)


class Resources:
    """Guest-only aggregate counters. Never record process names or user input."""
    def __init__(self):
        self.last = None

    def sample(self):
        cpu = list(map(int,Path("/proc/stat").read_text().splitlines()[0].split()[1:9]))
        total,idle = sum(cpu),sum(cpu[3:5])
        percent = None
        if self.last and total>self.last[0]:
            percent = min(100,max(0,round(100*(1-(idle-self.last[1])/(total-self.last[0])))))
        self.last = total,idle
        mem = {k:int(v.split()[0]) for k,v in
               (s.split(":",1) for s in Path("/proc/meminfo").read_text().splitlines())}
        oom = next((int(line.split()[1]) for line in Path("/proc/vmstat").read_text().splitlines()
                    if line.startswith("oom_kill ")),None)
        return percent,mem["MemTotal"]//1024,mem["MemAvailable"]//1024,oom

    def report(self,data,low):
        try:
            fd = os.open("/dev/biz-performance",os.O_WRONLY|os.O_NONBLOCK)
        except OSError:
            return
        try:
            from health import persistent
            cpu,total,free,oom = data
            zram = next((int(s.split()[2])//1024 for s in Path("/proc/swaps").read_text().splitlines()
                         if s.split()[:1]==["/dev/zram0"]),0)
            line = f"zram_mib={zram} t={GLib.get_monotonic_time()//1000000} cpu_pct={cpu} ram_mib={total} available_mib={free} oom_kills={oom}\n"
            line = line.rstrip()+f" home_disk={int(persistent())} low_memory={int(low)}\n"
            if Path("/dev/biz-dock-test").exists():
                # Only the headless CI guest has this port. Never open a stream.
                if not getattr(self,"audio_ready",False):
                    from sound import read
                    try:
                        sinks,sink = read("sink")
                        sources,source = read("source")
                        self.audio_ready = sink in sinks and source in sources
                    except (OSError,ValueError,subprocess.SubprocessError):
                        self.audio_ready = False
                line = line.rstrip()+f" hda_duplex={int(self.audio_ready)}\n"
            os.write(fd,line.encode("ascii"))
        except OSError:
            pass
        finally:
            os.close(fd)


def monitor(app, button, label, scroll):
    from content import query
    store = Gtk.ListStore(int,str,float,str,float,float,int)
    samples = {}
    app.model = store
    search = Gtk.SearchEntry(placeholder_text="Süreç ara")
    app.tools.add(search)
    view = Gtk.TreeView(model=store)
    def context(widget,event):
        if event.button!=3:
            return False
        from gi.repository import Gdk
        hit = widget.get_path_at_pos(int(event.x),int(event.y))
        if not hit:
            return menus.popup(app,event,[("Yenile",sample)])
        widget.get_selection().select_path(hit[0])
        pid,name,mem,state,cpu,seconds,threads = store[hit[0]]
        def copy(text):
            Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).set_text(text,-1)
        return menus.popup(app,event,[("Süreç Adını Kopyala",lambda:copy(name)),
            ("PID Kopyala",lambda:copy(str(pid))),("Ayrıntıları Kopyala",
                lambda:copy(f"{pid} · {name} · {mem:.1f} MiB · {state} · %{cpu:.1f} CPU · {threads} iş parçacığı")),None,
            ("Bu Süreci Filtrele",lambda:search.set_text(str(pid)))])
    view.connect("button-press-event",context)
    for i,title in enumerate(("PID","Süreç","Bellek (MiB)","Durum","CPU %","CPU süresi","İş parçacığı")):
        renderer = Gtk.CellRendererText(height=24)
        col = Gtk.TreeViewColumn(title,renderer,text=i)
        if i==2:
            col.set_cell_data_func(renderer,lambda c,r,m,it,*_: r.set_property("text",f"{m[it][2]:.1f}"))
        if i==4:
            col.set_cell_data_func(renderer,lambda c,r,m,it,*_:r.set_property("text",query(23,str(m[it][4]))))
        if i==5:
            col.set_cell_data_func(renderer,lambda c,r,m,it,*_:r.set_property("text",query(24,str(round(m[it][5]*1e7)))))
        col.set_sort_column_id(i)
        col.set_expand(i==1)
        view.append_column(col)
    scroll(app.main,view)
    app.tools.set_size_request(-1,52)
    summary = label("")
    app.side.add(summary)
    graph = Gtk.DrawingArea()
    graph.set_size_request(140,115)
    app.side.add(graph)
    history = deque(maxlen=90)
    resources = Resources()
    def paint(_,cr):
        w,h = graph.get_allocated_width(),graph.get_allocated_height()
        cr.set_source_rgba(.2,.8,.65,.95)
        cr.set_line_width(2)
        for i,v in enumerate(history):
            cr.line_to(w*(90-len(history)+i)/89,h*(1-v))
        cr.stroke()
    graph.connect("draw",paint)
    rows = []
    def refresh(*_):
        query = search.get_text().casefold()
        pos = view.get_vadjustment().get_value()
        store.clear()
        for row in rows:
            if query in row[1].casefold() or query in str(row[0]):
                store.append(row)
        view.get_vadjustment().set_value(pos)
        app.status.set_text(f"{len(store)} / {len(rows)} süreç")
    def sample():
        if app.get_mapped():
            rows[:] = list(processes(samples))
            cpu,total,free,oom = resources.sample()
            history.append(1-free/total)
            usage = "…" if cpu is None else f"%{cpu}"
            summary.set_text(f"CPU {usage} · {os.cpu_count()} vCPU\nBellek {history[-1]:.1%}\n"
                             f"{free} / {total} MiB boş\nBellek sonlandırması: {oom if oom is not None else '—'}")
            graph.queue_draw()
            refresh()
        return True
    search.connect("search-changed",refresh)
    button(app.side,"Bellek",lambda:store.set_sort_column_id(2,Gtk.SortType.DESCENDING))
    button(app.side,"CPU",lambda:store.set_sort_column_id(4,Gtk.SortType.DESCENDING)).set_tooltip_text("Bir sanal çekirdek %100 olarak sayılır.")
    button(app.side,"Çıkmaya Zorla…",lambda:docs.launch("quit"))
    button(app.side,"Süreç adı",lambda:store.set_sort_column_id(1,Gtk.SortType.ASCENDING))
    store.set_sort_column_id(2,Gtk.SortType.DESCENDING)
    app.connect("map",lambda *_:sample())
    timer = GLib.timeout_add(2000,sample)
    app.connect("destroy",lambda *_:GLib.source_remove(timer))
