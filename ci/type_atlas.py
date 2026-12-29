"""Build grayscale glyph coverage and fractional advances for the freestanding kernel."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

symbols = "".join(map(chr, range(32, 127))) + "ÇçĞğİıÖöŞşÜü©â"
root = Path("/usr/share/fonts/truetype/dejavu")
out = Path("build")
out.mkdir(exist_ok=True)
with (out / "type.bin").open("wb") as atlas, (out / "retina.bin").open("wb") as retina:
    for weight, size, baseline in [
        (490, 13, 12), (660, 13, 12),
        (0, 13, 12), (650, 18, 17), (520, 12, 11),
        # Menu medium/bold at 13.5 logical pixels, desktop captions at 14.
        (500, 13.5, 13), (700, 13.5, 13), (540, 14, 13),
    ]:
        path = out / "Inter.ttf" if weight else root / "DejaVuSansMono.ttf"
        font = ImageFont.truetype(str(path), round(size * 4))
        if weight:
            font.set_variation_by_axes([max(14, size), weight])
        for ch in symbols:
            advance = round(font.getlength(ch))
            assert 0 < advance < 96
            for phase in range(4):
                tile = Image.new("L", (96, 104))
                ImageDraw.Draw(tile).text((8+phase, baseline*4+8), ch, font=font, anchor="ls", fill=255)
                if phase == 0:
                    retina.write(tile.resize((48, 52), Image.Resampling.LANCZOS).tobytes())
                atlas.write(bytes([advance]))
                atlas.write(tile.resize((24,26), Image.Resampling.BOX if size <= 14
                                        else Image.Resampling.LANCZOS).tobytes())
assert (out / "retina.bin").stat().st_size == 8 * 109 * 48 * 52
assert (out / "type.bin").stat().st_size == 8 * 109 * 4 * 625
