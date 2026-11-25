from pathlib import Path

from PIL import Image, ImageDraw


ROOT = Path(__file__).resolve().parents[1]
ICON_DIR = ROOT / "src-tauri" / "icons"
SUPERSAMPLE = 4

GREEN = "#2F7A66"
WHITE = "#F7F9F6"
AMBER = "#F2B544"
CYAN = "#27B8C8"


def render(size: int, simplified: bool = False) -> Image.Image:
    scale = SUPERSAMPLE
    image = Image.new("RGBA", (size * scale, size * scale), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)

    def box(values):
        return tuple(round(value * scale * size / 1024) for value in values)

    draw.rounded_rectangle(box((64, 64, 960, 960)), radius=round(224 * scale * size / 1024), fill=GREEN)
    draw.arc(
        box((212, 212, 812, 812)),
        start=200,
        end=340,
        fill=AMBER,
        width=max(1, round(96 * scale * size / 1024)),
    )
    for values, radius in (
        ((326, 326, 448, 730), 38),
        ((326, 326, 712, 448), 38),
        ((326, 500, 612, 622), 38),
        ((326, 674, 712, 796), 38),
    ):
        draw.rounded_rectangle(
            box(values),
            radius=max(1, round(radius * scale * size / 1024)),
            fill=WHITE,
        )

    line_width = max(1, round(44 * scale * size / 1024))
    draw.line(box((594, 561, 686, 561)), fill=CYAN, width=line_width)
    draw.ellipse(box((684, 503, 800, 619)), fill=CYAN)
    if not simplified:
        draw.ellipse(box((720, 539, 764, 583)), fill=WHITE)

    return image.resize((size, size), Image.Resampling.LANCZOS)


def save_png(name: str, size: int, simplified: bool = False) -> None:
    render(size, simplified).save(ICON_DIR / name)


def main() -> None:
    ICON_DIR.mkdir(parents=True, exist_ok=True)
    base = render(1024)

    base.save(ICON_DIR / "icon.png")
    base.save(ICON_DIR / "icon.icns")
    base.save(
        ICON_DIR / "icon.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )

    save_png("32x32.png", 32, simplified=True)
    save_png("128x128.png", 128)
    save_png("128x128@2x.png", 256)

    for size in (30, 44, 71, 89, 107, 142, 150, 284, 310):
        save_png(f"Square{size}x{size}Logo.png", size, simplified=size <= 44)
    save_png("StoreLogo.png", 50, simplified=True)


if __name__ == "__main__":
    main()
