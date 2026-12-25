"""Draws a saved frame as a picture, the way a terminal would show it."""
import sys
from PIL import Image, ImageDraw, ImageFont
src, dst, font = sys.argv[1:4]
L = open(src).read().split("\n"); cols, rows = map(int, L[0].split())
f = ImageFont.truetype(font, 13); cw, ch = 8, 17
im = Image.new("RGB", (cols*cw, rows*ch)); d = ImageDraw.Draw(im)
for i in range(cols*rows):
    c, *v = map(int, L[i+1].split()); x, y = i % cols*cw, i//cols*ch
    d.rectangle((x, y, x+cw-1, y+ch-1), fill=tuple(v[3:]))
    if c == 0x2580: d.rectangle((x, y, x+cw-1, y+ch//2-1), fill=tuple(v[:3]))
    elif c != 32: d.text((x, y), chr(c), font=f, fill=tuple(v[:3]))
im.save(dst)
