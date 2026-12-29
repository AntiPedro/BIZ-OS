"""Original Bız artwork, drawn on a 96-unit grid at four times resolution."""
from math import sin, cos, pi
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
    return image.resize((80, 80), Image.Resampling.LANCZOS).tobytes()


def terminal():
    im = tile((102, 107, 119), (28, 29, 35))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle(box(4, 4, 92, 92), 20*S, "#15171c")
    d.rounded_rectangle(box(7, 7, 89, 89), 18*S, "#202227")
    d.line(box(22, 27, 42, 45, 22, 63), "white", 6*S, joint="curve")
    d.rounded_rectangle(box(45, 61, 73, 67), 2*S, "white")
    return im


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


def settings():
    im = tile((231, 235, 242), (130, 138, 151))
    d = ImageDraw.Draw(im)
    def ring(radius, color):
        d.ellipse(box(48-radius, 48-radius, 48+radius, 48+radius), color)
    for r, color in [(41, "#eef1f6"), (39, "#555d6c"), (37, "#353b46")]:
        ring(r, color)
    for i in range(24):
        a = i*pi/12
        d.line(box(48+25*cos(a), 48+25*sin(a), 48+36*cos(a), 48+36*sin(a)), "#d7dde4", 4*S)
    for r, color in [(29, "#f5f6fa"), (26, "#929dae"), (23, "#454e5d")]:
        ring(r, color)
    for i in range(6):
        a = i*pi/3
        d.line(box(48, 48, 48+24*cos(a), 48+24*sin(a)), "#c2cad5", 6*S)
    ring(13, "#f2f4f9")
    ring(10, "#687382")
    ring(7, "#333945")
    return im


def folders():
    im = tile((102, 203, 255), (14, 100, 220))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle(box(11, 22, 45, 56), 7*S, "#ddf6ff")
    d.rounded_rectangle(box(11, 29, 85, 75), 7*S, "#ebfaff")
    d.rounded_rectangle(box(11, 39, 85, 76), 7*S, "#83daff")
    d.line(box(17, 39, 79, 39), "white", S)
    return im


def launcher():
    im = tile((255, 255, 255), (223, 225, 234))
    d = ImageDraw.Draw(im)
    for i, color in enumerate(["#24acfa", "#fa5449", "#ffbd14", "#27c56a", "#9163f4",
                               "#3796ff", "#fb9833", "#fb4573", "#455269"]):
        x, y = 15 + i % 3 * 24, 15 + i // 3 * 24
        d.rounded_rectangle(box(x, y, x+18, y+18), 5*S, color)
    return im


def clock():
    im = tile((65, 66, 70), (10, 10, 11))
    d = ImageDraw.Draw(im)
    d.ellipse(box(5, 5, 91, 91), "#fafafc")
    for i in range(60):
        a = i*pi/30
        r = 33 if i % 5 == 0 else 37
        d.line(box(48+r*cos(a), 48+r*sin(a), 48+40*cos(a), 48+40*sin(a)), "#28282a", S)
    d.line(box(30, 35, 48, 48, 72, 30), "#141414", 4*S)
    d.line(box(46, 42, 60, 81), "#ff6927", 2*S)
    d.ellipse(box(44, 44, 52, 52), "#ff6927")
    return im


def photos():
    im = tile((255, 255, 255), (237, 238, 242))
    for i, color in enumerate(["#ffa800", "#ff5722", "#eb3178", "#8c47cb",
                               "#377cff", "#00bfde", "#59c650", "#ffdc00"]):
        petal = Image.new("RGBA", im.size)
        ImageDraw.Draw(petal).ellipse(box(36, 7, 60, 48), color+"cf")
        im = Image.alpha_composite(im, petal.rotate(-45*i))
    return im


def files():
    im = tile((76, 195, 255), (15, 104, 227))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle(box(13, 18, 83, 78), 9*S, "#fafbff")
    d.rounded_rectangle(box(13, 18, 34, 78), 7*S, "#bfddff")
    for y in (32, 46, 60):
        d.rounded_rectangle(box(41, y, 73, y+4), 2*S, "#3d8ee9")
    return im


def text_editor():
    im = tile((255, 255, 255), (223, 231, 243))
    d = ImageDraw.Draw(im)
    d.rectangle(box(0, 0, 96, 23), "#ffae2a")
    for y in (36, 49, 62, 75):
        d.line(box(14, y, 82, y), "#8693a7", 2*S)
    d.line(box(41, 83, 86, 29), "#294d87", 9*S)
    return im


def tasks():
    im = tile((46, 73, 94), (13, 22, 39))
    d = ImageDraw.Draw(im)
    for i in (23, 39, 55, 71):
        d.line(box(i, 14, i, 82), "#395469", S)
        d.line(box(12, i, 84, i), "#395469", S)
    d.line(box(9, 53, 26, 53, 35, 31, 46, 70, 57, 20, 66, 53, 87, 53),
           "#67f1c8", 5*S, joint="curve")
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
    for paint in (terminal, identity, monitor, settings, folders, launcher, clock, photos, files, text_editor, tasks, document, executable):
        raw = finish(paint())
        atlas.write(raw)
        base = Image.frombytes("RGBA", (80, 80), raw)
        for side in (18, 21, 26, 34, 40, 42, 48):
            cache.write(base.resize((side, side), Image.Resampling.LANCZOS).tobytes())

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
