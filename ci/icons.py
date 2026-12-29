"""Local GPL artwork and Bız-specific fallback tiles. See assets/tahoe/NOTICE.md."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

S = 4
N = 96 * S


def box(*args):
    return tuple(round(x * S) for x in args)


def tile(top, bottom):
    image = Image.new("RGBA", (N, N))
    draw = ImageDraw.Draw(image)
    for y in range(N):
        t = y / (N - 1)
        color = tuple(round(a + (b - a) * t) for a, b in zip(top, bottom))
        draw.line((0, y, N, y), color)
    return image


def finish(image):
    mask = Image.new("L", image.size)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, N-1, N-1), 23*S, 255)
    rim = Image.new("RGBA", image.size)
    draw = ImageDraw.Draw(rim)
    draw.rounded_rectangle((1, 1, N-2, N-2), 23*S, outline=(255, 255, 255, 115), width=S)
    draw.arc(box(3, 2, 93, 30), 203, 334, (255, 255, 255, 45), S)
    image = Image.alpha_composite(image, rim)
    image.putalpha(mask)
    return image


def identity():
    im = tile((70, 210, 255), (22, 69, 226))
    d = ImageDraw.Draw(im)
    d.polygon(box(0, 70, 96, 16, 96, 96, 0, 96), "#255ee5")
    d.polygon(box(0, 93, 96, 45, 96, 96, 0, 96), "#2949c6")
    d.line(box(25, 76, 25, 20, 55, 20, 69, 34, 55, 47, 39, 47), "white", 8*S, joint="curve")
    d.line(box(39, 47, 59, 47, 73, 61, 59, 76, 21, 76), "white", 8*S, joint="curve")
    return im


def monitor():
    im = tile((82, 90, 105), (28, 35, 50))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle(box(5, 5, 91, 91), 19*S, "#0d1924")
    for i in range(18, 86, 12):
        d.line(box(11, i, 85, i), "#263741", 2)
        d.line(box(i, 11, i, 85), "#263741", 2)
    line = box(9, 56, 24, 56, 32, 40, 40, 69, 51, 22, 62, 56, 71, 46, 78, 51, 87, 51)
    glow = Image.new("RGBA", im.size)
    ImageDraw.Draw(glow).line(line, (26, 238, 174, 185), 6*S)
    im = Image.alpha_composite(im, glow.filter(ImageFilter.GaussianBlur(4*S)))
    ImageDraw.Draw(im).line(line, "#65ffca", 3*S, joint="curve")
    return im


def document():
    im = tile((247, 251, 255), (184, 203, 228))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle(box(19, 10, 77, 86), 6*S, "#ffffff", "#a2b3cc", 2*S)
    d.polygon(box(55, 10, 77, 32, 55, 32), "#9cbce6")
    for y, right in [(40, 66), (49, 66), (58, 65), (67, 50)]:
        d.rounded_rectangle(box(29, y, right, y+3), S, "#7187a6")
    return im


def executable():
    im = tile((107, 144, 245), (52, 62, 170))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle(box(14, 14, 82, 82), 17*S, outline="#d5e5ff", width=3*S)
    d.polygon(box(37, 27, 68, 48, 37, 69), "#ffffff")
    return im


with Path("build/icons.rgba").open("wb") as atlas, Path("build/icon-cache.rgba").open("wb") as cache:
    tiles = ("Terminal", identity, monitor, "Settings", "folder default", "Launchpad",
             "Clock", "Photos", "Finder", "TextEdit", "Activity Monitor", document,
             executable, "trashempty@2x", "trashfull@2x", "Safari", "Calculator", "Calendar", "Notes", "Music")
    for source in tiles:
        if isinstance(source, str):
            with Image.open(Path("assets/tahoe") / (source + ".png")) as png:
                img = png.convert("RGBA")
            img = img.crop(img.getchannel("A").getbbox())
            side = max(img.size)
            base = Image.new("RGBA", (side, side))
            base.paste(img, ((side-img.width)//2, (side-img.height)//2))
        else:
            base = finish(source())
        # A soft contact shadow follows the actual shape, including folder tabs.
        dim = base.width
        pad = max(2, dim // 22)
        layer = Image.new("RGBA", (dim+2*pad, dim+2*pad))
        silhouette = Image.new("L", layer.size)
        silhouette.paste(base.getchannel("A"), (pad, pad + pad//2))
        layer.putalpha(silhouette.filter(ImageFilter.GaussianBlur(pad * 0.62))
                       .point([round(a*0.32) for a in range(256)]))
        layer.alpha_composite(base, (pad,pad))
        base = layer
        for size in (128, 18, 21, 26, 32, 33, 34, 40, 42, 48, 52, 54, 64, 44, 46, 50, 56, 60, 72, 80, 96, 58, 90, 116):
            resized = base.resize((size, size), Image.Resampling.LANCZOS)
            if size == 128:
                atlas.write(resized.convert("RGBa").tobytes())
            else:
                cache.write(resized.tobytes())

# Monochrome context menu glyphs in a 20-unit coordinate system.
def glyph(index):
    mask = Image.new("L", (20*S, 20*S))
    d = ImageDraw.Draw(mask)

    def line(*coords):
        d.line(box(*coords), 255, round(1.55*S), joint="curve")

    def rect(*coords):
        d.rounded_rectangle(box(*coords), 2*S, outline=255, width=round(1.5*S))

    def circle(*coords):
        d.ellipse(box(*coords), outline=255, width=round(1.5*S))

    if index == 0:
        line(9, 4, 3, 4, 3, 17, 16, 17, 16, 11)
        line(8, 12, 17, 3, 11, 3)
        line(17, 3, 17, 9)
    elif index == 1:
        rect(6, 6, 17, 18)
        line(4, 13, 2, 13, 2, 2, 13, 2, 13, 4)
    elif index == 2:
        circle(2, 2, 8, 8)
        circle(2, 12, 8, 18)
        line(7, 7, 17, 16)
        line(7, 13, 17, 4)
    elif index == 3:
        rect(4, 4, 16, 18)
        rect(7, 2, 13, 6)
        line(7, 10, 13, 10)
        line(7, 13, 11, 13)
    elif index == 4:
        line(2, 5, 18, 5)
        line(7, 3, 13, 3)
        line(4, 5, 5, 17, 15, 17, 16, 5)
        for x in (8, 12):
            line(x, 8, x, 14)
    elif index == 5:
        line(3, 17, 4, 13, 14, 3, 17, 6, 7, 16, 3, 17)
        line(12, 5, 15, 8)
        line(11, 17, 18, 17)
    elif index == 6:
        for x in (3, 11):
            for y in (3, 11):
                rect(x, y, x+6, y+6)
    elif index == 7:
        d.arc(box(3, 3, 17, 17), 20, 322, 255, 2*S)
        line(11, 7, 16, 7, 16, 2)
    elif index == 8:
        circle(2, 2, 18, 18)
        line(10, 9, 10, 15)
        line(10, 5, 10, 7)
    elif index == 9:
        line(3, 17, 9, 11)
        line(5, 9, 12, 16, 12, 12, 16, 8, 18, 8, 12, 2, 12, 4, 8, 8, 5, 9)
    elif index == 10:
        line(2, 16, 2, 4, 8, 4, 10, 6, 18, 6, 18, 16, 2, 16)
        line(7, 11, 13, 11)
        line(10, 8, 10, 14)
    elif index == 11:
        rect(4, 2, 16, 18)
        line(7, 10, 13, 10)
        line(10, 7, 10, 13)
    elif index == 12:
        for x, y in ((6, 5), (13, 10), (8, 15)):
            line(2, y, x-2, y)
            circle(x-2, y-2, x+2, y+2)
            line(x+2, y, 18, y)
    else:
        rect(2, 3, 18, 17)
        line(3, 14, 8, 9, 11, 12, 14, 9, 18, 14)
        circle(11, 5, 14, 8)
    return mask.resize((18, 18), Image.Resampling.LANCZOS).tobytes()


Path("build/menu.mask").write_bytes(b"".join(glyph(i) for i in range(14)))
