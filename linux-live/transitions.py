"""Feed Openbox client frames to the shared Golden Gate renderer."""
from Xlib import X, Xatom, error
from PIL import Image
from gi.repository import GdkPixbuf, GLib, Wnck
from backdrop import connection, remember
from windows import Genie, enabled

STALE = (error.XError,error.DisplayError,OSError,ValueError,AttributeError)


class Observer:
    def __init__(self,dock,screen):
        self.dock = dock
        self.clients = {}
        screen.connect("window-opened",self.add)
        screen.connect("window-closed",self.remove)
        for win in screen.get_windows():
            self.add(screen,win,False)

    def add(self,screen,win,opening=True):
        if (win.is_skip_tasklist() or win.get_window_type()!=Wnck.WindowType.NORMAL
                or win.get_xid() in self.clients or not connection()):
            return
        try:
            self.clients[win.get_xid()] = Client(self.dock,win,opening)
        except STALE:
            pass

    def remove(self,screen,win):
        item = self.clients.pop(win.get_xid(),None)
        if item:
            item.close()


class Client:
    def __init__(self,dock,win,opening):
        self.dock,self.win = dock,win
        d = connection()
        self.surface = d.create_resource_object("window",win.get_xid())
        self.alpha = d.intern_atom("_NET_WM_WINDOW_OPACITY")
        self.thumb = d.intern_atom("_BIZ_THUMBNAIL")
        self.native = bool(self.surface.get_full_property(d.intern_atom("_BIZ_NATIVE_GENIE"),Xatom.CARDINAL))
        self.animation = self.pending = self.pix = self.masked = None
        self.geometry = tuple(win.get_geometry())
        self.handlers = [win.connect("geometry-changed",self.resize),
                         win.connect("state-changed",self.state)]
        if not win.is_minimized():
            self.bind(opening and not self.native)

    def get_position(self):
        return self.geometry[:2]

    def get_screen(self):
        return self.dock.get_screen()

    def release(self):
        if self.pending:
            GLib.source_remove(self.pending)
            self.pending = None
        if self.pix:
            self.pix.free(onerror=error.CatchError())
            self.pix = None
            connection().flush()

    def stop(self):
        if self.animation:
            self.animation.destroy()
        self.unmask()

    def close(self):
        for handler in self.handlers:
            self.win.disconnect(handler)
        self.release()
        self.stop()

    def resize(self,win):
        if win.is_minimized():
            return
        old,self.geometry = self.geometry,tuple(win.get_geometry())
        if old[2:] != self.geometry[2:] and not self.pending:
            self.bind(False)

    def bind(self,reveal):
        self.release()
        from health import constrained
        if constrained():
            self.unmask()
            return
        d = connection()
        # Picom redirects the Openbox frame, not its nested client.
        frame = self.surface.query_tree().parent
        if frame.id == d.screen().root.id:
            frame = self.surface
        if reveal and enabled(self.dock) and frame.get_full_property(self.alpha,Xatom.CARDINAL) is None:
            self.masked = frame
            frame.change_property(self.alpha,Xatom.CARDINAL,32,[0],onerror=error.CatchError())
            d.flush()
        # A named pixmap retains the last frame even after unmap. No
        # polling or copying while the app is running.
        def capture():
            self.pending = None
            try:
                if self.win.is_minimized() or frame.get_attributes().map_state!=X.IsViewable:
                    return False
                self.geometry = tuple(self.win.get_geometry())
                g = frame.get_geometry()
                if g.depth not in (24,32) or not 0 < g.width*g.height <= 3200000:
                    return False
                trap = error.CatchError()
                pix = frame.composite_name_window_pixmap(onerror=trap)
                d.sync()
                if not trap.get_error():
                    self.pix = pix
                    self.size = g.width,g.height
                    if reveal:
                        self.play(True)
            except STALE:
                pass
            finally:
                if not self.animation:
                    self.unmask()
            return False
        self.pending = GLib.timeout_add(110 if reveal else 65,capture)

    def unmask(self):
        if self.masked:
            frame,self.masked = self.masked,None
            try:
                prop = frame.get_full_property(self.alpha,Xatom.CARDINAL)
                if prop and list(prop.value)==[0]:
                    frame.delete_property(self.alpha,onerror=error.CatchError())
                    connection().flush()
            except STALE:
                pass

    def state(self,win,changed,state):
        if not changed & Wnck.WindowState.MINIMIZED:
            return
        self.stop()
        if state & Wnck.WindowState.MINIMIZED:
            try:
                # Native yellow button already sent a frame. Shortcuts
                # bypassing GTK still need an animation.
                if not self.native or not self.surface.get_full_property(self.thumb,Xatom.STRING):
                    self.play(False)
            except STALE:
                pass
            finally:
                self.release()
        else:
            self.surface.delete_property(self.thumb,onerror=error.CatchError())
            connection().flush()
            self.bind(not self.native)
        self.dock.preview_window(win)

    def play(self,reverse):
        if not self.pix or not enabled(self.dock) or self.win.is_skip_tasklist():
            return
        w,h = self.size
        raw = self.pix.get_image(0,0,w,h,X.ZPixmap,0xffffffff)
        if not raw or len(raw.data)!=w*h*4:
            return
        rgb = Image.frombytes("RGB",(w,h),raw.data,"raw","BGRX")
        frame = GdkPixbuf.Pixbuf.new_from_bytes(GLib.Bytes.new(rgb.tobytes()),
                    GdkPixbuf.Colorspace.RGB,False,8,w,h,w*3)
        if not reverse:
            remember(self.win.get_xid(),frame)
        dock = self.dock
        index = next((i for i in dock.display if dock.running(i,[self.win])),1)
        tile = dock.tile
        x = round(dock.centers.get(index,dock.width/2)-tile/2)
        y = self.get_screen().get_height()-dock.margin-dock.bottom-tile
        anim = Genie(self,frame,(x,y,tile),reverse)
        anim.set_title("Biz Genie Restore" if reverse else "Biz Genie Minimize")
        def finish(*_):
            if self.animation is anim:
                self.animation = None
                self.unmask()
        def expire():
            if self.animation is anim:
                anim.destroy()
            return False
        anim.connect("destroy",finish)
        self.animation = anim
        GLib.timeout_add(1200,expire)
        anim.show_all()
