"""CI only. A temporary home in the image-building chroot, without a real display."""
from pathlib import Path
from apps import App
from utilities import Calculator, Editor, Gtk

calc = Calculator()
for key in ["1", "2", "÷", "4", "="]:
    calc.press(key)
assert calc.display.get_text() == "3"
for key in ["÷", "0", "="]:
    calc.press(key)
assert calc.display.get_text() == "Hata"

text = "Bız OS · çğıöşü İ"
editor = Editor(Gtk.Window())
editor.path = Path.home()/"örnek.txt"
editor.buf.set_text(text)
assert editor.save()
assert editor.path.read_text() == text and not editor.buf.get_modified()

for mode in ("notes", "reminders"):
    note = App(mode)
    note.buffer.set_text(text)
    assert note.current.path.read_text() == text
    if mode == "reminders":
        note.toggle()
        assert note.current.path.read_text() == "✓ "+text
        note.toggle()
        assert note.current.path.read_text() == text

files = App("files")
files.visit(Path("/usr/share/biz"))
files.back(-1)
assert files.path == Path.home()
files.back(1)
assert files.path == Path("/usr/share/biz")
photos = App("photos")
for _ in range(100):
    if not Gtk.events_pending():
        break
    Gtk.main_iteration_do(False)
assert len(photos.grid.get_children()) >= 2
print("Bız OS GTK checks passed", flush=True)
