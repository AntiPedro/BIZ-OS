"""Live-session accent and glass settings shared by the GTK applications."""
import json
from pathlib import Path
from gi.repository import Gdk, Gtk, Gio

STYLE = Path.home()/".config/biz-appearance"
LAYOUT = json.loads(Path("/usr/share/biz/layout.json").read_text())
COLORS = LAYOUT["COLORS"]
S = LAYOUT["SHELL"]


def read():
    try:
        color, amount = STYLE.read_text().strip().split()
        return (color if color in COLORS else COLORS[0], max(0,min(100,int(amount))))
    except (OSError,ValueError):
        return COLORS[0],56


def save(color, amount):
    STYLE.parent.mkdir(parents=True,exist_ok=True)
    tmp = STYLE.with_suffix(".tmp")
    tmp.write_text(f"{color} {int(amount)}")
    tmp.replace(STYLE)


class Theme:
    def __init__(self, window):
        self.window = window
        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_screen(window.get_screen(),self.provider,
                                                  Gtk.STYLE_PROVIDER_PRIORITY_USER+1)
        self.monitor = Gio.File.new_for_path(str(STYLE)).monitor_file(Gio.FileMonitorFlags.NONE,None)
        self.monitor.connect("changed",self.update)
        window.connect("destroy",self.dispose)
        self.update()

    def dispose(self,*_):
        self.monitor.cancel()
        Gtk.StyleContext.remove_provider_for_screen(self.window.get_screen(),self.provider)

    def update(self,*_):
        color,amount = read()
        self.opacity = amount/100
        self.accent = tuple(int(color[i:i+2],16)/255 for i in (0,2,4))
        css = """.gate .side.liquid button.chosen {background:transparent;color:white;}
            .gate treeview:selected,
            .gate button.day.chosen, .gate flowboxchild:selected,
            .gate scale highlight, .gate button.segment.selected {
            background-color:#%s; color:white; }
            .gate .side button:not(.chosen) image {color:lighter(#%s);}
            .gate .card {background:rgba(63,65,71,.48);box-shadow:inset 0 1px rgba(255,255,255,.13); border-radius:%dpx; padding:12px;}
            .gate button.dot {min-width:21px;min-height:21px;padding:0;border-radius:50%%;}
        """ % (color,color,S["GROUP_R"])
        for hexcode in COLORS:
            border = "2px solid white" if color==hexcode else "2px solid transparent"
            css += f".gate button#c{hexcode} {{background:#{hexcode};border:{border};}}"
        self.provider.load_from_data(css.encode())
        self.window.queue_draw()


def controls(panel, change_wallpaper):
    def group(title):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=S["GROUP_GAP"])
        box.get_style_context().add_class("card")
        box.add(Gtk.Label(label=title,xalign=0))
        panel.add(box)
        return box

    glass = group("Liquid Glass")
    preview = Gtk.Button()
    preview.set_relief(Gtk.ReliefStyle.NONE)
    from glass import PREF, ROOT
    from viewers import decode
    file = PREF.read_text().strip() if PREF.exists() else "strait.png"
    image = Gtk.Image()
    image.set_size_request(270,148)
    preview.jobs = set()
    from viewers import cancel
    preview.connect("destroy",cancel)
    allowed = ("baker-beach.jpg",str(PREF.parent/"biz-photo.jpg"))
    decode(preview,image,ROOT/(file if file in allowed else "strait.png"),272)
    preview.add(image)
    preview.connect("clicked",lambda _: change_wallpaper())
    glass.add(preview)
    slider = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,0,100,1)
    slider.set_value(read()[1])
    slider.set_draw_value(False)
    slider.set_tooltip_text("Pencere camı yoğunluğu")
    slider.connect("value-changed",lambda w:save(read()[0],w.get_value()))
    glass.add(slider)
    row = Gtk.Box(spacing=10)
    for color,name in zip(COLORS,("Mavi","Mor","Pembe","Kırmızı","Turuncu","Sarı","Yeşil","Grafit","Lavanta")):
        dot = Gtk.Button()
        dot.set_name("c"+color)
        dot.get_style_context().add_class("dot")
        dot.set_tooltip_text(name)
        dot.connect("clicked",lambda _,c=color:save(c,read()[1]))
        row.add(dot)
    group("Vurgu rengi").add(row)
