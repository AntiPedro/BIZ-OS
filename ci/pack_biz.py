"""Package a flat x86_64 binary for the Bız OS v1 loader."""
import argparse
from pathlib import Path
import struct
import zlib

parser = argparse.ArgumentParser()
parser.add_argument("source", type=Path)
parser.add_argument("output", type=Path)
parser.add_argument("--entry", type=int, default=0)
args = parser.parse_args()
code = args.source.read_bytes()
if not 0 <= args.entry < len(code) <= 4096 - 20:
    parser.error("invalid entry or image size")
header = struct.pack("<4sBBBBII", b"BIZ!", 1, 1, 1, 0, len(code), args.entry)
args.output.write_bytes(header + struct.pack("<I", zlib.crc32(header + code)) + code)
