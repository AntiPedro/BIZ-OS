"""Read only the generated numeric arrays, never execute source text."""
import json
import re
import sys
from pathlib import Path

tables = {}
source = (Path(__file__).resolve().parents[1]/"third_party/GoldenGate/shell_geometry.inc").read_text()
tables["SHELL"] = {k:int(v) for k,v in re.findall(r"const (\w+): f32 = (\d+)\.0;",source)}
tables["COLORS"] = re.findall(r"0x([0-9A-F]{6})",source)
assert len(tables["COLORS"])==9 and tables["SHELL"]["ROW_H"]==24
for line in Path(sys.argv[1]).read_text().splitlines():
    name = line.split(":")[0].split()[-1:]
    if name in (["GRID"], ["PHOTO_GRID"], ["KEYS"], ["TERM"], ["STRIPS"], ["FADE"], ["OVERVIEW"]):
        pairs = line.split("=", 1)[1].rstrip(";").replace("(", "[").replace(")", "]")
        tables[name[0]] = json.loads(pairs)
    if name and name[0] in ("METRICS", "STEP", "ZOOM", "HOP", "BAR", "LIGHTS", "PHOTO_HEADER", "RIM", "FALLOFF"):
        tables[name[0]] = json.loads(line.split("=", 1)[1].rstrip(";"))
assert len(tables["ZOOM"]) == 257 and len(tables["HOP"]) == 63
assert tables["BAR"] > 0 and len(tables["METRICS"][tables["STEP"]]) == 7
assert len(tables["PHOTO_GRID"]) == 4097 and len(tables["LIGHTS"]) == 3
print(json.dumps(tables))
