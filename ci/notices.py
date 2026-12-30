"""Package upstream notices from the decoder sources used by Cargo on CI."""
from pathlib import Path
import os
import shutil
import tomllib

registry = Path(os.getenv("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
for pkg in packages:
    if pkg["name"] not in {"bytemuck", "simd-adler32", "zune-core", "zune-jpeg", "zune-inflate", "zune-png"}:
        continue
    name = f'{pkg["name"]}-{pkg["version"]}'
    source = next(registry.glob(f"*/{name}"))
    dest = Path("build/root/licenses") / name
    dest.mkdir(parents=True, exist_ok=True)
    for item in source.iterdir():
        if item.is_file() and (item.name == "Cargo.toml" or item.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))):
            shutil.copyfile(item, dest / item.name)
