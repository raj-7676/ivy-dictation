"""The processor and the graphics card, part by part (own models, no brand). Writes machines.blend: collections 'chip' and 'card', parts keep their own names."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib import HERE
start(samples=96, light='studio_small_09', ground=(.02, .018, .016))
sc = bpy.context.scene
COL = {k: bpy.data.collections.new(k) for k in ('chip', 'card')}
for c in COL.values(): sc.collection.children.link(c)
R = random.Random(3)

# ---- materials ----
def board(name, base, line, scale):
    m = mat(name, rough=.42, coat=.35, coatr=.25); n = N(m); b = bsdf(m); tc = n('ShaderNodeTexCoord'); mp = n('ShaderNodeMapping'); mp.inputs['Scale'].default_value = (scale,) * 3; n.to(tc.outputs['Object'], mp.inputs[0])
    def t(k): x = n('ShaderNodeTexImage'); x.image = image(f'{HERE}/tex/pcb_{k}.png', True); n.to(mp.outputs[0], x.inputs[0]); return x.outputs[0]
    up = n.map(n('ShaderNodeSeparateXYZ', {'Vector': n('ShaderNodeNewGeometry').outputs['Normal']}).outputs[2], .3, .6); tr, go, pr = (n.math('MULTIPLY', t(k), up) for k in ('trace', 'gold', 'print')); c = n.mix(tr, base, line); c = n.mix(pr, c, (.62, .62, .58)); n.to(n.mix(go, c, (.83, .56, .22)), b.inputs['Base Color']); n.to(go, b.inputs['Metallic'])
    bp = n('ShaderNodeBump', {'Strength': .25, 'Distance': .004}); n.to(tr, bp.inputs['Height']); n.to(bp.outputs[0], b.inputs['Normal']); return m
def brushed(name, color, rough=.3, amount=.12, scale=(3, 260, 3), aniso=.0):
    m = mat(name, color=color, metal=1., rough=rough, aniso=aniso); n = N(m); tc = n('ShaderNodeTexCoord'); mp = n('ShaderNodeMapping'); mp.inputs['Scale'].default_value = scale; n.to(tc.outputs['Object'], mp.inputs[0])
    x = n('ShaderNodeTexNoise', {'Scale': 1.5, 'Detail': 6.}); n.to(mp.outputs[0], x.inputs['Vector']); n.to(n.map(x.outputs[0], .3, .7, rough - amount, rough + amount, False), bsdf(m).inputs['Roughness'])
    bp = n('ShaderNodeBump', {'Strength': .06, 'Distance': .002}); n.to(x.outputs[0], bp.inputs['Height']); n.to(bp.outputs[0], bsdf(m).inputs['Normal']); return m
def plastic(name, color, rough=.45, grain=.05):
    m = mat(name, color=color, rough=rough, spec=.4); n = N(m); tc = n('ShaderNodeTexCoord'); x = n('ShaderNodeTexNoise', {'Scale': 240., 'Detail': 2.}); n.to(tc.outputs['Object'], x.inputs['Vector']); bp = n('ShaderNodeBump', {'Strength': grain, 'Distance': .004}); n.to(x.outputs[0], bp.inputs['Height']); n.to(bp.outputs[0], bsdf(m).inputs['Normal']); return m
pcb = board('pcb', (.010, .016, .015), (.030, .052, .046), .62); sub = board('substrate', (.012, .035, .022), (.035, .095, .055), .8)
nickel = brushed('nickel', (.80, .78, .74), .27, .07, (90, 90, 90)); alu = brushed('alu', (.70, .71, .72), .30); steel = brushed('steel', (.62, .62, .61), .34); copper = brushed('copper', (.86, .40, .22), .25, .08, (30, 30, 30))
dark = plastic('shroud', (.021, .021, .023), .48); mid = brushed('gunmetal', (.16, .16, .17), .38, .1, (2, 200, 2)); black = plastic('black', (.008, .008, .009), .4); rubber = plastic('fan', (.013, .013, .014), .36, .02)
gold = mat('gold', color=(.95, .62, .24), metal=1., rough=.24); tin = mat('tin', color=(.75, .75, .74), metal=1., rough=.35); ceram = mat('ceramic', color=(.30, .22, .15), rough=.5); mirror = mat('die', color=(.22, .24, .28), metal=.9, rough=.05); grey = mat('choke', color=(.10, .10, .105), rough=.55)
ink = mat('engraving', color=(.20, .195, .19), metal=.5, rough=.6); orange = mat('accent', color=(.95, .24, .015), rough=.32, coat=.6, emit=(1., .28, .02), glow=.0)
grass = bpy.data.materials  # keeps the names reachable

def rounded(name, x, y, z, r, m, col, seg=8, notch=()):
    """A plate with round corners, optional notches (x, y, w, h) cut into its edges."""
    v = []
    for cx, cy, a in ((x / 2 - r, y / 2 - r, 0), (-x / 2 + r, y / 2 - r, 90), (-x / 2 + r, -y / 2 + r, 180), (x / 2 - r, -y / 2 + r, 270)):
        for i in range(seg + 1): t = math.radians(a + 90 * i / seg); v.append((cx + r * math.cos(t), cy + r * math.sin(t)))
    n = len(v); o = mesh(name, [(*p, -z / 2) for p in v] + [(*p, z / 2) for p in v], [tuple(range(n - 1, -1, -1)), tuple(range(n, 2 * n))] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)], m, col=col)
    for a, b, w, h in notch: cut(o, box('t', (w, h, z * 3), (a, b, 0)))
    return o
def text(t, size, loc, m, col, h=.0006, align='LEFT', rot=0):
    c = bpy.data.curves.new('text', 'FONT'); c.body = t; c.size = size; c.extrude = 0; c.fill_mode = 'FRONT' if hasattr(c, 'fill_mode') and False else c.fill_mode; c.align_x = align; c.font = bpy.data.fonts.load('C:/Windows/Fonts/arial.ttf', check_existing=True); o = link(bpy.data.objects.new('text', c), col); o.location = loc; o.rotation_euler[2] = rot; c.materials.append(m); return bake_text(o, col)
def bake_text(o, col):
    g = bpy.context.evaluated_depsgraph_get(); d = bpy.data.meshes.new_from_object(o.evaluated_get(g)); n = link(bpy.data.objects.new('engraving', d), col); n.location = o.location; n.rotation_euler = o.rotation_euler; bpy.data.objects.remove(o); return n

# ---- processor: 2 x 2, lies on z = 0 ----
C = COL['chip']
b = rounded('chip_board', 2., 2., .09, .05, sub, C, notch=((-1, .52, .10, .07), (1, .52, .10, .07), (-1, -.40, .10, .07), (1, -.40, .10, .07))); b.location.z = .045; bev(b, .006, 2)
pads = []; caps = []; ends = []
for side in range(4):
    a = side * math.pi / 2; ca, sa = math.cos(a), math.sin(a)
    def put(l, x, y, sx, sy, z, h): l.append(((ca * x - sa * y, sa * x + ca * y, z), (sx, sy, h) if side % 2 == 0 else (sy, sx, h)))
    for i in range(34): put(pads, -.86 + i * .052, -.955, .030, .045, .091, .003)
    for i in range(22):
        if 4 < i < 17 and side % 2 == 0: continue
        x = -.80 + i * .076; put(caps, x, -.872, .026, .042, .103, .024); put(ends, x, -.853, .028, .012, .103, .026); put(ends, x, -.891, .028, .012, .103, .026)
boxes('chip_pads', *zip(*pads), gold, C); boxes('chip_caps', *zip(*caps), ceram, C); boxes('chip_ends', *zip(*ends), tin, C)
low = rounded('chip_flange', 1.62, 1.62, .055, .07, nickel, C, notch=((-.81, 0, .10, .55), (.81, 0, .10, .55))); low.location.z = .118; bev(low, .012, 3)
lid = rounded('chip_lid', 1.36, 1.36, .125, .10, nickel, C); lid.location.z = .205; bev(lid, .020, 4)
e = [text('PROCESSOR', .118, (-.52, .32, .2684), ink, C), text('3.60 GHz   L1  20 MB', .064, (-.52, .20, .2684), ink, C), text('X 4 3 5 B 2 1 9   e4', .064, (-.52, .10, .2684), ink, C)]
q = [((-.44 + i * .022, -.48 + j * .022, .2684), (.021, .021, .0008)) for i in range(14) for j in range(14) if i in (0,) or j == 0 or R.random() < .5]; boxes('chip_code', *zip(*q), ink, C)
tri = mesh('chip_mark', [(-.93, -.93, .0912), (-.84, -.93, .0912), (-.93, -.84, .0912)], [(0, 1, 2)], gold, col=C)

# ---- graphics card: 3.24 x 1.40 x .50, lies on z = 0, fans up ----
K = COL['card']; FAN = [(-.70, .02), (.80, .02)]; RF = .545
bp_ = rounded('card_backplate', 3.10, 1.34, .035, .06, mid, K, notch=[(x, y, .22, .035) for x in (1.02, 1.27) for y in (-.36, -.24, -.12, 0, .12, .24, .36)]); bp_.location = (0.02, .02, .0175); bev(bp_, .008, 3)
p = rounded('card_pcb', 3.00, 1.24, .022, .03, pcb, K); p.location = (0, .0, .062)
edge = box('card_edge', (1.10, .13, .020), (-.52, -.665, .062), pcb, col=K); g = []
for i in range(41):
    if i == 11: continue
    for z in (.0735, .0505): g.append(((-1.045 + i * .0262, -.678, z), (.017, .10, .002)))
boxes('card_gold', *zip(*g), gold, K)
# what sits on the board
g = [((-.02, .02, .080), (.62, .62, .016))]; boxes('card_package', *zip(*g), sub, K); box('card_die', (.34, .30, .014), (-.02, .02, .095), mirror, .003, 2, K)
mem = [((-.02 + x, .02 + y, .088), (.19, .155, .028) if abs(y) > .4 else (.155, .19, .028)) for x, y in ((-.46, .22), (-.46, 0), (-.46, -.22), (.46, .22), (.46, 0), (.46, -.22), (-.2, .46), (.06, .46))]; m_ = boxes('card_memory', *zip(*mem), black, K); bev(m_, .006, 2)
ch = [((x, y, .118), (.105, .105, .09)) for x in (.86, 1.0) for y in np.linspace(-.44, .44, 7)] + [((-1.05, y, .118), (.105, .105, .09)) for y in np.linspace(-.3, .42, 5)]; c_ = boxes('card_chokes', *zip(*ch), grey, K); bev(c_, .012, 2)
mo = [((x, y, .084), (.07, .055, .022)) for x in (.74, 1.13) for y in np.linspace(-.46, .46, 9)]; boxes('card_mosfets', *zip(*mo), black, K)
sm = [((R.uniform(-1.4, 1.35), R.uniform(-.56, .56), .079), R.choice(((.034, .018, .014), (.018, .034, .014), (.05, .026, .016)))) for _ in range(330)]; sm = [s for s in sm if not (abs(s[0][0] + .02) < .58 and abs(s[0][1] - .02) < .56)]; boxes('card_smd', *zip(*sm), ceram, K)
cv = [cyl('c', .042, .13, (x, y, .138), tin, 24, .008) for x in (1.27, 1.38) for y in np.linspace(-.46, .30, 6)]; cv += [cyl('c', .043, .012, (o.location.x, o.location.y, .078), black, 24) for o in list(cv)]; j = join(cv, 'card_caps'); sc.collection.objects.unlink(j); K.objects.link(j)
pw = box('card_power', (.36, .13, .16), (.72, .585, .145), black, .008, 2, K); hs = [((.72 + (i - 1.5) * .084, .652, .145 + (k - .5) * .072), (.050, .02, .050)) for i in range(4) for k in range(2)]; boxes('card_powerholes', *zip(*hs), mat('hole', color=(.002, .002, .002), rough=.9), K)
# cooler
cp = box('card_plate', (.72, .72, .040), (-.02, .02, .122), copper, .008, 2, K)
xs = np.r_[np.arange(-1.50, 1.36, .0375)]; f = [((x, .02, .275), (.0075, 1.16, .24)) for x in xs]; boxes('card_fins', *zip(*f), alu, K)
pipes = []
for i, y in enumerate((-.26, -.09, .08, .25)):
    s_ = 1 if i % 2 else -1; pts = [(-.02 - s_ * .42, y, .165)] + [(x, y, .165) for x in np.linspace(-.02 - s_ * .3, s_ * 1.22, 14)] + [(s_ * (1.22 + .11 * math.sin(a)), y, .165 + .085 * (1 - math.cos(a))) for a in np.linspace(.2, math.pi, 12)] + [(x, y, .335) for x in np.linspace(s_ * 1.16, s_ * .2, 10)]
    pipes.append(curve('p', pts, .040, copper))
j = join(pipes, 'card_pipes'); sc.collection.objects.unlink(j); K.objects.link(j)
# shroud: one body, two round openings, a slanted middle, slots at the ends
def outline(pts, z0, z1, name, m, col): n = len(pts); return mesh(name, [(*p, z0) for p in pts] + [(*p, z1) for p in pts], [tuple(range(n - 1, -1, -1)), tuple(range(n, 2 * n))] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)], m, col=col)
body = outline([(-1.60, -.56), (-1.52, -.66), (-.10, -.66), (.02, -.60), (.98, -.60), (1.10, -.66), (1.50, -.66), (1.62, -.52), (1.62, .48), (1.48, .70), (.40, .70), (.28, .64), (-.72, .64), (-.84, .70), (-1.50, .70), (-1.60, .58)], .20, .47, 'card_shroud', dark, K)
cut(body, outline([(-1.56, -.60), (1.57, -.60), (1.57, .64), (-1.56, .64)], .1, .435, 'in', None, None))
for x, y in FAN: cut(body, cyl('h', RF, .4, (x, y, .45), None, 160))
for i in range(7): cut(body, box('s', (.022, .34, .3), (1.40 + i * .034 if i < 5 else 9, .02 + .0 * i, .45)))
for i in range(12): cut(body, box('s', (.10, .2, .045), (-1.40 + i * .255, .70, .30)))
for i in range(12): cut(body, box('s', (.10, .2, .045), (-1.40 + i * .255, -.66, .30)))
bev(body, .012, 3, 35)
# raised slanted panels and the orange line
def slab(pts, z0, z1, name, m): o = outline(pts, z0, z1, name, m, K); bev(o, .008, 3); return o
ring = lambda x, y, r, a0, a1, k=40: [(x + r * math.cos(t), y + r * math.sin(t)) for t in np.linspace(a0, a1, k)]
ca = math.acos(.62 / .60) if False else 0
for n_, (x, y) in enumerate(FAN):
    o = curve('card_rim%d' % n_, [(x + (RF + .018) * math.cos(t), y + (RF + .018) * math.sin(t), .470) for t in np.linspace(0, 2 * math.pi, 160, False)], .013, mid, K, cyclic=True)
slab([(-.135, -.60), (.055, -.60), (.235, .62), (.045, .62)], .462, .488, 'card_panel', mid)
slab([(.092, -.57), (.108, -.57), (.280, .59), (.264, .59)], .462, .482, 'card_line', orange)
slab([(1.40, -.60), (1.49, -.60), (1.585, -.49), (1.585, .02), (1.555, .02), (1.555, -.46), (1.47, -.565), (1.40, -.565)], .462, .482, 'card_corner', mid)
slab([(-1.575, .10), (-1.545, .10), (-1.545, .53), (-1.47, .635), (-1.38, .635), (-1.38, .67), (-1.49, .67), (-1.575, .56)], .462, .482, 'card_corner2', mid)
# fans
def fan(name, loc):
    blades = []; B = 11
    for k in range(B):
        a0 = k * 2 * math.pi / B; nr, nc = 14, 9; v = []; 
        for i in range(nr):
            t = i / (nr - 1); r = lerp(.150, .505, t); sweep = a0 + .62 * t ** 1.25; wide = lerp(.50, .56, t) * (1 - .18 * t * t)
            for j_ in range(nc): u_ = j_ / (nc - 1); an = sweep + (u_ - .5) * wide; z = lerp(.052, .036, t) * (1 - 2 * u_) + .016 * math.sin(math.pi * u_); v.append((r * math.cos(an), r * math.sin(an), z))
        blades.append(mesh('b', v, [(i * nc + j_, i * nc + j_ + 1, (i + 1) * nc + j_ + 1, (i + 1) * nc + j_) for i in range(nr - 1) for j_ in range(nc - 1)], rubber, True))
        so = blades[-1].modifiers.new('s', 'SOLIDIFY'); so.thickness = .010; so.offset = 0; blades[-1].modifiers.new('u', 'SUBSURF').render_levels = 1; blades[-1].modifiers['u'].levels = 1
    hub = cyl('hub', .165, .105, (0, 0, 0), rubber, 96, .018); cap = cyl('cap', .118, .010, (0, 0, .056), mid, 96, .004); dot = cyl('ring', .124, .006, (0, 0, .053), orange, 96, .001)
    n = 128; r0, r1, h = .507, .517, .045; v = []; 
    for i in range(n): a = 2 * math.pi * i / n; c, s = math.cos(a), math.sin(a); v += [(r0 * c, r0 * s, -h), (r1 * c, r1 * s, -h), (r1 * c, r1 * s, h), (r0 * c, r0 * s, h)]
    rim = mesh('rim', v, [(i * 4 + k, ((i + 1) % n) * 4 + k, ((i + 1) % n) * 4 + (k + 1) % 4, i * 4 + (k + 1) % 4) for i in range(n) for k in range(4)], rubber, True)
    o = join(blades + [hub, cap, dot, rim], name); sc.collection.objects.unlink(o); K.objects.link(o); o.location = loc; return o
for i, (x, y) in enumerate(FAN): fan('card_fan%d' % i, (x, y, .398)); arms = [box('a', (.42, .022, .014), (x + .36 * math.cos(t), y + .36 * math.sin(t), .335), black) for t in (.5, 2.6, 4.7)];
for o in [o for o in sc.collection.objects if o.name.startswith('a.') or o.name == 'a']: sc.collection.objects.unlink(o); K.objects.link(o); o.name = 'card_arm'
# bracket
br = box('card_bracket', (.022, 1.42, .52), (-1.665, .02, .25), steel, col=K)
for y in (.50, .22, -.06): cut(br, box('t', (.2, .19, .075), (-1.665, y, .125)))
cut(br, box('t', (.2, .17, .075), (-1.665, -.33, .125)))
for i in range(19):
    for k_ in range(3): cut(br, cyl('t', .026, .2, (0, 0, 0), None, 6)) if False else None
hx = []
for i in range(17):
    for k_ in range(3): hx.append(box('t', (.2, .042, .042), (-1.665, -.56 + i * .070 + (k_ % 2) * .035, .30 + k_ * .062)))
t = join(hx, 'holes'); cut(br, t); bev(br, .004, 2)
lip = box('card_lip', (.17, 1.30, .020), (-1.735, .06, .505), steel, .004, 2, K)
po = [((-1.64, y, .125), (.05, .165, .055)) for y in (.50, .22, -.06, -.33)]; boxes('card_ports', *zip(*po), black, K)
sw = [cyl('s', .024, .012, (x, y, .476), steel, 24, .003) for x, y in ((-1.50, -.55), (-1.50, .28), (1.50, .40), (1.33, -.55), (.02, .67), (-.02, -.635))]; j = join(sw, 'card_screws'); sc.collection.objects.unlink(j); K.objects.link(j)
for c in COL.values():
    for o in list(c.objects):
        if o.type == 'CURVE':
            d = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get())); n = o.name; bpy.data.objects.remove(o); o = link(bpy.data.objects.new(n, d), c)
        if o.modifiers: bake(o)
bpy.ops.wm.save_as_mainfile(filepath=f'{HERE}/machines.blend')
print('parts', {k: len(c.objects) for k, c in COL.items()}, 'faces', sum(len(o.data.polygons) for c in COL.values() for o in c.objects if o.type == 'MESH'))

# ---- a look at them ----
for o in C.objects: o.location.x -= 2.45; o.location.y -= 1.03
for o in K.objects: o.location.x += 2.45; o.location.y += 1.03
f = quick('floor', [(-60, -60, 0), (60, -60, 0), (60, 60, 0), (-60, 60, 0)], [(0, 1, 2, 3)], mat('floor', color=(.05, .046, .042), rough=.38))
area((-4, 5, 7), (0, 0, 0), (5, 2), 500); area((5, -4, 6), (1, 0, 0), (2, 5), 220, (1, .82, .62))
V = [((3.4, -9.2, 9.4), (.15, 0, .1), 62), ((-1.2, -4.6, 2.6), (-2.45, -1.03, .1), 60), ((1.0, -3.4, 3.2), (2.45, 1.03, .25), 48), ((-.4, -1.6, 1.4), (1.6, .9, .3), 50)]
def frame(t): l, k, z = V[int(t)]; [bpy.data.objects.remove(o) for o in list(sc.objects) if o.type == 'CAMERA']; camera(l, k, z)
go('machines', frame, 4)
