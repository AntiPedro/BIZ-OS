"""Sample only the guest X11 compositor's lower layers. No screenshots on disk."""
from functools import lru_cache
from PIL import Image, ImageOps
from Xlib import X, display, error
from Xlib.ext import composite
from gi.repository import GdkX11


@lru_cache(maxsize=1)
def wallpaper(path, size):
    raw = path.parent/"previews"/(path.name+".ppm")
    if size==(1920,1080) and raw.is_file():
        with Image.open(raw) as cached:
            cached.load()
            return cached
    with Image.open(path) as image:
        image.draft("RGB", size)
        return ImageOps.fit(image.convert("RGB"), size, method=Image.Resampling.BILINEAR)


@lru_cache(maxsize=1)
def connection():
    d = display.Display()
    if d.has_extension("Composite"):
        d.composite_query_version()
        return d


def behind(widget, frame, box, overlay=False):
    result = frame.crop(box)
    try:
        d = connection()
        if not d or not widget.get_window():
            return result
        root = d.screen().root
        prop = root.get_full_property(d.intern_atom("_NET_CLIENT_LIST_STACKING"), X.AnyPropertyType)
        if prop is None:
            return result
        ids = list(prop.value)
        own = widget.get_window().get_xid()
        if not overlay and own not in ids:
            return result
        for xid in ids[:ids.index(own)] if own in ids else ids:
            try:
                win = d.create_resource_object("window", int(xid))
                kinds = win.get_full_property(d.intern_atom("_NET_WM_WINDOW_TYPE"), X.AnyPropertyType)
                if kinds and d.intern_atom("_NET_WM_WINDOW_TYPE_DESKTOP") in kinds.value:
                    continue  # Wallpaper is already the base, don't read the full desktop.
                if win.get_attributes().map_state != X.IsViewable:
                    continue
                parent = win.query_tree().parent
                if parent.id != root.id:
                    win = parent
                bounds = win.get_geometry()
                x, y = bounds.x, bounds.y
                a, b = max(x,box[0]), max(y,box[1])
                w = min(x+bounds.width,box[2])-a
                h = min(y+bounds.height,box[3])-b
                if min(w,h) < 1 or bounds.depth not in (24,32):
                    continue
                trap = error.CatchError()
                pix = win.composite_name_window_pixmap(onerror=trap)
                try:
                    data = pix.get_image(a-x,b-y,w,h,X.ZPixmap,0xffffffff)
                    if data and len(data.data)==4*w*h:
                        rgba = bounds.depth == 32
                        image = Image.frombytes("RGBA" if rgba else "RGB",(w,h),data.data,
                                                "raw","BGRA" if rgba else "BGRX")
                        result.paste(image,(a-box[0],b-box[1]),image if rgba else None)
                finally:
                    if not trap.get_error():
                        pix.free()
            except error.XError:
                continue  # Window closed or unmapped between geometry and read.
        d.flush()
    except (AttributeError, OSError, error.XError, error.DisplayError):
        pass
    return result
