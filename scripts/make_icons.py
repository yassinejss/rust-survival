#!/usr/bin/env python3
"""Draws the original inventory icon set (assets/icons/item_<id>.png).

Ids follow ItemKind::ALL in src/items.rs. Needs Pillow:  pip install pillow
"""
from pathlib import Path
from PIL import Image, ImageDraw

S = 256  # drawn at 256, saved at 64
OUT = Path(__file__).resolve().parent.parent / "assets" / "icons"

WOOD = (140, 92, 48, 255); WOOD_D = (96, 60, 30, 255); WOOD_L = (190, 140, 80, 255)
STONE = (128, 130, 136, 255); STONE_L = (178, 180, 186, 255); STONE_D = (84, 86, 92, 255)
CLOTH = (214, 204, 170, 255); METAL = (176, 112, 82, 255); METAL_L = (220, 160, 120, 255)
RED = (186, 40, 70, 255); GREEN = (70, 140, 60, 255); FIRE = (244, 140, 36, 255); FIRE_L = (255, 214, 80, 255)


def canvas():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    return im, ImageDraw.Draw(im)


def handle(d, x0, y0, x1, y1, w=18):
    d.line((x0, y0, x1, y1), fill=WOOD_D, width=w + 6)
    d.line((x0, y0, x1, y1), fill=WOOD, width=w)


def wood(d):
    d.rounded_rectangle((30, 90, 226, 170), 30, fill=WOOD_D)
    d.rounded_rectangle((30, 100, 226, 160), 26, fill=WOOD)
    d.ellipse((24, 88, 84, 172), fill=WOOD_L, outline=WOOD_D, width=6)
    d.ellipse((42, 112, 66, 148), outline=WOOD_D, width=4)
    d.line((90, 112, 210, 112), fill=WOOD_D, width=4); d.line((90, 148, 210, 148), fill=WOOD_D, width=4)


def stone(d):
    d.polygon([(40, 190), (30, 130), (78, 70), (150, 60), (218, 110), (226, 180), (160, 206)], fill=STONE_D)
    d.polygon([(52, 184), (46, 134), (84, 82), (148, 74), (204, 114), (210, 172), (158, 192)], fill=STONE)
    d.polygon([(84, 82), (148, 74), (170, 104), (110, 118)], fill=STONE_L)


def cloth(d):
    d.rounded_rectangle((36, 66, 220, 196), 14, fill=(160, 150, 120, 255))
    d.rounded_rectangle((44, 74, 212, 188), 10, fill=CLOTH)
    d.polygon([(44, 74), (212, 74), (212, 118), (44, 150)], fill=(232, 224, 194, 255))
    d.line((44, 150, 212, 118), fill=(160, 150, 120, 255), width=4)


def metal(d):
    for cx, cy, r in ((90, 150, 52), (160, 120, 46), (150, 180, 38)):
        d.regular_polygon((cx, cy, r), 6, fill=(110, 66, 46, 255))
        d.regular_polygon((cx, cy, r - 8), 6, fill=METAL)
        d.regular_polygon((cx - 6, cy - 8, r - 24), 6, fill=METAL_L)


def berries(d):
    d.line((128, 80, 128, 40), fill=GREEN, width=10)
    d.ellipse((128, 30, 190, 66), fill=GREEN)
    for cx, cy in ((96, 130), (156, 130), (126, 176)):
        d.ellipse((cx - 40, cy - 40, cx + 40, cy + 40), fill=(110, 20, 44, 255))
        d.ellipse((cx - 34, cy - 34, cx + 34, cy + 34), fill=RED)
        d.ellipse((cx - 22, cy - 26, cx - 6, cy - 10), fill=(240, 150, 170, 255))


def hatchet(d):
    handle(d, 70, 220, 170, 60)
    d.polygon([(136, 40), (214, 34), (226, 100), (180, 108), (170, 78)], fill=STONE_D)
    d.polygon([(144, 48), (206, 44), (214, 94), (182, 98), (174, 76)], fill=STONE)
    d.line((206, 44, 214, 94), fill=STONE_L, width=8)
    d.line((150, 86, 176, 70), fill=CLOTH, width=10)


def pickaxe(d):
    handle(d, 70, 224, 150, 70)
    d.arc((30, 20, 226, 190), 205, 335, fill=STONE_D, width=30)
    d.arc((30, 20, 226, 190), 205, 335, fill=STONE, width=18)
    d.line((140, 86, 170, 80), fill=CLOTH, width=10)


def spear(d):
    d.line((40, 226, 190, 70), fill=WOOD_D, width=18)
    d.line((40, 226, 190, 70), fill=WOOD, width=10)
    d.polygon([(168, 50), (220, 22), (206, 84), (190, 98)], fill=STONE_D)
    d.polygon([(176, 56), (212, 34), (202, 80), (190, 90)], fill=STONE_L)
    d.line((172, 92, 196, 66), fill=CLOTH, width=10)


def hammer(d):
    handle(d, 70, 224, 150, 70)
    d.rounded_rectangle((100, 30, 226, 84), 10, fill=(70, 74, 84, 255))
    d.rounded_rectangle((106, 36, 220, 70), 8, fill=(150, 154, 168, 255))


def campfire(d):
    d.line((50, 214, 200, 170), fill=WOOD_D, width=26); d.line((50, 214, 200, 170), fill=WOOD, width=16)
    d.line((206, 214, 56, 170), fill=WOOD_D, width=26); d.line((206, 214, 56, 170), fill=WOOD, width=16)
    d.polygon([(128, 24), (180, 100), (172, 160), (128, 176), (84, 160), (76, 100)], fill=FIRE)
    d.polygon([(128, 76), (156, 120), (150, 156), (128, 166), (106, 156), (100, 120)], fill=FIRE_L)


def foundation(d):
    d.polygon([(128, 60), (226, 112), (128, 164), (30, 112)], fill=WOOD_L)
    d.polygon([(30, 112), (128, 164), (128, 206), (30, 154)], fill=WOOD_D)
    d.polygon([(226, 112), (128, 164), (128, 206), (226, 154)], fill=WOOD)
    d.line((79, 86, 177, 138), fill=WOOD_D, width=4); d.line((177, 86, 79, 138), fill=WOOD_D, width=4)


def wall(d):
    d.rounded_rectangle((36, 36, 220, 220), 8, fill=WOOD_D)
    for i, y in enumerate(range(44, 212, 42)):
        d.rectangle((44, y, 212, y + 36), fill=WOOD if i % 2 == 0 else WOOD_L)


def door(d):
    d.rounded_rectangle((60, 26, 196, 230), 8, fill=WOOD_D)
    d.rounded_rectangle((70, 36, 186, 220), 6, fill=WOOD)
    d.line((128, 36, 128, 220), fill=WOOD_D, width=4)
    d.ellipse((150, 120, 172, 142), fill=METAL_L)
    d.line((70, 80, 186, 80), fill=WOOD_D, width=4); d.line((70, 176, 186, 176), fill=WOOD_D, width=4)


def box(d):
    d.rounded_rectangle((30, 70, 226, 214), 8, fill=WOOD_D)
    d.rectangle((40, 80, 216, 204), fill=WOOD)
    d.rectangle((40, 80, 216, 108), fill=WOOD_L)
    d.rectangle((108, 120, 148, 156), fill=METAL); d.rectangle((118, 132, 138, 146), fill=(70, 50, 40, 255))
    d.line((40, 204, 216, 80), fill=WOOD_D, width=4)


def clothing(d):
    d.polygon([(90, 40), (166, 40), (226, 90), (194, 128), (176, 110), (176, 216), (80, 216), (80, 110), (62, 128), (30, 90)], fill=(40, 70, 44, 255))
    d.polygon([(96, 48), (160, 48), (214, 92), (192, 118), (170, 98), (170, 208), (86, 208), (86, 98), (64, 118), (42, 92)], fill=(80, 124, 76, 255))
    d.arc((104, 28, 152, 76), 0, 180, fill=(40, 70, 44, 255), width=8)


def torch(d):
    d.line((90, 226, 150, 110), fill=WOOD_D, width=26); d.line((90, 226, 150, 110), fill=WOOD, width=16)
    d.rounded_rectangle((126, 84, 178, 128), 10, fill=CLOTH)
    d.polygon([(152, 10), (200, 76), (190, 108), (152, 118), (114, 108), (106, 76)], fill=FIRE)
    d.polygon([(152, 52), (176, 84), (170, 104), (152, 110), (134, 104), (128, 84)], fill=FIRE_L)


# Order MUST match ItemKind::ALL.
DRAWERS = [wood, stone, cloth, metal, berries, hatchet, pickaxe, spear, hammer,
           campfire, foundation, wall, door, box, clothing, torch]

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for i, fn in enumerate(DRAWERS):
        im, d = canvas()
        fn(d)
        im.resize((64, 64), Image.LANCZOS).save(OUT / f"item_{i}.png", optimize=True)
    print(f"wrote {len(DRAWERS)} icons to {OUT}")
