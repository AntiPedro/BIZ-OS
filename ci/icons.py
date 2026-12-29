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


with Path("build/icons.rgba").open("wb") as atlas:
    for paint in (terminal, identity, monitor, settings, folders, launcher, clock, photos, files, text_editor, tasks):
        atlas.write(finish(paint()))
