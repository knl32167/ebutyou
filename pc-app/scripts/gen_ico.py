"""Generate crisp multi-resolution Windows .ico (16/32/48/256px) for EbutYou PC."""
import math
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def png_bytes(size):
    buf = bytearray(size * size * 4)
    c = size / 2.0
    bg_hw, bg_r = size * 0.46, size * 0.22
    badge_hw, badge_hh, badge_r = size * 0.36, size * 0.255, size * 0.075
    ax, ay = size * 0.42, size * 0.36
    bx, by = size * 0.42, size * 0.64
    cx, cy = size * 0.65, size * 0.50

    def rr(x, y, hw, hh, r):
        dx = max(abs(x - c) - (hw - r), 0.0)
        dy = max(abs(y - c) - (hh - r), 0.0)
        return math.hypot(dx, dy) - r

    def tri(px, py):
        d1 = (px - bx) * (ay - by) - (ax - bx) * (py - by)
        d2 = (px - cx) * (by - cy) - (bx - cx) * (py - cy)
        d3 = (px - ax) * (cy - ay) - (cx - ax) * (py - ay)
        return not (((d1 < 0) or (d2 < 0) or (d3 < 0)) and ((d1 > 0) or (d2 > 0) or (d3 > 0)))

    for y in range(size):
        for x in range(size):
            ra = ga = ba = aa = 0.0
            for sy in (0.25, 0.75):
                for sx in (0.25, 0.75):
                    px, py = x + sx, y + sy
                    if rr(px, py, bg_hw, bg_hw, bg_r) <= 0.0:
                        if rr(px, py, badge_hw, badge_hh, badge_r) <= 0.0:
                            r, g, b, a = (255, 255, 255, 255) if tri(px, py) else (255, 0, 51, 255)
                        else:
                            r, g, b, a = 15, 15, 15, 255
                    else:
                        r = g = b = a = 0
                    ra += r; ga += g; ba += b; aa += a
            i = (y * size + x) * 4
            buf[i] = int(ra / 4.0)
            buf[i + 1] = int(ga / 4.0)
            buf[i + 2] = int(ba / 4.0)
            buf[i + 3] = int(aa / 4.0)

    def chunk(ctype, data):
        c_ = ctype + data
        return struct.pack(">I", len(data)) + c_ + struct.pack(">I", zlib.crc32(c_) & 0xFFFFFFFF)

    raw = bytearray()
    for y in range(size):
        raw.append(0)
        raw.extend(buf[y * size * 4 : (y + 1) * size * 4])
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def main():
    sizes = [16, 32, 48, 256]
    imgs = [(s, png_bytes(s)) for s in sizes]
    out_dir = os.path.join(ROOT, "assets")
    os.makedirs(out_dir, exist_ok=True)
    out_path = os.path.join(out_dir, "ebutyou.ico")
    header = struct.pack("<HHH", 0, 1, len(imgs))
    offset = 6 + 16 * len(imgs)
    entries = bytearray()
    payload = bytearray()
    for s, data in imgs:
        dim = 0 if s == 256 else s
        entries.extend(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset))
        payload.extend(data)
        offset += len(data)
    with open(out_path, "wb") as f:
        f.write(header)
        f.write(entries)
        f.write(payload)
    print(f"Generated {out_path} ({os.path.getsize(out_path)} bytes)")


if __name__ == "__main__":
    main()
