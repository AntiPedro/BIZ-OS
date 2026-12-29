"""Create a sparse CI fixture and simulate a corrupt second generation."""
import os
import struct
import sys
from pathlib import Path

path = Path(sys.argv[1])
if (os.environ.get("GITHUB_ACTIONS") != "true" or path.name != "scratch.raw"
        or path.resolve().parent.parent != Path("build").resolve()):
    raise SystemExit("Invalid CI scratch location")
if sys.argv[2:] == ["damage"]:
    if (not path.parent.name.startswith("ovmf.") or path.is_symlink()
            or not path.is_file() or path.stat().st_nlink != 1
            or path.stat().st_size != 2**32):
        raise SystemExit("Not a scratch image")
    with path.open("r+b") as disk:
        disk.seek(31 * 512)
        if disk.read(16) != b"BIZOS-CI-SCRATCH":
            raise SystemExit("Missing fixture guard")
        offset = 16424 * 512
        for generation in (1, 2):
            disk.seek(offset + (generation % 2) * 262144)
            header = disk.read(512)
            if header[:8] != b"BIZFS015" or int.from_bytes(header[16:24], "little") != generation:
                raise SystemExit("Missing generation")
        disk.seek(offset + 40)
        disk.write(bytes([header[40] ^ 1]))
    raise SystemExit(0)
with path.open("xb") as disk:
    disk.truncate(4096 * 1024 * 1024)
    def put(sector, data):
        disk.seek(sector * 512)
        disk.write(data)
    boot = bytearray(512)
    boot[:11] = b"\xeb\x58\x90BIZOS   "
    struct.pack_into("<HBHBHHBHHHIIIHHIHH", boot, 11, 512, 8, 32, 2, 0, 0, 248,
                     0, 63, 255, 0, 8388608, 8192, 0, 0, 2, 1, 6)
    boot[64:67] = bytes((128, 0, 41))
    boot[71:90] = b"NO NAME    FAT32   "
    boot[510:] = b"\x55\xaa"
    info = bytearray(512)
    info[:4] = b"RRaA"
    info[484:496] = b"rrAa"+b"\xff"*8
    info[510:] = b"\x55\xaa"
    for base in (0, 6):
        put(base, boot)
        put(base+1, info)
    put(31, b"BIZOS-CI-SCRATCH")
    fat = [0x0ffffff8, 0x0fffffff] + [
        0x0fffffff if n in (2, 66, 130) else n+1 for n in range(2, 131)]
    for base in (32, 8224):
        put(base, struct.pack("<131I", *fat))
    root = bytearray(512)
    for i in range(2):
        struct.pack_into("<11sB14xHI", root, i*32, f"DESK{i}   BIZ".encode(), 32, 3+64*i, 262144)
    put(16416, root)
