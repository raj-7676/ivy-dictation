"""What all ten films share: Blender set-up, light, materials, camera, rendering. Run inside Blender 4.5."""
import bpy, bmesh, math, os, sys, time, random, json
import numpy as np
from mathutils import Vector, Matrix, Quaternion, Euler
HERE = os.path.dirname(os.path.abspath(__file__))
A = os.path.join(HERE, 'assets')
ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
FPS = 60

# ---------- small maths ----------
def clamp(x, a=0., b=1.): return max(a, min(b, x))
def part(t, a, b): return clamp((t - a) / (b - a))
def smooth(x): x = clamp(x); return x * x * (3 - 2 * x)
def inout(x): x = clamp(x); return 4 * x ** 3 if x < .5 else 1 - (-2 * x + 2) ** 3 / 2
def glide(x): x = clamp(x); return x * x * x * (x * (6 * x - 15) + 10)  # for the camera: no hard start, no hard stop
def out(x): x = clamp(x); return 1 - (1 - x) ** 3
def lerp(a, b, x): return a + (b - a) * x
def back(x, s=1.4): x = clamp(x) - 1; return x * x * ((s + 1) * x + s) + 1  # ends with a small overshoot
def nsmooth(x): x = np.clip(x, 0, 1); return x * x * (3 - 2 * x)

# The download: 0 to 6 seconds of film, never quite even, like a real one. The page shows the same number.
LOAD = 6.0
def progress(t):
    x = clamp(t / LOAD); return clamp(x + .035 * math.sin(x * math.pi * 2) * math.sin(x * math.pi) + .012 * math.sin(x * math.pi * 6) * (1 - x) * x * 4)

# ---------- scene ----------
def start(samples=64, light=None, strength=1., turn=0., ground=None, exposure=0., look='Khronos PBR Neutral', w=1280, h=800):
    """An empty scene. `light`: name of a Poly Haven HDRI, `ground`: colour that the camera sees behind everything."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene; p = bpy.context.preferences.addons['cycles'].preferences
    p.compute_device_type = 'OPTIX'; p.get_devices()
    for d in p.devices: d.use = d.type == 'OPTIX'
    s.render.engine = 'CYCLES'; c = s.cycles; c.device = 'GPU'; c.samples = samples; c.use_adaptive_sampling = True; c.adaptive_threshold = .02
    c.use_denoising = True; c.denoiser = 'OPTIX'; c.denoising_input_passes = 'RGB_ALBEDO_NORMAL'; c.max_bounces = 10; c.transmission_bounces = 10; c.glossy_bounces = 5; c.diffuse_bounces = 3; c.transparent_max_bounces = 12
    c.sample_clamp_indirect = 6; c.caustics_reflective = False; c.caustics_refractive = False; c.blur_glossy = .6; c.seed = 0
    s.render.use_persistent_data = True; s.render.resolution_x, s.render.resolution_y = w, h; s.render.fps = FPS
    s.render.image_settings.file_format = 'JPEG'; s.render.image_settings.quality = 97
    s.view_settings.view_transform = look.split(':')[0]; s.view_settings.look = look.split(':')[1] if ':' in look else 'None'; s.view_settings.exposure = exposure
    world = bpy.data.worlds.new('w'); s.world = world; world.use_nodes = True; n = world.node_tree.nodes; l = world.node_tree.links; n.clear()
    o = n.new('ShaderNodeOutputWorld'); bg = n.new('ShaderNodeBackground'); bg.inputs[1].default_value = strength
    if light:
        env = n.new('ShaderNodeTexEnvironment'); env.image = bpy.data.images.load(f'{A}/hdri/{light}.exr'); m = n.new('ShaderNodeMapping'); tc = n.new('ShaderNodeTexCoord')
        m.inputs['Rotation'].default_value[2] = math.radians(turn); l.new(tc.outputs['Generated'], m.inputs[0]); l.new(m.outputs[0], env.inputs[0]); l.new(env.outputs[0], bg.inputs[0])
    else: bg.inputs[0].default_value = (0, 0, 0, 1)
    if ground is not None:
        cam = n.new('ShaderNodeBackground'); cam.inputs[0].default_value = (*ground, 1); mix = n.new('ShaderNodeMixShader'); lp = n.new('ShaderNodeLightPath')
        l.new(lp.outputs['Is Camera Ray'], mix.inputs[0]); l.new(bg.outputs[0], mix.inputs[1]); l.new(cam.outputs[0], mix.inputs[2]); l.new(mix.outputs[0], o.inputs[0])
    else: l.new(bg.outputs[0], o.inputs[0])
    s['bg'] = bg.name
    return s
def world_strength(x):
    w = bpy.context.scene.world; w.node_tree.nodes[bpy.context.scene['bg']].inputs[1].default_value = x

def link(o, col=None):
    (col or bpy.context.scene.collection).objects.link(o); return o
def empty(name='e', loc=(0, 0, 0)):
    o = link(bpy.data.objects.new(name, None)); o.location = loc; return o
def camera(loc, look, lens=70, f=None, focus=None, shift=(0, 0)):
    c = bpy.data.cameras.new('cam'); o = link(bpy.data.objects.new('cam', c)); c.lens = lens; c.shift_x, c.shift_y = shift; c.clip_end = 1000
    bpy.context.scene.camera = o; aim(o, loc, look)
    if f: c.dof.use_dof = True; c.dof.aperture_fstop = f; c.dof.focus_distance = (Vector(focus or look) - Vector(loc)).length
    return o
def aim(o, loc, look, roll=0.):
    o.location = loc; q = (Vector(look) - Vector(loc)).to_track_quat('-Z', 'Y'); o.rotation_mode = 'QUATERNION'; o.rotation_quaternion = q @ Quaternion((0, 0, 1), roll)
def area(loc, look, size=(2, 2), power=100., color=(1, 1, 1), spread=None, visible=True):
    d = bpy.data.lights.new('area', 'AREA'); d.shape = 'RECTANGLE'; d.size, d.size_y = size; d.energy = power; d.color = color
    if spread: d.spread = math.radians(spread)
    o = link(bpy.data.objects.new('area', d)); aim(o, loc, look); o.visible_camera = False
    if not visible: o.visible_glossy = False
    return o
def spot(loc, look, power=500., angle=40, blend=.6, size=.15, color=(1, 1, 1)):
    d = bpy.data.lights.new('spot', 'SPOT'); d.energy = power; d.spot_size = math.radians(angle); d.spot_blend = blend; d.shadow_soft_size = size; d.color = color
    o = link(bpy.data.objects.new('spot', d)); aim(o, loc, look); return o
def point(loc, power=100., size=.2, color=(1, 1, 1)):
    d = bpy.data.lights.new('point', 'POINT'); d.energy = power; d.shadow_soft_size = size; d.color = color; o = link(bpy.data.objects.new('point', d)); o.location = loc; return o
def sun(direction, power=3., angle=1., color=(1, 1, 1)):
    d = bpy.data.lights.new('sun', 'SUN'); d.energy = power; d.angle = math.radians(angle); d.color = color; o = link(bpy.data.objects.new('sun', d)); aim(o, (0, 0, 0), direction); return o

# ---------- materials ----------
KEY = {'color': 'Base Color', 'rough': 'Roughness', 'metal': 'Metallic', 'ior': 'IOR', 'alpha': 'Alpha', 'glass': 'Transmission Weight', 'sss': 'Subsurface Weight', 'sssr': 'Subsurface Radius', 'ssss': 'Subsurface Scale', 'coat': 'Coat Weight', 'coatr': 'Coat Roughness', 'emit': 'Emission Color', 'glow': 'Emission Strength', 'aniso': 'Anisotropic', 'spec': 'Specular IOR Level', 'sheen': 'Sheen Weight', 'coatc': 'Coat Tint'}
def mat(name, **kw):
    m = bpy.data.materials.new(name); m.use_nodes = True; m.cycles.emission_sampling = 'NONE'; b = m.node_tree.nodes['Principled BSDF']
    for k, v in kw.items():
        if k in KEY: b.inputs[KEY[k]].default_value = (*v, 1) if k in ('color', 'emit', 'coatc') and len(v) == 3 else v
    return m
def bsdf(m): return m.node_tree.nodes['Principled BSDF']
class N:
    """Shorthand for building node trees: n = N(material); x = n('ShaderNodeTexNoise', {'Scale': 4}); n.to(x, 'Fac', y, 'Fac')"""
    def __init__(self, m): self.t = m.node_tree if hasattr(m, 'node_tree') and m.node_tree else m
    def __call__(self, kind, inputs=None, **props):
        x = self.t.nodes.new(kind)
        for k, v in props.items(): setattr(x, k, v)
        for k, v in (inputs or {}).items():
            if isinstance(v, bpy.types.NodeSocket): self.t.links.new(v, x.inputs[k])
            else: x.inputs[k].default_value = v
        return x
    def to(self, a, b): self.t.links.new(a, b); return b
    def math(self, op, a, b=None, c=None, clamp=False):
        x = self.t.nodes.new('ShaderNodeMath'); x.operation = op; x.use_clamp = clamp
        for i, v in enumerate((a, b, c)):
            if v is None: continue
            if isinstance(v, bpy.types.NodeSocket): self.t.links.new(v, x.inputs[i])
            else: x.inputs[i].default_value = v
        return x.outputs[0]
    def ramp(self, fac, *stops, mode='LINEAR'):
        x = self.t.nodes.new('ShaderNodeValToRGB'); e = x.color_ramp.elements; x.color_ramp.interpolation = mode
        while len(e) < len(stops): e.new(.5)
        for i, (p, c) in enumerate(stops): e[i].position = p; e[i].color = (*c, 1) if hasattr(c, '__len__') else (c, c, c, 1)
        self.t.links.new(fac, x.inputs[0]); return x.outputs[0]
    def map(self, v, a, b, c=0., d=1., smooth=True):
        x = self.t.nodes.new('ShaderNodeMapRange'); x.interpolation_type = 'SMOOTHSTEP' if smooth else 'LINEAR'
        for k, q in (('Value', v), ('From Min', a), ('From Max', b), ('To Min', c), ('To Max', d)):
            if isinstance(q, bpy.types.NodeSocket): self.t.links.new(q, x.inputs[k])
            else: x.inputs[k].default_value = q
        return x.outputs[0]
    def mix(self, fac, a, b, kind='RGBA', blend='MIX'):
        x = self.t.nodes.new('ShaderNodeMix'); x.data_type = kind; x.blend_type = blend; i, j, k = (0, 6, 7) if kind == 'RGBA' else (0, 2, 3)
        for s, v in ((i, fac), (j, a), (k, b)):
            if isinstance(v, bpy.types.NodeSocket): self.t.links.new(v, x.inputs[s])
            else: x.inputs[s].default_value = (*v, 1) if hasattr(v, '__len__') and len(v) == 3 else v
        return x.outputs[2 if kind == 'RGBA' else 0]
def image(path, data=False):
    i = bpy.data.images.load(path, check_existing=True)
    if data: i.colorspace_settings.name = 'Non-Color'
    return i
def textured(name, folder, scale=1., coord='UV', rough=None, bump=1., disp=0., tint=None, box=False):
    """A material from a folder of Poly Haven or ambientCG pictures."""
    import glob
    find = lambda *w: next((f for k in w for f in glob.glob(f'{folder}/*') if k.lower() in os.path.basename(f).lower() and not f.endswith('.png.png')), None)
    m = bpy.data.materials.new(name); m.use_nodes = True; m.cycles.emission_sampling = 'NONE'; n = N(m); b = bsdf(m); tc = n('ShaderNodeTexCoord'); mp = n('ShaderNodeMapping'); mp.inputs['Scale'].default_value = (scale,) * 3; n.to(tc.outputs[coord], mp.inputs[0])
    def tex(p, data):
        x = n('ShaderNodeTexImage'); x.image = image(p, data); n.to(mp.outputs[0], x.inputs[0])
        if box: x.projection = 'BOX'; x.projection_blend = .3
        return x.outputs[0]
    c = tex(find('Diffuse', '_Color', '_diff', '_col'), False)
    if tint: c = n.mix(1., c, tint, blend='MULTIPLY')
    n.to(c, b.inputs['Base Color'])
    r = find('Rough', '_arm')
    if rough is not None: b.inputs['Roughness'].default_value = rough
    elif r: n.to(tex(r, True), b.inputs['Roughness'])
    g = find('nor_gl', 'NormalGL', '_nor')
    if g and bump: nm = n('ShaderNodeNormalMap', {'Strength': bump}); n.to(tex(g, True), nm.inputs['Color']); n.to(nm.outputs[0], b.inputs['Normal'])
    d = find('Displacement', '_disp')
    if d and disp: x = n('ShaderNodeDisplacement', {'Scale': disp, 'Midlevel': .5}); n.to(tex(d, True), x.inputs['Height']); n.to(x.outputs[0], m.node_tree.nodes['Material Output'].inputs['Displacement']); m.displacement_method = 'BOTH'
    return m

# ---------- meshes ----------
def mesh(name, v, f=(), m=None, smooth_=False, col=None):
    d = bpy.data.meshes.new(name); d.from_pydata([tuple(x) for x in v], [], [tuple(x) for x in f]); d.update()
    if smooth_: d.shade_smooth()
    o = link(bpy.data.objects.new(name, d), col)
    if m: d.materials.append(m)
    return o
def box(name, size, loc=(0, 0, 0), m=None, bevel=0., seg=3, col=None):
    x, y, z = (a / 2 for a in size); v = [(sx * x, sy * y, sz * z) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
    o = mesh(name, v, [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)], m, col=col); o.location = loc
    if bevel: bev(o, bevel, seg)
    return o
def bev(o, w, seg=3, angle=30):
    b = o.modifiers.new('bevel', 'BEVEL'); b.width = w; b.segments = seg; b.limit_method = 'ANGLE'; b.angle_limit = math.radians(angle); b.harden_normals = True; o.data.shade_smooth(); return b
def boxes(name, c, s, m=None, col=None, attr=None):
    """Many boxes in one mesh. c, s: n x 3 centres and sizes."""
    c = np.asarray(c, np.float32); s = np.asarray(s, np.float32); n = len(c)
    k = np.array([[-1, -1, -1], [1, -1, -1], [1, 1, -1], [-1, 1, -1], [-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]], np.float32) / 2
    v = c[:, None] + s[:, None] * k[None]; q = np.array([[4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7], [3, 2, 1, 0]])
    f = (q[None] + 8 * np.arange(n)[:, None, None]).reshape(-1, 4); o = quick(name, v.reshape(-1, 3), f, m, col=col)
    for key, a in (attr or {}).items(): x = o.data.attributes.new(key, 'FLOAT', 'FACE'); x.data.foreach_set('value', np.repeat(np.asarray(a, np.float32), 6))
    return o
def quick(name, v, f, m=None, smooth_=False, col=None):
    """A mesh straight from numpy: v n x 3, f m x 3 or m x 4."""
    v = np.asarray(v, np.float32); f = np.asarray(f, np.int32); d = bpy.data.meshes.new(name); d.vertices.add(len(v)); d.vertices.foreach_set('co', v.ravel()); k = f.shape[1]
    d.loops.add(f.size); d.loops.foreach_set('vertex_index', f.ravel()); d.polygons.add(len(f)); d.polygons.foreach_set('loop_start', np.arange(0, f.size, k, dtype=np.int32))
    d.update(calc_edges=True)
    if smooth_: d.shade_smooth()
    o = link(bpy.data.objects.new(name, d), col)
    if m: d.materials.append(m)
    return o
def cyl(name, r, h, loc=(0, 0, 0), m=None, seg=64, bevel=0., r2=None, col=None):
    bm = bmesh.new(); bmesh.ops.create_cone(bm, cap_ends=True, segments=seg, radius1=r, radius2=r if r2 is None else r2, depth=h); d = bpy.data.meshes.new(name); bm.to_mesh(d); bm.free()
    o = link(bpy.data.objects.new(name, d), col); o.location = loc
    if m: d.materials.append(m)
    d.shade_smooth()
    if bevel: bev(o, bevel)
    else:
        e = o.modifiers.new('split', 'EDGE_SPLIT'); e.split_angle = math.radians(40)
    return o
def curve(name, pts, r=.02, m=None, col=None, radii=None, cyclic=False, res=6, smooth_=True):
    c = bpy.data.curves.new(name, 'CURVE'); c.dimensions = '3D'; c.bevel_depth = r; c.bevel_resolution = res; c.use_fill_caps = True; sp = c.splines.new('POLY'); sp.points.add(len(pts) - 1)
    sp.points.foreach_set('co', np.c_[np.asarray(pts, float), np.ones(len(pts))].ravel()); sp.use_cyclic_u = cyclic
    if radii is not None: sp.points.foreach_set('radius', radii)
    sp.use_smooth = smooth_; o = link(bpy.data.objects.new(name, c), col)
    if m: c.materials.append(m)
    return o
def cut(o, tool, op='DIFFERENCE'):
    b = o.modifiers.new('bool', 'BOOLEAN'); b.object = tool; b.operation = op; b.solver = 'EXACT'; bake(o); bpy.data.objects.remove(tool)
def bake(o):
    """Applies all modifiers."""
    g = bpy.context.evaluated_depsgraph_get(); d = bpy.data.meshes.new_from_object(o.evaluated_get(g)); o.modifiers.clear(); o.data = d; return o
def join(objs, name):
    """Several objects into one mesh, modifiers applied, places kept."""
    g = bpy.context.evaluated_depsgraph_get(); bpy.context.view_layer.update(); bm = bmesh.new(); mats = []
    for o in objs:
        d = bpy.data.meshes.new_from_object(o.evaluated_get(g)); d.transform(o.matrix_world); idx = []
        for m in d.materials:
            if m not in mats: mats.append(m)
            idx.append(mats.index(m))
        if idx: a = np.zeros(len(d.polygons), np.int32); d.polygons.foreach_get('material_index', a); d.polygons.foreach_set('material_index', np.array(idx)[np.clip(a, 0, len(idx) - 1)].astype(np.int32))
        bm.from_mesh(d); bpy.data.meshes.remove(d)
    d = bpy.data.meshes.new(name); bm.to_mesh(d); bm.free()
    for m in mats: d.materials.append(m)
    n = link(bpy.data.objects.new(name, d))
    for o in objs: bpy.data.objects.remove(o)
    return n
def bring(path, names=None, kind='objects'):
    """Everything (or the named things) from another .blend file."""
    with bpy.data.libraries.load(path) as (a, b): setattr(b, kind, [x for x in getattr(a, kind) if names is None or x in names])
    r = [x for x in getattr(b, kind) if x]
    if kind == 'objects':
        for o in r: link(o)
    return r

def bloom(strength=.35, threshold=1., size=.5, tint=(1, 1, 1)):
    """Light that spills round what is very bright, as in a real lens."""
    s = bpy.context.scene; s.use_nodes = True; t = s.node_tree; t.nodes.clear(); a = t.nodes.new('CompositorNodeRLayers'); g = t.nodes.new('CompositorNodeGlare'); o = t.nodes.new('CompositorNodeComposite'); g.glare_type = 'BLOOM'; g.quality = 'HIGH'
    for k, v in (('Strength', strength), ('Threshold', threshold), ('Size', size)):
        if k in g.inputs: g.inputs[k].default_value = v
    t.links.new(a.outputs['Image'], g.inputs['Image']); t.links.new(g.outputs[0], o.inputs[0]); s.render.compositor_device = 'GPU'; return g

# ---------- rendering ----------
def go(name, frame, length):
    """frame(t) puts everything where it is at second t. Args after --:  look 0.5,3,6.2 [width] [samples]   or   film [first] [last]"""
    s = bpy.context.scene; mode = ARGS[0] if ARGS else 'look'
    if mode == 'look':
        ts = [float(x) for x in ARGS[1].split(',')]; w = int(ARGS[2]) if len(ARGS) > 2 else 640; s.render.resolution_y = round(s.render.resolution_y * w / s.render.resolution_x); s.render.resolution_x = w
        if len(ARGS) > 3: s.cycles.samples = int(ARGS[3])
        d = f'{HERE}/out/{name}'; os.makedirs(d, exist_ok=True)
        for f in os.listdir(d): os.remove(f'{d}/{f}')
        for i, t in enumerate(ts):
            a = time.time(); frame(t); b = time.time(); s.render.filepath = f'{d}/{i:02d}.jpg'; bpy.ops.render.render(write_still=True); print(f'LOOK {name} {t}: scene {b - a:.2f} s, picture {time.time() - b:.2f} s', flush=True)
    elif mode == 'preview': # the whole film small and quick, every 4th picture (or every ARGS[3]-th from ARGS[1] to ARGS[2] seconds)
        s.render.resolution_x, s.render.resolution_y = 480, 300; s.cycles.samples = 12; d = f'{HERE}/prev/{name}'; os.makedirs(d, exist_ok=True); a = float(ARGS[1]) if len(ARGS) > 1 else 0.; z = float(ARGS[2]) if len(ARGS) > 2 else length; st = int(ARGS[3]) if len(ARGS) > 3 else 4; k = 0; t0 = time.time()
        for f in os.listdir(d): os.remove(f'{d}/{f}')
        for i in range(round(a * FPS), round(z * FPS), st): frame(i / FPS); s.render.filepath = f'{d}/{k:05d}.jpg'; bpy.ops.render.render(write_still=True); k += 1
        print(f'PREVIEW {name} {k} pictures {time.time() - t0:.0f} s')
    else:
        n = round(length * FPS); a = int(ARGS[1]) if len(ARGS) > 1 else 0; z = min(n, int(ARGS[2]) if len(ARGS) > 2 else n); d = f'{HERE}/frames/{name}'; os.makedirs(d, exist_ok=True); t0 = time.time(); k = 0
        st = f'{HERE}/frames/{name}.stamp'; since = (os.path.getmtime(st), int(open(st).read())) if os.path.exists(st) else (0, 0) # pictures from this number on that are older than the stamp are made again
        for i in range(a, z):
            p = f'{d}/{i:05d}.jpg'
            if os.path.exists(p) and os.path.getsize(p) > 2000 and not (i >= since[1] and os.path.getmtime(p) < since[0]): continue
            frame(i / FPS); s.render.filepath = p; bpy.ops.render.render(write_still=True); k += 1
            if k % 10 == 0: open(f'{HERE}/frames/{name}.txt', 'w').write(f'{i + 1} of {n}, {(time.time() - t0) / k:.2f} s a picture')
        print(f'FILM {name} done, {k} pictures, {time.time() - t0:.0f} s', flush=True)

def backdrop(m, back=9., width=40., front=-16., r=5., top=16.):
    """A seamless studio wall: the floor bends up behind the scene."""
    a = np.linspace(0, math.pi / 2, 24); p = [(front, 0.)] + [(back - r + r * math.sin(x), r - r * math.cos(x)) for x in a] + [(back, top)]
    v = [(s * width / 2, y, z) for y, z in p for s in (-1, 1)]; return mesh('backdrop', v, [(i * 2, i * 2 + 1, i * 2 + 3, i * 2 + 2) for i in range(len(p) - 1)], m, True)
