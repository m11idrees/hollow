# Builds the Android launcher icon from assets/hero_idle.png (runs automatically in the build).
import math, os
from PIL import Image, ImageDraw, ImageFilter

OUT = "android_res"
SS = 4  # supersampling for smooth edges

def make_layers(size):
    """Returns (background, foreground) square images of the given size."""
    n = size * SS
    c = n / 2

    # background: deep dark violet with a soft glow in the middle
    bg = Image.new("RGB", (n, n), (10, 8, 16))
    glow = Image.new("RGB", (n, n), (0, 0, 0))
    gd = ImageDraw.Draw(glow)
    for i in range(40, 0, -1):
        r = n * 0.46 * i / 40
        k = (1 - i / 40) ** 1.6
        gd.ellipse([c - r, c - r, c + r, c + r], fill=(int(70 * k), int(28 * k), int(105 * k)))
    bg = Image.blend(bg, Image.eval(glow, lambda v: min(255, v + 10)), 0.9)
    bg = bg.filter(ImageFilter.GaussianBlur(n * 0.01))

    # foreground: ring + hero mask, kept inside the adaptive-icon safe zone (centre 61%)
    fg = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(fg)
    R = n * 0.285
    for rr, w, col in [(R, n * 0.022, (214, 208, 226, 255)), (R * 0.84, n * 0.007, (176, 166, 190, 150))]:
        d.ellipse([c - rr, c - rr, c + rr, c + rr], outline=col, width=max(1, int(w)))
    # purple dot on top of the ring
    dr = n * 0.016
    d.ellipse([c - dr, c - R - dr, c + dr, c - R + dr], fill=(168, 82, 242, 255))

    hero = Image.open("assets/hero_idle.png").convert("RGBA").crop((28, 34, 100, 100))
    target_w = int(R * 1.28)
    target_h = int(target_w * hero.height / hero.width)
    hero = hero.resize((target_w, target_h), Image.LANCZOS)
    fg.alpha_composite(hero, (int(c - target_w / 2), int(c - target_h / 2 + n * 0.005)))

    return bg.resize((size, size), Image.LANCZOS), fg.resize((size, size), Image.LANCZOS)

def save(img, folder, name):
    os.makedirs(f"{OUT}/{folder}", exist_ok=True)
    img.save(f"{OUT}/{folder}/{name}")

# adaptive layers are 108dp: ldpi..xxxhdpi
for folder, px in [("mipmap-mdpi", 108), ("mipmap-hdpi", 162), ("mipmap-xhdpi", 216),
                   ("mipmap-xxhdpi", 324), ("mipmap-xxxhdpi", 432)]:
    bg, fg = make_layers(px)
    save(bg, folder, "ic_launcher_background.png")
    save(fg, folder, "ic_launcher_foreground.png")

# plain (legacy) icons, 48dp: rounded square with both layers merged
for folder, px in [("mipmap-mdpi", 48), ("mipmap-hdpi", 72), ("mipmap-xhdpi", 96),
                   ("mipmap-xxhdpi", 144), ("mipmap-xxxhdpi", 192)]:
    bg, fg = make_layers(px * 2)
    merged = bg.convert("RGBA")
    merged.alpha_composite(fg)
    merged = merged.resize((px, px), Image.LANCZOS)
    mask = Image.new("L", (px * 4, px * 4), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, px * 4 - 1, px * 4 - 1], radius=px * 4 * 0.22, fill=255)
    mask = mask.resize((px, px), Image.LANCZOS)
    merged.putalpha(mask)
    save(merged, folder, "ic_launcher.png")

# adaptive icon definition (Android 8+)
os.makedirs(f"{OUT}/mipmap-anydpi-v26", exist_ok=True)
with open(f"{OUT}/mipmap-anydpi-v26/ic_launcher.xml", "w") as f:
    f.write('<?xml version="1.0" encoding="utf-8"?>\n'
            '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
            '    <background android:drawable="@mipmap/ic_launcher_background"/>\n'
            '    <foreground android:drawable="@mipmap/ic_launcher_foreground"/>\n'
            '</adaptive-icon>\n')
print("icons written to", OUT)
