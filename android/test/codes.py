"""Tries CodeReader on codes another program draws, as a camera sees them: turned, tilted, soft, grainy, unevenly lit.

    python test/codes.py <folder of the compiled classes> [java]

It needs segno, numpy and Pillow. It says how many of each kind were read, and fails if a text is ever read wrong, or
too few are read.
"""
import random, struct, subprocess, sys
import numpy as np, segno
from PIL import Image, ImageFilter
from segno import consts

random.seed(7); np.random.seed(7)
ABC = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~%&=:/"


def link(length):
    return ("nlz:login?" + "".join(random.choice(ABC) for _ in range(length)))[:length]


def plane(at, to):
    """The eight numbers with which Pillow takes each point of the photograph from the drawing."""
    rows = []
    for (x, y), (u, v) in zip(to, at):
        rows += [[x, y, 1, 0, 0, 0, -u * x, -u * y], [0, 0, 0, x, y, 1, -v * x, -v * y]]
    return np.linalg.solve(np.array(rows, float), np.array(at, float).reshape(8))


def photograph(code, wide=1280, high=960, fill=0.75, turn=0.0, tilt=0.0, soft=0.0, grain=0.0, light=0.0, low=30, top=225):
    cells = np.array([[1 if c else 0 for c in row] for row in code.matrix], np.uint8)
    cells = np.pad(cells, 4)
    draw = Image.fromarray(np.where(np.kron(cells, np.ones((8, 8), np.uint8)) == 1, low, top).astype(np.uint8))
    side, half = draw.size[0], fill * min(wide, high) / 2
    corners = []
    for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        px, py = x * np.cos(turn) - y * np.sin(turn), x * np.sin(turn) + y * np.cos(turn)
        deep = 1 + tilt * (0.8 * px + 0.6 * py)
        corners.append((wide / 2 + half * px / deep, high / 2 + half * py / deep))
    # Drawn at twice the size and halved, as a lens gathers what falls on a point.
    big = [(2 * x, 2 * y) for x, y in corners]
    at = [(0, 0), (side, 0), (side, side), (0, side)]
    seen = draw.transform((2 * wide, 2 * high), Image.Transform.PERSPECTIVE, plane(at, big), Image.Resampling.BICUBIC, fillcolor=150)
    seen = seen.resize((wide, high), Image.Resampling.BOX)
    if soft:
        seen = seen.filter(ImageFilter.GaussianBlur(soft))
    grey = np.asarray(seen, float)
    if light:
        grey = grey * np.linspace(1 - light, 1, wide)[None, :]
    if grain:
        grey = grey + np.random.normal(0, grain, grey.shape)
    return np.clip(grey, 0, 255).astype(np.uint8)


def codes():
    """Each kind of trial: its name, the pictures with their texts, and the least that must be read."""
    make = lambda text, version, level: segno.make(text, version=version, error=level, boost_error=False, micro=False)
    whole = []
    for version in range(1, 41):
        for level in "lmqh":
            for mode in ("byte", "alphanumeric", "numeric"):
                abc = {"byte": ABC, "alphanumeric": "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:", "numeric": "0123456789"}[mode]
                # As much as this version takes, so every block holds data.
                wider = 0 if version < 10 else 1 if version < 27 else 2
                count = {"byte": 16 if wider else 8, "alphanumeric": 9 + 2 * wider, "numeric": 10 + 2 * wider}[mode]
                bits = consts.SYMBOL_CAPACITY[version][getattr(consts, f"ERROR_LEVEL_{level.upper()}")] - 4 - count
                room = {"byte": bits // 8, "alphanumeric": bits * 2 // 11, "numeric": bits * 3 // 10}[mode]
                text = "".join(random.choice(abc) for _ in range(room))
                code = segno.make(text, version=version, error=level, mode=mode, boost_error=False, micro=False)
                cell = 4
                side = (17 + 4 * version + 8) * cell
                whole.append((text, photograph(code, side + 40, side + 40, side / (side + 40))))
    yield "every version, level and mode, flat", whole, 1.0
    for name, lengths, how, least in [
        ("a sign-in, held as a hand holds it", (250, 450), dict(turn=0.15, tilt=0.08, soft=0.6, grain=4), 0.97),
        ("a sign-in, any way up", (250, 450), dict(turn=None, tilt=0.06, soft=0.5, grain=4), 0.95),
        ("a sign-in, tilted far", (250, 450), dict(turn=0.2, tilt=0.18, soft=0.5, grain=4), 0.85),
        ("a sign-in, soft", (250, 450), dict(turn=0.1, tilt=0.05, soft=1.4, grain=3), 0.9),
        ("a sign-in, half in shade", (250, 450), dict(turn=0.1, tilt=0.05, soft=0.6, grain=4, light=0.6), 0.95),
        ("a sign-in, faint", (250, 450), dict(turn=0.1, tilt=0.05, soft=0.6, grain=3, low=110, top=170), 0.9),
        ("a sign-in, small in the picture", (250, 450), dict(turn=0.1, tilt=0.05, soft=0.4, grain=3, fill=0.5), 0.9),
        ("an action, near", (700, 1200), dict(turn=0.1, tilt=0.04, soft=0.5, grain=3, fill=0.92, wide=1920, high=1080), 0.9),
    ]:
        shots = []
        for _ in range(40):
            text = link(random.randint(*lengths))
            here = dict(how)
            here["turn"] = random.uniform(0, 6.283) if how["turn"] is None else random.uniform(-1, 1) * how["turn"]
            here["tilt"] = random.uniform(-1, 1) * how["tilt"]
            shots.append((text, photograph(segno.make(text, error=random.choice("lm"), boost_error=False, micro=False), **here)))
        yield name, shots, least
    # Codes with some of their cells the wrong way. A cell in 50 is a byte in 7, which level H mends; the others have more
    # wrong than theirs can. None is read wrong.
    for level, share, least in (("h", 0.02, 0.95), ("l", 0.02, 0.0), ("m", 0.2, 0.0), ("l", 0.5, 0.0)):
        shots = []
        for _ in range(40):
            text = link(random.randint(20, 900))
            code = segno.make(text, error=level, boost_error=False, micro=False)
            cells = np.array([list(row) for row in code.matrix]) != 0
            hurt = np.random.random(cells.shape) < share
            hurt[:9, :9] = hurt[-9:, :9] = hurt[:9, -9:] = False
            code = type("Hurt", (), {"matrix": cells ^ hurt})
            shots.append((text, photograph(code, turn=random.uniform(0, 6.283), soft=0.4, grain=3)))
        yield f"level {level.upper()}, {share:.0%} of the cells wrong", shots, least
    # No code: nothing is read.
    none = []
    for _ in range(30):
        grey = np.random.normal(128, 60, (960, 1280)) if _ % 2 else np.kron(np.random.randint(0, 2, (96, 128)) * 200 + 20, np.ones((10, 10)))
        none.append((None, np.clip(grey, 0, 255).astype(np.uint8)))
    yield "no code in the picture", none, 1.0


def main():
    java = sys.argv[2] if len(sys.argv) > 2 else "java"
    bad = False
    for name, shots, least in codes():
        sent = b"".join(struct.pack(">ii", g.shape[1], g.shape[0]) + g.tobytes() for _, g in shots)
        done = subprocess.run([java, "-cp", sys.argv[1], "org.null0z.wallet.ReadCodes"], input=sent, capture_output=True)
        lines = done.stdout.decode("utf-8").splitlines()
        if done.returncode or len(lines) != len(shots):
            sys.exit(f"{name}: the reader stopped after {len(lines)} of {len(shots)}\n{done.stderr.decode()[-2000:]}")
        right = wrong = 0
        times = []
        for (text, _), line in zip(shots, lines):
            took, _, said = line.partition(" ")
            times.append(int(took))
            right += said == (text or "-")
            wrong += said != (text or "-") and said != "-"
        failed = wrong or right < least * len(shots)
        bad |= bool(failed)
        print(f"{'NO ' if failed else 'ok '} {name}: {right} of {len(shots)}, {wrong} wrong, {sorted(times)[len(times) // 2]} ms, {max(times)} at most", flush=True)
    sys.exit(bad)


if __name__ == "__main__":
    main()
