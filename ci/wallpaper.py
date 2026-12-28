from pathlib import Path
from PIL import Image

# Pack the wallpaper outside the kernel so boot requires no PNG decoder.
with Image.open("assets/strait.png") as source:
    assert source.size == (1672, 941)
    Path("build/strait.rgb").write_bytes(source.convert("RGB").tobytes())
