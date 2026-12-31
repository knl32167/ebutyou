"""Generate crisp PNG launcher icons for EbutYou across mdpi..xxxhdpi."""
import math
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SIZES = {
    "mipmap-mdpi": 48,
    "mipmap-hdpi": 72,
    "mipmap-xhdpi": 96,
    "mipmap-xxhdpi": 144,
    "mipmap-xxxhdpi": 192,
}


def write_png(path, w, h, rgba_bytes):
    def chunk(ctype, data):
        c = ctype + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)

    raw = bytearray()
    stride = w * 4
    for y in range(h):
        raw.append(0)
        raw.extend(rgba_bytes[y * stride : (y + 1) * stride])
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), 9)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", ihdr))
        f.write(chunk(b"IDAT", idat))
        f.write(chunk(b"IEND", b""))


def rounded_rect_sdf(x, y, cx, cy, hw, hh, r):
    dx = max(abs(x - cx) - (hw - r), 0.0)
    dy = max(abs(y - cy) - (hh - r), 0.0)
    return math.hypot(dx, dy) - r


def point_in_triangle(px, py, ax, ay, bx, by, cx, cy):
    d1 = (px - bx) * (ay - by) - (ax - bx) * (py - by)
    d2 = (px - cx) * (by - cy) - (bx - cx) * (py - cy)
    d3 = (px - ax) * (cy - ay) - (cx - ax) * (py - ay)
    has_neg = (d1 < 0) or (d2 < 0) or (d3 < 0)
    has_pos = (d1 > 0) or (d2 > 0) or (d3 > 0)
    return not (has_neg and has_pos)


def render_icon(size):
    buf = bytearray(size * size * 4)
    c = size / 2.0
    bg_hw = size * 0.46
    bg_r = size * 0.22
    badge_hw = size * 0.36
    badge_hh = size * 0.255
    badge_r = size * 0.075
    tri_ax, tri_ay = size * 0.42, size * 0.36
    tri_bx, tri_by = size * 0.42, size * 0.64
    tri_cx, tri_cy = size * 0.65, size * 0.50

    for y in range(size):
        for x in range(size):
            # 2x2 supersampling for crisp edges
            r_acc = g_acc = b_acc = a_acc = 0.0
            for sy in (0.25, 0.75):
                for sx in (0.25, 0.75):
                    px = x + sx
                    py = y + sy
                    if rounded_rect_sdf(px, py, c, c, bg_hw, bg_hw, bg_r) <= 0.0:
                        if rounded_rect_sdf(px, py, c, c, badge_hw, badge_hh, badge_r) <= 0.0:
                            if point_in_triangle(px, py, tri_ax, tri_ay, tri_bx, tri_by, tri_cx, tri_cy):
                                r, g, b, a = 255, 255, 255, 255
                            else:
                                r, g, b, a = 255, 0, 51, 255
                        else:
                            r, g, b, a = 15, 15, 15, 255
                    else:
                        r, g, b, a = 0, 0, 0, 0
                    r_acc += r
                    g_acc += g
                    b_acc += b
                    a_acc += a
            idx = (y * size + x) * 4
            buf[idx] = int(r_acc / 4.0)
            buf[idx + 1] = int(g_acc / 4.0)
            buf[idx + 2] = int(b_acc / 4.0)
            buf[idx + 3] = int(a_acc / 4.0)
    return buf


def main():
    for folder, sz in SIZES.items():
        out_dir = os.path.join(ROOT, "res", folder)
        os.makedirs(out_dir, exist_ok=True)
        out_path = os.path.join(out_dir, "ic_launcher.png")
        write_png(out_path, sz, sz, render_icon(sz))
        print(f"Generated {out_path} ({sz}x{sz})")


if __name__ == "__main__":
    main()
