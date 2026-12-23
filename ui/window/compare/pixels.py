# share of pixels that differ by more than 24 of 255 in any colour, per picture: pixels.py <reference> <candidate> [prefix]
import os, sys
from PIL import Image, ImageChops
a, b = sys.argv[1:3]; only = sys.argv[3] if len(sys.argv) > 3 else ''
r = []
for d, _, fs in os.walk(a):
    for f in fs:
        n = os.path.relpath(os.path.join(d, f), a)
        if not f.endswith('.png') or not n.startswith(only) or not os.path.exists(os.path.join(b, n)): continue
        x, y = Image.open(os.path.join(a, n)).convert('RGB'), Image.open(os.path.join(b, n)).convert('RGB')
        if x.size != y.size: r.append((1, n)); continue
        m = ImageChops.difference(x, y).split(); m = ImageChops.lighter(ImageChops.lighter(m[0], m[1]), m[2]).point(lambda v: 255 if v > 24 else 0)
        r.append((m.histogram()[255] / (x.size[0] * x.size[1]), n))
for s, n in sorted(r, reverse=True): print(f'{s:.4f} {n}')
