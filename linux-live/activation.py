"""One activation target per app and X11 session, including cold start."""
import os
import socket
from gi.repository import GLib, Gdk


def claim(name):
    # Linux abstract sockets disappear on exit. Bind before constructing any
    # widgets, so a second request during startup queues on the first process.
    address = f"\0biz.live.{os.getuid()}.{os.getenv('DISPLAY')}.{name}"
    endpoint = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
    endpoint.setblocking(False)
    try:
        endpoint.bind(address)
    except OSError as exc:
        import errno
        if exc.errno != errno.EADDRINUSE:
            raise
        try:
            endpoint.sendto(b"present", address)
        except BlockingIOError:
            pass
        except ConnectionRefusedError:
            endpoint.bind(address)
            return endpoint
        endpoint.close()
        raise SystemExit(0)
    return endpoint


def listen(endpoint, window):
    def present(*_):
        requested = False
        for _ in range(32):
            try:
                requested |= endpoint.recv(16) == b"present"
            except BlockingIOError:
                break
        if requested:
            window.deiconify()
            window.present_with_time(Gdk.CURRENT_TIME)
        return True
    watch = GLib.io_add_watch(endpoint.fileno(), GLib.IO_IN, present)
    def close(*_):
        GLib.source_remove(watch)
        endpoint.close()
    window.connect("destroy",close)
