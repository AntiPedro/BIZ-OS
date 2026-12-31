"""Golden Gate utility windows backed by Linux and GTK."""
import datetime
from decimal import Decimal, DecimalException, getcontext
import json
import operator
from pathlib import Path
import subprocess
import sys

import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gdk, GLib, Gtk, Pango

ROOT = Path("/usr/share/biz")
layout = json.loads((ROOT/"layout.json").read_text())
getcontext().prec = 14
getcontext().Emax = 1000
getcontext().Emin = -1000


class Calculator(Gtk.Fixed):
    def __init__(self):
        super().__init__()
        self.set_size_request(230, 399)
        self.display = Gtk.Label(xalign=1)
        self.display.set_ellipsize(Pango.EllipsizeMode.START)
        self.display.set_size_request(205, 90)
        self.put(self.display, 10, 34)
        self.ops = {"+": operator.add, "−": operator.sub, "×": operator.mul, "÷": operator.truediv}
        self.press("AC")
        for (x, y), key in zip(layout["KEYS"], "AC ± % ÷ 7 8 9 × 4 5 6 − 1 2 3 + ⌫ 0 , =".split()):
            button = Gtk.Button(label=key)
            button.set_name("op" if key in self.ops or key == "=" else "digit")
            button.set_size_request(47, 47)
            button.connect("clicked", lambda _, k=key: self.press(k))
            self.put(button, x-23, y-23)

    def press(self, key):
        if key == "AC":
            self.value, self.left, self.pending, self.fresh = "0", Decimal(0), None, True
        elif key.isdigit() or key == ",":
            if self.fresh:
                self.value = "0"
            if key == "," and "." not in self.value:
                self.value += "."
            elif key.isdigit() and len(self.value) < 14:
                self.value = ("" if self.value == "0" else self.value)+key
            self.fresh = False
        elif key == "⌫" and not self.fresh:
            self.value = self.value[:-1]
            if self.value in ("", "-"):
                self.value = "0"
        elif key == "±":
            self.value = self.value[1:] if self.value.startswith("-") else "-"+self.value
        elif key == "%":
            self.value = str(Decimal(self.value)/100)
            self.fresh = True
        elif key in self.ops or key == "=":
            try:
                if self.pending and not self.fresh:
                    self.value = str(self.ops[self.pending](self.left, Decimal(self.value)))
                self.left = Decimal(self.value)
                self.pending = key if key != "=" else None
                self.fresh = True
            except DecimalException:
                self.press("AC")
                self.display.set_text("Hata")
                return
        text = self.value.replace(".", ",")
        self.display.set_markup(f'<span size="{"xx-large" if len(text)<10 else "large"}">{text}</span>')


def terminal(win):
    gi.require_version("Vte", "2.91")
    from gi.repository import Vte
    view = Vte.Terminal()
    bg, fg, x, y = layout["TERM"]
    def color(n):
        result = Gdk.RGBA()
        result.parse(f"#{n:06x}")
        return result
    view.set_color_foreground(color(fg))
    view.set_color_background(color(bg))
    view.set_font(Pango.FontDescription("DejaVu Sans Mono 11"))
    view.set_scrollback_lines(8000)
    view.set_size(86, 25)
    view.set_margin_start(x)
    view.set_margin_top(y)
    view.connect("child-exited", lambda *_: win.destroy())
    def started(widget, pid, error, *_):
        if error or pid < 0:
            view.feed(("Bash başlatılamadı: " + str(error)).encode())
        elif widget:
            widget.grab_focus()

    def start(widget):
        # Launch once, with a mapped terminal and its final PTY dimensions.
        widget.disconnect(handler)
        widget.grab_focus()
        widget.spawn_async(Vte.PtyFlags.DEFAULT, str(Path.home()), ["/bin/bash"],
                           None, GLib.SpawnFlags.DEFAULT, None, None, -1,
                           None, started, None)

    handler = view.connect("map", start)
    def shortcut(_, event):
        mask = Gdk.ModifierType.CONTROL_MASK | Gdk.ModifierType.SHIFT_MASK
        if event.state & mask == mask:
            key = Gdk.keyval_name(event.keyval).lower()
            if key == "c":
                view.copy_clipboard_format(Vte.Format.TEXT)
                return True
            if key == "v":
                view.paste_clipboard()
                return True
        return False
    view.connect("key-press-event", shortcut)
    return view


class Editor(Gtk.Box):
    def __init__(self, win):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.win = win
        self.path = None
        bar = Gtk.Box(spacing=6)
        bar.set_border_width(8)
        self.pack_start(bar, False, False, 0)
        for name, fn in [("Yeni", self.new), ("Aç", self.load), ("Kaydet", self.save),
                         ("Farklı kaydet", lambda: self.save(True))]:
            b = Gtk.Button(label=name)
            b.connect("clicked", lambda _, action=fn: action())
            bar.add(b)
        self.status = Gtk.Label(label="Adsız")
        bar.add(self.status)
        view = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR)
        view.set_left_margin(30)
        view.set_top_margin(22)
        pane = Gtk.ScrolledWindow()
        pane.set_size_request(620, 365)
        pane.add(view)
        self.pack_start(pane, True, True, 0)
        self.buf = view.get_buffer()
        self.buf.connect("modified-changed", self.update)
        win.connect("delete-event", lambda *_: not self.confirm())
        win.connect("key-press-event", self.shortcut)

    def shortcut(self, _, event):
        if event.state & Gdk.ModifierType.CONTROL_MASK:
            action = {"s": self.save, "o": self.load, "n": self.new}.get(Gdk.keyval_name(event.keyval))
            if action:
                action()
                return True
        return False

    def update(self, *_):
        self.status.set_text((self.path.name[:24] if self.path else "Adsız")+(" •" if self.buf.get_modified() else ""))

    def confirm(self):
        if not self.buf.get_modified():
            return True
        dialog = Gtk.MessageDialog(transient_for=self.win, modal=True, text="Değişiklikler kaydedilsin mi?")
        dialog.add_buttons("Vazgeç", 0, "Kaydetmeden devam et", 1, "Kaydet", 2)
        answer = dialog.run()
        dialog.destroy()
        return answer == 1 or (answer == 2 and self.save())

    def choose(self, save):
        mode = Gtk.FileChooserAction.SAVE if save else Gtk.FileChooserAction.OPEN
        dialog = Gtk.FileChooserDialog(title="Metin", transient_for=self.win, action=mode)
        dialog.add_buttons("Vazgeç", 0, "Kaydet" if save else "Aç", 1)
        dialog.set_do_overwrite_confirmation(True)
        path = Path(dialog.get_filename()) if dialog.run() == 1 else None
        dialog.destroy()
        return path

    def set_doc(self, path, value):
        self.path = path
        self.buf.set_text(value)
        self.buf.set_modified(False)
        self.update()

    def new(self):
        if self.confirm():
            self.set_doc(None, "")

    def load(self):
        if self.confirm() and (path := self.choose(False)):
            try:
                if path.stat().st_size > 8388608:
                    raise ValueError("8 MiB metin sınırı")
                text = path.read_text(encoding="utf-8")
                if "\0" in text:
                    raise ValueError("Metin dosyası değil")
                self.set_doc(path, text)
            except (OSError, ValueError) as err:
                self.status.set_text(str(err)[:36])

    def save(self, other=False):
        path = self.choose(True) if other or not self.path else self.path
        if not path:
            return False
        try:
            import tempfile
            with tempfile.NamedTemporaryFile(dir=path.parent, delete=False, mode="w", encoding="utf-8") as f:
                tmp = Path(f.name)
                f.write(self.buf.get_text(*self.buf.get_bounds(), True))
            tmp.replace(path)
        except OSError as err:
            self.status.set_text(str(err)[:36])
            if "tmp" in locals():
                tmp.unlink(missing_ok=True)
            return False
        self.path = path
        self.buf.set_modified(False)
        self.update()
        return True


def clock():
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
    box.set_border_width(22)
    now = Gtk.Label()
    box.add(now)
    def tick():
        now.set_markup('<span size="xx-large">'+datetime.datetime.now().strftime("%H:%M:%S")+'</span>')
        return True
    tick()
    GLib.timeout_add_seconds(1, tick)
    box.add(Gtk.Calendar())
    button = Gtk.Button(label="Alarm ve kronometre")
    button.connect("clicked", lambda _: subprocess.Popen(["gnome-clocks"]))
    box.add(button)
    return box


if __name__ == "__main__":
    mode = sys.argv[1]
    name = {"editor":"Metin Düzenleyici","terminal":"Terminal","calc":"Hesap Makinesi","clock":"Saat"}[mode]
    window = Gtk.Window(title="Bız OS · "+name)
    window.get_style_context().add_class("gate")
    window.set_position(Gtk.WindowPosition.CENTER)
    window.connect("destroy", Gtk.main_quit)
    window.set_resizable(mode not in ("calc", "clock"))
    window.add({"editor": lambda: Editor(window), "terminal": lambda: terminal(window),
                "calc": Calculator, "clock": clock}[mode]())
    window.show_all()
    Gtk.main()
