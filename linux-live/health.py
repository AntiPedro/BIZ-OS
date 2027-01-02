"""Small, guest-only signals shared between the bar, compositor and assistant."""
import os
from pathlib import Path
import time

RUNTIME = Path(os.environ.get("XDG_RUNTIME_DIR",f"/run/user/{os.getuid()}"))
PRESSURE = RUNTIME/"biz-low-memory"


def persistent():
    # A bind mount may use the same device as its parent, so check mountinfo.
    try:
        return any(row.split()[4]=="/home" and " - ext4 " in row
                   for row in Path("/proc/self/mountinfo").read_text().splitlines())
    except OSError:
        return False


def session_note():
    return ("Kişisel disk bağlı. Ev klasöründeki dosyalar ve tercihler korunur. Oturum parolası geçicidir."
            if persistent() else "Geçici oturum. Dosyalar, tercihler ve parola kapanışta silinir.")


def pressure(total,free,was_low):
    # Hysteresis keeps effects from toggling every sample on a busy desktop.
    return free < min(512,max(160,total//8)) + (144 if was_low else 0)


def update(total,free):
    low = pressure(total,free,PRESSURE.exists())
    try:
        if low:
            PRESSURE.touch(mode=0o600)
        elif PRESSURE.exists():
            PRESSURE.unlink()
    except OSError:
        pass
    return low


def constrained():
    try:
        return time.time()-PRESSURE.stat().st_mtime < 20
    except OSError:
        return False


def watch():
    from organizer import Resources
    counters = Resources()
    while True:
        try:
            data = counters.sample()
            low = update(data[1],data[2])
            counters.report(data,low)
        except (OSError,ValueError,IndexError,KeyError):
            pass
        time.sleep(5)
