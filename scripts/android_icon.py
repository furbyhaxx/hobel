"""The Android launcher icon, drawn from an app's one PNG.

The launcher cuts an adaptive icon to its own shape: of a 108 dp layer it shows the middle 72 dp.
A filled icon covers those 72 dp over its own edge colour. A logo on transparency sits on white,
inside the 66 dp circle every shape keeps.
"""

from __future__ import annotations

import subprocess
from pathlib import Path

from android_capabilities import AndroidError

GENERATOR = r'''
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.nio.file.Files;
import java.nio.file.Path;
import javax.imageio.ImageIO;

class HobelIcon {
    static BufferedImage scale(BufferedImage image, int w, int h) {
        while (true) {
            int nw = Math.max(w, image.getWidth() / 2), nh = Math.max(h, image.getHeight() / 2);
            var next = new BufferedImage(nw, nh, BufferedImage.TYPE_INT_ARGB_PRE);
            var graphics = next.createGraphics();
            graphics.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
            graphics.drawImage(image, 0, 0, nw, nh, null);
            graphics.dispose();
            image = next;
            if (nw == w && nh == h) return image;
        }
    }

    static void write(BufferedImage image, double canvas, double extent, Path file) throws Exception {
        int size = (int) Math.round(canvas);
        double ratio = extent / Math.max(image.getWidth(), image.getHeight());
        int w = Math.max(1, (int) Math.round(image.getWidth() * ratio));
        int h = Math.max(1, (int) Math.round(image.getHeight() * ratio));
        var out = new BufferedImage(size, size, BufferedImage.TYPE_INT_ARGB);
        var graphics = out.createGraphics();
        graphics.drawImage(scale(image, w, h), (size - w) / 2, (size - h) / 2, null);
        graphics.dispose();
        Files.createDirectories(file.getParent());
        ImageIO.write(out, "png", file.toFile());
    }

    static int edge(BufferedImage art) {
        int w = art.getWidth(), h = art.getHeight(), inset = Math.min(w, h) / 50;
        int[] at = {
            art.getRGB(w / 2, inset), art.getRGB(w / 2, h - 1 - inset),
            art.getRGB(inset, h / 2), art.getRGB(w - 1 - inset, h / 2),
        };
        int color = 0;
        for (int shift = 0; shift < 24; shift += 8) {
            int sum = 0;
            for (int rgb : at) sum += (rgb >> shift) & 255;
            color |= (sum / at.length) << shift;
        }
        return color;
    }

    public static void main(String[] args) throws Exception {
        var image = ImageIO.read(Path.of(args[0]).toFile());
        if (image == null) throw new IllegalArgumentException("Invalid launcher icon PNG: " + args[0]);
        int left = image.getWidth(), top = image.getHeight(), right = -1, bottom = -1;
        long solid = 0;
        for (int y = 0; y < image.getHeight(); y++) {
            for (int x = 0; x < image.getWidth(); x++) {
                if ((image.getRGB(x, y) >>> 24) < 128) continue;
                left = Math.min(left, x);
                top = Math.min(top, y);
                right = Math.max(right, x);
                bottom = Math.max(bottom, y);
                solid++;
            }
        }
        if (solid == 0) throw new IllegalArgumentException("Launcher icon PNG has nothing opaque: " + args[0]);
        var art = image.getSubimage(left, top, right - left + 1, bottom - top + 1);
        boolean filled = solid >= 0.75 * art.getWidth() * art.getHeight();
        var out = Path.of(args[1]);
        String[] names = {"ldpi", "mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"};
        double[] densities = {0.75, 1, 1.5, 2, 3, 4};
        for (int i = 0; i < names.length; i++) {
            var dir = out.resolve("mipmap-" + names[i]);
            double dp = densities[i];
            write(image, 48 * dp, 48 * dp, dir.resolve("hobel_launcher.png"));
            write(art, 108 * dp, (filled ? 72 : 46) * dp, dir.resolve("hobel_launcher_foreground.png"));
        }
        var adaptive = out.resolve("mipmap-anydpi-v26");
        var values = out.resolve("values");
        Files.createDirectories(adaptive);
        Files.createDirectories(values);
        Files.writeString(adaptive.resolve("hobel_launcher.xml"), """
            <adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
                <background android:drawable="@color/hobel_launcher_background"/>
                <foreground android:drawable="@mipmap/hobel_launcher_foreground"/>
            </adaptive-icon>
            """);
        Files.writeString(values.resolve("hobel_launcher.xml"),
            "<resources><color name=\"hobel_launcher_background\">#%06X</color></resources>\n"
                .formatted(filled ? edge(art) : 0xFFFFFF));
    }
}
'''


def stage_resources(java: str | Path, icon: Path, stage: Path) -> Path:
    """Writes `icon` as an adaptive launcher icon, with its older square sizes, under `stage`."""
    source, out = stage / "HobelIcon.java", stage / "icons"
    source.write_text(GENERATOR, encoding="utf-8")
    run = subprocess.run(
        [str(java), "-Djava.awt.headless=true", source, icon, out], check=False
    )
    if run.returncode:
        raise AndroidError(f"launcher icon generation failed (exit {run.returncode})")
    return out
