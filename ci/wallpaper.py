from pathlib import Path
from PIL import Image, ImageOps

# Build the cover and its gallery mip directly from the full-size original.
with Image.open("assets/baker-beach.jpg") as source:
    assert source.size == (6240,4160)
    for w,h,name in [(3840,2160,"bridge"), (320,180,"bridge-small")]:
        tile = ImageOps.fit(source.convert("RGB"), (w,h), method=Image.Resampling.LANCZOS)
        Path(f"build/{name}.rgb").write_bytes(tile.tobytes())

# Retain the original PNG for the archive.
with Image.open("assets/strait.png") as source:
    assert source.size == (1672, 941)
    Path("build/strait.rgb").write_bytes(source.convert("RGB").tobytes())

# Original 4K landscape encoded as six height curves, not an RGB bitmap.
from math import sin
from struct import pack
with Path("build/ridges.bin").open("wb") as out:
    for layer in range(6):
        for x in range(3840):
            u = x / 3840
            y = 930 + 176*layer + sum(
                155 * sin((7+layer)*u*2**k + layer*4.3 + k*k) / 2**k
                for k in range(8))
            out.write(pack("<H", round(y)))

# Small, deterministic test fixtures for the freestanding decoders.
for ext in ("png","jpg"):
    Image.new("RGB",(16,12),(222,75,35)).save(f"build/sample.{ext}.bin", format="JPEG" if ext=="jpg" else "PNG")
