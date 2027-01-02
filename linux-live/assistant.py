"""Sentez desktop window. Keep cloud conversation and local actions separate."""
import math
from threading import Event
import time

from gi.repository import Gtk, GLib, Pango
import conversation as voice
import sentez
import documents as docs
import operations as ops
from viewers import pool


def text(value,style=""):
    w = Gtk.Label(label=value,xalign=0,wrap=True,selectable=True)
    w.set_line_wrap_mode(Pango.WrapMode.WORD_CHAR)
    w.set_max_width_chars(55)
    if style:
        w.get_style_context().add_class(style)
    return w


def ribbon(_,cr):
    width,height = _.get_allocated_width(),_.get_allocated_height()
    cr.translate(width/2,height/2)
    cr.set_line_cap(1)
    t = time.monotonic()*4 if _.active else 0
    for layer,(r,g,b) in enumerate(((.26,.84,1),(.45,.50,1),(.87,.50,1))):
        for i in range(8):
            for x in range(-110,111,2):
                a = math.cos(math.pi*x/220)**2
                y = a*(17*math.sin(x*.055+layer*2+t)+6*math.sin(x*.098+t+i*.17)+i*1.2-4)
                cr.line_to(x,y)
            cr.set_source_rgba(r,g,b,.86 if i==4 else .22)
            cr.set_line_width(1.8 if i==4 else 1)
            cr.stroke()
    return True


def build(ui):
    app = ui.app
    messages = []
    options = None
    pending = None
    busy = False
    recording = None
    stop = Event()
    app.connect("destroy",lambda *_:stop.set())
    ui.body.set_spacing(12)
    wave = Gtk.DrawingArea()
    wave.set_size_request(-1,70)
    wave.active = False
    wave.connect("draw",ribbon)
    ui.body.add(wave)
    heading = text("Ne yapmak istersin?","sentez-title")
    heading.set_halign(Gtk.Align.CENTER)
    ui.body.add(heading)
    stream = Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=10)
    ui.body.add(stream)
    pane = ui.body.get_parent()
    while pane and not isinstance(pane,Gtk.ScrolledWindow):
        pane = pane.get_parent()
    def bottom(*_):
        if pane:
            adj = pane.get_vadjustment()
            adj.set_value(max(0,adj.get_upper()-adj.get_page_size()))
    stream.connect("size-allocate",bottom)
    def say(value,style="reply"):
        line = text(value,style)
        line.set_halign(Gtk.Align.END if style=="question" else Gtk.Align.START)
        stream.add(line)
        line.show()
        if len(stream.get_children())>24:
            stream.get_children()[0].destroy()
    def reset():
        messages.clear()
        for row in stream.get_children():
            row.destroy()
        say("Yerel komutlar bu bilgisayarda çalışır. Sohbet ve sesli giriş için bir hizmet bağlayabilirsin.")
    reset()
    bar = Gtk.Box(spacing=8)
    app.main.pack_start(bar,False,False,2)
    choice = Gtk.ComboBoxText()
    choice.append_text("Yerel")
    choice.append_text("Sohbet")
    choice.set_active(0)
    bar.add(choice)
    entry = Gtk.Entry(placeholder_text="Sentez’e yaz…",max_length=1000)
    bar.pack_start(entry,True,True,0)
    mic = Gtk.Button(label="Konuş")
    send = Gtk.Button(label="Gönder")
    send.get_style_context().add_class("sentez-send")
    bar.add(mic)
    bar.add(send)
    actions = Gtk.Box(spacing=8)
    actions.set_no_show_all(True)
    app.main.pack_start(actions,False,False,0)
    yes = Gtk.Button(label="Uygula")
    no = Gtk.Button(label="Vazgeç")
    actions.add(yes)
    actions.add(no)
    yes.show()
    no.show()
    listen = Gtk.CheckButton(label="Yanıtları seslendir")
    app.side.pack_end(listen,False,False,8)
    def controls():
        for w in (choice,entry,send,app.side):
            w.set_sensitive(not busy and pending is None)
        mic.set_sensitive(recording is not None or (not busy and pending is None))
        actions.set_visible(pending is not None)
        mic.set_label("Durdur" if recording is not None else "Konuş")
        if not busy and pending is None:
            entry.grab_focus()
    def animate():
        wave.queue_draw()
        return wave.active and not ui.closed
    def run(task,done,status):
        nonlocal busy
        busy = True
        controls()
        ui.status(status)
        wave.active = True
        if not ops.load("general").get("reduce"):
            GLib.timeout_add(66,animate)
        def finish(job):
            nonlocal busy,recording
            busy = False
            recording = None
            if ui.closed:
                return False
            wave.active = False
            wave.queue_draw()
            ui.status("")
            controls()
            try:
                result = job.result()
            except ValueError as exc:
                say(str(exc) if type(exc)==ValueError else "Geçersiz hizmet yanıtı.")
            except Exception:
                say("İşlem tamamlanamadı. Bağlantıyı, modeli veya ses aygıtını kontrol et.")
            else:
                done(result)
            return False
        pool.submit(task).add_done_callback(lambda job:GLib.idle_add(finish,job))
    def answer(reply):
        say(reply)
        if listen.get_active():
            run(lambda:voice.speak(reply),lambda _:None,"Seslendiriliyor…")
    def confirm(preview,fn,title="Uygula"):
        nonlocal pending
        say(preview)
        pending = fn
        yes.set_label(title)
        controls()
    def decide(_,accept):
        nonlocal pending
        task,pending = pending,None
        controls()
        if accept and task:
            task()
        else:
            say("Vazgeçildi.")
    yes.connect("clicked",decide,True)
    no.connect("clicked",decide,False)
    def local(query):
        say(query,"question")
        prompt,action = sentez.plan(query)
        if action is sentez.diagnose:
            run(action,answer,prompt)
        elif action:
            confirm(prompt,lambda:run(action,answer,"Uygulanıyor…"))
        else:
            answer(prompt)
    def submit(*_):
        query = entry.get_text().strip()
        if not query or busy or pending:
            return
        if choice.get_active()==0:
            entry.set_text("")
            local(query)
        elif not options:
            say("Sohbet için soldan Hizmet bağlantısı’nı aç.")
        else:
            say(query,"question")
            entry.set_text("")
            outgoing = [*messages,{"role":"user","content":query}]
            def receive(reply):
                messages[:] = [*outgoing,{"role":"assistant","content":reply}][-10:]
                answer(reply)
            run(lambda:voice.chat(options,outgoing),receive,"Yanıt bekleniyor…")
    def record(*_):
        nonlocal recording
        if recording is not None:
            stop.set()
            return
        if not options or not options[3]:
            say("Konuşmak için Hizmet bağlantısı’nda bir konuşma tanıma modeli belirle.")
            return
        def captured(wav):
            def received(transcript):
                entry.set_text(transcript)
                ui.status("Metni kontrol et ve Gönder’e bas.")
            confirm(f"Ses kaydını metne çevirmek için {voice.service(options[0]).hostname} adresine gönder?",
                    lambda:run(lambda:voice.transcribe(options,wav),received,"Metne çevriliyor…"),"Sesi gönder")
        stop.clear()
        recording = stop
        run(lambda:voice.listen(stop),captured,"Mikrofon açık · En fazla 8 saniye · Durdur’a basabilirsin")
    mic.connect("clicked",record)
    entry.connect("activate",submit)
    send.connect("clicked",submit)
    def picked(combo):
        remote = combo.get_active()==1
        heading.set_text("Sohbet" if remote else "Ne yapmak istersin?")
        entry.set_placeholder_text("Hizmete mesaj yaz…" if remote else "Sentez’e yaz…")
        ui.status("Mesaj ve son 5 sohbet turu hizmete gönderilir." if remote else "Yerel komutlar")
    choice.connect("changed",picked)
    def configure():
        nonlocal options
        dialog = Gtk.Dialog(title="Hizmet bağlantısı",transient_for=app,modal=True)
        dialog.get_style_context().add_class("gate")
        dialog.add_buttons("Vazgeç",Gtk.ResponseType.CANCEL,"Bağlantıyı kaldır",2,"Kullan",Gtk.ResponseType.OK)
        box = dialog.get_content_area()
        box.set_spacing(7)
        box.set_border_width(18)
        box.add(text("OpenAI uyumlu hizmet · Bağlantı bilgileri Sentez’den çıkınca silinir. Sohbette mesajlar ve son beş tur bu hizmete iletilir."))
        fields = []
        for i,title in enumerate(("API adresi (https://…/v1)","API anahtarı (isteğe bağlı)","Sohbet modeli","Konuşma tanıma modeli")):
            box.add(text(title))
            edit = Gtk.Entry(text=options[i] if options else "",visibility=i!=1,max_length=1024)
            fields.append(edit)
            box.add(edit)
        dialog.show_all()
        code = dialog.run()
        values = tuple(w.get_text().strip() for w in fields)
        dialog.destroy()
        if code==Gtk.ResponseType.OK:
            voice.service(values[0])
            options = values
        elif code==2:
            options = None
        else:
            return
        reset()
        choice.set_active(0)
        ui.status("Hizmet ayarlandı." if options else "Bağlantı kaldırıldı.")
    def history():
        items = ops.load("sentez-history").get("items",[])
        if not items:
            say("Henüz kayıtlı bir geri dönüş noktası yok.")
            return
        dlg = Gtk.Dialog(title="Tercihleri geri yükle",transient_for=app,modal=True)
        dlg.add_buttons("Vazgeç",Gtk.ResponseType.CANCEL,"Seç",Gtk.ResponseType.OK)
        group = dlg.get_content_area()
        group.set_border_width(18)
        picker = Gtk.ComboBoxText()
        for row in items:
            picker.append_text(row["time"]+"   "+row["name"])
        picker.set_active(0)
        group.add(picker)
        dlg.show_all()
        code = dlg.run()
        index = picker.get_active()
        dlg.destroy()
        if code==Gtk.ResponseType.OK:
            confirm("Bu noktadaki Dock, hareket ve gösterge tercihleri geri yüklensin mi?",
                    lambda:run(lambda:sentez.restore(index),answer,"Geri yükleniyor…"))
    ui.side("Yeni konuşma",reset)
    ui.side("Neden kasıyor?",lambda:local("Neden kasıyor?"))
    ui.side("Ses ayarları",lambda:docs.launch("settings","Ses"))
    app.side.add(text("ÇALIŞMA MODLARI","section"))
    for title,*_ in sentez.MODES.values():
        ui.side(title,lambda name=title:local(name+" modu"))
    app.side.add(text("TERCİHLER","section"))
    ui.side("Geri dönüş noktası",lambda:local("Ayarları kaydet"))
    ui.side("Geri yükle…",history)
    ui.side("Hizmet bağlantısı…",configure)
    controls()
