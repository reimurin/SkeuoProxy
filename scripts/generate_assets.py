#!/usr/bin/env python3
"""
Pure-stdlib (zero-dependency) iOS 6 skeuomorphic PNG asset generator.
Generates crisp @1x and @2x resources directly into app/Resources/:
  - Icon.png (57x57), Icon@2x.png (114x114)
  - Icon-72.png (72x72), Icon-72@2x.png (144x144)
  - Default.png (320x480), Default@2x.png (640x960)
  - Default-568h@2x.png (640x1136)
  - Default-Portrait~ipad.png (768x1024)
  - nav_bar_bg.png (1x44), nav_bar_bg@2x.png (2x88)
  - tab_connect.png / @2x (30/60), tab_nodes.png / @2x, tab_settings.png / @2x
  - btn_power_idle.png / @2x (104/208)
  - btn_power_pressed.png / @2x (104/208)
  - btn_power_on.png / @2x (104/208)
"""

import math
import os
import struct
import zlib

OUT_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "app", "Resources")


def write_png(path, width, height, pixels):
    """pixels: flat bytes of length width * height * 4 (RGBA)."""
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(pixels[y * stride:(y + 1) * stride])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def clamp(v, lo=0.0, hi=255.0):
    return int(max(lo, min(hi, round(v))))


def lerp(a, b, t):
    return a + (b - a) * t


def downsample_2x(width, height, hi_pixels):
    """Box-filter 2x supersampled RGBA buffer for crisp anti-aliased edges."""
    out = bytearray(width * height * 4)
    hi_stride = (width * 2) * 4
    o_idx = 0
    for y in range(height):
        y0 = (y * 2) * hi_stride
        y1 = y0 + hi_stride
        for x in range(width):
            x0 = x * 8
            for c in range(4):
                total = (
                    hi_pixels[y0 + x0 + c]
                    + hi_pixels[y0 + x0 + 4 + c]
                    + hi_pixels[y1 + x0 + c]
                    + hi_pixels[y1 + x0 + 4 + c]
                )
                out[o_idx + c] = total >> 2
            o_idx += 4
    return bytes(out)


def render_nav_bar(width, height):
    buf = bytearray(width * height * 4)
    idx = 0
    for y in range(height):
        t = y / max(1, height - 1)
        if t < 0.49:
            u = t / 0.49
            r, g, b = lerp(136, 98, u), lerp(159, 125, u), lerp(188, 158, u)
        else:
            u = (t - 0.49) / 0.51
            r, g, b = lerp(74, 54, u), lerp(100, 77, u), lerp(134, 108, u)
        if y == 0:
            r, g, b = lerp(r, 255, 0.35), lerp(g, 255, 0.35), lerp(b, 255, 0.35)
        elif y == height - 1:
            r, g, b = 32, 48, 68
        for _ in range(width):
            buf[idx] = clamp(r)
            buf[idx + 1] = clamp(g)
            buf[idx + 2] = clamp(b)
            buf[idx + 3] = 255
            idx += 4
    return bytes(buf)


def render_launch(width, height, scale=1):
    """Authentic iOS 6 pinstripe + dark linen header launch screen."""
    buf = bytearray(width * height * 4)
    nav_h = 64 * scale
    deck_h = nav_h + 196 * scale
    stripe_w = max(1, 2 * scale)
    period = 4 * scale
    idx = 0
    for y in range(height):
        for x in range(width):
            if y < nav_h:
                t = y / max(1, nav_h - 1)
                if t < 0.31:  # status bar band
                    r, g, b = 28, 34, 42
                else:
                    u = (t - 0.31) / 0.69
                    r, g, b = lerp(118, 62, u), lerp(142, 86, u), lerp(172, 118, u)
            elif y < deck_h:
                r, g, b = 43, 48, 54
                if (x % (3 * scale) < scale) or (y % (3 * scale) < scale):
                    r, g, b = r + 8, g + 8, b + 8
                if y == deck_h - 1:
                    r, g, b = 200, 206, 212
            elif y >= height - (49 * scale):
                # bottom tab bar silhouette
                t = (y - (height - 49 * scale)) / max(1, 49 * scale - 1)
                r, g, b = lerp(42, 18, t), lerp(44, 20, t), lerp(48, 22, t)
            else:
                if (x % period) < stripe_w:
                    r, g, b = 214, 220, 225
                else:
                    r, g, b = 203, 210, 216
            buf[idx] = clamp(r)
            buf[idx + 1] = clamp(g)
            buf[idx + 2] = clamp(b)
            buf[idx + 3] = 255
            idx += 4
    return bytes(buf)


def render_tab_icon(size, kind):
    """Template alpha-mask PNG for UITabBarItem (connect / nodes / settings)."""
    buf = bytearray(size * size * 4)
    cx = (size - 1) * 0.5
    cy = (size - 1) * 0.5
    s = size / 30.0
    idx = 0
    for y in range(size):
        for x in range(size):
            dx = (x - cx) / s
            dy = (y - cy) / s
            dist = math.hypot(dx, dy)
            on = False
            if kind == "connect":
                ang = math.degrees(math.atan2(dy, dx))
                on = (abs(dist - 8.5) <= 1.8 and not (-120 < ang < -60)) or (abs(dx) <= 1.6 and -11.0 <= dy <= -2.0)
            elif kind == "nodes":
                for row in (-6.5, 0.0, 6.5):
                    if (-10.0 <= dx <= 10.0) and abs(dy - row) <= 1.65:
                        on = True
            elif kind == "settings":
                ang = math.atan2(dy, dx)
                tooth = 9.5 + 1.9 * math.cos(8.0 * ang)
                on = (4.2 <= dist <= tooth)
            alpha = 255 if on else 0
            buf[idx] = 255
            buf[idx + 1] = 255
            buf[idx + 2] = 255
            buf[idx + 3] = alpha
            idx += 4
    return bytes(buf)


def render_power_button(size, state):
    buf = bytearray(size * size * 4)
    cx = (size - 1) * 0.5
    cy = (size - 1) * 0.5
    outer_r = size * 0.46
    bezel_r = size * 0.41
    cap_r = size * 0.36

    if state == "on":
        glow = (76, 217, 100)
        cap_top, cap_bot = (64, 146, 86), (34, 94, 50)
        icon_col = (228, 255, 232)
    elif state == "pressed":
        glow = (120, 165, 210)
        cap_top, cap_bot = (42, 48, 56), (62, 68, 76)
        icon_col = (190, 215, 240)
    else:
        glow = None
        cap_top, cap_bot = (92, 99, 108), (48, 53, 60)
        icon_col = (226, 232, 238)

    glyph_r = size * 0.145
    glyph_w = max(1.5, size * 0.032)

    idx = 0
    for y in range(size):
        for x in range(size):
            dx = x - cx
            dy = y - cy
            dist = math.hypot(dx, dy)
            r = g = b = a = 0.0
            if dist <= outer_r + 1.0:
                a = max(0.0, 1.0 - max(0.0, dist - outer_r)) * 255.0
                if dist > bezel_r:
                    t = (dy / outer_r) * 0.5 + 0.5
                    r = g = b = lerp(215, 70, t)
                    if glow:
                        r, g, b = lerp(r, glow[0], 0.18), lerp(g, glow[1], 0.18), lerp(b, glow[2], 0.18)
                elif dist > cap_r:
                    t = (dy / bezel_r) * 0.5 + 0.5
                    r = g = b = lerp(26, 86, t)
                    if glow:
                        r, g, b = lerp(r, glow[0], 0.55), lerp(g, glow[1], 0.55), lerp(b, glow[2], 0.55)
                else:
                    t = (dy / cap_r) * 0.5 + 0.5
                    r, g, b = lerp(cap_top[0], cap_bot[0], t), lerp(cap_top[1], cap_bot[1], t), lerp(cap_top[2], cap_bot[2], t)
                    if dy < 0:
                        spec = max(0.0, 1.0 - math.hypot(dx / (cap_r * 0.85), (dy + cap_r * 0.35) / (cap_r * 0.65)))
                        sa = (spec ** 2.0) * (0.14 if state == "pressed" else 0.30)
                        r, g, b = lerp(r, 255, sa), lerp(g, 255, sa), lerp(b, 255, sa)
                    ang = math.degrees(math.atan2(dy, dx))
                    on_arc = (not (-122.0 < ang < -58.0)) and (abs(dist - glyph_r) <= glyph_w * 0.5)
                    on_stem = (abs(dx) <= glyph_w * 0.5) and (-glyph_r * 1.18 <= dy <= -glyph_r * 0.18)
                    if on_arc or on_stem:
                        r, g, b = icon_col
            buf[idx] = clamp(r)
            buf[idx + 1] = clamp(g)
            buf[idx + 2] = clamp(b)
            buf[idx + 3] = clamp(a)
            idx += 4
    return bytes(buf)


def rounded_rect_alpha(x, y, size, corner_r):
    """Anti-aliased iOS 6 rounded-corner mask alpha in [0.0, 1.0]."""
    cx = max(corner_r, min(size - 1 - corner_r, x))
    cy = max(corner_r, min(size - 1 - corner_r, y))
    d = math.hypot(x - cx, y - cy)
    return max(0.0, min(1.0, corner_r - d + 0.5))


def smoothstep(edge0, edge1, x):
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0))) if edge1 != edge0 else (1.0 if x >= edge0 else 0.0)
    return t * t * (3.0 - 2.0 * t)


def render_app_icon(size):
    buf = bytearray(size * size * 4)
    cx = (size - 1) * 0.5
    cy = (size - 1) * 0.5
    radius = size * 0.30
    ring_w = max(2.0, size * 0.065)
    # Classic iOS 6 icon corner radius (~17.5% of icon size: 10px@57, 12.6px@72)
    corner_r = size * 0.175

    idx = 0
    for y in range(size):
        ny = y / max(1, size - 1)
        sym_y = min(y, size - 1 - y)
        bg_r, bg_g, bg_b = lerp(42, 20, ny), lerp(72, 34, ny), lerp(112, 56, ny)
        stripe = 2.5 if (y % 2 == 0) else -2.0
        for x in range(size):
            # Force exact horizontal symmetry (avoids IEEE-754 left/right bevel mismatch)
            sym_x = min(x, size - 1 - x)
            dx_c = max(0.0, corner_r - sym_x)
            dy_c = max(0.0, corner_r - sym_y)
            d_corner = math.hypot(dx_c, dy_c)
            edge_dist = corner_r - d_corner
            mask_a = max(0.0, min(1.0, edge_dist + 0.5))
            if mask_a <= 0.001:
                buf[idx] = 0
                buf[idx + 1] = 0
                buf[idx + 2] = 0
                buf[idx + 3] = 0
                idx += 4
                continue

            # Symmetric normalized horizontal coordinate in [0.0, 0.5]
            snx = sym_x / max(1, size - 1)
            r, g, b = bg_r + stripe, bg_g + stripe, bg_b + stripe
            dx, dy = sym_x - cx, y - cy
            dist = math.hypot(dx, dy)
            glow = max(0.0, 1.0 - dist / (size * 0.55))
            r, g, b = lerp(r, 70, glow * 0.28), lerp(g, 155, glow * 0.28), lerp(b, 200, glow * 0.22)
            if abs(dist - radius) <= ring_w * 0.5:
                r, g, b = lerp(92, 52, ny), lerp(230, 178, ny), lerp(136, 98, ny)
            elif dist <= size * 0.115:
                r, g, b = lerp(245, 195, ny), lerp(250, 210, ny), lerp(255, 228, ny)
            if abs(abs(dx) - abs(dy)) <= max(1.0, size * 0.025) and size * 0.12 < dist < radius - ring_w * 0.5:
                r, g, b = lerp(r, 200, 0.45), lerp(g, 245, 0.45), lerp(b, 220, 0.45)

            # Iconic iOS 6 curved upper glass reflection (perfectly L/R symmetric + anti-aliased)
            curve_y = 0.46 - 0.16 * ((snx - 0.5) * 2.0) ** 2
            feather = 1.5 / max(1.0, size)
            gloss_mask = 1.0 - smoothstep(curve_y - feather, curve_y + feather, ny)
            if gloss_mask > 0.001:
                sheen = lerp(0.32, 0.06, min(1.0, ny / max(0.01, curve_y))) * gloss_mask
                r, g, b = lerp(r, 255, sheen), lerp(g, 255, sheen), lerp(b, 255, sheen)

            # Crisp symmetric inner bevel edge along all 4 sides & rounded corners
            bevel_w = max(1.6, size * 0.012)
            if edge_dist <= bevel_w:
                bevel_fade = 1.0 - smoothstep(0.0, bevel_w, edge_dist)
                if ny < 0.5:
                    tint = 0.30 * bevel_fade
                    r, g, b = lerp(r, 255, tint), lerp(g, 255, tint), lerp(b, 255, tint)
                else:
                    tint = 0.18 * bevel_fade
                    r, g, b = lerp(r, 0, tint), lerp(g, 0, tint), lerp(b, 0, tint)

            buf[idx] = clamp(r)
            buf[idx + 1] = clamp(g)
            buf[idx + 2] = clamp(b)
            buf[idx + 3] = clamp(mask_a * 255.0)
            idx += 4
    return bytes(buf)


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    jobs = [
        ("Icon.png", 57, 57, downsample_2x(57, 57, render_app_icon(114))),
        ("Icon@2x.png", 114, 114, downsample_2x(114, 114, render_app_icon(228))),
        ("Icon-72.png", 72, 72, downsample_2x(72, 72, render_app_icon(144))),
        ("Icon-72@2x.png", 144, 144, downsample_2x(144, 144, render_app_icon(288))),
        ("Default.png", 320, 480, render_launch(320, 480, 1)),
        ("Default@2x.png", 640, 960, render_launch(640, 960, 2)),
        ("Default-568h@2x.png", 640, 1136, render_launch(640, 1136, 2)),
        ("Default-Portrait~ipad.png", 768, 1024, render_launch(768, 1024, 1)),
        ("nav_bar_bg.png", 1, 44, render_nav_bar(1, 44)),
        ("nav_bar_bg@2x.png", 2, 88, render_nav_bar(2, 88)),
        ("tab_connect.png", 30, 30, downsample_2x(30, 30, render_tab_icon(60, "connect"))),
        ("tab_connect@2x.png", 60, 60, downsample_2x(60, 60, render_tab_icon(120, "connect"))),
        ("tab_nodes.png", 30, 30, downsample_2x(30, 30, render_tab_icon(60, "nodes"))),
        ("tab_nodes@2x.png", 60, 60, downsample_2x(60, 60, render_tab_icon(120, "nodes"))),
        ("tab_settings.png", 30, 30, downsample_2x(30, 30, render_tab_icon(60, "settings"))),
        ("tab_settings@2x.png", 60, 60, downsample_2x(60, 60, render_tab_icon(120, "settings"))),
        ("btn_power_idle.png", 104, 104, downsample_2x(104, 104, render_power_button(208, "idle"))),
        ("btn_power_idle@2x.png", 208, 208, downsample_2x(208, 208, render_power_button(416, "idle"))),
        ("btn_power_pressed.png", 104, 104, downsample_2x(104, 104, render_power_button(208, "pressed"))),
        ("btn_power_pressed@2x.png", 208, 208, downsample_2x(208, 208, render_power_button(416, "pressed"))),
        ("btn_power_on.png", 104, 104, downsample_2x(104, 104, render_power_button(208, "on"))),
        ("btn_power_on@2x.png", 208, 208, downsample_2x(208, 208, render_power_button(416, "on"))),
    ]
    for name, w, h, data in jobs:
        out = os.path.join(OUT_DIR, name)
        write_png(out, w, h, data)
        print(f"Generated {name} ({w}x{h})")


if __name__ == "__main__":
    main()
