#!/usr/bin/env python3
"""Unit tests for scripts/android_app.py."""

from __future__ import annotations

import argparse
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import android_app


class ExtraKotlinSourcesTests(unittest.TestCase):
    def make_app(self, root: Path) -> android_app.AppCrate:
        manifest = root / "Cargo.toml"
        manifest.write_text("[package]\nname = 'demo'\n", encoding="utf-8")
        return android_app.AppCrate(
            manifest=manifest,
            target_dir=root / "target",
            package={
                "id": "demo",
                "name": "demo",
                "version": "0.1.0",
                "manifest_path": str(manifest),
                "targets": [],
            },
            lib="demo",
            kotlin=root / "rune-kotlin",
        )

    def test_discovers_default_android_src_and_extra_dirs_without_duplicates(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            app = self.make_app(root)
            default_src = root / "android" / "src" / "com" / "example"
            default_src.mkdir(parents=True)
            a_kt = default_src / "Helper.kt"
            a_kt.write_text("package com.example\nobject Helper\n", encoding="utf-8")
            (default_src / "README.txt").write_text("ignored", encoding="utf-8")

            extra_dir = root / "extra-kt"
            extra_dir.mkdir()
            b_kt = extra_dir / "Extra.kt"
            b_kt.write_text("package com.example\nobject Extra\n", encoding="utf-8")

            args = argparse.Namespace(kotlin_src=[root / "android" / "src", extra_dir])
            found = android_app.extra_kotlin_sources(app, args)
            self.assertEqual(found, [a_kt.resolve(), b_kt.resolve()])

    def test_missing_kotlin_src_raises_android_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            app = self.make_app(root)
            args = argparse.Namespace(kotlin_src=[root / "does-not-exist"])
            with self.assertRaises(android_app.AndroidError):
                android_app.extra_kotlin_sources(app, args)

    def test_parser_accepts_repeatable_kotlin_src(self) -> None:
        parser = android_app.build_parser("android-app")
        args = parser.parse_args(["--kotlin-src", "a", "--kotlin-src", "b"])
        self.assertEqual(args.kotlin_src, [Path("a"), Path("b")])


class MediaPlaybackManifestTests(unittest.TestCase):
    def make_app(self, root: Path) -> android_app.AppCrate:
        manifest = root / "Cargo.toml"
        manifest.write_text("[package]\nname = 'demo'\n", encoding="utf-8")
        return android_app.AppCrate(
            manifest=manifest,
            target_dir=root / "target",
            package={
                "id": "demo",
                "name": "demo",
                "version": "0.1.0",
                "manifest_path": str(manifest),
                "targets": [],
            },
            lib="demo",
            kotlin=root / "rune-kotlin",
        )

    def test_media_playback_flag_adds_permissions_and_service(self) -> None:
        template = (Path(__file__).resolve().parent / "android-manifest.xml").read_text(
            encoding="utf-8"
        )
        parser = android_app.build_parser("android-app")
        args = parser.parse_args(["--media-playback"])
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            root, _, _ = android_app.manifest_for(app, args, template)
        a = android_app.A
        perms = {el.get(a + "name") for el in root.findall("uses-permission")}
        self.assertIn("android.permission.FOREGROUND_SERVICE", perms)
        self.assertIn("android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK", perms)
        app_el = root.find("application")
        self.assertIsNotNone(app_el)
        assert app_el is not None
        svc = app_el.find(f"service[@{a}name='dev.rune.RuneMediaService']")
        self.assertIsNotNone(svc)
        assert svc is not None
        self.assertEqual(svc.get(a + "exported"), "false")
        self.assertEqual(svc.get(a + "foregroundServiceType"), "mediaPlayback")

    def test_without_media_playback_flag_omits_service(self) -> None:
        template = (Path(__file__).resolve().parent / "android-manifest.xml").read_text(
            encoding="utf-8"
        )
        parser = android_app.build_parser("android-app")
        args = parser.parse_args([])
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            root, _, _ = android_app.manifest_for(app, args, template)
        a = android_app.A
        app_el = root.find("application")
        assert app_el is not None
        self.assertIsNone(app_el.find(f"service[@{a}name='dev.rune.RuneMediaService']"))


if __name__ == "__main__":
    unittest.main()
