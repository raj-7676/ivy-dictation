"""Makes every film and picture of the setup's ring (src/assets/magnet) and of "Choose your hardware" (src/assets/machines).

    python films.py <work folder> [when loop done rest fans end switch]     without names: all of them, 1 to 2 hours on an RTX 4060

Blender (magnet.py) writes its pictures to the work folder and goes on where it stopped; here they become the app's files.
PACK=1 in the environment: only the second part, the pictures are there.
Needs ffmpeg, numpy, Pillow and Blender 4.5 (its path in BLENDER if it is somewhere else). Once before that:
  1. Poly Haven's HDRI "White Studio 01" (4K EXR, CC0) as assets/hdri/white_studio_01.exr beside this file
  2. python pcb_tex.py, then blender -b -P machines.py: processor and graphics card (machines.blend)"""
import json, os, subprocess, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.join(HERE, '..', '..', 'src', 'assets')
BLENDER = os.environ.get('BLENDER', r'C:\Program Files\Blender Foundation\Blender 4.5\blender.exe')
FLOOR = np.array([29, 26, 23.])  # the panel's color
TURN, MORE = 144, 30  # pictures of one turn, and how many of the next one follow so that it can take over in full motion
SAME = 38  # the first pictures of the end, before the arms leave, are the same for both machines and for one
FANS, STRIP = 32, 144  # pictures of the way from one blade to the next; height of the strip below a switch film
SWITCHES = 'both-card', 'both-chip', 'card-both', 'chip-both', 'card-chip', 'chip-card'
picture = lambda path: np.asarray(Image.open(path).convert('RGBA')).astype(float)


def film(path, pictures, crf):
    out, last, steps = None, None, []
    for p in pictures:
        if not out:
            out = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{p.shape[1]}x{p.shape[0]}', '-r', '60', '-i', '-',
                '-vf', 'format=gbrp,scale=out_range=tv:out_color_matrix=bt709,format=yuv420p', '-c:v', 'libx264', '-preset', 'slow', '-crf', str(crf), '-bf', '2', '-x264-params', 'aq-mode=3',
                '-color_primaries', 'bt709', '-color_trc', 'bt709', '-colorspace', 'bt709', '-movflags', '+faststart', path], stdin=subprocess.PIPE)
        out.stdin.write(p.round().clip(0, 255).astype('uint8').tobytes())
        steps.append(0. if last is None else float(np.abs(p - last).mean())); last = p
    out.stdin.close()
    assert out.wait() == 0
    print(os.path.basename(path), len(steps), 'pictures', os.path.getsize(path) // 1024, 'KB; largest steps', [(i, round(steps[i], 2)) for i in sorted(range(len(steps)), key=lambda i: -steps[i])[:4]], flush=True)


def on_floor(p, i=99):
    """On the panel's color. The loader has no shadow, so the shadow of the end comes slowly."""
    a = p[..., 3:] / 255; k = min(1, i / 26); k = k * k * (3 - 2 * k)
    if k < 1: a = a * np.where((p[..., :3].max(2, keepdims=True) * a < 6) & (a < .8), k, 1)
    return p[..., :3] * a + FLOOR * (1 - a)


def heights(path):
    """The progress at which each pixel is reached, 0 to 1. The picture has 16 bits, which Pillow cannot read in color."""
    w, h = Image.open(path).size
    raw = np.frombuffer(subprocess.run(['ffmpeg', '-v', 'error', '-i', path, '-f', 'rawvideo', '-pix_fmt', 'rgba64le', '-'], capture_output=True, check=True).stdout, '<u2').reshape(h, w, 4) / 65535.
    there = raw[..., 3] > .06; v = raw[..., 0]; first, last = np.quantile(v[there], (.002, .998)); v = np.where(there, np.clip((v - first) / (last - first) * .985, .006, .985), 0); known = there.copy()
    around = lambda a: sum(np.roll(np.roll(np.pad(a, 1), y, 0), x, 1) for y in (-1, 0, 1) for x in (-1, 0, 1))[1:-1, 1:-1]
    for _ in range(10):  # the edge goes on a little outside, so that nothing shines through between two pixels
        n = around(known.astype(float)); new = ~known & (n > 0); v = np.where(new, around(np.where(known, v, 0)) / np.maximum(n, 1), v); known |= new
    return Image.fromarray((v * 255).round().astype('uint8'))


def fans(folder):
    """The fans while they turn, on the gold card (upper half) and on the bare one, 4 beside each other; see-through outside their two openings."""
    tiles = [on_floor(picture(os.path.join(folder, f'{kind}{i:02}.png'))) for kind in ('gold', 'bare') for i in range(FANS)]; mask = Image.new('L', (tiles[0].shape[1] * 4, tiles[0].shape[0] * 4))
    for ring in json.load(open(os.path.join(folder, 'place.json')))['openings']: ImageDraw.Draw(mask).polygon([(x * 4, y * 4) for x, y in ring], fill=255)
    mask = mask.reduce(4).filter(ImageFilter.GaussianBlur(.8)); wide = np.asarray(mask.filter(ImageFilter.MaxFilter(7)))[..., None] > 0
    tiles = [np.dstack([np.where(wide, p, FLOOR), mask]) for p in tiles]
    return Image.fromarray(np.vstack([np.hstack(tiles[i:i + 4]) for i in range(0, len(tiles), 4)]).round().clip(0, 255).astype('uint8'), 'RGBA')


def with_arms(p, arms):
    """Below the picture of a jump: where arms lie over the fans (CardFans.tsx paints turning fans into the rest)."""
    a = np.asarray(Image.open(arms).convert('L')).astype(float); strip = np.zeros((STRIP, p.shape[1], 3)); strip[:a.shape[0], :a.shape[1]] = a[..., None]; strip[a.shape[0]:, :a.shape[1]] = a[-1:, :, None]; return np.vstack([p, strip])


def main(work, *what):
    at = lambda *p: os.path.join(work, *p)
    to = lambda *p: os.path.join(ASSETS, *p)
    files = lambda folder: [at(folder, f) for f in sorted(os.listdir(at(folder))) if f.endswith('.png')]
    render = lambda mode, folder, *more: subprocess.run([BLENDER, '-b', '--python-exit-code', '1', '-P', os.path.join(HERE, 'magnet.py'), '--', mode, at(folder), *more], check=True, stdout=subprocess.DEVNULL, creationflags=0x4000) if not os.environ.get('PACK') else None  # below normal: the PC stays usable
    half = lambda p: np.vstack([p[..., :3] * (p[..., 3:] / 255), np.repeat(p[..., 3:], 3, 2)])  # films have no transparency: it stands below the picture
    turn = lambda i: np.hstack([half(picture(at('loop', f'{k}{i % TURN:04}.png'))) for k in ('full', 'bare')])
    save = lambda image, *p: image.save(to(*p), quality=92, method=6)
    os.makedirs(to('magnet'), exist_ok=True)
    for mode in what or ('when', 'loop', 'done', 'rest', 'fans', 'end', 'switch'):
        if mode == 'end':
            for who in ('both', 'card', 'chip'):
                os.makedirs(at('end-' + who), exist_ok=True)
                for p in files('end-both')[:SAME] if who != 'both' else ():
                    if not os.path.exists(q := at('end-' + who, os.path.basename(p))): Image.open(p).save(q)
                render('end', 'end-' + who, who); film(to('magnet', f'end-{who}.mp4'), (on_floor(picture(p), i) for i, p in enumerate(files('end-' + who))), 16)
        elif mode == 'switch':
            for name in SWITCHES:
                render('switch', 'switch-' + name, name); render('arms', 'arms-' + name, name)
                film(to('machines', name + '.mp4'), (with_arms(on_floor(picture(p)), a) for p, a in zip(files('switch-' + name), files('arms-' + name), strict=True)), 17)
        else:
            render(mode, mode)
            if mode == 'loop': film(to('magnet', 'loop.mp4'), (turn(i) for i in range(TURN + MORE)), 17); save(Image.fromarray(turn(0).round().astype('uint8')), 'magnet', 'loop.webp')
            if mode == 'when': heights(at('when', 'when.png')).save(to('magnet', 'heights.png'), optimize=True)
            if mode == 'done': save(Image.open(at('done', 'done.png')), 'magnet', 'done.webp')
            if mode == 'fans': save(fans(at('fans')), 'machines', 'fans.webp')
            if mode == 'rest':
                for who in ('both', 'card', 'chip'): save(Image.open(at('rest', who + '.png')), 'machines', who + '.webp')


if __name__ == '__main__': main(os.path.abspath(sys.argv[1]), *sys.argv[2:])
