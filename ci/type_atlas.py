"""Build grayscale glyph coverage and fractional advances for the freestanding kernel."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

symbols = "".join(map(chr, range(32, 127))) + "ÇçĞğİıÖöŞşÜü©"
root = Path("/usr/share/fonts/truetype/dejavu")
out = Path("build")
out.mkdir(exist_ok=True)
with (out / "type.bin").open("wb") as atlas:
    for face, size, baseline in [
        ("DejaVuSans", 13, 12), ("DejaVuSans-Bold", 13, 12),
        ("DejaVuSansMono", 13, 12), ("DejaVuSans-Bold", 18, 17),
        ("DejaVuSans", 12, 11),
    ]:
        font = ImageFont.truetype(str(root / (face + ".ttf")), size * 4)
        for ch in symbols:
            tile = Image.new("L", (96, 104))
            ImageDraw.Draw(tile).text((8, baseline * 4 + 8), ch, font=font, anchor="ls", fill=255)
            advance = round(font.getlength(ch))
            assert 0 < advance < 96
            atlas.write(bytes([advance]))
            atlas.write(tile.resize((24, 26), Image.Resampling.LANCZOS).tobytes())
assert (out / "type.bin").stat().st_size == 5 * 108 * 625
