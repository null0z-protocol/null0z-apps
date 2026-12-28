"""Makes the pictures src/open.rs opens in its tests: one picture in each form, by another program (Pillow 12.3.0)."""
import struct, zlib
from pathlib import Path
from PIL import Image

AT = Path(__file__).parent
SIZE = (24, 16)


def picture(mode, of):
    made = Image.new(mode, SIZE)
    made.putdata([of(x, y) for y in range(SIZE[1]) for x in range(SIZE[0])])
    return made


def deep():
    """16 bits a colour, in the seven passes of a PNG that comes in more and more finely; Pillow writes neither."""
    rows = b""
    for x0, y0, dx, dy in [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]:
        for y in range(y0, SIZE[1], dy):
            rows += b"\0" + b"".join(struct.pack(">3H", x * 2570, y * 3855, 40 * 257) for x in range(x0, SIZE[0], dx))
    chunk = lambda name, data: struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
    head = struct.pack(">2I5B", *SIZE, 16, 2, 0, 0, 1)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


rgb = picture("RGB", lambda x, y: (x * 10, y * 15, 40))
grey = picture("L", lambda x, y: x * 10)
clear = picture("RGBA", lambda x, y: (x * 10, y * 15, 40, 128 if x >= 12 else 255))
black = Image.new("RGB", SIZE)
rgb.save(AT / "rgb.png")
rgb.quantize(256).save(AT / "palette.png")
(AT / "deep.png").write_bytes(deep())
rgb.save(AT / "moves.png", save_all=True, append_images=[black])
rgb.save(AT / "rgb.jpg", quality=95, subsampling=0)
rgb.save(AT / "passes.jpg", quality=95, subsampling=0, progressive=True)
rgb.convert("CMYK").save(AT / "print.jpg", quality=95, subsampling=0)
rgb.save(AT / "lossy.webp", quality=95)
rgb.save(AT / "exact.webp", lossless=True)
rgb.save(AT / "moves.webp", lossless=True, save_all=True, append_images=[black], duration=100)
grey.save(AT / "grey.png")
grey.save(AT / "grey.jpg", quality=95)
clear.save(AT / "clear.webp", lossless=True, exact=True)
