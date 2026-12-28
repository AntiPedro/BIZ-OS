"""Exercise the guest's actual PS/2 path through QEMU's private stdio monitor."""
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


def main():
    log = Path(sys.argv[1])
    log.touch()
    with subprocess.Popen(sys.argv[2:], stdin=subprocess.PIPE,
                          stdout=subprocess.DEVNULL) as vm:
        try:
            expect(vm, log, 0, READY, 90)
            check(vm, log, "help", "Available commands\n")
            check(vm, log, "version", "Bız OS Kernel v0.2\n")
            check(vm, log, [*"echo", "spc", "shift-b", "1", "x", "backspace",
                            "shift-1"], "B1!\n")
            check(vm, log, "memory", "Usable at boot:")
            check(vm, log, "time", "RTC:")
            check(vm, log, "uptime", "Uptime:")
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
