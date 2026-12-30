"""Build grayscale glyph coverage and fractional advances for the freestanding kernel."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

symbols = "".join(map(chr, range(32, 127))) + "ÇçĞğİıÖöŞşÜü©âÂîÎûÛéÉèñáàßäÄ•…–‘’“”€"
root = Path("/usr/share/fonts/truetype/dejavu")
out = Path("build")
out.mkdir(exist_ok=True)
# Cache frequent UI pairs in quarter pixels. Never kern the terminal face.
kern = bytearray()
with (out / "type.bin").open("wb") as atlas, (out / "retina.bin").open("wb") as retina:
    for weight, size, baseline in [
        (420, 14, 13), (600, 14, 13),
        (0, 13, 12), (650, 18, 17), (490, 12.5, 12),
        # Menu and caption baselines share the same 14 px grid.
        (500, 14, 14), (700, 14, 14), (530, 14, 14),
    ]:
        path = out / "Inter.ttf" if weight else root / "DejaVuSansMono.ttf"
        font = ImageFont.truetype(str(path), round(size * 4))
        if weight:
            font.set_variation_by_axes([max(14, size), weight])
        table = bytearray(len(symbols)**2)
        if weight:
            for left in "AVTWYFLPRKÇĞÖÜİTofrvwy":
                for right in "AVTWYaoeıiuöüO.,-":
                    delta = round(font.getlength(left+right) - font.getlength(left) - font.getlength(right))
                    table[symbols.index(left)*len(symbols)+symbols.index(right)] = max(-8,min(4,delta)) & 255
        kern.extend(table)
        for ch in symbols:
            if ch != " ":
                assert font.getmask(ch).getbbox(), (weight, ch)
            advance = round(font.getlength(ch))
            assert 0 < advance < 96
            for phase in range(4):
                tile = Image.new("L", (96, 104))
                ImageDraw.Draw(tile).text((8+phase, baseline*4+8), ch, font=font, anchor="ls", fill=255)
                if phase < 2:
                    retina.write(tile.resize((48, 52), Image.Resampling.LANCZOS).tobytes())
                atlas.write(bytes([advance]))
                mask = tile.resize((24,26), Image.Resampling.LANCZOS)
                # Suppress ringing around stems and retain fractional advances.
                atlas.write(mask.point([max(0, min(255, round((a-4)*255/247))) for a in range(256)]).tobytes())
assert (out / "retina.bin").stat().st_size == 8 * 131 * 2 * 48 * 52
assert (out / "type.bin").stat().st_size == 8 * 131 * 4 * 625
assert len(kern) == 8*131*131
assert not any(kern[2*131*131:3*131*131])
(out / "kern.bin").write_bytes(kern)
