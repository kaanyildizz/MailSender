"""MailSender uygulama ikonu: gradyanlı yuvarlak kare üzerinde beyaz, dolu zarf.
Çalıştırma: python ikon_uret.py  -> mailsender.ico, mailsender.png (256), logo64.png
"""
from PIL import Image, ImageDraw, ImageFilter

S = 1024  # çalışma boyutu (4x süper örnekleme)


def gradyan(w, h, ust, alt):
    g = Image.new("RGB", (w, h))
    px = g.load()
    for y in range(h):
        for x in range(w):
            t = (x * 0.35 + y * 0.65) / (w * 0.35 + h * 0.65)
            px[x, y] = tuple(round(a + (b - a) * t) for a, b in zip(ust, alt))
    return g


def ciz():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    pad = 40
    r = 230
    maske = Image.new("L", (S, S), 0)
    ImageDraw.Draw(maske).rounded_rectangle((pad, pad, S - pad, S - pad), r, fill=255)
    zemin = gradyan(S // 4, S // 4, (79, 70, 229), (37, 99, 235)).resize((S, S), Image.BICUBIC)
    img.paste(zemin, (0, 0), maske)

    # Zarf
    ex0, ey0, ex1, ey1 = 210, 300, S - 210, S - 300
    golge = Image.new("L", (S, S), 0)
    ImageDraw.Draw(golge).rounded_rectangle((ex0, ey0 + 24, ex1, ey1 + 24), 56, fill=110)
    golge = golge.filter(ImageFilter.GaussianBlur(28))
    koyu = Image.new("RGBA", (S, S), (20, 20, 70, 255))
    img.paste(koyu, (0, 0), Image.composite(golge, Image.new("L", (S, S), 0), maske))

    d = ImageDraw.Draw(img)
    d.rounded_rectangle((ex0, ey0, ex1, ey1), 56, fill=(255, 255, 255, 255))
    # Kapak: zarfın üst kenarından ortaya inen V (gradyan rengiyle kalın çizgi)
    cx = (ex0 + ex1) // 2
    vy = ey0 + (ey1 - ey0) * 0.56
    renk = (72, 84, 232, 255)
    w = 34
    d.line([(ex0 + 40, ey0 + 40), (cx, vy), (ex1 - 40, ey0 + 40)], fill=renk, width=w, joint="curve")
    for x, y in [(ex0 + 40, ey0 + 40), (cx, vy), (ex1 - 40, ey0 + 40)]:
        d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=renk)
    return img


img = ciz()
boyutlar = [16, 20, 24, 32, 40, 48, 64, 128, 256]
img.resize((256, 256), Image.LANCZOS).save("mailsender.ico", sizes=[(s, s) for s in boyutlar])
img.resize((256, 256), Image.LANCZOS).save("mailsender.png")
img.resize((64, 64), Image.LANCZOS).save("logo64.png")
# Önizleme şeridi
on = Image.new("RGBA", (16 + 24 + 32 + 48 + 64 + 128 + 256 + 8 * 10, 276), (240, 242, 245, 255))
x = 10
for s in [16, 24, 32, 48, 64, 128, 256]:
    on.alpha_composite(img.resize((s, s), Image.LANCZOS), (x, 10 + 256 - s))
    x += s + 10
on.save("onizleme.png")
