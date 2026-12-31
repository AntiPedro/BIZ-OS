"""Build Openbox decoration masks and bindings in the disposable CI chroot."""
import json
from pathlib import Path
import xml.etree.ElementTree as ET

root = Path("/usr/share/biz")
layout = json.loads((root / "layout.json").read_text())
base = Path("/etc/skel/.config")
theme = Path("/usr/share/themes/BizGate/openbox-3")
theme.mkdir(parents=True, exist_ok=True)
rules = [
    "border.width: 1", "padding.width: 4", "padding.height: 7",
    "window.handle.width: 0", "window.client.padding.width: 0",
    "window.label.text.justify: Center", "window.*.title.bg: flat solid",
    "window.*.title.bg.color: #29292c", "window.*.label.bg: Parentrelative",
    "window.*.button.*.bg: Parentrelative", "window.active.label.text.color: #fafafa",
    "window.inactive.label.text.color: #ababaf", "window.*.border.color: #444447",
    "menu.items.bg: flat solid", "menu.items.bg.color: #252529",
    "menu.items.text.color: #eeeeee", "menu.items.active.bg: flat solid",
    "menu.items.active.bg.color: #2972df", "menu.items.active.text.color: #ffffff",
]
for name, rgb in zip(("close", "iconify", "max"), layout["LIGHTS"]):
    rules += [f"window.active.button.{name}.*.image.color: #{rgb:06x}",
              f"window.inactive.button.{name}.*.image.color: #79797b"]
    for suffix in ("", "_hover", "_pressed", "_toggled"):
        data = []
        for y in range(-6, 7):
            row = 0
            for x in range(-6, 7):
                mark = {"close": abs(x) == abs(y), "iconify": y == 0,
                        "max": x == 0 or y == 0}[name]
                if x*x+y*y <= 32 and not (suffix and mark and max(abs(x), abs(y)) <= 3):
                    row |= 1 << (x+6)
            data.extend((row & 255, row >> 8))
        bits = ", ".join(hex(v) for v in data)
        (theme / (name+suffix+".xbm")).write_text(
            "#define icon_width 13\n#define icon_height 13\n"
            "static unsigned char icon_bits[] = {\n"+bits+"};\n")
(theme / "themerc").write_text("\n".join(rules)+"\n")
path = base / "openbox/rc.xml"
tree = ET.parse(path)
ns = tree.getroot().tag.removesuffix("openbox_config")
if ns:
    ET.register_namespace("", ns[1:-1])
section = tree.find(ns+"theme")
section.find(ns+"name").text = "BizGate"
section.find(ns+"titleLayout").text = "CIML"
keyboard = tree.find(ns+"keyboard")
for key, command in {
    "W-space": "dock.py --apps", "W-e": "apps.py files", "W-p": "apps.py photos",
    "W-n": "apps.py notes", "W-a": "apps.py settings", "W-Tab": "shell.py --overview",
    "W-t": "utilities.py terminal", "W-c": "utilities.py calc",
    "W-d": "utilities.py editor", "W-k": "utilities.py clock",
}.items():
    for old in keyboard.findall(ns+"keybind"):
        if old.get("key") == key:
            keyboard.remove(old)
    binding = ET.SubElement(keyboard, ns+"keybind", key=key)
    action = ET.SubElement(binding, ns+"action", name="Execute")
    ET.SubElement(action, ns+"command").text = "python3 /usr/share/biz/"+command
tree.write(path, encoding="utf-8", xml_declaration=True)
(base / "picom.conf").write_text("""
shadow = true;
shadow-radius = 17;
shadow-opacity = 0.40;
shadow-offset-x = -12;
shadow-offset-y = -9;
shadow-exclude = [ "window_type = 'dock'", "window_type = 'desktop'" ];
corner-radius = 13;
rounded-corners-exclude = [ "window_type = 'dock'", "window_type = 'desktop'" ];
# QEMU XRender can leave only hover damage visible after a map/unmap.
# Recompose the full frame on updates, without opacity transitions.
use-damage = false;
fading = false;
""")
(base / "gtk-3.0/gtk.css").write_text((root / "style.css").read_text())
with (base / "gtk-3.0/settings.ini").open("a") as settings:
    settings.write("gtk-decoration-layout=close,minimize,maximize:\n")
    settings.write("gtk-xft-antialias=1\ngtk-xft-hinting=1\ngtk-xft-hintstyle=hintslight\n")
