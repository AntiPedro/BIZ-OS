"""Fit only the selected Bız OS QEMU window. No persistent Windows changes."""
import ctypes as c
from ctypes import wintypes as w
import sys

u = c.WinDLL("user32", use_last_error=True)
u.SetProcessDPIAware()
h = w.HWND(int(sys.argv[1]))
pid = w.DWORD()
title = c.create_unicode_buffer(512)
u.GetWindowThreadProcessId(h, c.byref(pid))
u.GetWindowTextW(h, title, len(title))
if pid.value != int(sys.argv[2]) or not title.value.startswith("QEMU (Bız OS"):
    raise SystemExit("Unexpected window")

class Monitor(c.Structure):
    _fields_ = [("size", w.DWORD), ("bounds", w.RECT), ("work", w.RECT), ("flags", w.DWORD)]

u.MonitorFromWindow.restype = w.HANDLE
monitor = w.HANDLE(u.MonitorFromWindow(h, 2))
info = Monitor()
info.size = c.sizeof(info)
if not u.GetMonitorInfoW(monitor, c.byref(info)):
    raise c.WinError(c.get_last_error())
b = info.bounds
def report():
    r = w.RECT()
    if not u.GetClientRect(h, c.byref(r)):
        raise c.WinError(c.get_last_error())
    p = w.POINT()
    u.ClientToScreen(h, c.byref(p))
    print("QEMU", p.x, p.y, r.right, r.bottom, "monitor", b.left, b.top, b.right-b.left, b.bottom-b.top)
    return (p.x, p.y, r.right, r.bottom) == (b.left, b.top, b.right-b.left, b.bottom-b.top)

if not report() and "--fit" in sys.argv:
    if u.IsZoomed(h) or u.IsIconic(h):
        u.ShowWindow(h, 9)
    style = u.GetWindowLongW(h, -16)
    if not u.SetWindowLongW(h, -16, style & ~0x00cf0000):
        raise c.WinError(c.get_last_error())
    if not u.SetWindowPos(h, 0, b.left, b.top, b.right-b.left, b.bottom-b.top, 0x60):
        raise c.WinError(c.get_last_error())
    if not report():
        raise SystemExit("Window still clipped")
