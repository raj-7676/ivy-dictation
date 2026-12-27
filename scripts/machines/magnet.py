"""Ivy's setup: a ring. Black magnetic liquid creeps round a steel ring while Ivy downloads and measures; a small magnet keeps circling, and the spikes
follow it. At 100% the magnet makes one quick round and leaves gold behind, the spikes become arms, and they take hold of the processor, the graphics card, or both.

blender -b -P magnet.py -- loop <out> [first last]     one turn, each picture twice: full (all of the liquid) and bare (none), with alpha
                             when <out>                  at which progress each pixel is reached
                             done <out>                  the finished ring, gold and at rest
                             end  <out> both|card|chip [first last]     the end
                             rest <out>                  its last picture for both, card and chip: the machines in "Choose your hardware"
                             switch <out> chip-card      the gold goes from one machine to the other (also chip-both, both-card and so on)
                             look <out> both|card|chip 0.3,1.2 [percent samples]     single moments of the end
DRAFT=1 in the environment: small and quick, to judge the movement."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from goo import *
from mathutils.kdtree import KDTree
from bpy_extras.object_utils import world_to_camera_view
FANS = (-.70, .02), (.80, .02)  # their middles on the card (machines.py)
MODE, OUT = ARGS[0], ARGS[1]; os.makedirs(OUT, exist_ok=True); DRAFT = bool(os.environ.get('DRAFT')); TAU = 2 * np.pi; rng = np.random.default_rng(4)
TURN, JUMP, END = 2.4, .62, 3.5     # seconds of one turn; the end: when the arms leave, and how long it is
s = start(samples=32, light='white_studio_01', strength=.75, turn=40); s.render.film_transparent = True; s.render.image_settings.file_format = 'PNG'; s.render.image_settings.color_mode = 'RGBA'; s.render.image_settings.compression = 15
# ---- the liquid: black, and gold as far round the ring as the magnet has come (everything that is not the ring counts as its beginning) ----
liquid = mat('liquid', rough=.065, coatr=.02, spec=.7); n = N(liquid); b = bsdf(liquid); lap = n('ShaderNodeValue').outputs[0]; lap.default_value = -1.; g = n.map(n.math('SUBTRACT', lap, n('ShaderNodeAttribute', attribute_name='place').outputs['Fac']), 0., .045)
n.to(n.mix(g, (.004, .0035, .004), (1., .55, .06)), b.inputs['Base Color']); n.to(g, b.inputs['Metallic']); n.to(n.math('SUBTRACT', 1., g), b.inputs['Coat Weight']); b.inputs['Emission Color'].default_value = (1., .40, .05, 1); n.to(n.math('MULTIPLY', n.math('MULTIPLY', g, n.math('SUBTRACT', 1., g)), 14.), b.inputs['Emission Strength'])
steel = mat('steel', color=(.55, .54, .53), metal=1., rough=.30); floor = mesh('floor', [(-40, -40, 0), (40, -40, 0), (40, 40, 0), (-40, 40, 0)], [(0, 1, 2, 3)], mat('floor', color=(.012, .010, .008), rough=.6)); floor.is_shadow_catcher = True; wet = bpy.data.collections.new('wet')
# ---- the ring ----
R, r, HIGH = 1.22, .150, 1.95; U, V = 1500, 200; A_, B_ = np.meshgrid(np.linspace(0, TAU, U, False), np.linspace(0, TAU, V, False), indexing='ij'); way = lambda a: np.stack([np.sin(a), 0 * a, np.cos(a)], -1); back_ = np.array([0, 1., 0])
nor = (way(A_) * np.cos(B_)[..., None] + back_ * np.sin(B_)[..., None]).reshape(-1, 3); base = (way(A_) * R).reshape(-1, 3) + nor * r; place = (A_ / TAU).ravel(); ii = np.arange(U * V).reshape(U, V); nx = lambda a, k: np.roll(a, -1, k); F = np.stack([ii, nx(ii, 0), nx(nx(ii, 0), 1), nx(ii, 1)], -1).reshape(-1, 4)
na, nb = 78, 9; S = np.array([((i + .5 * (j % 2)) / na * TAU, j / nb * TAU) for i in range(na) for j in range(nb)]); S[:, 0] += rng.normal(0, .006, len(S)); sn = way(S[:, 0]) * np.cos(S[:, 1])[:, None] + back_ * np.sin(S[:, 1])[:, None]; sp = way(S[:, 0]) * R + sn * r; size = (.20 + .10 * np.cos(S[:, 1])) * rng.uniform(.85, 1.12, len(S)); first = (S[:, 0] % TAU) / TAU; GROW = .045
kd = KDTree(len(sp)); [kd.insert(p, i) for i, p in enumerate(sp)]; kd.balance(); near = np.empty(U * V, np.int32); dist = np.empty(U * V, np.float32)
for i, p in enumerate(base): _, near[i], dist[i] = kd.find(p)
shape = np.clip(1 - dist / .072, 0, 1) ** 2; ring = empty('ring', (0, 0, HIGH)); body = quick('body', base - nor * .004, F, steel, True); skin = quick('skin', base, F, liquid, True); wet.objects.link(skin)
for k, v in (('place', place), ('when', np.where(shape > .001, np.maximum(first[near] + GROW * (.5 - np.sin(np.arcsin(np.clip(1 - 2 * shape, -1, 1)) / 3)), place), place))): skin.data.attributes.new(k, 'FLOAT', 'POINT').data.foreach_set('value', v.astype(np.float32))
bm = bmesh.new(); bmesh.ops.create_uvsphere(bm, u_segments=48, v_segments=24, radius=.082); me = bpy.data.meshes.new('magnet'); bm.to_mesh(me); bm.free(); me.shade_smooth(); magnet = link(bpy.data.objects.new('magnet', me)); me.materials.append(mat('magnet', color=(1., .55, .06), metal=1., rough=.18, emit=(1., .26, .01), glow=.55)); lamp = point((0, 0, 0), 26, .1, (1., .45, .08))
for o in (body, skin, magnet, lamp): o.parent = ring
def stand(w, full=True, calm=1., leave=0., most=False):
    """w: where the magnet is, in turns (0 to 1, clockwise from the top). calm 0: no spikes. leave: 0 to 1, the liquid runs off from the top down."""
    a = TAU * w; behind = (a - S[:, 0]) % TAU; rise = np.minimum(1, np.exp(-behind / .85) + np.exp(-((TAU - behind) / .16) ** 2)); long = 1.5 if most else .62 + .85 * rise + .05 * np.sin(3 * a + S[:, 1] * 3 + S[:, 0] * 7); k = size * long * calm * full
    film = (.010 if full else -.012) * np.ones(len(base)); h = (base[:, 2] / (R + r) + 1) / 2; gone = nsmooth((leave * 1.25 - .02 - (1 - h)) / .12) if leave > 0 else 0.; film = film * (1 - gone) - .02 * gone
    skin.data.vertices.foreach_set('co', (base + nor * film[:, None] + sn[near] * (shape * k[near])[:, None]).astype(np.float32).ravel()); skin.data.update(); at = Vector((math.sin(a), 0, math.cos(a))) * (R - .36); magnet.location = at; lamp.location = at + Vector((0, -.25, 0))
# ---- light ----
key = area((-5, -3, 7 + HIGH), (0, 0, HIGH), (3, 3), 260); rim = area((4.5, 3.2, 2.2 + HIGH), (0, 0, HIGH), (.7, 4.5), 300, (1., .36, .05)); rim2 = area((-4.8, 2.6, 1.6 + HIGH), (0, 0, HIGH), (.4, 4.), 170, (1., .42, .08)); top = area((0, 1, 8 + HIGH), (0, 0, HIGH), (6, 3), 210)
back = area((-2.6, 10.5, 10.3), (0, 0, 0), (13, 6), 0, (1., .95, .75))  # gold wants something warm to mirror; it comes with the gold
for x in (rim, rim2, back): x.light_linking.receiver_collection = wet
def light_at(x):
    """0: round the ring. 1: over the machines, as in the pictures of "Choose your hardware"."""
    for o, a, a_, b, b_ in ((key, (-5, -3, 7 + HIGH), (0, 0, HIGH), (-5, -3, 7), (0, 0, 1)), (rim, (4.5, 3.2, 2.2 + HIGH), (0, 0, HIGH), (4.5, 3.2, 3.2), (0, 0, 1)), (rim2, (-4.8, 2.6, 1.6 + HIGH), (0, 0, HIGH), (-4.8, 2.6, 2.6), (0, 0, 1)), (top, (0, 1, 8 + HIGH), (0, 0, HIGH), (0, 1, 8), (0, 0, 0))): aim(o, Vector(a).lerp(Vector(b), x), Vector(a_).lerp(Vector(b_), x))
def warm(x): rim.data.color = (1., lerp(.36, .62, x), lerp(.05, .25, x)); rim2.data.color = (1., lerp(.42, .66, x), lerp(.08, .28, x))
# ---- camera. The loader's square is the upper middle of the end's picture, 640 of its 960 high; "Choose your hardware" shows its rows 80 to 720 and the middle 1440 of its width ----
SENSOR = 57.; K = SENSOR / 33.75; cam = camera((0, -9, 3), (0, 0, 1), 85); c = cam.data; c.sensor_fit = 'VERTICAL'
def window(kind): s.render.resolution_x, s.render.resolution_y, c.sensor_height, c.shift_y = {'square': (640, 640, SENSOR * 2 / 3, 0), 'end': (1424, 800, SENSOR, -1 / 6), 'rest': (1440, 640, SENSOR * 2 / 3, -1 / 8), 'switch': (1080, 480, SENSOR * 2 / 3, -1 / 8)}[kind]; s.render.resolution_percentage = 60 if DRAFT else 100; s.cycles.samples = 14 if DRAFT else 128 if kind == 'rest' else 28
START, WIDE, LAST = ((-1.15, -8.4, 1.5 + HIGH), (0, 0, HIGH), 85), ((2.4, -11.6, 7.6), (.15, 0, 1.30), 70 * K), ((2.506, -9.158, 9.018), (.225, .726, .2), 73 * K)
def look_from(z1, z2): v = [Vector(a).lerp(Vector(b), z1).lerp(Vector(d), z2) for a, b, d in zip(START[:2], WIDE[:2], LAST[:2])]; aim(cam, *v); c.lens = lerp(lerp(START[2], WIDE[2], z1), LAST[2], z2)
look_from(0, 0)
def shot(path): s.render.filepath = path; bpy.ops.render.render(write_still=True)
def missing(name): p = f'{OUT}/{name}.png'; return None if os.path.exists(p) and os.path.getsize(p) > 2000 else p
t0 = time.time(); k = 0
if MODE in ('loop', 'when', 'done'):
    window('square'); floor.is_shadow_catcher = False; floor.visible_camera = False
    if MODE == 'loop':
        a, z = map(int, ARGS[2:4]) if len(ARGS) > 3 else (0, round(TURN * FPS))
        for i in range(a, z):
            for name, full in (('full', True), ('bare', False)):
                if p := missing(f'{name}{i:04}'): stand(i / FPS / TURN, full); shot(p); k += 1
        print(f'LOOP {k} pictures, {time.time() - t0:.0f} s')
    elif MODE == 'done': lap.default_value = 2.; warm(1); back.data.energy = 300; magnet.hide_render = True; lamp.data.energy = 0; stand(0, calm=.55); s.cycles.samples = 96; shot(f'{OUT}/done.png')
    else:
        m = bpy.data.materials.new('when'); m.use_nodes = True; m.cycles.emission_sampling = 'NONE'; t = m.node_tree; t.nodes.clear(); e = t.nodes.new('ShaderNodeEmission'); q = t.nodes.new('ShaderNodeAttribute'); q.attribute_name = 'when'; o = t.nodes.new('ShaderNodeOutputMaterial'); t.links.new(q.outputs['Fac'], e.inputs['Color']); t.links.new(e.outputs[0], o.inputs[0])
        stand(0, most=True); skin.data.materials[0] = m; body.hide_render = magnet.hide_render = True; s.cycles.samples = 64; s.cycles.use_denoising = False; s.view_settings.view_transform = 'Raw'; s.render.image_settings.color_depth = '16'; shot(f'{OUT}/when.png')
else:
    world = np.array([0, 0, HIGH])
    def source(i, n, r_):
        side = -1 if i == 0 else 1; k = np.flatnonzero((sp[:, 0] * side > .30) & (np.cos(S[:, 1]) > .3) & (sp[:, 2] < .95)); k = r_.permutation(k)[:n]; return world + sp[k] + sn[k] * size[k][:, None] * .75, sn[k]
    FROM, TO = ((-2.75, -1., 0), (3., 1., 0)), ((-2.185, -.652, 0), (2.485, .652, 0))
    fin = Finale(tuple(world), m=liquid, size=.40, emerge=True, blob=.135, src=source, chip=FROM[0], card=FROM[1], n=40, seed=5, thick=(.045, .075), arch=.8); both = fin.chip, fin.card
    for x in (fin.goo.o, fin.hair.o, fin.chip.skin, fin.card.skin): wet.objects.link(x)
    def hold(who, j):
        """The arms, j seconds after they left: Finale.at for one machine or both."""
        on = {'both': (0, 1), 'chip': (0,), 'card': (1,)}[who]; fin.goo.w.default_value = j * .8; P, Q, HP, HQ = [np.zeros((0, 3))], [np.zeros(0)], [], []
        for i, g_ in enumerate(fin.G):
            p, q = g_.at(j); q = q * (i in on); HP.append(p[g_.thinset]); HQ.append(q[g_.thinset])
            if i in on: a, b_ = dense(p[g_.fatset], q[g_.fatset]); d, e = g_.lumps(j, heart=fin.heart, size=fin.size * (1 - smooth(part(j, .35, 1.1))), emerge=True); P += [a, d]; Q += [b_, e * smooth(part(j, 0, .14))]; g_.m.coat(g_.coat(j), g_.spots())
            else: g_.m.coat(0, [(0, 0)])
        fin.goo.put(np.concatenate(P), np.concatenate(Q)); fin.hair.put(np.concatenate(HP), np.concatenate(HQ))
    BLADE = TAU / 11; SPEED = (7 - BLADE) / .8  # after BLADE the fan looks the same. In full motion it turns SPEED a second, and stands as in `rest` at END
    def turned(t): x = clamp((t - 2) / 1.4); return SPEED * (1.4 * (x ** 3 - x ** 4 / 2) + max(0, t - 3.4)), SPEED * smooth(x)
    def turn(t):
        """The fans begin to turn when the gold has the card. Fast things are blurred in a picture."""
        for o in fin.card.fans:
            o.animation_data_clear(); a, v = turned(t)
            for f, x in ((0, -1), (2, 1)): o.rotation_euler[2] = a + x * v / FPS; o.keyframe_insert('rotation_euler', index=2, frame=f)
            for q in o.animation_data.action.fcurves: q.extrapolation = 'LINEAR'; [setattr(e, 'interpolation', 'LINEAR') for e in q.keyframe_points]
        s.render.use_motion_blur = v > 0; s.render.motion_blur_shutter = .6; s.frame_set(1)
    def frame(who, t):
        j = t - JUMP; x = 1 - (1 - smooth(part(t, .02, JUMP + .15))) ** 1.6; near_ = glide(part(t, JUMP + 1.75, END - .12)); away = part(t, JUMP + 1.50, JUMP + 2.20)
        for m, a, b_, far in zip(both, FROM, TO, (-6.4, 7.6)): m.root.location = Vector(a).lerp(Vector(b_), near_) + Vector((far * (1 - x), 0, 0))
        q = clamp(t / JUMP); go_ = .42 * q + .58 * q * q; lap.default_value = 2. if q >= 1 else go_ * 1.05 if t > 0 else -1.  # the magnet's last, quick round; it begins as quickly as it circled before
        ring.location.z = HIGH - 4.6 * away ** 2 * (3 - 2 * away); gone = away >= 1; small = 1 - smooth(part(t, JUMP, JUMP + .14)); magnet.scale = (max(small, .001),) * 3; lamp.data.energy = 26 * small
        for o in (body, skin, magnet): o.hide_render = gone or (o is magnet and small <= 0)
        if not gone: stand(go_ % 1. if q < 1 else 0., calm=1 - smooth(part(t, JUMP + .10, JUMP + .85)), leave=part(t, JUMP + .30, JUMP + 1.45))
        if j >= 0: hold(who, j)
        else: fin.rest()
        bpy.context.view_layer.update(); look_from(glide(part(t, .04, JUMP + .95)), near_); light_at(near_); warm(smooth(part(t, .1, JUMP + .5))); back.data.energy = 300 * smooth(part(t, JUMP + .1, JUMP + 1.5))
    def switch(a, b_):
        """Arms leave the machine that has the gold, or that loses it, and reach for the other one. Begins and ends in the pictures of `rest`."""
        i = 1 if b_ == 'card' or (b_ == 'both' and a == 'chip') else 0; to, src = both[i], both[1 - i]; frame('both', END); fin.card.spin(7.); r_ = np.random.default_rng(8); n_ = 40; sg = 1 if i else -1
        x, y = (sg * r_.uniform(.05, .92, n_), r_.uniform(-.8, .8, n_)) if src.who == 'chip' else (sg * r_.uniform(.1, 1.6, n_), r_.uniform(-.6, .6, n_)); s0 = src.world(np.c_[x, y, src.height(x, y) + .005]); d = np.array(to.root.location - src.root.location); d /= np.linalg.norm(d)
        grab = Grab(to, s0, d * .55 + np.c_[r_.normal(0, .25, (n_, 2)), r_.uniform(.7, 1.3, n_)], seed=11, side=d[:2], calm=1.25, thick=(.05, .085), blob=.15, arch=1.1, emerge=True); last = np.c_[x, y][np.argsort(-sg * x)[:6]]; stays, had = src.who == b_ or b_ == 'both', to.who == a or a == 'both'
        def at(t):
            p, q = grab.at(t); c_, e = dense(p[grab.fatset], q[grab.fatset]); f, g_ = grab.lumps(t, heart=s0.mean(0), size=.3, emerge=True); k = smooth(part(t, 0, .12)); fin.goo.w.default_value = t * .8; fin.goo.put(np.concatenate([c_, f]), np.concatenate([e * k, g_ * k])); H = np.zeros((len(fin.hair.c.splines), fin.hair.k, 3)); Q = np.zeros(H.shape[:2]); H[:len(grab.thinset)], Q[:len(grab.thinset)] = p[grab.thinset], q[grab.thinset] * k; fin.hair.put(H, Q)
            to.coat(1. if had else grab.coat(t), grab.spots()); src.coat(1. if stays else 1 - inout(part(t, .10, 1.15)), last); fin.card.spin(7.)
        return at
    def only_fans():
        """The picture is cut to the two fans: x, y, width, height in the picture, from the top left."""
        bpy.context.view_layer.update(); W, H = s.render.resolution_x, s.render.resolution_y; P = [world_to_camera_view(s, cam, fin.card.root.matrix_world @ Vector((x + .60 * math.cos(a), y + .60 * math.sin(a), z))) for x, y in FANS for z in (.40, .50) for a in np.linspace(0, TAU, 60)]
        x0, x1, y0, y1 = [f(v) for v, f in ((min(p.x for p in P) * W, math.floor), (max(p.x for p in P) * W, math.ceil), (min(p.y for p in P) * H, math.floor), (max(p.y for p in P) * H, math.ceil))]
        x0 -= x0 % 4; y1 = H - (H - y1) // 4 * 4; w = -(-(x1 - x0) // 8) * 8; h = -(-(y1 - y0) // 8) * 8; y0 = y1 - h
        s.render.use_border = s.render.use_crop_to_border = True; s.render.border_min_x, s.render.border_max_x, s.render.border_min_y, s.render.border_max_y = x0 / W, (x0 + w) / W, y0 / H, y1 / H; print('FANS', x0, H - y1, w, h, 'of', W, H); return x0, H - y1, w, h
    if MODE == 'fans':
        window('rest'); n_ = 32; which = [int(x) for x in ARGS[2].split(',')] if len(ARGS) > 2 else range(n_); frame('card', END); x0, y0, w, h = only_fans(); seen = lambda x, y: world_to_camera_view(s, cam, fin.card.root.matrix_world @ Vector((x, y, .47)))
        rings = [[(p.x * s.render.resolution_x - x0, (1 - p.y) * s.render.resolution_y - y0) for p in (seen(x + .535 * math.cos(a), y + .535 * math.sin(a)) for a in np.linspace(0, TAU, 90, False))] for x, y in FANS]; open(f'{OUT}/place.json', 'w').write(json.dumps({'part': (x0, y0, w, h), 'openings': rings}))
        for kind in ('gold', 'bare'):
            for i in which:
                if p := missing(f'{kind}{i:02}'): fin.card.spin(7. + BLADE * i / n_); fin.card.coat(1. if kind == 'gold' else 0., [(0, 0)]) if kind == 'bare' else fin.G[1].m.coat(1., fin.G[1].spots()); shot(p); k += 1
        print(f'FANS {k} pictures, {time.time() - t0:.0f} s')
    elif MODE == 'switch':
        window('switch'); at = switch(*ARGS[2].split('-'))
        for i in range(round(1.95 * FPS)):
            if p := missing(f'{i:04}'): at(i / FPS); shot(p); k += 1
        print(f'SWITCH {ARGS[2]} {k} pictures, {time.time() - t0:.0f} s')
    elif MODE == 'arms':  # where the arms lie over the fans, white on black
        window('switch'); at = switch(*ARGS[2].split('-')); at(0); only_fans(); show = lambda c: mat('m%g' % c, color=(0, 0, 0), emit=(c, c, c), glow=1.)
        white, black_ = show(1.), show(0.); s.world.node_tree.nodes[s['bg']].inputs[1].default_value = 0; [setattr(o.data, 'energy', 0) for o in s.objects if o.type == 'LIGHT']; s.view_settings.view_transform = 'Raw'; s.cycles.use_denoising = False; s.cycles.samples = 16; s.render.film_transparent = False
        for o in s.objects:
            if o.type in ('MESH', 'CURVE') and o is not fin.goo.o:
                for i in range(len(o.data.materials)): o.data.materials[i] = white if o is fin.hair.o else black_
        for q in fin.goo.mod.node_group.nodes:
            if q.type == 'SET_MATERIAL': q.inputs['Material'].default_value = white
        floor.is_shadow_catcher = False
        for i in range(round(1.95 * FPS)):
            if p := missing(f'{i:04}'): at(i / FPS); shot(p); k += 1
        print(f'ARMS {ARGS[2]} {k} pictures, {time.time() - t0:.0f} s')
    elif MODE == 'rest':
        window('rest')
        for who in ('both', 'card', 'chip'): frame(who, END); fin.card.spin(7.); shot(f'{OUT}/{who}.png')
    else:
        window('end'); who = ARGS[2]
        if MODE == 'look':
            s.render.resolution_percentage = int(ARGS[4]) if len(ARGS) > 4 else 42; s.cycles.samples = int(ARGS[5]) if len(ARGS) > 5 else 14
            for i, t in enumerate(ARGS[3].split(',')): frame(who, float(t)); shot(f'{OUT}/look{i:02}.png')
        else:
            a, z = map(int, ARGS[3:5]) if len(ARGS) > 4 else (0, round((END + .25) * FPS))  # a little longer, so that the fans turn on until the choices take over
            for i in range(a, z):
                if p := missing(f'{i:04}'): frame(who, min(i / FPS, END)); turn(i / FPS if who != 'chip' else 0); shot(p); k += 1
            print(f'END {who} {k} pictures, {time.time() - t0:.0f} s')
