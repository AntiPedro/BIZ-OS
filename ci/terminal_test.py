"""Exercise the guest's actual PS/2 path through QEMU's private stdio monitor."""
import re
import subprocess
import sys
import time
from pathlib import Path

PROMPT = "biz@os:~$ "
READY = PROMPT + "\nTERMINAL READY\n"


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
    for suffix, message in [("pf", "FAULT 14 PAGE FAULT"), ("gp", "FAULT 13 GENERAL PROTECTION")]:
        offset = log.stat().st_size
        enter(vm, [*"probe", "minus", *suffix])
        report = expect(vm, log, offset, "CPU halted.")
        if message not in report or "RIP=" not in report or "ERR=" not in report:
            raise AssertionError(report)
        if suffix == "pf" and "CR2=0xffffc00000000000" not in report:
            raise AssertionError("Wrong guard address")
        offset = log.stat().st_size
        vm.stdin.write(b"system_reset\n")
        vm.stdin.flush()
        expect(vm, log, offset, READY, 90)


def measure(vm, log):
    output = check(vm, log, "uptime", "Uptime:")
    result = re.search(r"Uptime: (\d+) s\nPIT ticks: (\d+)", output)
    if not result:
        raise AssertionError(output)
    return tuple(map(int, result.groups()))


def monitor(vm, command):
    vm.stdin.write((command + "\n").encode("ascii"))
    vm.stdin.flush()


def pixels(vm, log, width, height, name):
    path = log.parent / (name + ".ppm")
    try:
        monitor(vm, f"screendump {path}")
        for _ in range(100):
            time.sleep(0.05)
            if not path.exists():
                continue
            parts = path.read_bytes().split(b"\n", 3)
            if len(parts) != 4 or len(parts[-1]) != width * height * 3:
                continue
            if parts[:3] != [b"P6", f"{width} {height}".encode(), b"255"]:
                raise AssertionError("Unexpected QEMU display mode")
            def rgb(x, y):
                start = 3 * (y * width + x)
                return parts[-1][start:start + 3].hex()
            return rgb
        raise TimeoutError("Missing QEMU PPM")
    finally:
        path.unlink(missing_ok=True)


def graphics(vm, log, width, height):
    report = check(vm, log, "display", f"Display: {width}x{height}x32")
    stride, size = map(int, re.search(r"pitch=(\d+) bytes=(\d+)", report).groups())
    shifts = set(map(int, re.search(r"RGB shifts: (\d+)/(\d+)/(\d+)", report).groups()))
    if stride < width * 4 or stride % 4 or size != stride * height or shifts != {0, 8, 16}:
        raise AssertionError(report)
    mouse = check(vm, log, "mouse", "PS/2 mouse ID")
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
    if pixels(vm, log, width, height, "terminal")(0, 166) != "000000":
        raise AssertionError("Cursor remained on terminal")
    check(vm, log, "version", "Bız OS Kernel v0.4")
    check(vm, log, "memory", "Frame pool used: 76 KiB")


def main():
    log = Path(sys.argv[1])
    log.touch()
    with subprocess.Popen(sys.argv[2:], stdin=subprocess.PIPE,
                          stdout=subprocess.DEVNULL) as vm:
        try:
            boot = expect(vm, log, 0, READY, 90)
            for marker in ("IDT READY", "FRAMES OK", "PAGING OK", "HEAP OK"):
                if marker not in boot:
                    raise AssertionError(marker)
            if sys.argv[-1].endswith("file=build/probes.iso"):
                probe_faults(vm, log)
                return
            if sys.argv[-1].endswith("file=build/small.iso"):
                graphics(vm, log, 800, 600)
                return
            graphics(vm, log, 1024, 768)
            check(vm, log, "help", "Available commands\n")
            check(vm, log, "version", "Bız OS Kernel v0.4\n")
            check(vm, log, [*"echo", "spc", "shift-b", "1", "x", "backspace",
                            "shift-1"], "B1!\n")
            check(vm, log, [*"ver", "tab"], "Bız OS Kernel v0.4")
            check(vm, log, ["up"], "Bız OS Kernel v0.4")
            check(vm, log, [*"help", "up", "down"], "Available commands")
            check(vm, log, [*"echo", "spc", "a", "c", "left", "b"], "abc\n")
            check(vm, log, [*"echo", "spc", *("a" * 90), "left", "delete", "b"],
                  "a" * 89 + "b\n")
            report = check(vm, log, "memory", "Usable at boot:")
            values = [int(n) for n in re.findall(r": (\d+) KiB", report)]
            if len(values) != 5:
                raise AssertionError(report)
            ram, usable, used, free, heap = values
            if not (ram >= usable == used + free and used == 19 * 4 and free > 0 and 0 < heap <= 64):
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
            offset = log.stat().st_size
            enter(vm, "panic")
            panic = expect(vm, log, offset, "CPU halted.")
            if "Controlled terminal panic" not in panic or "KERNEL PANIC" not in panic:
                raise AssertionError("Wrong panic")
            offset = log.stat().st_size
            vm.stdin.write(b"system_reset\n")
            vm.stdin.flush()
            expect(vm, log, offset, READY, 90)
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
            print(log.read_text(encoding="utf-8", errors="replace"))


if __name__ == "__main__":
    main()
