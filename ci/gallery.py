"""Contact sheet of real guest captures, with requested and actual modes."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageOps

root = Path("build")
rows = [("1280x720", root/"desktop-1280x720.png"),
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
