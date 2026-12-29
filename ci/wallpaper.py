from pathlib import Path
from PIL import Image

# Pack the wallpaper outside the kernel so boot requires no PNG decoder.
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
