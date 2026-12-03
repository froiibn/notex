"""Convert the approved artwork into Windows ICO frames; never modify the PNG.

Run from any directory: python rust-port/assets/generate-app-icon.py
Pillow is needed only to regenerate the checked-in ICO, not to build notex.
"""
from io import BytesIO
from pathlib import Path
import struct

from PIL import Image, ImageOps

SOURCE = Path(__file__).with_name("notex-icon-graffiti.png")
OUTPUT = SOURCE.with_suffix(".ico")
SIZES = (16, 24, 32, 48, 64, 128, 256)


def frames():
    with Image.open(SOURCE) as original:
        # Premultiplied filtering prevents the hidden RGB of transparent pixels
        # from introducing a fringe. Every size comes directly from the source.
        source = original.convert("RGBA").convert("RGBa")
        result = []
        for size in SIZES:
            scaled = ImageOps.contain(source, (size, size), Image.Resampling.LANCZOS).convert("RGBA")
            frame = Image.new("RGBA", (size, size), (0, 0, 0, 0))
            frame.alpha_composite(scaled, ((size - scaled.width) // 2, (size - scaled.height) // 2))
            result.append(frame)
        return result


def dib(frame):
    size = frame.width
    bottom_up = frame.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    color = bottom_up.tobytes("raw", "BGRA")
    stride = ((size + 31) // 32) * 4
    mask = bytearray(stride * size)
    for index, alpha in enumerate(bottom_up.getchannel("A").tobytes()):
        if alpha == 0:
            y, x = divmod(index, size)
            mask[y * stride + x // 8] |= 0x80 >> (x % 8)
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, len(color), 0, 0, 0, 0)
    return header + color + mask


def generate():
    images = frames()
    payloads = [dib(frame) for frame in images]
    output = BytesIO()
    output.write(struct.pack("<HHH", 0, 1, len(images)))
    offset = 6 + 16 * len(images)
    for size, payload in zip(SIZES, payloads):
        output.write(struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(payload), offset))
        offset += len(payload)
    for payload in payloads:
        output.write(payload)
    OUTPUT.write_bytes(output.getvalue())
    print(f"Created {OUTPUT}: {', '.join(map(str, SIZES))} px, 32-bit RGBA")


if __name__ == "__main__":
    generate()
