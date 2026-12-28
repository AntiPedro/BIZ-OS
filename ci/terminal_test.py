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
            check(vm, log, "help", "Available commands\n")
            check(vm, log, "version", "Bız OS Kernel v0.3\n")
            check(vm, log, [*"echo", "spc", "shift-b", "1", "x", "backspace",
                            "shift-1"], "B1!\n")
            check(vm, log, [*"ver", "tab"], "Bız OS Kernel v0.3")
            check(vm, log, ["up"], "Bız OS Kernel v0.3")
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
