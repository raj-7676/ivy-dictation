"""The symbiote: a living liquid that shoots out feelers, takes hold of the machines, crawls over them and covers them."""
from lib import *
from mathutils.bvhtree import BVHTree
from lib import HERE
HOME = {'chip': Vector((-2.45, -1.03, 0)), 'card': Vector((2.45, 1.03, 0))}

def honey(name='honey', black=False, base=(1., .30, .012), trans=.35, glow=.10, rough=.06):
    """Thick, wet, golden: light goes a good way in and comes out warmer. black=True: the film's symbiote, black with a warm shine."""
    if black: return mat(name, color=(.0035, .0032, .0035), rough=.07, coat=1., coatr=.03, spec=.6)
    m = mat(name, rough=rough, coat=.6, coatr=.02, ior=1.47, color=base, glass=trans); b = bsdf(m); b.inputs['Subsurface Weight'].default_value = 1.; b.inputs['Subsurface Radius'].default_value = (1., .32, .03); b.inputs['Subsurface Scale'].default_value = .22
    b.inputs['Emission Color'].default_value = (1., .25, .01, 1); b.inputs['Emission Strength'].default_value = glow; return m

class Goo:
    """Points with a size, melted into one skin."""
    def __init__(self, m, voxel=.024, blur=9, name='goo', threshold=.12, rough=.030):
        self.o = mesh(name, [(0, 0, -50)]); t = bpy.data.node_groups.new(name, 'GeometryNodeTree'); t.interface.new_socket('Geometry', in_out='INPUT', socket_type='NodeSocketGeometry'); t.interface.new_socket('Geometry', in_out='OUTPUT', socket_type='NodeSocketGeometry')
        n = N(t); i = n('NodeGroupInput'); o = n('NodeGroupOutput'); at = n('GeometryNodeInputNamedAttribute', {'Name': 'r'}, data_type='FLOAT')
        p = n('GeometryNodeMeshToPoints', {'Mesh': i.outputs[0], 'Radius': at.outputs[0]}); v = n('GeometryNodePointsToVolume', {'Points': p.outputs[0], 'Voxel Size': voxel, 'Radius': at.outputs[0]}, resolution_mode='VOXEL_SIZE')
        q = n('GeometryNodeVolumeToMesh', {'Volume': v.outputs[0], 'Threshold': threshold}); g = q.outputs[0]
        if blur: b = n('GeometryNodeBlurAttribute', {'Iterations': blur}, data_type='FLOAT_VECTOR'); n.to(n('GeometryNodeInputPosition').outputs[0], b.inputs['Value'] if 'Value' in b.inputs else b.inputs[0]); s = n('GeometryNodeSetPosition', {'Geometry': g, 'Position': b.outputs[0]}); g = s.outputs[0]
        if rough: # never quite even, like something alive
            ns = n('ShaderNodeTexNoise', {'Scale': 2.6, 'Detail': 1.}, noise_dimensions='4D'); self.w = ns.inputs['W']; q_ = n('ShaderNodeVectorMath', operation='SCALE'); n.to(n('GeometryNodeInputNormal').outputs[0], q_.inputs[0]); n.to(n.math('MULTIPLY', n.math('SUBTRACT', ns.outputs[0], .45), rough * 3), q_.inputs['Scale']); s = n('GeometryNodeSetPosition', {'Geometry': g, 'Offset': q_.outputs[0]}); g = s.outputs[0]
        k = n('GeometryNodeSetShadeSmooth', {'Geometry': g}); z = n('GeometryNodeSetMaterial', {'Geometry': k.outputs[0]}); z.inputs['Material'].default_value = m; n.to(z.outputs[0], o.inputs[0])
        self.mod = self.o.modifiers.new('goo', 'NODES'); self.mod.node_group = t
    def put(self, p, r):
        """p: n x 3, r: n"""
        p = np.asarray(p, np.float32).reshape(-1, 3); r = np.asarray(r, np.float32).ravel(); k = r > 1e-4; p, r = p[k], r[k]
        if not len(p): p, r = np.array([[0, 0, -50]], np.float32), np.array([.05], np.float32)
        d = self.o.data; d.clear_geometry(); d.vertices.add(len(p)); d.vertices.foreach_set('co', p.ravel()); a = d.attributes.get('r') or d.attributes.new('r', 'FLOAT', 'POINT'); a.data.foreach_set('value', r); d.update()

class Hairs:
    """Strands too thin for the skin: `n` tubes of `k` points."""
    def __init__(self, m, n, k, name='hairs'):
        c = bpy.data.curves.new(name, 'CURVE'); c.dimensions = '3D'; c.bevel_depth = 1.; c.bevel_resolution = 3; c.use_fill_caps = True
        for _ in range(n): s = c.splines.new('POLY'); s.points.add(k - 1); s.use_smooth = True
        c.materials.append(m); self.c = c; self.o = link(bpy.data.objects.new(name, c)); self.k = k
    def put(self, p, r):
        """p: n x k x 3, r: n x k"""
        p = np.concatenate([p, np.ones((*p.shape[:2], 1))], 2).astype(np.float32); r = np.maximum(r, 0).astype(np.float32)
        for s, a, b in zip(self.c.splines, p, r):
            if b.max() < 1e-4: a = a * 0 + np.array([0, 0, -50, 1], np.float32)
            s.points.foreach_set('co', a.ravel()); s.points.foreach_set('radius', b)
        self.c.update_tag()

class Machine:
    """Processor or graphics card, standing in the scene, with its heights (for what crawls over it) and its skin of honey."""
    def __init__(self, who, m=None, loc=None, rot=0., scale=1., voxel=.016):
        have = bpy.data.collections.get(who)
        if not have:
            with bpy.data.libraries.load(f'{HERE}/machines.blend') as (a, b): b.collections = [who]
            have = b.collections[0]
        self.who = who; self.root = empty(who + '_root', loc if loc is not None else HOME[who]); self.root.rotation_euler[2] = rot; self.root.scale = (scale,) * 3; self.parts = {}
        for o in list(have.objects): link(o); o.parent = self.root; self.parts[o.name] = o
        self.fans = [o for k, o in self.parts.items() if k.startswith('card_fan')]
        # heights, holes closed
        self.half = (1.02, 1.02) if who == 'chip' else (1.78, .76); bm = bmesh.new()
        for o in self.parts.values(): d = o.data.copy(); d.transform(o.matrix_basis); bm.from_mesh(d); bpy.data.meshes.remove(d)
        tree = BVHTree.FromBMesh(bm); self.step = .02; hx, hy = self.half; nx, ny = int(2 * hx / self.step) + 1, int(2 * hy / self.step) + 1; h = np.zeros((nx, ny), np.float32)
        for i in range(nx):
            for j in range(ny):
                q = tree.ray_cast(Vector((-hx + i * self.step, -hy + j * self.step, 3)), Vector((0, 0, -1)))[0]; h[i, j] = q.z if q else 0
        k = 5 if who == 'card' else 2; pad = lambda a, f, n: f([np.roll(np.roll(a, x, 0), y, 1) for x in range(-n, n + 1) for y in range(-n, n + 1)], 0); e = np.pad(h, k); e = pad(pad(e, np.max, k), np.min, k)[k:-k, k:-k]; self.h = np.maximum(e, h)
        # the skin: the whole machine, 2 hundredths thicker, soft
        if m:
            me = bpy.data.meshes.new('s'); free = bmesh.new() # no honey on the fans: they turn
            for o in self.parts.values():
                if o not in self.fans: d = o.data.copy(); d.transform(o.matrix_basis); free.from_mesh(d); bpy.data.meshes.remove(d)
            # the open sides below the card's cover are closed by the honey: in there gold mirrors itself until it is red (Yash: "what is this red sort of thing")
            for x0, x1, y0, y1 in ((-1.56, -.10, -.605, -.54), (-.12, 1.02, -.560, -.52), (1.0, 1.58, -.605, -.54), (1.53, 1.585, -.60, .60), (-1.56, -1.51, -.60, .60)) if who == 'card' else (): bmesh.ops.create_cube(free, size=1, matrix=Matrix.Translation(((x0 + x1) / 2, (y0 + y1) / 2, .235)) @ Matrix.Diagonal((x1 - x0, y1 - y0, .39, 1)))
            free.to_mesh(me); free.free(); s = link(bpy.data.objects.new(who + '_skin', me)); s.parent = self.root; t = bpy.data.node_groups.new('skin_' + who, 'GeometryNodeTree')
            for io in ('INPUT', 'OUTPUT'): t.interface.new_socket('Geometry', in_out=io, socket_type='NodeSocketGeometry')
            n = N(t); i = n('NodeGroupInput'); o = n('NodeGroupOutput'); v = n('GeometryNodeMeshToVolume', {'Mesh': i.outputs[0], 'Voxel Size': voxel, 'Interior Band Width': voxel * 3}, resolution_mode='VOXEL_SIZE'); q = n('GeometryNodeVolumeToMesh', {'Volume': v.outputs[0], 'Threshold': .1})
            b = n('GeometryNodeBlurAttribute', {'Iterations': 5}, data_type='FLOAT_VECTOR'); n.to(n('GeometryNodeInputPosition').outputs[0], b.inputs[0]); z = n('GeometryNodeSetPosition', {'Geometry': q.outputs[0], 'Position': b.outputs[0]}); n.to(z.outputs[0], o.inputs[0]); s.modifiers.new('g', 'NODES').node_group = t; bpy.context.view_layer.update(); bake(s); s.data.materials.clear(); s.data.materials.append(m); s.data.shade_smooth()
            nv = len(s.data.vertices); a = np.empty(nv * 3, np.float32); s.data.vertices.foreach_get('co', a); self.v = a.reshape(-1, 3).copy(); a = np.empty(nv * 3, np.float32); s.data.vertices.foreach_get('normal', a); self.n = a.reshape(-1, 3).copy(); self.skin = s
            r = np.random.default_rng(4); w = r.uniform(1.2, 2.6, (6, 3)); f = r.uniform(0, 6.28, 6); self.wave = np.sin(self.v[:, 0] * 5.1 + 2.2 * np.sin(self.v[:, 1] * 3.3)) + np.sin(self.v[:, 1] * 6.7 + 1.7 * np.sin(self.v[:, 0] * 4.1 + 1)); self.grain = sum(np.sin(self.v @ w[i] * (2.2 + i) + f[i]) / (1 + i * .5) for i in range(6)) / 3
            t = bpy.data.node_groups.new('cut_' + who, 'GeometryNodeTree') # what has no honey yet is cut away
            for io in ('INPUT', 'OUTPUT'): t.interface.new_socket('Geometry', in_out=io, socket_type='NodeSocketGeometry')
            n = N(t); i = n('NodeGroupInput'); o = n('NodeGroupOutput'); at = n('GeometryNodeInputNamedAttribute', {'Name': 'thick'}, data_type='FLOAT'); c = n('FunctionNodeCompare', {0: at.outputs[0], 1: .0004}, data_type='FLOAT', operation='LESS_THAN'); g = n('GeometryNodeDeleteGeometry', {'Geometry': i.outputs[0], 'Selection': c.outputs[0]}, domain='POINT'); n.to(g.outputs[0], o.inputs[0]); s.modifiers.new('cut', 'NODES').node_group = t; s.data.attributes.new('thick', 'FLOAT', 'POINT')
            self.free = np.any([np.hypot(self.v[:, 0] - o.location.x, self.v[:, 1] - o.location.y) < .53 for o in self.fans] or [np.zeros(nv, bool)], 0) & (self.v[:, 2] < .40)
            self.coat(0., [(0, 0)])
        bm.free()
    def height(self, x, y):
        """Height of the machine at places in its own space."""
        i = (np.asarray(x) + self.half[0]) / self.step; j = (np.asarray(y) + self.half[1]) / self.step; nx, ny = self.h.shape; inside = (i >= 0) & (j >= 0) & (i < nx - 1) & (j < ny - 1); i = np.clip(i, 0, nx - 1.001); j = np.clip(j, 0, ny - 1.001); a, b = i.astype(int), j.astype(int); u, v = i - a, j - b; h = self.h
        return np.where(inside, (h[a, b] * (1 - u) + h[a + 1, b] * u) * (1 - v) + (h[a, b + 1] * (1 - u) + h[a + 1, b + 1] * u) * v, 0.)
    def coat(self, x, spots, thick=.016):
        """x: 0 bare to 1 covered, starting at `spots` (places on the machine)."""
        s = self.skin; s.hide_render = x <= 0
        if x <= 0: return
        d = np.min([np.hypot(self.v[:, 0] - a, self.v[:, 1] - b) for a, b in spots], 0) + (self.h.max() - self.v[:, 2]) * .55 + self.grain * .16; lo, hi = d.min(), d.max(); front = lerp(lo - .05, hi + .35, x); e = np.where(self.free, -1, front - d)
        k = (thick + .022) * np.sqrt(np.clip(e / .09, 0, 1)) + .034 * np.exp(-((e - .10) / .07) ** 2) * np.clip(e / .05, 0, 1) * (1 - x ** 6); k = np.where(e > 0, k, 0)
        s.data.vertices.foreach_set('co', (self.v + self.n * ((k + .0045 * self.wave * np.clip(e / .2, 0, 1))[:, None] - .016)).astype(np.float32).ravel()); s.data.attributes['thick'].data.foreach_set('value', k.astype(np.float32)); s.data.update()
    def spin(self, a):
        for o in self.fans: o.rotation_euler[2] = a
    def world(self, p):
        """Own places (n x 3) to places in the scene."""
        m = np.array(self.root.matrix_world); return p @ m[:3, :3].T + m[:3, 3]

class Grab:
    """One hold on one machine. src: where the strands leave (n x 3) and way: the direction they leave in (n x 3), n = strands."""
    AIR, LAND = 90, 70
    def __init__(self, machine, src, way, seed=1, thick=(.050, .085), side=(1., 0.), calm=1., n_lumps=70, blob=.20, arch=1., emerge=False):
        r = np.random.default_rng(seed); self.m = machine; S = len(src); self.S = S; self.src = np.array(src, float); way = np.array(way, float); way /= np.linalg.norm(way, axis=1, keepdims=True) + 1e-9
        k = np.arange(S); self.fat = np.where(k % 5 == 0, r.uniform(*thick, S), np.where(k % 5 == 2, r.uniform(.018, .032, S), r.uniform(.0045, .012, S)))
        hx, hy = machine.half; sx, sy = side; c = np.array(self.m.root.location)
        # where they land: from the near edge to well inside, spread along the other side
        reach = r.uniform(0, 1, S) ** 1.3; along = (k + .5) / S * 2 - 1; along = along[r.permutation(S)] * .82; ux, uy = np.array([sx, sy]) / math.hypot(sx, sy)
        X = -ux * hx * (.90 - 1.25 * reach) * .92 + -uy * hx * along; Y = -uy * hy * (.90 - 1.25 * reach) * .92 + ux * hy * along if abs(ux) > .3 else -uy * hy * (.9 - 1.25 * reach) + ux * hy * along; X = np.clip(X, -hx * .9, hx * .9); Y = np.clip(Y, -hy * .85, hy * .85)
        self.spot = np.c_[X, Y]; land = self.m.world(np.c_[X, Y, self.m.height(X, Y) + .012]); d = land - self.src; far = np.linalg.norm(d, axis=1, keepdims=True); w = np.cross(d, [0, 0, 1.]); w /= np.linalg.norm(w, axis=1, keepdims=True) + 1e-9
        self.d, self.w, self.far = d, w, far; self.land = land; lift = r.uniform(.25, .75, (S, 1)) * arch; self.p1 = d * .22 + way * far * r.uniform(.16, .42, (S, 1)) + w * r.uniform(-.35, .35, (S, 1)); self.p2 = d * .80 + np.array([0, 0, 1.]) * lift * far * .42 + w * r.uniform(-.28, .28, (S, 1))
        # how they crawl on: a wandering walk over the surface
        L = self.LAND; walk = np.zeros((S, L, 2)); p = self.spot.copy(); a = np.arctan2(uy, ux) + r.uniform(-1.1, 1.1, S); turn = r.uniform(-.05, .05, S)
        for i in range(L): walk[:, i] = p; home_ = np.arctan2(-p[:, 1] / hy, -p[:, 0] / hx); edge = np.clip((np.maximum(np.abs(p[:, 0]) / hx, np.abs(p[:, 1]) / hy) - .70) / .25, 0, 1); turn = turn * .93 + r.normal(0, .035, S) + edge * .16 * np.sin(home_ - a); a = a + turn; p = p + np.c_[np.cos(a), np.sin(a)] * .024 * (hx if self.m.who == 'card' else 1.)
        z = self.m.height(walk[..., 0], walk[..., 1]); over = (np.abs(walk[..., 0]) > hx * .96) | (np.abs(walk[..., 1]) > hy * .93); self.stays = 1 - np.minimum(1, np.cumsum(over, 1)); self.stays = np.concatenate([np.ones((S, self.AIR)), np.minimum(1, np.cumsum(self.stays[:, ::-1], 1)[:, ::-1] / 7)], 1) # none hangs over the edge
        lies = np.any([np.hypot(walk[..., 0] - o.location.x, walk[..., 1] - o.location.y) < .58 for o in self.m.fans] or [np.zeros((S, L), bool)], 0).astype(float); lies = np.mean([np.roll(lies, k, 1) for k in (-2, -1, 0, 1, 2)], 0); self.lies = np.concatenate([np.zeros((S, self.AIR)), lies], 1) # what lies over a fan melts before it turns
        for _ in range(4): z[:, 1:-1] = np.maximum(z[:, 1:-1], (z[:, :-2] + z[:, 2:]) / 2 - .001)
        self.walk = self.m.world(np.dstack([walk, z + .006]).reshape(-1, 3)).reshape(S, L, 3)
        q = (k % 5 == 0); thin = ~q & (k % 5 != 2); self.begin = np.where(thin, r.uniform(0, .16, S), r.uniform(.10, .34, S)); self.takes = np.where(thin, r.uniform(.20, .34, S), r.uniform(.30, .46, S)) / calm; self.go_ = np.where(thin, r.uniform(1.0, 1.5, S), r.uniform(1.15, 1.6, S)); self.phase = r.uniform(0, 6.28, S); self.creep = r.uniform(.45, 1., S); self.calm = calm
        self.lump_on = r.choice(np.flatnonzero(q), n_lumps); self.lump_t = np.sort(r.uniform(.16, .92, n_lumps)); self.lump_r = blob * r.uniform(.45, 1., n_lumps) ** 1.2; self.lump_off = r.normal(0, 1, (n_lumps, 3)) * .055; self.lump_from = r.normal(0, 1, (n_lumps, 3)); self.lump_from /= np.linalg.norm(self.lump_from, axis=1, keepdims=True)
        self.thinset = np.flatnonzero(self.fat < .036); self.fatset = np.flatnonzero(self.fat >= .036); self.emerge = emerge
    def at(self, t, src=None):
        """Strands at t seconds after the start: places S x K x 3 and sizes S x K."""
        S = self.S; s0 = self.src if src is None else src; t = t * self.calm; A = self.AIR; a = np.linspace(0, 1, A)[None, :, None]; b = 1 - a; slack = 1 - .8 * nsmooth((t - self.begin - self.takes) / .7)[:, None]
        d = self.land - s0; p1 = d * .25 * (1 - slack) + self.p1 * slack; p2 = d * .75 * (1 - slack) + (self.p2 - self.d + d) * slack + np.array([0, 0, .18]) * self.far * (1 - slack) * .4
        air = s0[:, None] + 3 * b * b * a * p1[:, None] + 3 * b * a * a * p2[:, None] + a ** 3 * d[:, None]
        wild = .10 * (.18 + .82 * slack) * np.minimum(1, self.far); wave = wild[:, :, None] * (np.sin(a * 8.5 - t * 13 + self.phase[:, None, None]) + .5 * np.sin(a * 17 - t * 19 + 2 * self.phase[:, None, None])) * np.sin(np.pi * a); air = air + self.w[:, None] * wave; air[..., 2:] += wave * .5
        P = np.concatenate([air, self.walk], 1); u = np.r_[np.linspace(0, 1, A), 1 + np.arange(1, self.LAND + 1) / self.LAND][None]
        fly = 1 - (1 - np.clip((t - self.begin) / self.takes, 0, 1)) ** 2.2; crawl = nsmooth((t - self.begin - self.takes) / 1.5) * self.creep; head = (fly + crawl)[:, None]; tail = (nsmooth((t - self.go_) / .42) * 1.02)[:, None]
        R = self.fat[:, None] * np.sqrt(np.clip((head - u) / (.10 + .25 * (head > 1)), 0, 1)) * np.where(tail > 0, np.sqrt(np.clip((u - tail) / .16, 0, 1)), 1) * (head > .01)
        waist = np.where(u < 1, 1 - .42 * np.sin(np.pi * np.clip(u, 0, 1)), 1.); lump = 1 + .9 * np.maximum(0, np.sin(u * 10 - t * 15 + self.phase[:, None])) ** 4 * (u < 1); root = 1 + (.25 if self.emerge else 1.4 * (1 - smooth(part(t, .25, .8)))) * np.exp(-u / .07) * (tail <= 0); foot = 1 + 1.3 * np.exp(-((u - 1) / .06) ** 2) * (head > 1); flat = np.where(u > 1, .80 * (1 - .45 * np.clip(u - 1, 0, 1)), 1.)
        fade = 1 - nsmooth((t - 1.75) / .6) * (u >= 1)
        return P, R * waist * lump * root * foot * flat * fade * self.stays * (1 - self.lies * nsmooth((t - 1.10) / .35))
    def lumps(self, t, src=None, heart=None, size=.4, emerge=False):
        """The mass that flows along the thick strands. Before it leaves it is a body of radius `size` round `heart`."""
        t = t * self.calm; k = self.lump_on; s0 = (self.src if src is None else src)[k]; heart = s0.mean(0) if heart is None else np.asarray(heart); u = nsmooth((t - self.lump_t) / .55); a = u[:, None]; b = 1 - a; d = self.land[k] - s0
        way = s0 + 3 * b * b * a * (d * .3) + 3 * b * a * a * (d * .78 + np.array([0, 0, .16]) * self.far[k]) + a ** 3 * d; spin = t * 2.; c, s = math.cos(spin), math.sin(spin); f = self.lump_from @ np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]]); home = s0 - d * .02 if emerge else heart + f * size * .62; p = home * (1 - nsmooth(u * 3))[:, None] + way * nsmooth(u * 3)[:, None] + self.lump_off * np.sin(np.pi * u)[:, None]
        r = self.lump_r * (1 - .50 * np.sin(np.pi * u)) * (1 - .42 * nsmooth((u - .72) / .28)) * (1 - nsmooth((t - self.lump_t - .55) / .4)); v = d / (np.linalg.norm(d, axis=1, keepdims=True) + 1e-9); long = (.35 + 2.3 * np.sin(np.pi * u))[:, None]; r = r * (nsmooth(u * 4) if emerge else 1.)
        k = np.linspace(-1, 1, 7); q = (p[:, None] + v[:, None] * (k[None, :, None] * r[:, None, None] * long[:, None])).reshape(-1, 3); q[:, 2] += (np.sin(k * 3)[None] * r[:, None] * .15).ravel(); return q, (r[:, None] * (1 - .55 * k[None] ** 2)).ravel()
    def coat(self, t): return inout(part(t * self.calm, .34, 1.75))
    def spots(self): return self.spot[self.fatset][:6]

def dense(P, R, gap=.35):
    """Strands as points so close that they melt into a smooth rope."""
    n = 3; k = np.linspace(0, 1, n, False)[None, None, :, None]; a = P[:, :-1, None] * (1 - k) + P[:, 1:, None] * k; r = R[:, :-1, None] * (1 - k[..., 0]) + R[:, 1:, None] * k[..., 0]; return a.reshape(-1, 3), r.reshape(-1)

class Finale:
    """The end that five films share: the symbiote leaves its place, parts in two and takes hold of both machines."""
    def __init__(self, heart=(0, 0, .75), m=None, n=36, seed=5, src=None, hair_m=None, voxel=.024, size=.42, emerge=False, blob=.20, chip=None, card=None, pose=None, calm=1., thick=(.050, .085), arch=1.):
        self.m = m or honey(); self.emerge = emerge; self.heart = np.array(heart, float); self.size = size; self.chip = Machine('chip', self.m, loc=chip); self.card = Machine('card', self.m, loc=card); self.goo = Goo(self.m, voxel); r = np.random.default_rng(seed); self.G = []; self.home = [x.root.location.copy() for x in (self.chip, self.card)]
        for k, a in zip((self.chip, self.card), pose or ()): k.root.rotation_euler = [math.radians(x) for x in a]
        bpy.context.view_layer.update()
        for i, k in enumerate((self.chip, self.card)):
            c = np.array(k.root.location); side = (c - self.heart)[:2]; a = np.arctan2(side[1], side[0]) + r.uniform(-1.25, 1.25, n); e = r.uniform(-.25, 1.1, n); way = np.c_[np.cos(a) * np.cos(e), np.sin(a) * np.cos(e), np.sin(e)]
            s0, w0 = (self.heart + way * size * .62, way) if src is None else src(i, n, r); self.G.append(Grab(k, s0, w0, seed=seed + 1 + i, side=side, calm=calm, thick=thick, arch=arch, blob=blob, emerge=emerge))
        self.hair = Hairs(hair_m or self.m, sum(len(g.thinset) for g in self.G), Grab.AIR + Grab.LAND); f = r.normal(0, 1, (46, 3)); self.f = f / np.linalg.norm(f, axis=1, keepdims=True) * r.uniform(.25, 1., (46, 1)); self.fr = r.uniform(.30, .52, 46); self.fp = r.uniform(0, 6.28, 46)
    def slide(self, x, far=(5., 5.)):
        """x: 0 far outside, 1 in place."""
        for k, h, s, f in zip((self.chip, self.card), self.home, (-1, 1), far): k.root.location = h + Vector((s * f * (1 - x), 0, 0))
        bpy.context.view_layer.update()
    def body(self, t, size=None, heart=None):
        """The lump of living honey, before it goes."""
        size = self.size if size is None else size; h = self.heart if heart is None else np.asarray(heart); a = t * 1.7 + self.fp * .15; c, s = np.cos(a), np.sin(a); p = np.c_[self.f[:, 0] * c - self.f[:, 1] * s, self.f[:, 0] * s + self.f[:, 1] * c, self.f[:, 2] * (1 + .15 * np.sin(t * 5 + self.fp))]; p *= 1 + .16 * np.sin(t * 6.3 + self.fp)[:, None]; return h + p * size * .80, self.fr * size * (1 + .1 * np.sin(t * 8 + self.fp * 2))
    def at(self, t, extra=None, body=True, src=None):
        """t: seconds since the symbiote jumps."""
        self.goo.w.default_value = t * .8
        P, R, HP, HR = [], [], [], []
        for i, g in enumerate(self.G):
            p, q = g.at(t, None if src is None else src[i]); a, b = dense(p[g.fatset], q[g.fatset]); P.append(a); R.append(b); HP.append(p[g.thinset]); HR.append(q[g.thinset]); x = 1 - smooth(part(t, .35, 1.1)); a, b = g.lumps(t, None if src is None else src[i], heart=self.heart, size=self.size * x, emerge=self.emerge); k = smooth(part(t, .0, .14)); P.append(a); R.append(b * k); g.m.coat(g.coat(t), g.spots())
        x = self.size * (1 - smooth(part(t, .25, 1.15)))
        if body and x > .01: a, b = self.body(t, x); P.append(a); R.append(b)
        if extra is not None: P.append(extra[0]); R.append(extra[1])
        self.goo.put(np.concatenate(P), np.concatenate(R)); self.hair.put(np.concatenate(HP), np.concatenate(HR))
    def rest(self, extra=None):
        """Nothing of it to be seen yet."""
        self.goo.put(*(extra if extra is not None else (np.zeros((0, 3)), np.zeros(0)))); n = len(self.hair.c.splines); self.hair.put(np.zeros((n, self.hair.k, 3)), np.zeros((n, self.hair.k))); self.chip.coat(0, [(0, 0)]); self.card.coat(0, [(0, 0)])
