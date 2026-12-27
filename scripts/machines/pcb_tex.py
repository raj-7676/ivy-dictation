"""A circuit board as pictures: traces in bundles with 45 degree bends, vias, white print. tex/pcb_{trace,gold,print}.png"""
import random, math
from PIL import Image, ImageDraw, ImageFont
S = 4096; r = random.Random(5)
tr = Image.new('L', (S, S), 0); go = Image.new('L', (S, S), 0); pr = Image.new('L', (S, S), 0); dt, dg, dp = map(ImageDraw.Draw, (tr, go, pr))
D = [(1, 0), (.7071, .7071), (0, 1), (-.7071, .7071), (-1, 0), (-.7071, -.7071), (0, -1), (.7071, -.7071)]
for b in range(260):
    n = r.choice((2, 3, 4, 6, 8, 12, 16)); gap = r.choice((13, 15, 18)); w = r.choice((5, 6, 7)); k = r.randrange(0, 8, 2) if r.random() < .8 else r.randrange(8); x, y = r.uniform(0, S), r.uniform(0, S)
    legs = [(k, r.uniform(150, 900))]
    for _ in range(r.randint(1, 4)): k = (k + r.choice((-1, 1))) % 8; legs.append((k, r.uniform(80, 700)))
    val = r.randint(120, 255)
    for i in range(n):
        pts = []; o = (i - n / 2) * gap; px, py = x, y
        for j, (k, L) in enumerate(legs):
            d = D[k]; nx, ny = -d[1], d[0]
            if j == 0: pts.append((px + nx * o, py + ny * o))
            else:
                d0 = D[legs[j - 1][0]]; mx, my = -d0[1] + nx, d0[0] + ny; m = 2 / (mx * mx + my * my); pts.append((px + mx * o * m, py + my * o * m))
            px += d[0] * L; py += d[1] * L
        d = D[legs[-1][0]]; pts.append((px - d[1] * o, py + d[0] * o)); dt.line(pts, fill=val, width=w, joint='curve')
        for e in (pts[0], pts[-1]):
            dt.ellipse([e[0] - 9, e[1] - 9, e[0] + 9, e[1] + 9], fill=255); dg.ellipse([e[0] - 8, e[1] - 8, e[0] + 8, e[1] + 8], fill=255); dg.ellipse([e[0] - 4, e[1] - 4, e[0] + 4, e[1] + 4], fill=0)
for _ in range(1500):
    x, y = r.uniform(0, S), r.uniform(0, S); q = r.choice((6, 7, 9)); dg.ellipse([x - q, y - q, x + q, y + q], fill=255); dg.ellipse([x - q / 2, y - q / 2, x + q / 2, y + q / 2], fill=0)
f = ImageFont.truetype('C:/Windows/Fonts/consola.ttf', 30)
for _ in range(420):
    x, y = r.uniform(0, S), r.uniform(0, S); t = r.choice('CRLUQDJ') + str(r.randint(1, 999)); dp.text((x, y), t, font=f, fill=230)
    if r.random() < .5: w, h = r.choice(((40, 22), (60, 34), (90, 50))); dp.rectangle([x, y + 38, x + w, y + 38 + h], outline=230, width=3)
for n, i in (('trace', tr), ('gold', go), ('print', pr)): i.resize((2048, 2048), Image.LANCZOS).save(f'tex/pcb_{n}.png')
