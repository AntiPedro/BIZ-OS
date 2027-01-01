"""One activation target per app and X11 session, including cold start."""
import os
import socket
import struct
from gi.repository import GLib, Gdk


def claim(name, message=b"present"):
    # Linux abstract sockets disappear on exit. Bind before constructing any
    # widgets, so a second request during startup queues on the first process.
    address = f"\0biz.live.{os.getuid()}.{os.getenv('DISPLAY')}.{name}"
    endpoint = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
    endpoint.setblocking(False)
    endpoint.setsockopt(socket.SOL_SOCKET,socket.SO_PASSCRED,1)
    try:
        endpoint.bind(address)
    except OSError as exc:
        import errno
        if exc.errno != errno.EADDRINUSE:
            raise
        try:
            endpoint.sendto(message, address)
        except BlockingIOError:
            pass
        except ConnectionRefusedError:
            endpoint.bind(address)
            return endpoint
        endpoint.close()
        raise SystemExit(0)
    return endpoint


def notify(name,message):
    return send(name,b'open:'+message.encode())


def send(name,payload):
    address = f"\0biz.live.{os.getuid()}.{os.getenv('DISPLAY')}.{name}"
    with socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM) as channel:
        channel.settimeout(.04)
        try:
            channel.sendto(payload,address)
        except OSError:
            return False
    return True


def listen(endpoint, window, handler=None,raise_window=True):
    def present(*_):
        requested = False
        for _ in range(32):
            try:
                msg,control,flags,_ = endpoint.recvmsg(8192,socket.CMSG_SPACE(12))
                if flags or not any(level==socket.SOL_SOCKET and kind==socket.SCM_CREDENTIALS
                             and struct.unpack("3i",data)[1]==os.getuid() for level,kind,data in control):
                    continue
                if msg==b"minimize":
                    if hasattr(window,"genie"):
                        from windows import shrink
                        shrink(window)
                    continue
                if handler and msg.startswith(b"open:"):
                    handler(os.fsdecode(msg[5:]))
                requested = True
            except BlockingIOError:
                break
        if requested and raise_window:
            window.deiconify()
            window.present_with_time(Gdk.CURRENT_TIME)
        return True
    watch = GLib.io_add_watch(endpoint.fileno(), GLib.IO_IN, present)
    def close(*_):
        GLib.source_remove(watch)
        endpoint.close()
    window.connect("destroy",close)
