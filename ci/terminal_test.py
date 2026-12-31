"""Exercise the guest's actual PS/2 path through QEMU's private stdio monitor."""
import re
import subprocess
import sys
import time
from pathlib import Path

PROMPT = "biz@os:~$ "
READY = "DESKTOP READY\n"
PAGE_BYTES = 4096
HEAP_PAGES = 4096
GUARD_BASE = 0xffff_c000_0000_0000
# Lower guard, heap, upper guard. The probe reads the last word before stack 0.
STACK_PROBE = GUARD_BASE + (HEAP_PAGES + 2) * PAGE_BYTES - 8


def expect(vm, log, offset, marker, timeout=12):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        output = log.read_bytes()[offset:].decode("utf-8", errors="replace")
        if ("PANIC:" in output and marker != "CPU halted.") or vm.poll() is not None:
            raise RuntimeError("Kernel panic or unexpected QEMU exit")
        if marker in output:
            return output
        time.sleep(0.05)
    raise TimeoutError(f"Missing serial output: {marker!r}")


def receive_uart(uart, log, marker, timeout):
    # Consume the full-duplex socket, including firmware chatter. Watching
    # a separate log without reading the socket can stall the emulated UART.
    deadline = time.monotonic() + timeout
    data = bytearray()
    with log.open("ab", buffering=0) as trace:
        while time.monotonic() < deadline:
            uart.settimeout(max(0.01, deadline - time.monotonic()))
            try:
                block = uart.recv(4096)
            except TimeoutError:
                break
            if not block:
                raise RuntimeError("COM1 disconnected")
            trace.write(block)
            data.extend(block)
            if b"PANIC:" in data:
                raise RuntimeError("Kernel panic on COM1")
            if marker.encode() in data:
                return data.decode("utf-8", errors="replace")
            if len(data) > 1024 * 1024:
                raise RuntimeError("Excessive COM1 output")
    raise TimeoutError(f"COM1 missing {marker!r} after {len(data)} bytes")


def enter(vm, keys):
    for key in [*keys, "ret"]:
        vm.stdin.write(f"sendkey {key} 30\n".encode("ascii"))
        vm.stdin.flush()
        time.sleep(0.10)


def check(vm, log, keys, expected):
    offset = log.stat().st_size
    enter(vm, keys)
    response = expect(vm, log, offset, PROMPT)
    if expected not in response:
        raise AssertionError(f"{keys}: expected {expected!r}, got {response!r}")
    return response


def probe_faults(vm, log):
    for suffix, message in [("pf", "FAULT 14 PAGE FAULT"), ("gp", "FAULT 13 GENERAL PROTECTION"),
                            ("stack", "FAULT 14 PAGE FAULT")]:
        offset = log.stat().st_size
        enter(vm, [*"probe", "minus", *suffix])
        report = expect(vm, log, offset, "CPU halted.")
        if message not in report or "RIP=" not in report or "ERR=" not in report:
            raise AssertionError(report)
        if suffix in ("pf", "stack"):
            expected = STACK_PROBE if suffix == "stack" else GUARD_BASE
            fault = re.search(r"FAULT 14 PAGE FAULT[^\n]*\bCR2=(0x[0-9a-fA-F]+)\b", report)
            if not fault or int(fault[1], 16) != expected:
                raise AssertionError(f"{suffix}: expected CR2={expected:#x}, got {report!r}")
        offset = log.stat().st_size
        vm.stdin.write(b"system_reset\n")
        vm.stdin.flush()
        expect(vm, log, offset, READY, 90)
        hotkey(vm, log)


def measure(vm, log):
    output = check(vm, log, "uptime", "Uptime:")
    result = re.search(r"Uptime: (\d+) s\nPIT ticks: (\d+)", output)
    if not result:
        raise AssertionError(output)
    return tuple(map(int, result.groups()))


def monitor(vm, command):
    vm.stdin.write((command + "\n").encode("ascii"))
    vm.stdin.flush()


def save_png(path, width, height, rgb):
    import struct
    import zlib

    def chunk(tag, data):
        return (struct.pack(">I", len(data)) + tag + data
                + struct.pack(">I", zlib.crc32(tag + data)))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    stride = width * 3
    rows = b"".join(b"\0" + rgb[i:i + stride] for i in range(0, len(rgb), stride))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                     + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def hotkey(vm, log):
    offset = log.stat().st_size
    monitor(vm, "sendkey f1 30")
    expect(vm, log, offset, "TERMINAL READY\n")


def desktop(vm, log, width, height):
    x, y, buttons = width // 2, height // 2, 0
    step = min(51, (width-16)//13)
    tile = (16*step + 8)//17
    pad = (tile + 4)//8
    gap = (484*tile + 500)//1000
    first = (width - step * 13 - 2*pad - gap) // 2 + pad + step // 2
    tray_h = tile + (156*tile+500)//1000 + (148*tile+500)//1000
    tray_y = height - tray_h - (tile+5)//10
    dock_y = tray_y + tray_h//2
    shot = pixels(vm, log, width, height, "desktop")
    if shot(first, dock_y) == shot(0, dock_y):
        raise AssertionError("Missing Dock icon")

    def move(tx, ty):
        nonlocal x, y
        while (x, y) != (tx, ty):
            dx = max(-96, min(96, tx - x))
            dy = max(-96, min(96, ty - y))
            x, y = x + dx, y + dy
            offset = log.stat().st_size
            monitor(vm, f"mouse_move {dx} {dy}")
            expect(vm, log, offset, f"DESK {x} {y} {buttons}\n")

    def button(state):
        nonlocal buttons
        buttons = state
        offset = log.stat().st_size
        monitor(vm, f"mouse_button {state}")
        return expect(vm, log, offset, f"DESK {x} {y} {state}\n")

    def click(tx, ty):
        move(tx, ty)
        return button(1) + button(0)

    def launch(index, name):
        status = click(first + index * step, dock_y)
        match = re.search(rf"FOCUS {name} (\d+) (\d+) (\d+) (\d+)", status)
        if not match:
            raise AssertionError(status)
        return tuple(map(int, match.groups()))

    move(first + step, dock_y)
    time.sleep(0.5)
    hover = pixels(vm, log, width, height, "dock-hover")
    px, py = first + step, tray_y - 5
    if hover(px, py) == shot(px, py):
        raise AssertionError("Dock did not expand on pointer hover")
    # The rounded tray has a bright upper rim and a distinct frosted interior.
    edge_x = first - step // 2 + 1
    if len({shot(edge_x, tray_y + dy) for dy in (8, 12, 19, 24, 30)}) < 2:
        raise AssertionError("Dock glass lost its tonal variation")
    move(width // 2, height // 2)
    time.sleep(0.6)
    restored = pixels(vm, log, width, height, "dock-restored")
    for dx in range(-step, 2 * step, 4):
        for dy in range(-24, step, 4):
            point = first + dx, tray_y + dy
            if restored(*point) != shot(*point):
                raise AssertionError(f"Dock left a trail at {point}")
    wx, wy, _, _ = launch(11, "Web")
    if "CLOSED" not in click(wx+17, wy+16):
        raise AssertionError("Web Dock launch/close failed")
    # Warm the window vector, then repeat the same open/close workload.
    samples = []
    for _ in range(5):
        ax,ay,_,_ = launch(7,"About")
        start = log.stat().st_size
        if "CLOSED" not in click(ax+17,ay+16):
            raise AssertionError("Close during allocation probe")
        expect(vm,log,start,"COMPOSITOR IDLE ")
        expect(vm,log,start,"FADE END")
        report=log.read_bytes()[start:].decode("utf-8",errors="replace")
        samples.append(tuple(map(int,re.findall(r"COMPOSITOR IDLE (\d+) (\d+)",report)[-1])))
    move(width//2,height//2)
    time.sleep(0.5)
    if len(set(samples[1:])) != 1:
        raise AssertionError(f"Heap or frame growth during repeated close: {samples}")
    # Reorder without opening, check the new slot, then restore it.
    for src, dest in [(2, 3), (3, 2)]:
        move(first + src * step, dock_y)
        down = button(1)
        move(first + dest * step, dock_y)
        if "FOCUS" in down + button(0):
            raise AssertionError("Dragging a Dock icon launched it")
        if src == 2:
            tx, ty, _, _ = launch(dest, "Terminal")
            if "CLOSED" not in click(tx + 17, ty + 16):
                raise AssertionError("Moved Dock icon did not launch Terminal")
    click(width - 146, 12)
    pixels(vm, log, width, height, "controls")
    result = click(width - 290, 150)
    tile = re.search(r"FOCUS Clock (\d+) (\d+)", result)
    if not tile or "CLOSED" not in click(int(tile[1])+17, int(tile[2])+16):
        raise AssertionError(result)
    click(width - 117, 12)
    pixels(vm, log, width, height, "search")
    offset = log.stat().st_size
    enter(vm, "klasor")
    result = expect(vm, log, offset, "FOCUS Folders ")
    found = re.search(r"FOCUS Folders (\d+) (\d+)", result)
    if not found or "CLOSED" not in click(int(found[1])+17, int(found[2])+16):
        raise AssertionError(result)
    # Select the two launchers, capture the marquee, then reposition one.
    move(width - 145, 34)
    button(1)
    move(width - 18, 190)
    pixels(vm, log, width, height, "selection")
    if "BOX SELECT 2" not in button(0):
        raise AssertionError("Desktop selection failed")
    start = log.stat().st_size
    monitor(vm, "sendkey ctrl-a 40")
    expect(vm, log, start, "DESKTOP ALL")
    click(128, 80)
    move(width - 58, 60)
    button(1)
    move(width - 188, 60)
    if "ICONS MOVED" not in button(0):
        raise AssertionError("Desktop drag failed")
    move(180, 146)
    if "CONTEXT OPEN" not in button(2):
        raise AssertionError("Context menu missing")
    button(0)
    move(255, 168)
    pixels(vm, log, width, height, "context")
    click(255, 146 + 7 + 3 * 29 + 12)
    start = log.stat().st_size
    monitor(vm, "sendkey ctrl-spc 40")
    time.sleep(0.4)
    enter(vm, "sum")
    expect(vm, log, start, "BIZ START sum.biz PID=")
    left, top, files_width, _ = launch(8, "Files")

    for _ in range(2):
        offset = log.stat().st_size
        monitor(vm, "sendkey tab 40")
        expect(vm, log, offset, "FILES TAB SWITCH")
        time.sleep(0.2)

    def toolbar(index):
        click(left + 144 + (2*index+1)*((files_width-156)//8)//2, top + 54)

    def submit(keys, marker):
        start = log.stat().st_size
        enter(vm, keys)
        return expect(vm, log, start, marker)

    submit([], "BIZ START sum.biz PID=")
    toolbar(3)
    submit("work", "VFS MKDIR")
    toolbar(4)
    submit("move", "VFS CREATE")
    move(left + 190, top + 102 + 2 * 24 + 11)
    button(1)
    move(left + 190, top + 102 + 24 + 11)
    if "VFS MOVE" not in button(0):
        raise AssertionError("File drop missed work directory")
    submit(["down"], "FOCUS Files")
    toolbar(6)
    submit([], "VFS TRASH")
    toolbar(4)
    submit("note", "VFS CREATE")
    toolbar(5)
    submit("draft", "VFS RENAME")
    start = log.stat().st_size
    monitor(vm, "sendkey ctrl-c 30")
    time.sleep(0.2)
    monitor(vm, "sendkey ctrl-v 30")
    expect(vm, log, start, "CLIP PASTE")
    # Select the original before editing, leaving the copy in the directory.
    monitor(vm, "sendkey up 30")
    time.sleep(0.2)
    pixels(vm, log, width, height, "files")
    start = log.stat().st_size
    result = submit([], "FOCUS Text")
    tx, ty = map(int, re.search(r"FOCUS Text (\d+) (\d+)", result).groups())
    fade = log.read_bytes().index(b"FOCUS Text", start)
    expect(vm, log, fade, "FADE END")
    # Synchronize with completed guest redraws instead of assuming TCG speed.
    for key, action, length in [
        ("b", "EDIT", 1), ("f10", "TR", 1), ("i", "EDIT", 3),
        ("f10", "US", 3), ("z", "EDIT", 4), ("ctrl-a", "SELECT", 4),
        ("ctrl-x", "CUT", 0), ("ctrl-v", "PASTE", 4),
    ]:
        start = log.stat().st_size
        monitor(vm, f"sendkey {key} 30")
        expect(vm, log, start, f"TEXT FRAME {action} {length}\n")

    if "CLOSED" in click(tx + 17, ty + 16):
        raise AssertionError("Dirty document closed without confirmation")
    # The task manager must route dirty text through the same close policy.
    mx, my, mw, _ = launch(10, "Tasks")
    click(mx + 170, my + 55)
    attempted = click(mx + mw - 65, my + 116)
    if "FOCUS Text" not in attempted or "CLOSED" in attempted:
        raise AssertionError("Tasks bypassed unsaved text protection")
    launch(10, "Tasks")
    click(mx + 60, my + 55)
    if "CLOSED" not in click(mx + 17, my + 16):
        raise AssertionError("Tasks did not return to Text")
    saved = click(tx + 220, ty + 53)
    if "VFS WRITE" not in saved or "TEXT SAVE 4 bytes" not in saved:
        raise AssertionError(saved)
    pixels(vm, log, width, height, "text")
    click(tx + 17, ty + 16)
    reopened = submit([], "FOCUS Text")
    if "VFS READ" not in reopened or "TEXT OPEN 4 bytes" not in reopened:
        raise AssertionError("Reopen bypassed VFS")
    click(tx + 17, ty + 16)
    toolbar(6)
    submit([], "VFS TRASH")
    start = log.stat().st_size
    monitor(vm, "sendkey ctrl-z 30")
    expect(vm, log, start, "VFS RESTORE")
    toolbar(6)
    submit([], "VFS TRASH")
    toolbar(0)
    toolbar(1)
    toolbar(2)
    # Root now contains the read-only sum.biz before the work directory.
    monitor(vm, "sendkey down 30")
    time.sleep(0.2)
    toolbar(6)
    submit([], "VFS TRASH")
    if "CLOSED" not in click(left + 17, top + 16):
        raise AssertionError("Files close failed")
    # Test the task manager against a real running PID, then restore the
    # minimized terminal and independently check the result with ps.
    tx, ty, _, _ = launch(2, "Terminal")
    reply = check(vm, log, [*"run", "spc", *"pulse"], "Started PID ")
    pid = re.search(r"Started PID ([0-9]+)", reply)[1]
    if "MINIMIZED" not in click(tx + 36, ty + 16):
        raise AssertionError("Terminal minimize failed")
    mx, my, mw, _ = launch(10, "Tasks")
    if "TASK PROTECTED PID=1" not in click(mx + mw - 65, my + 129):
        raise AssertionError("Kernel protection missing")
    pixels(vm, log, width, height, "tasks")
    if f"TASK STOP PID={pid}" not in click(mx + mw - 65, my + 187):
        raise AssertionError("Wrong task stopped")
    if "DEVICE PANEL OPEN" not in click(mx + 288, my + 55):
        raise AssertionError("Device panel did not open")
    pixels(vm, log, width, height, "devices")
    click(mx + 170, my + 55)
    pixels(vm, log, width, height, "task-windows")
    if "FOCUS Terminal" not in click(mx + 75, my + 116):
        raise AssertionError("Window restore failed")
    check(vm, log, "ps", f"{pid} Pulse Exited")
    launch(10, "Tasks")
    closed = click(mx + mw - 65, my + 116)
    if "FOCUS Terminal" not in closed or "CLOSED" not in closed:
        raise AssertionError("Window close through Tasks failed")
    click(mx + 60, my + 55)
    if "CLOSED" not in click(mx + 17, my + 16):
        raise AssertionError("Tasks close failed")
    left, top, w, h = launch(0, "Folders")
    pixels(vm, log, width, height, "folders")
    offset = log.stat().st_size
    enter(vm, ["home", "down"])
    selected = expect(vm, log, offset, "FOCUS About ")
    child = re.search(r"FOCUS About (\d+) (\d+)", selected)
    if not child or "CLOSED" not in click(int(child[1])+17, int(child[2])+16):
        raise AssertionError(selected)
    click(left + 58, top + 150)
    click(left + w - 32, top + 52)
    result = click(left + 245, top + 114)
    photo = re.search(r"FOCUS Photos (\d+) (\d+)", result)
    if not photo:
        raise AssertionError(result)
    pixels(vm, log, width, height, "photos")
    px, py = int(photo[1]), int(photo[2])
    for dx, dy, event in [(220, 120, "PREVIEW"), (280, 150, "ZOOM"), (40, 85, "FILES"), (40, 53, "LIBRARY")]:
        result = click(px + dx, py + dy)
        if "GALLERY " + event not in result:
            raise AssertionError((event, result))
    click(px + 17, py + 16)
    click(left + 17, top + 16)
    left, top, w, h = launch(1, "Launcher")
    pixels(vm, log, width, height, "launcher")
    result = click(left + 24 + 5 * ((w - 48) // 4) // 2, top + 108)
    clock = re.search(r"FOCUS Clock (\d+) (\d+) (\d+) (\d+)", result)
    if not clock:
        raise AssertionError(result)
    cx, cy, cw, ch = map(int, clock.groups())
    face = pixels(vm, log, width, height, "clock")
    if not any(face(cx + cw // 2 + dx, cy + ch // 2 + dy) == "ff9500"
               for dx in range(-3, 4) for dy in range(-3, 4)):
        raise AssertionError("Clock missing orange hand pivot")
    click(cx + 17, cy + 16)
    click(left + 17, top + 16)
    left, top, w, h = launch(7, "About")
    move(left + w - 2, top + h - 2)
    button(1)
    move(x + 18, y + 16)
    if "EDGE RESIZE" not in button(0):
        raise AssertionError("Resize handle failed")
    for index in range(2):
        start = log.stat().st_size
        monitor(vm, "sendkey f11 30")
        expect(vm, log, start, "FULLSCREEN TOGGLE")
        expect(vm, log, start, "FADE START")
        expect(vm, log, start, "FADE END")
        if index == 0 and pixels(vm, log, width, height, "fullscreen")(17, 16) != "ff5f57":
            raise AssertionError("Fullscreen window did not cover menu bar")
    move(left + 120, top + 18)
    button(1)
    move(x + 36, y + 24)
    dropped = button(0)
    if f"DROPPED {left + 36} {top + 24}" not in dropped:
        raise AssertionError(dropped)
    left, top = left + 36, top + 24
    if pixels(vm, log, width, height, "window")(left + 17, top + 16) != "ff5f57":
        raise AssertionError("Moved window is missing its close button")
    if "CLOSED" not in click(left + 17, top + 16):
        raise AssertionError("Close failed")
    left, top, _, _ = launch(5, "Info")
    if "MINIMIZED" not in click(left + 36, top + 16):
        raise AssertionError("Minimize failed")
    left, top, _, _ = launch(6, "Settings")
    pixels(vm, log, width, height, "settings")
    if "PREFERENCE CHANGED" not in click(left + 480, top + 102):
        raise AssertionError("Accent control missing")
    if "DAWN SELECTED" not in click(left + 110, top + 212):
        raise AssertionError("4K wallpaper selection failed")
    pixels(vm, log, width, height, "dawn")
    click(left + 290, top + 125)
    # Keep the window offset separate from the live pointer coordinates in move().
    for offset_y, name in [(65, "light"), (65, None), (401, "rgb"), (401, None)]:
        if "PREFERENCE CHANGED" not in click(left + 480, top + offset_y):
            raise AssertionError(f"Settings toggle failed at {offset_y}")
        if name:
            time.sleep(0.4)
            pixels(vm, log, width, height, name)
    if "CLOSED" not in click(left + 17, top + 16):
        raise AssertionError("Settings close failed")
    left, top, _, _ = launch(2, "Terminal")
    if "RESIZED" not in click(left + 55, top + 17):
        raise AssertionError("Maximize failed")
    if "RESIZED" not in click(6 + 55, 38 + 17):
        raise AssertionError("Restore failed")
    check(vm, log, "version", "Bız OS Kernel v0.25.0")
    pixels(vm, log, width, height, "terminal-window")
    # Open an overlapping window from the system menu, then focus the
    # exposed terminal edge. The current app's menu should target Terminal.
    click(40, 16)
    if "FOCUS About" not in click(64, 83):
        raise AssertionError("System menu did not launch About")
    if "FOCUS Terminal" not in click(left + 12, top + 55):
        raise AssertionError("Terminal did not come to front")
    click(250, 12)
    if "MINIMIZED" not in click(200, 50):
        raise AssertionError("Active window menu failed")
    launch(2, "Terminal")


def pixels(vm, log, width, height, name):
    if name in {"clock","settings","window","terminal-window","search","folders","files","launcher","context","selection","controls","text","tasks","photos","task-windows","fullscreen"}:
        time.sleep(0.35)
    path = log.parent / (name + ".ppm")
    try:
        expected = width, height
        detail = "no file"
        for attempt in range(3):
            path.unlink(missing_ok=True)
            monitor(vm, f"screendump {path}")
            for _ in range(100):
                time.sleep(0.05)
                if not path.exists():
                    continue
                parts = path.read_bytes().split(b"\n", 3)
                if len(parts) != 4:
                    detail = "incomplete PPM header"
                    continue
                if parts[0] != b"P6" or parts[2] != b"255":
                    raise AssertionError(f"Invalid QEMU PPM header: {parts[:3]!r}")
                width, height = map(int, parts[1].split())
                size = width * height * 3
                detail = f"{width}x{height}, {len(parts[3])}/{size} RGB bytes"
                if len(parts[3]) == size:
                    break
            else:
                continue
            if (width, height) != expected:
                print(f"{name}: framebuffer {expected}, QEMU capture {detail}", flush=True)
                if attempt < 2:
                    time.sleep(0.25)
                    continue
                # A VGA scanout may align a non-multiple of eight to a byte group.
                # Preserve the original image and report the mismatch separately.
                if not (name == "mode-1366x768" and expected == (1366, 768)
                        and height == 768 and width in (1360, 1368)):
                    raise AssertionError(f"Expected {expected}, got {detail}")
            if name.startswith("mode-") or name in ("devices","paint","reminders","capture","calendar","notes","wall-mode","launch-grid","overview","widgets","calculator","clock", "video", "web", "light", "rgb", "dawn", "notices", "locked", "fullscreen","selection", "context", "tasks", "task-windows", "files", "text", "controls", "search", "folders", "launcher", "photos", "desktop", "terminal-window", "dock-hover", "window", "settings"):
                save_png(Path(f"build/{name}-{width}x{height}.png"), width, height, parts[-1])
            def rgb(x, y):
                start = 3 * (y * width + x)
                return parts[-1][start:start + 3].hex()
            rgb.size = (width, height)
            return rgb
        raise TimeoutError(f"{name}: expected {expected}, QEMU capture: {detail}")
    finally:
        path.unlink(missing_ok=True)


def expected_pool_kib(width, height):
    # 16 MiB heap, eleven tables, seven guarded stacks, three private user spaces and three compositor planes plus up to 8 MiB of client surfaces.
    stack_pages = (4 + 3) * 8
    table_pages = 11 + 1 + 3 * 7
    surface = min(8 * 1024 * 1024, width * height * 4)
    canvas_pages = (width * height * 4 * 3 + surface + 4095) // 4096
    return (HEAP_PAGES + table_pages + stack_pages + canvas_pages) * 4


def graphics(vm, log, width, height):
    report = check(vm, log, "display", f"Display: {width}x{height}x32")
    stride, size = map(int, re.search(r"pitch=(\d+) bytes=(\d+)", report).groups())
    shifts = set(map(int, re.search(r"RGB shifts: (\d+)/(\d+)/(\d+)", report).groups()))
    if stride < width * 4 or stride % 4 or size != stride * height or shifts != {0, 8, 16}:
        raise AssertionError(report)
    mouse = check(vm, log, "mouse", "PS/2 mouse ID")
    background = pixels(vm, log, width, height, "desktop-edge")(0, 166)
    offset = log.stat().st_size
    enter(vm, "graphics")
    expect(vm, log, offset, "GRAPHICS READY")
    x, y = width // 2, height // 2
    before = pixels(vm, log, width, height, "before")
    for px, py in [(32, 84), (340, 84), (420, 168)]:
        if before(px, py) != "909aa3":
            raise AssertionError(f"Primitive missing at {px},{py}")
    if before(170, 92) != "45525c" or before(x, y) != "d9dce0":
        raise AssertionError("Missing fill or cursor")

    def event(command, marker):
        start = log.stat().st_size
        monitor(vm, command)
        return expect(vm, log, start, marker)

    def move(dx, dy):
        nonlocal x, y
        x = max(0, min(width - 1, x + dx))
        y = max(0, min(height - 1, y + dy))
        event(f"mouse_move {dx} {dy}", f"MOVE {x} {y}\n")

    old_x, old_y = x, y
    move(48, 48)
    after = pixels(vm, log, width, height, "after")
    if after(old_x, old_y) != "17191c" or after(x, y) != "d9dce0":
        raise AssertionError("Stale or missing pointer")
    # Keep movements below a single PS/2 packet's signed range.
    while (x, y) != (64, 230):
        move(max(-96, min(96, 64 - x)), max(-96, min(96, 230 - y)))
    # QEMU 8.2 uses L/R/M bits in both ui/console.h and hw/input/ps2.h.
    for button in (1, 2, 4):
        event(f"mouse_button {button}", f"POINTER buttons={button} wheel=0\n")
        event("mouse_button 0", "POINTER buttons=0 wheel=0\n")
    if pixels(vm, log, width, height, "focus")(32, 216) != "d9dce0":
        raise AssertionError("Layer did not receive focus")
    if "wheel=true" in mouse:
        result = event("mouse_move 0 0 1", "\n")
        if not re.search(r"wheel=-?[1-9]\d*", result):
            raise AssertionError(result)
    move(-96, -64)
    if pixels(vm, log, width, height, "edge")(0, 166) != "d9dce0":
        raise AssertionError("Pointer did not clamp to the left edge")
    check(vm, log, "exit", "TERMINAL RESTORED")
    # The desktop keeps the live cursor after exit. Move it before checking for trails.
    event("mouse_move 48 0", "DESK 48 166 0\n")
    restored = pixels(vm, log, width, height, "terminal")
    if restored(0, 166) != background or restored(48, 166) != "d9dce0":
        raise AssertionError("Desktop cursor left a trail or failed to move after exit")
    check(vm, log, "version", "Bız OS Kernel v0.25.0")
    check(vm, log, "memory", f"Frame pool used: {expected_pool_kib(width, height)} KiB")


def native_release(vm, log, boot):
    if "Display: 1920x1080x32 " not in boot or "VIEWPORT 1920x1080 scale=100" not in boot:
        raise AssertionError("Release did not boot at native 1080p")
    desktop_image = pixels(vm, log, 1920, 1080, "desktop")
    if len({desktop_image(x, 540) for x in range(0, 1920, 120)}) < 4:
        raise AssertionError("Blank release desktop")
    # Reach the middle of the 1080p tray through the real PS/2 path.
    y = 540
    for target in (1030, 540):
        while y != target:
            dy = max(-80, min(80, target-y))
            offset = log.stat().st_size
            monitor(vm, f"mouse_move 0 {dy}")
            y += dy
            expect(vm, log, offset, f"DESK 960 {y} 0\n")
        time.sleep(0.8)
        shot = pixels(vm, log, 1920, 1080, "dock-hover" if y == 1030 else "dock-restored")
        changed = sum(shot(x, row) != desktop_image(x, row)
                      for x in range(860, 1060, 4) for row in range(956, 991, 3))
        if (y == 1030 and changed < 10) or (y == 540 and changed):
            raise AssertionError(f"Unexpected Dock expansion or trail at y={y}: {changed}")
    samples = []
    for i in range(3):
        for command, marker in [("f1", "TERMINAL READY"), ("alt-f4", "CLOSED")]:
            start = log.stat().st_size
            monitor(vm, f"sendkey {command} 30")
            expect(vm, log, start, marker, 30)
            expect(vm, log, start, "FADE END", 30)
            deadline = time.monotonic() + 5
            while True:
                report = log.read_bytes()[start:].decode(errors="replace")
                if re.search(r"FADE END frames=\d+ ticks=\d+ render_ticks=\d+\n", report):
                    break
                if time.monotonic() > deadline:
                    raise AssertionError(report)
                time.sleep(0.05)
            match = re.search(r"FADE END frames=(\d+) ticks=(\d+) render_ticks=(\d+)", report)
            if not match:
                raise AssertionError(report)
            frames, ticks, cost = map(int, match.groups())
            if not frames or not ticks:
                raise AssertionError(match[0])
            samples.append(f"{command} frames={frames} elapsed_ms={ticks*10} "
                           f"animation_fps={frames*100/ticks:.2f} mean_render_ms={cost*10/frames:.2f}")
            if command == "f1" and i == 0:
                pixels(vm, log, 1920, 1080, "terminal-window")
                check(vm, log, "version", "Bız OS Kernel v0.25.0")
            time.sleep(0.3)
    Path("build/render-1080p-timings.txt").write_text("\n".join(samples)+"\n")
    print(*samples, sep="\n")
    workspace_checks(vm,log)


def workspace_checks(vm, log):
    def key(name, marker=None):
        start = log.stat().st_size
        monitor(vm, f"sendkey {name} 40")
        if marker:
            expect(vm, log, start, marker, 30)
        time.sleep(0.35)

    key("f5", "GRID OPEN")
    grid = pixels(vm, log, 1920, 1080, "launch-grid")
    # Verify that the first icon has real detail, then use the search path.
    if len({grid(x, y) for x in range(270, 350, 5) for y in range(140, 215, 5)}) < 4:
        raise AssertionError("Missing launcher icon")
    for letter in "hesap":
        key(letter)
    key("ret", "TOOL OPEN")
    for digit in ("9", "minus", "2"):
        key(digit)
    key("ret", "CALC EVALUATED")
    pixels(vm, log, 1920, 1080, "calculator")
    key("c")
    for digit in ("9", "slash", "0"):
        key(digit)
    key("ret", "CALC ERROR")
    key("alt-f4","CLOSED")
    for query, name in [("izim","paint"), ("hat", "reminders"), ("ekran", "capture"), ("takvim", "calendar"), ("notlar", "notes"), ("dinamik", "wall-mode")]:
        key("f5", "GRID OPEN")
        for letter in query:
            key(letter)
        key("ret", "TOOL OPEN")
        if name == "reminders":
            key("a")
            key("ret", "REMINDER ADDED")
            key("ret", "REMINDER TOGGLED")
        if name == "paint":
            key("backspace")
            key("z")
            key("ret","VFS WRITE")
        if name == "capture":
            key("ret","CAPTURE SAVED")
        if name == "notes":
            for letter in "biz":
                key(letter)
            key("ctrl-s", "VFS WRITE")
        if name == "calendar":
            key("right")
            key("home")
        pixels(vm, log, 1920, 1080, name)
        key("alt-f4","CLOSED")
    key("f5","GRID OPEN")
    for letter in "foto":
        key(letter)
    key("ret","FOCUS Photos")
    pixels(vm,log,1920,1080,"photos")
    key("alt-f4","CLOSED")
    key("f5","GRID OPEN")
    for letter in "web":
        key(letter)
    key("ret","FOCUS Web")
    key("ctrl-n","WEB TAB SWITCH")
    key("ctrl-n","WEB TAB SWITCH")
    key("alt-f4","CLOSED")
    key("f1", "TERMINAL READY")
    check(vm, log, "help", "Available commands")
    key("f6", "OVERVIEW OPEN")
    overview = pixels(vm, log, 1920, 1080, "overview")
    # A real Terminal preview contains text near the upper left of its client.
    # The one-window envelope is centred on (960,574), with a 30 px caption.
    colors = {overview(x, y) for x in range(620, 920, 2) for y in range(380, 490, 2)}
    if len(colors) < 8:
        raise AssertionError("Missing live terminal thumbnail")
    key("ret", "FOCUS Terminal")
    key("f7", "SPACE SWITCH")
    key("f8", "WIDGET TOGGLE")
    pixels(vm, log, 1920, 1080, "widgets")
    key("f8", "WIDGET TOGGLE")
    key("f7", "SPACE SWITCH")
    check(vm, log, "version", "Bız OS Kernel v0.25.0")
    key("alt-f4","CLOSED")


def main():
    import os
    log = Path(sys.argv[1])
    log.touch()
    with subprocess.Popen(sys.argv[2:], stdin=subprocess.PIPE,
                          stdout=subprocess.DEVNULL) as vm:
        try:
            if sys.argv[-1].endswith("file=build/serial.iso"):
                import socket
                with socket.socket(socket.AF_UNIX) as uart:
                    for _ in range(100):
                        try:
                            uart.connect(str(log.parent / "com.sock"))
                            break
                        except (FileNotFoundError, ConnectionRefusedError):
                            time.sleep(0.05)
                    else:
                        raise RuntimeError("COM1 socket missing")
                    boot = receive_uart(uart, log, READY, 90)
                    if "PS/2 unavailable, COM1 fallback" not in boot:
                        raise AssertionError("Missing keyboard fallback")
                    uart.settimeout(5)
                    for byte in b"versiox\x08n\r":
                        uart.sendall(bytes([byte]))
                        time.sleep(0.12)
                    receive_uart(uart, log, "Bız OS Kernel v0.25.0", 12)
                    monitor(vm, "quit")
                    vm.wait(timeout=10)
                return
            boot = expect(vm, log, 0, READY, 90)
            for marker in ("IDT READY", "FRAMES OK", "PAGING OK", "HEAP MULTIBANK OK", "HEAP OK", "SCHEDULER READY"):
                if marker not in boot:
                    raise AssertionError(marker)
            if sys.argv[-1].endswith("file=build/biz-os.iso"):
                native_release(vm, log, boot)
                return
            if sys.argv[-1].endswith("file=build/network.iso"):
                if not all(msg in boot for msg in ("DNS A OK","HTTP 200 OK","HTTP INVALID REJECTED")):
                    raise AssertionError("DNS or TCP/HTTP fixture failed")
                hotkey(vm, log)
                body = check(vm, log, [*"browse","spc",*"lab","dot",*"html"], "BIZ HTTP OK")
                if "hidden" in body:
                    raise AssertionError("Script leaked into visible page text")
                check(vm, log, [*"write","spc",*"next","dot",*"html","spc",*"second"], "File written")
                offset = log.stat().st_size
                enter(vm, [*"web","spc",*"lab","dot",*"html"])
                expect(vm, log, offset, "WEB PAGE LOADED")
                expect(vm, log, offset, "FOCUS Web")
                expect(vm, log, offset, "FADE END")
                pixels(vm, log, 1280, 720, "web")
                for _ in range(2):
                    toggle = log.stat().st_size
                    monitor(vm, "sendkey f11 30")
                    expect(vm, log, toggle, "FULLSCREEN TOGGLE")
                    expect(vm, log, toggle, "FADE END")
                expect(vm, log, offset, "WEB LINKS READY")
                offset = log.stat().st_size
                enter(vm, ["tab"])
                expect(vm, log, offset, "WEB PAGE LOADED")
                offset = log.stat().st_size
                monitor(vm, "sendkey left 30")
                expect(vm, log, offset, "WEB PAGE LOADED")
                expect(vm, log, offset, "WEB LINKS READY")
                offset = log.stat().st_size
                monitor(vm, "sendkey right 30")
                expect(vm, log, offset, "WEB PAGE LOADED")
                return
            if sys.argv[-1].endswith("file=build/pcm.iso"):
                hotkey(vm, log)
                check(vm, log, [*"play","spc",*"sum","dot",*"biz"], "Invalid PCM WAV")
                offset = log.stat().st_size
                check(vm, log, [*"play","spc",*"noise","dot",*"wav"], "PCM started")
                expect(vm, log, offset, "PCM STOP")
                offset = log.stat().st_size
                enter(vm, [*"video","spc",*"clip","dot","y","4","m"])
                expect(vm, log, offset, "Y4M READY")
                capture = expect(vm, log, offset, "FADE END")
                x, y, w, h = map(int, re.search(r"FOCUS Photos (\d+) (\d+) (\d+) (\d+)", capture).groups())
                sample = (x + w//2 + 30, y + h//2 + 30)
                levels = set()
                for _ in range(15):
                    time.sleep(0.15)
                    rgb = pixels(vm, log, 800, 600, "video")(*sample)
                    if rgb[:2] == rgb[2:4] == rgb[4:]:
                        levels.add(rgb)
                    if len(levels) >= 2:
                        break
                else:
                    raise AssertionError(f"Expected varying grayscale frames, got {levels}")
                monitor(vm, "sendkey spc 30")
                expect(vm, log, offset, "VIDEO TOGGLE")
                time.sleep(0.3)
                stopped = pixels(vm, log, 800, 600, "paused")(*sample)
                time.sleep(0.4)
                if stopped != pixels(vm, log, 800, 600, "paused")(*sample):
                    raise AssertionError("Video changed while paused")
                monitor(vm, "quit")
                vm.wait(timeout=10)
                return
            if sys.argv[-1].endswith("file=build/parallel4.iso"):
                if "AP runtime workers=3" not in boot or "AP DISPATCH OK" not in boot:
                    raise AssertionError(boot)
                for lane in range(4):
                    if not re.search(rf"CPU {lane} boot jobs=[1-9]\d* stolen=\d+ queued=0", boot):
                        raise AssertionError(f"Missing CPU {lane} queue")
                return
            if sys.argv[-1].endswith("file=build/parallel.iso"):
                for lane in (0,1):
                    if not re.search(rf"CPU {lane} boot jobs=[1-9]\d* stolen=\d+ queued=0", boot):
                        raise AssertionError(f"No completed dispatch for CPU {lane}")
                for marker in ("AP DISPATCH OK","SMP FONT workers=1 completed=1", "VirtIO GPU online","GPU XRGB DMA READY", "VIRTIO GPU SCANOUT OK"):
                    if marker not in boot:
                        raise AssertionError(marker)
                for key, marker, shot in [
                    ("f9", "NOTICES OPEN", "notices"),
                    ("f9", "NOTICES CLOSED", None),
                    ("f12", "SESSION SETUP", None),
                    ("2468", "SESSION LOCKED", "locked"),
                    ("1357", "SESSION DENIED", None),
                    ("2468", "SESSION RESUMED", None),
                ]:
                    offset = log.stat().st_size
                    if key.startswith("f"):
                        monitor(vm, f"sendkey {key} 30")
                    else:
                        enter(vm, key)
                    expect(vm, log, offset, marker)
                    if marker == "SESSION DENIED":
                        expect(vm, log, offset, "SESSION RETRY READY")
                    time.sleep(0.6)
                    if shot:
                        pixels(vm, log, 800, 600, shot)
                offset = log.stat().st_size
                monitor(vm, "mouse_move 33 -22")
                expect(vm, log, offset, "DESK 433 278 0")
                hotkey(vm, log)
                check(vm, log, "version", "Bız OS Kernel v0.25.0")
                check(vm, log, "whoami", "Profile owner")
                check(vm, log, [*"write","spc",*"mine","spc",*"private"], "File written")
                check(vm, log, [*"wc","spc",*"mine"], "bytes=7 newlines=0 nul=0 AP blocks=1")
                check(vm, log, [*"profile","spc",*"guest"], "Profile guest")
                check(vm, log, [*"cat","spc",*"mine"], "Cannot open local text")
                check(vm, log, [*"write","spc",*"mine","spc",*"guest"], "File written")
                check(vm, log, "ps", "Permission denied")
                check(vm, log, [*"install","spc",*"factor","dot",*"biz"], "Permission denied")
                check(vm, log, "sync", "Permission denied")
                offset = log.stat().st_size
                enter(vm, [*"profile","spc",*"owner"])
                expect(vm, log, offset, "SESSION LOCKED")
                enter(vm, "2468")
                expect(vm, log, offset, "Profile owner")
                expect(vm, log, offset, PROMPT)
                check(vm, log, [*"cat","spc",*"mine"], "private")
                offset = log.stat().st_size
                check(vm, log, "beep", "PIT channel 2 programmed")
                expect(vm, log, offset, "PIT2 STOP")
                time.sleep(0.4)
                monitor(vm, "quit")
                vm.wait(timeout=10)
                if "GPU MIRROR STOPPED" in log.read_text(errors="replace"):
                    raise AssertionError("Secondary display stopped")
                return
            mode = re.search(r"file=build/mode-(\d+x\d+)\.iso$", sys.argv[-1])
            if mode:
                requested = mode[1]
                match = re.search(r"Display: (\d+)x(\d+)x32 pitch=(\d+) bytes=(\d+)", boot)
                if not match:
                    raise AssertionError(boot)
                w, h, pitch, size = map(int, match.groups())
                if pitch < w*4 or pitch%4 or size != pitch*h:
                    raise AssertionError(match[0])
                actual = f"{w}x{h}"
                status = "native" if requested == actual else "fallback"
                if requested in ("1024x768","1920x1080") and status != "native":
                    raise AssertionError(f"{requested} booted as {actual}")
                viewport = re.search(r"VIEWPORT (\d+)x(\d+) scale=(\d+)", boot)
                vw,vh,scale = map(int, viewport.groups())
                if (vw,vh) != (w*100//scale,h*100//scale):
                    raise AssertionError(viewport[0])
                image = pixels(vm, log, w, h, "mode-"+requested)
                sw, sh = image.size
                if image.size != (w, h):
                    status = "scanout-mismatch"
                if len({image(sw*i//8,sh//2) for i in range(8)})<3:
                    raise AssertionError("Blank desktop")
                start = log.stat().st_size
                monitor(vm, "mouse_move 23 -17")
                expect(vm, log, start, f"DESK {vw//2+23} {vh//2-17} 0")
                result = f"{requested} framebuffer={actual} capture={sw}x{sh} {status} {viewport[0]}"
                print(result)
                with Path("build/render-modes.txt").open("a") as out:
                    print(result,file=out)
                return
            if sys.argv[-1].endswith("file=build/scheduler.iso"):
                for marker in ("ARCHIVE CHECK OK","IMAGE CHECK OK","AA COVERAGE OK","PAINT ROUNDTRIP OK","CALC CHECK OK", "SCHED ROUNDROBIN 4x64 OK", "SCHED REGISTERS STACK OK",
                               "SCHED IRQ WAKE OK", "SCHED EXIT REUSE OK",
                               "WEIGHTED SLICE OK", "PORT RIGHTS OK","IPC LIMIT WRAP OK", "MAILBOX FIFO OK", "PREEMPT IRQ OK", "PID LIFECYCLE OK",
                               "PORT PEER EXCHANGE OK","ZERO PAGE ISOLATION OK", "RING3 SYSCALL ISOLATION OK", "USER FAULT RECOVERY OK",
                               "BIZ VALIDATION OK", "BIZ RING3 EXIT 55 OK"):
                    if marker not in boot:
                        raise AssertionError(marker)
                hotkey(vm, log)
                def dispatches():
                    report = check(vm, log, "tasks", "TID  Kernel thread")
                    row = re.search(r"\d+  rtc  (?:Sleeping\(\d+\)|Ready)  32 KiB  (\d+)", report)
                    if not row:
                        raise AssertionError(report)
                    return int(row[1])
                check(vm, log, [*"kill", "spc", "1"], "Protected PID")
                reply = check(vm, log, [*"run", "spc", *"counter"], "Started PID ")
                pid = re.search(r"Started PID ([0-9]+)", reply)[1]
                check(vm, log, "ps", f"{pid} Counter Ready")
                first = dispatches()
                time.sleep(0.65)
                if dispatches() <= first:
                    raise AssertionError("RTC worker stalled")
                stop = [*"kill", "spc", *pid]
                check(vm, log, stop, f"Stopped PID {pid}")
                check(vm, log, stop, "No such live PID")
                check(vm, log, "ps", f"{pid} Counter Exited")
                reply = check(vm, log, [*"run", "spc", *"user"], "Started PID ")
                user = re.search(r"Started PID ([0-9]+)", reply)[1]
                time.sleep(0.5)
                report = check(vm, log, "ps", f"{user} User Exited")
                if not re.search(rf"{user} User Exited [1-9][0-9]* {user} 0\b", report):
                    raise AssertionError(report)
                reply = check(vm, log, [*"run", "spc", *"sum", "dot", *"biz"], "Started PID ")
                app = re.search(r"Started PID ([0-9]+)", reply)[1]
                report = check(vm, log, "ps", f"{app} Biz Exited")
                if not re.search(rf"{app} Biz Exited [0-9]+ 55 0\b", report):
                    raise AssertionError(report)
                return
            if sys.argv[-1].endswith("file=build/storage.iso"):
                for marker in ("PACKED SNAPSHOT OK","VFS REVOKE OK","VFS LARGE OK","TRANSFER TRASH OK","VFS OK","LAYOUT RECOVERY OK","FAT32 VOLUME READY"):
                    if marker not in boot:
                        raise AssertionError(marker)
                hotkey(vm, log)
                if os.environ.get("BIZ_RECOVERY") == "1":
                    if "DISK REOPEN" not in boot:
                        raise AssertionError("No valid snapshot found")
                    check(vm, log, [*"cat","spc",*"docs","slash",*"note"], "first")
                    return
                check(vm, log, [*"mkdir","spc",*"docs"], "Directory created")
                check(vm, log, [*"write","spc",*"docs","slash",*"old","spc",*"recover"], "File written")
                check(vm, log, [*"copy","spc",*"docs","slash",*"old","spc","slash"], "Transfer OK")
                check(vm, log, [*"mkdir","spc",*"archive"], "Directory created")
                check(vm, log, [*"move","spc",*"old","spc",*"archive"], "Transfer OK")
                check(vm, log, [*"trash","spc",*"docs","slash",*"old"], "Moved to trash")
                for content in ("first", "second"):
                    check(vm, log, [*"write","spc",*"docs","slash",*"note","spc",*content], "File written")
                    check(vm, log, "sync", "Snapshot committed")
                offset = log.stat().st_size
                monitor(vm, "system_reset")
                again = expect(vm, log, offset, READY, 90)
                if "DISK REOPEN" not in again:
                    raise AssertionError(again)
                hotkey(vm, log)
                check(vm, log, [*"cat","spc",*"docs","slash",*"note"], "second")
                check(vm, log, [*"cat","spc",*"archive","slash",*"old"], "recover")
                check(vm, log, "restore", "Restored")
                check(vm, log, [*"cat","spc",*"docs","slash",*"old"], "recover")
                check(vm, log, [*"browse","spc",*"docs","slash",*"note"], "second")
                check(vm, log, [*"calc","spc","6","spc","shift-8","spc","7"], "Result 42")
                check(vm, log, [*"install","spc",*"factor","dot",*"biz"], "Installed")
                offset = log.stat().st_size
                check(vm, log, [*"run","spc",*"factor","dot",*"biz"], "Started PID")
                expect(vm, log, offset, "APP RESULT factor.biz 720 fault=0")
                check(vm, log, [*"uninstall","spc",*"factor","dot",*"biz"], "Uninstalled")
                check(vm, log, [*"run","spc",*"factor","dot",*"biz"], "Application not found")
                return
            if sys.argv[-1].endswith("file=build/probes.iso"):
                hotkey(vm, log)
                probe_faults(vm, log)
                return
            if sys.argv[-1].endswith("file=build/small.iso"):
                desktop(vm, log, 800, 600)
                graphics(vm, log, 800, 600)
                return
            width, height = 1280, 720
            desktop(vm, log, width, height)
            graphics(vm, log, width, height)
            check(vm, log, "tasks", "  rtc  ")
            check(vm, log, "help", "Available commands\n")
            check(vm, log, [*"wc","spc",*"sum","dot",*"biz"], "AP blocks=")
            check(vm, log, "devices", "Limine framebuffer online")
            check(vm, log, "cpus", "CPU 0 boot jobs=")
            check(vm, log, "heap", f"mapped={HEAP_PAGES * PAGE_BYTES}")
            check(vm, log, "df", "quota=2097152 file_max=196608")
            check(vm, log, "version", "Bız OS Kernel v0.25.0\n")
            check(vm, log, [*"echo", "spc", "shift-b", "1", "x", "backspace",
                            "shift-1"], "B1!\n")
            check(vm, log, [*"ver", "tab"], "Bız OS Kernel v0.25.0")
            check(vm, log, ["up"], "Bız OS Kernel v0.25.0")
            check(vm, log, [*"help", "up", "down"], "Available commands")
            check(vm, log, [*"echo", "spc", "a", "c", "left", "b"], "abc\n")
            check(vm, log, [*"echo", "spc", *("a" * 90), "left", "delete", "b"],
                  "a" * 89 + "b\n")
            report = check(vm, log, "memory", "Usable at boot:")
            values = [int(n) for n in re.findall(r": (\d+) KiB", report)]
            if len(values) != 5:
                raise AssertionError(report)
            ram, usable, used, free, heap = values
            if not (ram >= usable == used + free
                    and used == expected_pool_kib(width, height)
                    and free > 0 and 0 < heap <= 16 * 1024):
                raise AssertionError(report)
            check(vm, log, "time", "RTC:")
            seconds, ticks = measure(vm, log)
            time.sleep(5)
            later, more = measure(vm, log)
            if not (4 <= later - seconds <= 10 and more > ticks):
                raise AssertionError("Timer stalled or drifted across PM wrap")
            check(vm, log, "about", "Copyright © 2026 Bız OS")
            check(vm, log, "info", "x86_64")
            check(vm, log, "colors", "Sky White Mint Gold Red")
            for _ in range(5):
                check(vm, log, "help", "Available commands")
            check(vm, log, "clear", PROMPT)

            offset = log.stat().st_size
            enter(vm, "reboot")
            expect(vm, log, offset, READY, 90)
            hotkey(vm, log)
            offset = log.stat().st_size
            enter(vm, "panic")
            panic = expect(vm, log, offset, "CPU halted.")
            if "Controlled terminal panic" not in panic or "KERNEL PANIC" not in panic:
                raise AssertionError("Wrong panic")
            offset = log.stat().st_size
            vm.stdin.write(b"system_reset\n")
            vm.stdin.flush()
            expect(vm, log, offset, READY, 90)
            hotkey(vm, log)
            enter(vm, "shutdown")
            if vm.wait(timeout=10) != 0:
                raise RuntimeError("QEMU shutdown failed")
        finally:
            if vm.poll() is None:
                vm.terminate()
                try:
                    vm.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    vm.kill()
            serial = log.read_text(encoding="utf-8", errors="replace")
            batches = [line for line in serial.splitlines() if line.startswith("RENDER ")]
            profiles = [line for line in serial.splitlines() if line.startswith("PROFILE ")]
            for line in profiles:
                values = dict((key,int(val)) for key,val in re.findall(r"(\w+)=(\d+)",line))
                if not (1 <= values["n"] <= 128 and values["min_us"] <= values["p99_us"] <= values["max_us"] and values["min_us"] <= values["avg_us"] <= values["max_us"]):
                    raise AssertionError(line)
            if batches:
                image = Path(sys.argv[-1].split("file=")[-1]).stem
                summary = profiles.copy()
                for line in batches:
                    values = dict((key,int(val)) for key,val in re.findall(r"(\w+)=(\d+)",line))
                    count = values["batches"]
                    if not 0 <= values.get("reused", -1) <= count:
                        raise AssertionError("Invalid cached frame count")
                    seconds = max(1,values["elapsed"])/100
                    summary.append(f"{line} updates_per_s={count/seconds:.2f} mean_render_ms={values['ticks']*10/count:.2f} pixels_per_update={values['pixels']//count}")
                Path(f"build/render-{image}.txt").write_text("\n".join(summary)+"\n")
            print(serial)


if __name__ == "__main__":
    main()
