"""Regenerate kaje.ico with Python's standard library."""

from pathlib import Path
from struct import pack
from zlib import compress, crc32


SIZES = (16, 32, 48, 256)
ACCENT = (0x25, 0x63, 0xEB)  # docs/DESIGN.md, açık tema
SAMPLES = (0.125, 0.375, 0.625, 0.875)


def letter(x, y):
    """Draw a K on a 16-unit grid."""
    stem = 4 <= x <= 6.5 and 3.5 <= y <= 12.5
    arms = 6 <= x <= 12 and 3.5 <= y <= 12.5 and abs(abs(y - 8) - (x - 6)) <= 1.5
    return stem or arms


def png_chunk(kind, data):
    return pack(">I", len(data)) + kind + data + pack(">I", crc32(kind + data))


def png_image(size):
    pixels = bytearray()
    for row in range(size):
        pixels.append(0)  # PNG filtresi: None
        for col in range(size):
            coverage = sum(
                letter((col + x) * 16 / size, (row + y) * 16 / size)
                for y in SAMPLES
                for x in SAMPLES
            ) / (len(SAMPLES) ** 2)
            pixels.extend(round(channel + coverage * (255 - channel)) for channel in ACCENT)

    header = pack(">2I5B", size, size, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", header)
        + png_chunk(b"IDAT", compress(pixels, 9))
        + png_chunk(b"IEND", b"")
    )


def main():
    directory = bytearray(pack("<3H", 0, 1, len(SIZES)))
    data = bytearray()
    offset = len(directory) + 16 * len(SIZES)
    for size in SIZES:
        image = png_image(size)
        dimension = size % 256  # ICO dizininde 0, 256 pikseli temsil eder.
        directory.extend(
            pack("<4B2H2I", dimension, dimension, 0, 0, 1, 24, len(image), offset)
        )
        data.extend(image)
        offset += len(image)
    Path(__file__).with_name("kaje.ico").write_bytes(directory + data)


if __name__ == "__main__":
    main()
