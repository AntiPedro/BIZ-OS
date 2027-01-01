"""Golden Gate utility windows backed by Linux and GTK."""
import datetime
from decimal import Decimal, DecimalException, getcontext
import json
import operator
from pathlib import Path
import subprocess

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
        convert = Gtk.Button(label="Birim dönüştür")
        convert.connect("clicked",self.convert)
        self.put(convert,12,2)
        def context(widget,event):
            if event.button!=3:
                return False
            import menus
            return menus.popup(self,event,[("Sonucu Kopyala",lambda:Gtk.Clipboard.get(
                Gdk.SELECTION_CLIPBOARD).set_text(self.display.get_text(),-1)),("Temizle",lambda:self.press("AC"))])
        self.add_events(Gdk.EventMask.BUTTON_PRESS_MASK)
        self.connect("button-press-event",context)
        self.ops = {"+": operator.add, "−": operator.sub, "×": operator.mul, "÷": operator.truediv}
        self.press("AC")
        for (x, y), key in zip(layout["KEYS"], "AC ± % ÷ 7 8 9 × 4 5 6 − 1 2 3 + ⌫ 0 , =".split()):
            button = Gtk.Button(label=key)
            button.set_name("op" if key in self.ops or key == "=" else "digit")
            button.set_size_request(47, 47)
            button.connect("clicked", lambda _, k=key: self.press(k))
            self.put(button, x-23, y-23)

    def convert(self,*_):
        import content
        from glass import dialog_surface
        popup = Gtk.Dialog(title="Birim Dönüştür",transient_for=self.get_toplevel(),modal=True)
        box = popup.get_content_area()
        box.set_border_width(18)
        box.set_spacing(10)
        field = Gtk.Entry(placeholder_text="5 ft → cm",width_chars=30)
        result = Gtk.Label(selectable=True)
        box.add(Gtk.Label(label="Uzunluk, sıcaklık, kütle, alan, hız ve diğer birimler"))
        box.add(field)
        box.add(result)
        popup.add_button("Kapat",Gtk.ResponseType.CLOSE)
        copy = popup.add_button("Kopyala",Gtk.ResponseType.OK)
        def update(*_):
            value = content.query(1,field.get_text())
            result.set_text(value or "Örnek  20 °C → °F")
            copy.set_sensitive(bool(value))
        field.connect("changed",update)
        update()
        dialog_surface(popup)
        popup.show_all()
        if popup.run()==Gtk.ResponseType.OK:
            content.copy(result.get_text())
        popup.destroy()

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

class Editor(Gtk.Box):
    def __init__(self, win):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.win = win
        self.path = None
        from glass import lib
        bar = Gtk.Box(spacing=4)
        bar.set_border_width(5)
        bar.set_size_request(-1,int(lib.metric(18,64)))
        bar.get_style_context().add_class("editorbar")
        self.pack_start(bar, False, False, 0)
        for name, icon,fn in [("Yeni","document-new",self.new),("Aç","document-open",self.load),
                              ("Kaydet","document-save",self.save),
                              ("Farklı kaydet","document-save-as",lambda:self.save(True))]:
            b = Gtk.Button.new_from_icon_name(icon+"-symbolic",Gtk.IconSize.MENU)
            b.set_tooltip_text(name)
            b.connect("clicked", lambda _, action=fn: action())
            bar.add(b)
        self.status = Gtk.Label(label="Adsız")
        self.status.set_ellipsize(Pango.EllipsizeMode.END)
        bar.pack_start(self.status,True,True,6)
        view = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR)
        import menus
        menus.text_actions(view)
        face = Gtk.ComboBoxText()
        for family in ("Inter","Noto Sans","Monospace"):
            face.append_text(family)
        face.set_active(0)
        face.set_tooltip_text("Görüntüleme yazı tipi · dosya düz metin olarak kaydedilir")
        bar.add(face)
        size = Gtk.SpinButton.new_with_range(10,40,1)
        size.set_value(15)
        size.set_tooltip_text("Görüntüleme boyutu")
        bar.add(size)
        self.font = Gtk.CssProvider()
        view.get_style_context().add_provider(self.font,Gtk.STYLE_PROVIDER_PRIORITY_USER+3)
        def typography(*_):
            self.font.load_from_data(f'textview {{font:{size.get_value_as_int()}px "{face.get_active_text()}";}}'.encode())
        face.connect("changed",typography)
        size.connect("value-changed",typography)
        typography()
        for icon,align in (("left",Gtk.Justification.LEFT),("center",Gtk.Justification.CENTER),
                           ("right",Gtk.Justification.RIGHT)):
            b = Gtk.Button.new_from_icon_name("format-justify-"+icon+"-symbolic",Gtk.IconSize.MENU)
            b.set_tooltip_text("Görünümde hizala")
            b.connect("clicked",lambda _,a=align:view.set_justification(a))
            bar.add(b)
        view.set_left_margin(30)
        view.set_right_margin(30)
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
        from glass import dialog_surface
        dialog_surface(dialog)
        answer = dialog.run()
        dialog.destroy()
        return answer == 1 or (answer == 2 and self.save())

    def choose(self, save):
        mode = Gtk.FileChooserAction.SAVE if save else Gtk.FileChooserAction.OPEN
        dialog = Gtk.FileChooserDialog(title="Metin", transient_for=self.win, action=mode)
        dialog.add_buttons("Vazgeç", 0, "Kaydet" if save else "Aç", 1)
        dialog.set_do_overwrite_confirmation(True)
        from glass import dialog_surface
        dialog_surface(dialog)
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

    def load(self,path=None):
        if self.confirm() and (path := path or self.choose(False)):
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
    source = GLib.timeout_add_seconds(1, tick)
    box.connect("destroy",lambda *_:GLib.source_remove(source))
    box.add(Gtk.Calendar())
    button = Gtk.Button(label="Alarm ve kronometre")
    button.connect("clicked", lambda _: subprocess.Popen(["gnome-clocks"]))
    box.add(button)
    import content
    stack = Gtk.Stack(transition_type=Gtk.StackTransitionType.SLIDE_LEFT_RIGHT)
    stack.add_titled(box,"clock","Saat")
    stack.add_titled(content.timer_page(),"timer","Zamanlayıcı")
    tabs = Gtk.StackSwitcher(stack=stack,halign=Gtk.Align.CENTER)
    view = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=6)
    view.add(tabs)
    view.add(stack)
    return view
