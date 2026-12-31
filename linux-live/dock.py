"""Golden Gate motion tables with a native X11/GTK presentation layer."""
import json
import sys
import subprocess
import time
import math
from functools import lru_cache
from pathlib import Path

import cairo
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GdkPixbuf, Gtk

ROOT = Path("/usr/share/biz")
layout = json.loads((ROOT / "layout.json").read_text())
apps = [
    ("Finder", "Dosyalar", ["pcmanfm"]),
    ("Safari", "Firefox", ["firefox-esr"]),
    ("TextEdit", "Metin Düzenleyici", ["mousepad"]),
    ("Calculator", "Hesap Makinesi", ["galculator"]),
    ("Terminal", "Terminal", ["xterm"]),
    ("Activity Monitor", "Görevler", ["xterm", "-e", "htop"]),
    ("Settings", "Görünüm", ["lxappearance"]),
]
images = [GdkPixbuf.Pixbuf.new_from_file(str(ROOT / "tahoe" / (a[0]+".png"))) for a in apps]


@lru_cache(maxsize=192)
def icon(i, size):
    return images[i].scale_simple(size, size, GdkPixbuf.InterpType.BILINEAR)


class Dock(Gtk.Window):
    def __init__(self):
        super().__init__()
        self.set_title("Bız OS Dock")
        self.set_type_hint(Gdk.WindowTypeHint.DOCK)
        self.set_decorated(False)
        self.set_accept_focus(False)
        self.set_keep_above(True)
        self.stick()
        self.set_app_paintable(True)
        screen = self.get_screen()
        if not screen.is_composited() or not screen.get_rgba_visual():
            raise RuntimeError("No alpha compositor")
        self.set_visual(screen.get_rgba_visual())
        self.width = min(screen.get_width(), 820)
        self.height = 165
        self.set_default_size(self.width, self.height)
        self.move((screen.get_width()-self.width)//2, screen.get_height()-self.height)
        self.step = min(80, max(layout["STEP"], screen.get_width()//29))
        self.tile, self.top, self.bottom, self.pad, self.margin, _, self.radius = layout["METRICS"][self.step]
        self.hover = None
        self.boxes = []
        self.sizes = [float(self.tile)] * len(apps)
        self.bounce = {}
        self.ticking = False
        self.add_events(Gdk.EventMask.POINTER_MOTION_MASK | Gdk.EventMask.LEAVE_NOTIFY_MASK |
                        Gdk.EventMask.BUTTON_PRESS_MASK)
        self.connect("motion-notify-event", self.motion)
        self.connect("leave-notify-event", self.leave)
        self.connect("button-press-event", self.click)
        self.connect("draw", self.paint)

    def animate(self):
        if not self.ticking:
            self.ticking = True
            self.add_tick_callback(self.frame)

    def motion(self, _, event):
        self.hover = event.x
        self.animate()

    def leave(self, *_):
        self.hover = None
        self.animate()

    def click(self, _, event):
        if event.button != 1:
            return
        for i, (x, y, size) in enumerate(self.boxes):
            if x <= event.x < x+size and y <= event.y < y+size:
                subprocess.Popen(apps[i][2])
                self.bounce[i] = time.monotonic()
                self.animate()
                break

    def frame(self, _, clock):
        moving = False
        for i, size in enumerate(self.sizes):
            center = self.width/2 + (i-(len(apps)-1)/2)*self.step
            index = 256 if self.hover is None else min(256, round(abs(self.hover-center)*64/self.step))
            target = self.tile*(1 + 0.52*layout["ZOOM"][index]/256)
            if abs(target-size) > 0.15:
                moving = True
                self.sizes[i] += (target-size)*0.32
            else:
                self.sizes[i] = target
        self.queue_draw()
        self.ticking = moving or bool(self.bounce)
        return self.ticking

    def paint(self, _, cr):
        cr.set_operator(cairo.OPERATOR_SOURCE)
        cr.set_source_rgba(0, 0, 0, 0)
        cr.paint()
        cr.set_operator(cairo.OPERATOR_OVER)
        gap = self.step-self.tile
        width = sum(self.sizes)+gap*len(apps)+2*self.pad
        left = (self.width-width)/2
        base = self.height-self.margin
        top = base-self.tile-self.top-self.bottom
        r = self.radius
        for j, (x, y) in enumerate(((left+width-r, top+r), (left+width-r, base-r),
                                     (left+r, base-r), (left+r, top+r))):
            cr.arc(x, y, r, (j-1)*math.pi/2, j*math.pi/2)
        cr.close_path()
        glass = cairo.LinearGradient(0, top, 0, base)
        glass.add_color_stop_rgba(0, .87, .92, 1, .42)
        glass.add_color_stop_rgba(1, .10, .14, .21, .58)
        cr.set_source(glass)
        cr.fill_preserve()
        cr.set_line_width(1.2)
        cr.set_source_rgba(1, 1, 1, .62)
        cr.stroke()
        x = left+self.pad+gap/2
        self.boxes = []
        region = cairo.Region(cairo.RectangleInt(int(left), int(top), math.ceil(width), base-top))
        for i, value in enumerate(self.sizes):
            size = round(value)
            t = int((time.monotonic()-self.bounce.get(i, -1))*100)
            if t >= 62:
                self.bounce.pop(i, None)
                t = 0
            y = base-self.bottom-size-round(self.tile*.38*layout["HOP"][t]/256)
            self.boxes.append((round(x), y, size))
            region.union(cairo.RectangleInt(round(x), y, size, size))
            Gdk.cairo_set_source_pixbuf(cr, icon(i, size), round(x), y)
            cr.paint()
            x += value+gap
        self.get_window().input_shape_combine_region(region, 0, 0)
        return True


def launcher():
    window = Gtk.Window(title="Bız OS · Uygulamalar")
    window.set_position(Gtk.WindowPosition.CENTER)
    window.set_border_width(22)
    window.connect("destroy", Gtk.main_quit)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16)
    window.add(box)
    search = Gtk.SearchEntry()
    search.set_placeholder_text("Uygulama ara")
    box.pack_start(search, False, False, 0)
    grid = Gtk.FlowBox()
    grid.set_min_children_per_line(4)
    grid.set_max_children_per_line(4)
    grid.set_selection_mode(Gtk.SelectionMode.NONE)
    box.pack_start(grid, True, True, 0)

    def launch(_, args):
        subprocess.Popen(args)
        window.destroy()

    for i, (_, label, args) in enumerate(apps):
        button = Gtk.Button(label=label)
        button.set_image(Gtk.Image.new_from_pixbuf(icon(i, 72)))
        button.set_image_position(Gtk.PositionType.TOP)
        button.set_always_show_image(True)
        button.set_relief(Gtk.ReliefStyle.NONE)
        button.connect("clicked", launch, args)
        grid.add(button)

    def matches(child):
        text = child.get_child().get_label().casefold()
        return search.get_text().casefold() in text

    def first(_):
        for child in grid.get_children():
            if matches(child):
                child.get_child().clicked()
                break

    grid.set_filter_func(matches)
    search.connect("search-changed", lambda _: grid.invalidate_filter())
    search.connect("activate", first)
    search.connect("stop-search", lambda _: window.destroy())
    return window


if "--about" in sys.argv:
    about = Gtk.AboutDialog()
    about.set_program_name("Bız OS")
    about.set_version("Linux Live")
    about.set_comments("Debian 13 tabanlı canlı masaüstü\nOpenbox · GTK · Golden Gate")
    about.set_website("https://github.com/AntiPedro/BIZ-OS")
    about.run()
    about.destroy()
    sys.exit(0)

surface = launcher() if "--apps" in sys.argv else Dock()
surface.show_all()
Gtk.main()
