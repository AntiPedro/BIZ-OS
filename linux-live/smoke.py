"""Offline desktop checks, or a separate CI-only user-network guest."""
import os
import sys
import json
from pathlib import Path
import shutil
import subprocess
import time
from PIL import Image, ImageOps, ImageChops, ImageStat

net = sys.argv[1:]==["--network"]
if net and os.environ.get("GITHUB_ACTIONS")!="true":
    raise SystemExit("Network test is CI-only")
shutil.copyfile("/usr/share/OVMF/OVMF_VARS_4M.fd", "vars.fd")
vm = subprocess.Popen([
    "qemu-system-x86_64", "-machine", "q35,usb=off", "-accel", "tcg",
    "-cpu", "max", "-smp", "2", "-m", "2048", "-nodefaults",
    "-device", "virtio-tablet-pci",
    "-audiodev","none,id=bizsound",
    "-device","ich9-intel-hda,id=audio0",
    "-device","hda-micro,bus=audio0.0,audiodev=bizsound",
    "-device","virtio-serial-pci","-chardev","file,id=events,path=events.log",
    "-device","virtserialport,chardev=events,name=org.biz.dock-test",
    "-chardev","file,id=stats,path=net-stats.log" if net else "file,id=stats,path=stats.log",
    "-device","virtserialport,chardev=stats,name=org.biz.performance",
    *(["-drive","file=test-home.qcow2,format=qcow2,if=virtio",
       "-netdev","user,id=nat0","-device","virtio-net-pci,netdev=nat0,romfile="]
      if net else ["-nic","none"]),
    "-display", "none", "-device", "VGA,vgamem_mb=64,edid=on,xres=1920,yres=1080",
    "-drive", "if=pflash,unit=0,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd",
    "-drive", "if=pflash,unit=1,format=raw,file=vars.fd",
    "-drive", "media=cdrom,format=raw,readonly=on,file=biz-linux.iso",
    "-boot", "order=d", "-serial", "file:net.log" if net else "file:serial.log", "-qmp", "stdio",
], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)


def command(name, **args):
    print(json.dumps(dict(execute=name, arguments=args)), file=vm.stdin, flush=True)
    for line in vm.stdout:
        response = json.loads(line)
        if "error" in response:
            raise RuntimeError(response)
        if "return" in response:
            return
    raise RuntimeError("QEMU exited")


def capture(name):
    command("screendump", filename="screen.ppm")
    frame = Image.open("screen.ppm").convert("RGB")
    frame.save(("net-" if net else "")+name+".png")
    return frame


def difference(a, b, box):
    return sum(ImageStat.Stat(ImageChops.difference(a, b).crop(box)).mean) / 3


try:
    assert "QMP" in json.loads(vm.stdout.readline())
    command("qmp_capabilities")
    wallpaper = Image.open("strait.png").convert("RGB")
    # Keep the boot branding available for review even after the desktop loads.
    for attempt in range(110):
        time.sleep(0.5 if attempt < 20 else 5)
        screen = capture("desktop")
        w, h = screen.size
        if attempt < 20 and (w, h) == (800, 600):
            r, g, b = screen.getpixel((96, 152))
            if b > 170 and g > 110 and b > r + 35:
                screen.save("boot-menu.png")
        if w < 640 or h < 480:
            continue
        ref = ImageOps.fit(wallpaper, screen.size)
        # The top right is occupied by desktop widgets on wide displays.
        if (difference(screen, ref, (0, 50, w//2 if w>=1600 else w, h - 100)) < 16
                and difference(screen, ref, (0, 0, w, 30)) > 12
                and difference(screen, ref, (w//2-110, h-75, w//2+110, h-18)) > 12):
            break
    else:
        raise RuntimeError("Missing desktop, top bar or dock")
    # Look for the actual blue Finder artwork at its generated slot.
    print(f"Desktop {w}x{h}", flush=True)
    if net:
        # Run the installed probe inside the guest. Its green xterm banner
        # appears only after a verified TLS connection and expected response.
        command("human-monitor-command", **{"command-line":"sendkey ctrl-alt-t"})
        for _ in range(20):
            time.sleep(1)
            before = capture("terminal")
            if sum(n for n,c in before.getcolors(w*h) if c==(17,24,39))>50000:
                break
        else:
            raise RuntimeError("Network terminal did not open")
        # Avoid the Turkish keyboard's dotless i physical key.
        for ch in ("b","n","e","t","ret"):
            command("human-monitor-command", **{"command-line":"sendkey "+ch+" 50"})
            time.sleep(.25)
        def green(frame):
            return sum(n for n,(r,g,b) in frame.getcolors(w*h) if g>100 and g>2*r and g>2*b)
        base = green(before)
        for _ in range(30):
            time.sleep(1)
            if green(capture("https"))>base+3000:
                print("Guest user network, DNS and verified HTTPS passed",flush=True)
                break
        else:
            raise RuntimeError("Guest HTTPS not verified")
        assert "home_disk=1" in Path("net-stats.log").read_text(), "Missing persistent /home"
        print("Personal volume mounted for the network guest",flush=True)
        raise SystemExit(0)
    # The fallback panel uses Papirus and has only six launchers.
    layout = json.loads(Path("layout.json").read_text())
    step = min(w//17, 64, max(layout["STEP"], w//40))
    size, _, bottom, _, margin, _, _ = layout["METRICS"][step]
    icon = Image.open("tahoe/Finder.png").convert("RGBA").resize((size, size))
    mask = icon.getchannel("A").point(lambda a: 255 if a > 240 else 0)
    assert mask.getbbox()
    x = round(w/2 - 6.5*step - size/2)
    y = h - margin - bottom - size
    for _ in range(12):
        time.sleep(1)
        crop = capture("desktop").crop((x, y, x+size, y+size))
        diff = ImageChops.difference(crop, icon.convert("RGB"))
        if max(ImageStat.Stat(diff, mask).mean) < 30:
            break
    else:
        raise RuntimeError("Golden Gate Dock icon missing or misplaced")
    def pointer(px, py):
        events = [{"type":"abs","data":{"axis":axis,"value":int(32767*pos/(span-1))}}
                  for axis, pos, span in [("x",px,w),("y",py,h)]]
        command("input-send-event", events=events)

    still = capture("rest")
    if w>=1600 and h>=900:
        if difference(still,ref,(w-220,295,w-42,470))<16:
            raise RuntimeError("Calendar widget did not appear")
    # No lens outline across the top or bottom edge. The island is
    # centered between the menu labels and the hardware indicators.
    if w>=1600:
        band = layout["BAR"]
        for x0 in (w//2-210,w//2+110):
            for edge in (0,band-1):
                line = still.crop((x0,edge,x0+90,edge+1))
                mid = still.crop((x0,band//2,x0+90,band//2+1))
                if max(ImageStat.Stat(ImageChops.difference(line,mid)).mean)>12:
                    raise RuntimeError("Visible frame around menu strip")
        if max(ImageStat.Stat(still.crop((w//2-65,6,w//2+52,band-6))).mean)>12:
            raise RuntimeError("Missing centered status island")
    pointer(w//2, y+size//2)
    for _ in range(12):
        time.sleep(1)
        hovered = capture("magnified")
        if difference(still, hovered, (w//2-110,y-24,w//2+110,y+size)) > 9:
            break
    else:
        raise RuntimeError("Dock did not magnify on pointer entry")
    pointer(w//2,h//2)
    time.sleep(2)
    command("human-monitor-command", **{"command-line":"sendkey meta_l-f8"})
    for _ in range(25):
        time.sleep(1)
        stats = capture("dock-timing")
        if difference(still, stats, (w//2-120,h//2-65,w//2+120,h//2+65)) >= 10:
            break
    else:
        raise RuntimeError("Missing Dock timing dialog")
    command("human-monitor-command", **{"command-line":"sendkey alt-f4"})
    for _ in range(15):
        time.sleep(1)
        if difference(still, capture("timing-closed"), (w//2-120,h//2-65,w//2+120,h//2+65)) < 10:
            break
    else:
        raise RuntimeError("Dock timing dialog did not close")
    command("human-monitor-command", **{"command-line": "sendkey ctrl-alt-t"})
    for _ in range(15):
        time.sleep(2)
        terminal = capture("terminal")
        dark = sum(n for n, rgb in terminal.getcolors(w*h)
                   if all(abs(x-y) <= 3 for x, y in zip(rgb, (17, 24, 39))))
        if dark > 50000:
            break
    else:
        raise RuntimeError("Terminal shortcut failed")
    def key(combo):
        command("human-monitor-command", **{"command-line": "sendkey "+combo})
        time.sleep(1)

    key("alt-f4")
    # Real QMP button edges on the virtual tablet. Hold once to prove
    # that pointer down cannot open an app, then verify release and closure.
    time.sleep(2)
    center = (w//2-135,h//2-100,w//2+135,h//2+100)

    def mouse(down,button="left"):
        command("input-send-event",events=[{"type":"btn","data":{"button":button,"down":down}}])
        time.sleep(.06)

    def click(px,py,button="left"):
        pointer(px,py)
        time.sleep(.4)
        mouse(True,button)
        mouse(False,button)
        time.sleep(1)

    def expect_change(tag,box,threshold):
        for _ in range(7):
            frame = capture(tag)
            if difference(still,frame,box)>threshold:
                return
            time.sleep(1)
        raise RuntimeError("Missing visual response: "+tag)

    def edge(dx):
        return dx if w>=1600 else w-dx
    def region(a,y0,b,y1):
        return min(edge(a),edge(b)),y0,max(edge(a),edge(b)),y1
    click(edge(63),layout["BAR"]+42)
    expect_change("desktop-selected",region(111,layout["BAR"]+70,14,layout["BAR"]+102),5)
    pointer(edge(170),layout["BAR"]+2)
    time.sleep(.4)
    mouse(True)
    pointer(edge(22),layout["BAR"]+207)
    time.sleep(1)
    expect_change("desktop-drag",region(158,layout["BAR"]+28,123,layout["BAR"]+186),6)
    mouse(False)
    time.sleep(1)
    expect_change("desktop-multiple",region(113,layout["BAR"]+178,12,layout["BAR"]+210),6)
    click(w//2,h//2)
    click(w//2,h//2,"right")
    # GTK flips the 432px menu above the cursor if the Dock reserves
    # the remaining vertical space. Verify both its height and its width.
    for _ in range(8):
        menu = capture("desktop-menu")
        def section(side,offset):
            cy = h//2+side*offset
            return difference(still,menu,(w//2+22,cy-32,w//2+392,cy+32))
        if any(min(section(side,depth) for depth in (64,260,430))>15 for side in (-1,1)):
            break
        time.sleep(.5)
    else:
        raise RuntimeError("No full-height desktop context menu above or below pointer")
    key("esc")
    click(20,layout["BAR"]//2)
    expect_change("system-menu",(27,44,165,121),15)
    key("esc")
    pointer(w//2,h//2)
    print("Desktop click, drag, multiple selection and menus passed",flush=True)

    panels = [
        ("meta_l-b","notifications",(w-405,65,w-100,340)),
        ("meta_l-x","control-center",(w-364,68,w-70,462)),
        ("meta_l-s","spotlight",(w//2-300,205,w//2+300,240))]
    if w>=1600:
        panels.insert(1,(None,"island",(w//2-158,45,w//2+158,132)))
    for combo,name,area in panels:
        if name=="notifications":
            click(w-58,layout["BAR"]//2)
        else:
            if name=="island":
                click(w//2,layout["BAR"]//2)
            else:
                key(combo)
        time.sleep(1)
        expect_change(name,area,14)
        if name=="spotlight":
            key("t")
            key("a")
            key("k")
            expect_change("spotlight-results",(w//2-280,279,w//2+240,307),12)
        key("esc")
        for _ in range(10):
            if difference(still,capture("panel-dismissed"),area)<10:
                break
            time.sleep(.5)
        else:
            raise RuntimeError("Panel failed to dismiss: "+name)
        print("Flyout passed",name,flush=True)

    # Exercise an actual menu command and its file monitor, not only popup paint.
    click(350,190,"right")
    key("home")
    key("ret")
    expect_change("new-folder-dialog",(250,100,w-250,h-100),1)
    key("ret")
    first_y = layout["BAR"]+8+3*108
    icon_box = region(93,first_y+8,33,first_y+56)
    expect_change("new-folder",icon_box,12)
    click(edge(63),first_y+32,"right")
    expect_change("folder-actions",region(249,first_y+55,136,first_y+148),9)
    key("esc")
    pointer(edge(63),first_y+32)
    mouse(True)
    pointer(edge(219),first_y+32)
    time.sleep(1)
    mouse(False)
    pointer(w//2,h//2)
    time.sleep(1)
    expect_change("folder-moved",region(249,first_y+8,189,first_y+56),12)
    click(w//2,h//2)
    print("Created a folder from the desktop menu, opened item actions and moved the icon",flush=True)

    for clicks, case in [(1,"single"),(2,"double")]:
        pointer(w//2-step//2,y+size//2)
        time.sleep(2)
        for _ in range(clicks):
            mouse(True)
            if clicks==1:
                time.sleep(1)
                if difference(still,capture("held"),center)>10:
                    raise RuntimeError("Application opened before mouse release")
            mouse(False)
        pointer(w//2,h//2)
        for _ in range(25):
            time.sleep(1)
            if difference(still,capture(case+"-click"),center)>22:
                break
        else:
            raise RuntimeError("Dock did not open app on "+case+" click")
        time.sleep(3)
        key("alt-f4")
        for _ in range(15):
            time.sleep(1)
            if difference(still,capture(case+"-close"),center)<10:
                break
        else:
            raise RuntimeError("Duplicate window after "+case+" click")
        time.sleep(2)
        settled = capture(case+"-settled")
        calendar_box = (w//2-step//2-size//2,y,w//2-step//2+size//2,y+size)
        if difference(still,settled,calendar_box)>18:
            raise RuntimeError("Dock changed the pinned tile after "+case+" click")
        if difference(still,settled,center)>=10:
            raise RuntimeError("Late duplicate after "+case+" click")
        print("Dock",case,"click: one close restored desktop",flush=True)
    for shortcut, title in [("meta_l-e", "files"), ("meta_l-p", "photos"),
                            ("meta_l-n", "notes"), ("meta_l-a", "settings"),
                            ("meta_l-spc", "launcher"), ("meta_l-t", "vte"),
                            ("meta_l-c", "calculator"), ("meta_l-d", "editor"),
                            ("meta_l-k", "clock"), ("meta_l-f6", "calendar"),
                            ("meta_l-f7", "monitor"), ("meta_l-tab", "overview")]:
        before = capture("before")
        key(shortcut)
        stable = 0
        for _ in range(20):
            time.sleep(1)
            after = capture(title)
            visible = difference(before, after, (w//2-100, h//2-100, w//2+100, h//2+100)) > 22
            if title == "settings":
                # Both the sidebar and the content pane must be painted.
                for dx in (-390, 280):
                    x = w//2 + dx
                    visible &= difference(before, after, (x-45, h//2-90, x+45, h//2+90)) > 22
            stable = stable + 1 if visible else 0
            if stable >= 2:
                print("Visible:", title, flush=True)
                break
        else:
            raise RuntimeError("No window for "+title)
        if title == "settings":
            # Navigate through the actual live-session shortcut to the same
            # settings instance, preserving its existing window and history.
            key("meta_l-f9")
            for _ in range(12):
                time.sleep(.7)
                dock_page = capture("dock-settings")
                if difference(after,dock_page,(w//2-220,h//2-240,w//2+470,h//2+220))>5:
                    break
            else:
                raise RuntimeError("Dock settings page did not appear")
        if title == "files":
            click(w//2-110,h//2,"right")
            for _ in range(8):
                opened = capture("files-menu")
                if difference(after,opened,(w//2-105,h//2+5,w//2+76,h//2+75))>5:
                    break
                time.sleep(.5)
            else:
                raise RuntimeError("No Finder context menu")
            key("esc")
            # A CSD inset must not create an opaque Arc frame around the sidebar.
            inset = after.crop((w//2-530, h//2-120, w//2-510, h//2+120))
            if sum(count for count,rgb in inset.getcolors(4800)
                   if max(abs(a-b) for a,b in zip(rgb,(45,51,62))) < 3) > 4200:
                raise RuntimeError("Unexpected thick GTK frame")
            command("human-monitor-command", **{"command-line":"sendkey ctrl-m"})
            time.sleep(.22)
            capture("genie")
            time.sleep(1.5)
            if difference(before, capture("minimized"), (w//4,h//4,3*w//4,3*h//4)) >= 10:
                raise RuntimeError("Genie minimize did not return to desktop")
            key("alt-tab")
            for _ in range(10):
                if difference(after, capture("restored"), (w//4,h//4,3*w//4,3*h//4)) < 10:
                    break
                time.sleep(1)
            else:
                raise RuntimeError("Cannot restore files")
        if title == "vte":
            # A blank VTE widget or error dialog must not count as a working shell.
            # seq 100 prints enough lines to fill the terminal, also on Turkish Q.
            for char in ("s", "e", "q", "spc", "1", "0", "0", "ret"):
                command("human-monitor-command", **{"command-line": "sendkey "+char+" 50"})
                time.sleep(0.2)
            for _ in range(10):
                time.sleep(1)
                output = capture("vte-output")
                changed = ImageChops.difference(after, output).convert("L")
                changed = changed.crop((0, h//2-140, w//2, h//2+140))
                if sum(changed.histogram()[45:]) > 400:
                    break
            else:
                raise RuntimeError("VTE did not render shell output")
        key("alt-f4")
        for _ in range(12):
            if difference(before, capture("returned"), (w//4, h//4, 3*w//4, 3*h//4)) < 10:
                break
            time.sleep(1)
        else:
            raise RuntimeError("Window failed to close: "+title)

    # Move the centre-left tile across two neighbours. Release must never
    # launch it. Drag it up again to remove it, then check the new left edge.
    def drag(start,end,tag):
        pointer(*start)
        time.sleep(1)
        mouse(True)
        for i in range(1,9):
            pointer(*(round(a+(b-a)*i/8) for a,b in zip(start,end)))
            time.sleep(.12)
        time.sleep(.6)
        capture(tag+"-held")
        mouse(False)
        pointer(w//2,h//2)
        time.sleep(2)
        frame = capture(tag)
        if difference(still,frame,center)>10:
            raise RuntimeError("Drag opened application: "+tag)
        return frame

    pos = w//2-step//2,y+size//2
    dest = pos[0]+2*step,pos[1]
    moved = drag(pos,(w//2+step,dest[1]),"dock-move")
    def slot(frame,cx):
        return frame.crop((cx-size//2,y,cx-size//2+size,y+size))
    region = (0,0,size,size)
    if difference(slot(still,pos[0]),slot(moved,dest[0]),region)>18:
        raise RuntimeError("Dock reorder did not place the selected tile")
    removed = drag(dest,(dest[0],h-220),"dock-remove")
    if difference(slot(still,round(w/2-6.5*step)),slot(removed,w//2-6*step),region)>18:
        raise RuntimeError("Dock did not close the gap after removal")
    print("Dock drag reorder and drag-out passed",flush=True)
    key("meta_l-spc")
    calendar = Image.open("tahoe/Calendar.png").convert("RGBA").resize((72,72))
    opaque = calendar.getchannel("A").point(lambda a:255 if a>245 else 0)
    for _ in range(15):
        app_grid = capture("launchpad-pin")
        # Locate the calendar art in the third column, second line. Use
        # the guest pixels instead of assuming a specific GTK theme height.
        score,cx,cy = min((sum(ImageStat.Stat(ImageChops.difference(
            app_grid.crop((px-36,py-36,px+36,py+36)),calendar.convert("RGB")),opaque).mean)/3,px,py)
            for px in range(w//2+56,w//2+124,4) for py in range(h//2-152,h//2-42,4))
        if score<25:
            break
        time.sleep(1)
    else:
        raise RuntimeError("Launchpad Calendar not found")
    print(f"Calendar at {cx},{cy} (error {score:.1f}), dragging to {pos}",flush=True)
    pointer(cx,cy)
    time.sleep(2)
    grid_at_rest = capture("calendar-hover")
    click(cx,cy,"right")
    menu_area = (cx+8,cy+8,cx+145,cy+54)
    for _ in range(10):
        if difference(grid_at_rest,capture("launcher-options"),menu_area)>10:
            print("Launchpad tile context menu visible",flush=True)
            key("esc")
            break
        time.sleep(.5)
    else:
        raise RuntimeError("No launcher context menu over Calendar")
    # Escape dismisses a separate X11 grab. Synchronize on the restored
    # tile, so a slow popup unmap cannot consume the next button press.
    pointer(cx-10,cy-8)
    time.sleep(.4)
    stable = 0
    for _ in range(12):
        dismissed = capture("launcher-returned")
        stable = stable+1 if difference(grid_at_rest,dismissed,menu_area)<5 else 0
        if stable>=2:
            break
        time.sleep(.4)
    else:
        raise RuntimeError("Launcher popup did not return control to its tile")
    mouse(True)
    time.sleep(.5)
    for k in range(1,17):
        pointer(round(cx+(pos[0]-cx)*k/16),round(cy+(pos[1]-cy)*k/16))
        time.sleep(.14)
        if k==8:
            capture("calendar-drag")
    time.sleep(1)
    capture("dock-insert")
    mouse(False)
    time.sleep(2)
    pointer(w//2,h//2)
    for _ in range(10):
        time.sleep(1)
        restored = capture("dock-pinned")
        if min(difference(slot(still,pos[0]),slot(restored,pos[0]+k*step),region)
               for k in range(-5,7))<=18 and difference(slot(still,round(w/2-6.5*step)),
                                                        slot(restored,round(w/2-6.5*step)),region)<=18:
            break
    else:
        raise RuntimeError("Launchpad drag did not re-pin the Calendar")
    print("Launchpad to Dock drag passed",flush=True)
    # Exercise Firefox in the offline 2 GiB guest. Only the last JS frame
    # paints the result bar. No live accounts or external sites are involved.
    key("meta_l-f10")
    for _ in range(60):
        time.sleep(2)
        browser = capture("firefox-check")
        if sum(n for n,(r,g,b) in browser.getcolors(w*h)
               if abs(r-8)<3 and abs(g-118)<3 and abs(b-89)<3)>11000:
            print("Firefox offline canvas workload completed",flush=True)
            break
    else:
        raise RuntimeError("Firefox did not complete the offline frame test")
    time.sleep(6)
    reports = Path("stats.log").read_text().splitlines()
    samples = [dict(field.split("=") for field in s.split()) for s in reports if "oom_kills=" in s]
    assert any(s["cpu_pct"].isdigit() and 0<=int(s["cpu_pct"])<=100 and
               0<int(s["available_mib"])<=int(s["ram_mib"]) for s in samples),reports[-2:]
    assert int(samples[-1]["zram_mib"])>0,samples[-1]
    assert samples[-1]["oom_kills"]=="0",samples[-1]
    assert samples[-1]["home_disk"]=="0",samples[-1]
    print("Guest resources:",samples[-1],flush=True)
    assert any(s.get("hda_duplex")=="1" for s in samples),samples[-1]
    print("Guest HDA playback and non-monitor capture endpoints detected",flush=True)
finally:
    if vm.poll() is None:
        vm.terminate()
        vm.wait(timeout=10)
    if Path("events.log").exists():
        events = Path("events.log").read_text(errors="replace").splitlines()
        times = [s for s in events if s.startswith("clisse-frame ")]
        if times:
            print("GTK Dock timing (frame intervals, FPS, mean ms, p99 ms)",flush=True)
            print(*times,sep="\n",flush=True)
        print(*[s for s in events if not s.startswith("clisse-frame ")][-45:],sep="\n",flush=True)
