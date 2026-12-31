"""Read only the generated numeric arrays, never execute source text."""
import json
import sys
from pathlib import Path

tables = {}
for line in Path(sys.argv[1]).read_text().splitlines():
    name = line.split(":")[0].split()[-1:]
    if name and name[0] in ("METRICS", "STEP", "ZOOM", "HOP", "BAR"):
        tables[name[0]] = json.loads(line.split("=", 1)[1].rstrip(";"))
assert len(tables["ZOOM"]) == 257 and len(tables["HOP"]) == 63
assert tables["BAR"] > 0 and len(tables["METRICS"][tables["STEP"]]) == 7
print(json.dumps(tables))
