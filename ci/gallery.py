"""Contact sheet of real guest captures, with requested and actual modes."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageOps

root = Path("build")
rows = [("Release 1920x1080", root/"desktop-1920x1080.png"),
        ("1280x720", root/"desktop-1280x720.png"),
        ("800x600", root/"desktop-800x600.png")]
for line in (root/"render-modes.txt").read_text().splitlines():
    rows.append((line, next(root.glob("mode-"+line.split()[0]+"-*.png"))))
sheet = Image.new("RGB", (1440, 440*((len(rows)+1)//2)), "#15171a")
draw = ImageDraw.Draw(sheet)
for i,(title,path) in enumerate(rows):
    x,y = i%2*720,i//2*440
    with Image.open(path) as image:
        tile = ImageOps.contain(image,(700,400),Image.Resampling.LANCZOS)
        sheet.paste(tile,(x+(720-tile.width)//2,y+28))
    draw.text((x+10,y+7),title,fill="white")
sheet.save(root/"display-modes.png")

# Preserve the guest's original pixel grid for typography review.
for path in [root/"desktop-1280x720.png", root/"desktop-1920x1080.png"]:
    with Image.open(path) as frame:
        w,h=frame.size
        strip=Image.new("RGB",(w,400))
        strip.paste(frame.crop((0,0,w,26)),(0,0))
        strip.paste(frame.crop((w-148,26,w,400)),(w-148,26))
        strip.paste(frame.crop((w//2-420,h-110,w//2+420,h)),(0,40))
        strip.paste(frame.crop((0,0,350,26)).resize((1050,78), Image.Resampling.NEAREST),(0,170))
        strip.save(root/f"type-detail-{w}x{h}.png")

# Guard the actual guest output against missing UI layers and empty crops.
from PIL import ImageChops, ImageStat
report = []
for w,h in [(800,600),(1280,720),(1920,1080)]:
    with Image.open(root/f"desktop-{w}x{h}.png") as guest:
        assert guest.size==(w,h)
        zones = {"menu":(0,0,170,28), "dock":(w//2-230,h-60,w//2+230,h-14),
                 "caption":(w-108,40,w,150)}
        for name,box in zones.items():
            area = guest.crop(box).convert("L")
            contrast = ImageStat.Stat(area).stddev[0]
            if contrast < 5:
                raise AssertionError((name,w,h,contrast))
            # Measure neighboring pixel contrast against a blurred
            # reference. Raw measurements are not a host display capture.
            from PIL import ImageFilter
            softness = area.filter(ImageFilter.GaussianBlur(0.75))
            edge = ImageStat.Stat(ImageChops.difference(area, softness)).rms[0]
            if edge <= 0:
                raise AssertionError((name,w,h,"no edge detail"))
            report.append(f"{w}x{h} {name} luma_std={contrast:.2f} edge_rms={edge:.3f}")
for name in ("files","photos","settings","terminal-window"):
    with Image.open(root/f"{name}-1280x720.png") as frame, Image.open(root/"desktop-1280x720.png") as desk:
        diff = ImageChops.difference(frame.convert("RGB"),desk.convert("RGB"))
        if diff.crop((400,240,880,480)).getbbox() is None:
            raise AssertionError(f"Missing window: {name}")
(root/"render-visual.txt").write_text("\n".join(report)+"\n")
