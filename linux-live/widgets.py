"""Desktop cards adapted from Golden Gate shell/src/widgets.rs."""
import calendar
import json
import math
import time
from datetime import datetime
from functools import lru_cache
from pathlib import Path
from zoneinfo import ZoneInfo
import cairo
from gi.repository import GLib, Pango, PangoCairo, Gdk, Gio
from glass import background,texture
from PIL import ImageFilter
import operations as ops

SMALL, MEDIUM, GAP, RADIUS, MARGIN = 170,356,16,21,16
CITIES = (("Cupertino","America/Los_Angeles"),("Tokyo","Asia/Tokyo"),
          ("Sydney","Australia/Sydney"),("Paris","Europe/Paris"))
WHITE = (1,1,1)
GRAY = (.73,.73,.75)
INK = (.07,.07,.08)
RED = (1,.23,.19)
ORANGE = (1,.584,0)


@lru_cache(maxsize=24)
def font(size):
    return Pango.FontDescription(f"Inter Semi-Bold {size}px")


def text(cr,value,x,y,size=13,color=WHITE,align=.5):
    layout = PangoCairo.create_layout(cr)
    layout.set_font_description(font(size))
    layout.set_text(str(value),-1)
    w,h = layout.get_pixel_size()
    cr.set_source_rgb(*color)
    cr.move_to(round(x-align*w),round(y-h/2))
    PangoCairo.show_layout(cr,layout)


def dot(cr,x,y,r,color):
    cr.set_source_rgb(*color)
    cr.arc(x,y,r,0,math.tau)
    cr.fill()


def face(cr,cx,cy,r,t,ticks=True):
    dark = ticks or not 6<=t.hour<18
    fc,ink = (INK,WHITE) if dark else ((.92,.92,.93),INK)
    dot(cr,cx,cy,r,fc)
    cr.set_line_cap(cairo.LINE_CAP_ROUND)
    def hand(frac,start,end,width):
        a = frac*math.tau
        dx,dy = math.sin(a),-math.cos(a)
        cr.set_line_width(width)
        cr.move_to(cx+dx*start,cy+dy*start)
        cr.line_to(cx+dx*end,cy+dy*end)
        cr.stroke()
    if ticks:
        cr.set_source_rgba(*ink,.35)
        for i in range(60):
            if i%5:
                hand(i/60,r*.93,r*.97,max(.8,r*.012))
    nr = r*(.79 if ticks else .74)
    for i in range(1,13):
        a = i*math.pi/6
        text(cr,i,cx+math.sin(a)*nr,cy-math.cos(a)*nr,20 if ticks else 9,ink)
    mn = t.minute+t.second/60
    hr = t.hour%12+mn/60
    for fraction,length in ((hr/12,.50),(mn/60,.84)):
        hand(fraction,0,r*.14,max(1.2,r*.028))
        hand(fraction,r*.14,r*length,r*.075)
    dot(cr,cx,cy,r*.06,ink)
    cr.set_source_rgb(*ORANGE)
    hand(t.second/60,-r*.16,r*.90,max(1.,r*.018))
    dot(cr,cx,cy,r*.045,ORANGE)
    dot(cr,cx,cy,r*.017,fc)


def forecast(lat=41.0082,lon=28.9784,details=False):
    # Same six-hour forecast as widgets.rs. No IP geolocation.
    from http.client import HTTPSConnection
    conn = HTTPSConnection("api.open-meteo.com",timeout=6)
    try:
        conn.request("GET",f"/v1/forecast?latitude={float(lat)}&longitude={float(lon)}"
                     "&current=temperature_2m,weather_code,is_day&hourly=temperature_2m,weather_code,is_day"
                     "&daily=temperature_2m_max,temperature_2m_min,sunrise,sunset&timezone=auto&forecast_days=3&timeformat=unixtime")
        response = conn.getresponse()
        if response.status!=200:
            return None
        data = json.loads(response.read(256*1024))
        if details:
            return data
        current,hours,days = (data[k] for k in ("current","hourly","daily"))
        def symbol(code,day):
            return ("☀" if day else "☾") if code<2 else "☁" if code<50 else "❄" if 71<=code<=77 else "☂"
        next_hours = [(ts,round(temp),symbol(code,day)) for ts,temp,code,day in
                      zip(*(hours[k] for k in ("time","temperature_2m","weather_code","is_day"))) if ts>time.time()][:6]
        return (round(current["temperature_2m"]),symbol(current["weather_code"],current["is_day"]),
                round(days["temperature_2m_max"][0]),round(days["temperature_2m_min"][0]),
                int(days["sunrise"][0]),int(days["sunset"][0]),next_hours)
    finally:
        conn.close()


class Cards:
    options = ("Dünya Saati","Hava Durumu","Saat","Takvim","Bellek")
    @classmethod
    def settings(cls,screen):
        values = ops.load("widgets")
        if screen.get_width()>=1600 and screen.get_height()>=900:
            for key in cls.options[:-1]:
                values.setdefault(key,True)
        return values

    def __init__(self,desk):
        self.desk = desk
        self.enabled = self.settings(desk.get_screen())
        ops.STATE.mkdir(exist_ok=True,parents=True)
        self.watch = Gio.File.new_for_path(str(ops.STATE)).monitor_directory(Gio.FileMonitorFlags.NONE,None)
        self.watch.connect("changed",self.reload)
        self.timer = self.weather = None
        self.loading = False
        self.message = "Tahmin için tıkla"
        self.images = {}
        desk.connect("destroy",self.dispose)
        self.schedule()

    def reload(self,monitor,file,*_):
        if file.get_basename()=="widgets":
            self.enabled = self.settings(self.desk.get_screen())
            self.schedule()
            self.desk.queue_draw()

    def dispose(self,*_):
        if _:
            self.watch.cancel()
        if self.timer:
            GLib.source_remove(self.timer)
            self.timer = None

    def schedule(self):
        self.dispose()
        if any(self.enabled.values()):
            self.timer = GLib.timeout_add_seconds(1,self.update)

    def update(self):
        for key,x,y,w,h in self.layout():
            if key in ("Saat","Dünya Saati") or datetime.now().second==0:
                self.desk.queue_draw_area(x,y,w,h)
        return True

    def toggle(self,name):
        self.enabled[name] = not self.enabled.get(name)
        ops.save("widgets",self.enabled)
        self.schedule()
        self.desk.queue_draw()

    def menu(self):
        return [(("✓  " if self.enabled.get(k) else "")+k,lambda name=k:self.toggle(name)) for k in self.options]

    def layout(self):
        scale = min(1.25,(self.desk.w-135)/(2*MEDIUM+GAP+2*MARGIN),(self.desk.h-144)/(2*SMALL+GAP))
        right = self.desk.w-round(MARGIN*scale)-(0 if self.desk.w>=1600 else self.desk.cw+10)
        top = 30+round(MARGIN*scale)
        wide = [k for k in self.options[:2] if self.enabled.get(k)]
        small = [k for k in ("Takvim","Saat","Güneş","Bellek")
                 if (bool(self.weather) and "Hava Durumu" in wide if k=="Güneş" else self.enabled.get(k))]
        for row,keys,span in ((0,reversed(wide),MEDIUM),(int(bool(wide)),small,SMALL)):
            for i,key in enumerate(keys):
                yield (key,right-round((span+i*(span+GAP))*scale),
                       top+round(row*(SMALL+GAP)*scale),round(span*scale),round(SMALL*scale))

    def click(self,x,y):
        import documents as docs
        for key,l,t,w,h in self.layout():
            if not (l<=x<l+w and t<=y<t+h):
                continue
            if key in ("Hava Durumu","Güneş"):
                if not self.loading:
                    from preferences import async_read
                    self.loading = True
                    self.message = "Tahmin alınıyor…"
                    self.desk.queue_draw_area(l,t,w,h)
                    def done(result):
                        self.loading = False
                        self.weather = result
                        self.message = "Bağlantı yok · Yeniden dene"
                        self.desk.queue_draw()
                    async_read(self.desk,forecast,done)
            else:
                docs.launch({"Takvim":"calendar","Bellek":"monitor"}.get(key,"clock"))
            return True
        return False

    def paint(self,cr):
        from desktop import rounded,intersects
        now = datetime.now().astimezone()
        for key,x,y,w,h in self.layout():
            if not intersects((x,y,x+w,y+h),cr.clip_extents()):
                continue
            rect = x,y,w,h
            if rect not in self.images:
                img = background(self.desk).crop((x,y,x+w,y+h))
                pix = texture(img.filter(ImageFilter.GaussianBlur(14)),round(RADIUS*h/SMALL),1)
                if pix:
                    self.images[rect] = Gdk.cairo_surface_create_from_pixbuf(pix,1,None)
            cr.save()
            cr.translate(x,y)
            if rect in self.images:
                cr.set_source_surface(self.images[rect],0,0)
                cr.paint()
            cr.scale(h/SMALL,h/SMALL)
            width = MEDIUM if key in self.options[:2] else SMALL
            rounded(cr,.5,.5,width-1,SMALL-1,RADIUS)
            cr.set_source_rgba(*((.10,.22,.39,.64) if key=="Hava Durumu" else (.065,.065,.08,.67)))
            cr.fill_preserve()
            cr.set_source_rgba(1,1,1,.15)
            cr.set_line_width(1)
            cr.stroke()
            self.content(cr,key,now)
            cr.restore()

    def content(self,cr,key,now):
        if key=="Saat":
            face(cr,85,85,75,now)
        elif key=="Dünya Saati":
            for i,(city,zone) in enumerate(CITIES):
                local = now.astimezone(ZoneInfo(zone))
                cx = MEDIUM*(i+.5)/4
                face(cr,cx,58,33,local,False)
                text(cr,city,cx,108)
                text(cr,("Dün","Bugün","Yarın")[max(0,min(2,(local.date()-now.date()).days+1))],cx,125,11,GRAY)
                diff = (local.utcoffset()-now.utcoffset()).total_seconds()/3600
                text(cr,f"{diff:+g} H",cx,140,11,GRAY)
        elif key=="Takvim":
            text(cr,now.strftime("%B").upper(),16,24,12,RED,0)
            for i,day in enumerate("PPSÇPCS"):
                text(cr,day,21+i*21,43,11,GRAY)
            for row,week in enumerate(calendar.monthcalendar(now.year,now.month)):
                for col,day in enumerate(week):
                    if day:
                        x,y = 21+21*col,62+17*row
                        if day==now.day:
                            dot(cr,x,y,9,RED)
                        text(cr,day,x,y,11,WHITE if col<5 or day==now.day else GRAY)
        elif key=="Hava Durumu":
            text(cr,"İstanbul",17,23,15,WHITE,0)
            if not self.weather:
                text(cr,"☁",310,45,37)
                text(cr,self.message,17,88,17,WHITE,0)
            else:
                temp,symbol,hi,lo,_,_,hours = self.weather
                text(cr,f"{temp}°",14,59,44,WHITE,0)
                text(cr,symbol,313,32,28)
                text(cr,f"Y: {hi}°  D: {lo}°",339,65,13,WHITE,1)
                for i,(ts,deg,icon) in enumerate(hours):
                    x = 17+(MEDIUM-34)*(i+.5)/6
                    text(cr,datetime.fromtimestamp(ts,ZoneInfo("Europe/Istanbul")).strftime("%H"),x,97,11,GRAY)
                    text(cr,icon,x,119,16)
                    text(cr,f"{deg}°",x,139,12)
            text(cr,"Open-Meteo",339,158,9,GRAY,1)
        elif key=="Güneş":
            rise,setting = self.weather[4:6]
            def stamp(ts):
                return datetime.fromtimestamp(ts,ZoneInfo("Europe/Istanbul")).strftime("%H:%M")
            text(cr,"GÜN BATIMI",16,23,12,WHITE,0)
            text(cr,stamp(setting),16,52,26,WHITE,0)
            cr.set_line_width(2)
            cr.set_source_rgba(1,1,1,.65)
            def curve(t):
                return t*170,105+17*math.cos(math.tau*t)
            for i in range(101):
                cr.line_to(*curve(i/100))
            cr.stroke()
            dot(cr,*curve(max(.04,min(.96,(time.time()-rise)/max(1,setting-rise)))),5,WHITE)
            text(cr,"Gün doğumu "+stamp(rise),16,147,12,WHITE,0)
        else:
            stats = {s.split(":")[0]:int(s.split()[1]) for s in Path("/proc/meminfo").read_text().splitlines()}
            text(cr,"Bellek",85,47,15)
            text(cr,str(stats["MemAvailable"]//1024)+" MiB boş",85,92,17)
