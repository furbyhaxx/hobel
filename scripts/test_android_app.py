#!/usr/bin/env python3
"""Unit tests for scripts/android_app.py."""

from __future__ import annotations

import argparse
from dataclasses import replace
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
            kotlin=root / "hobel-kotlin",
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


class CapabilityManifestTests(unittest.TestCase):
    def make_app(self, root: Path) -> android_app.AppCrate:
        manifest = root / "Cargo.toml"
        manifest.write_text("[package]\nname = 'demo'\n", encoding="utf-8")
        kotlin = root / "hobel-kotlin"
        provider = kotlin / "dev/hobel/HobelCaptureProvider.kt"
        provider.parent.mkdir(parents=True)
        provider.touch()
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
            kotlin=kotlin,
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
        svc = app_el.find(f"service[@{a}name='dev.hobel.HobelMediaService']")
        self.assertIsNotNone(svc)
        assert svc is not None
        self.assertEqual(svc.get(a + "exported"), "false")
        self.assertEqual(svc.get(a + "foregroundServiceType"), "mediaPlayback")

    def test_share_target_filters_cover_both_actions_and_keep_deep_links_separate(
        self,
    ) -> None:
        template = (
            Path(__file__).with_name("android-manifest.xml").read_text(encoding="utf-8")
        )
        parser = android_app.build_parser("android-app")
        a = android_app.A
        for options in (["--share-target"], ["--share-target", "text/plain"]):
            with self.subTest(options=options), tempfile.TemporaryDirectory() as tmp:
                args = parser.parse_args(
                    [
                        "--scheme",
                        "example",
                        "--share-target",
                        "application/pdf",
                        *options,
                    ]
                )
                root, _, _ = android_app.manifest_for(
                    self.make_app(Path(tmp)), args, template
                )
                activity = root.find(
                    f"application/activity[@{a}name='{android_app.ACTIVITY}']"
                )
                assert activity is not None
                self.assertEqual(activity.get(a + "launchMode"), "singleTask")
                self.assertEqual(activity.get(a + "exported"), "true")
                filters = {
                    f.find("action").get(a + "name"): f
                    for f in activity.findall("intent-filter")
                }
                for action in ("SEND", "SEND_MULTIPLE"):
                    filter_ = filters[f"android.intent.action.{action}"]
                    self.assertCountEqual(
                        [el.get(a + "mimeType") for el in filter_.findall("data")],
                        ["text/plain", "image/*", "application/pdf"],
                    )
                    self.assertEqual(
                        filter_.find("category").get(a + "name"),
                        "android.intent.category.DEFAULT",
                    )
                self.assertEqual(
                    filters["android.intent.action.VIEW"]
                    .find("data")
                    .get(a + "scheme"),
                    "example",
                )
        with self.assertRaises(argparse.ArgumentTypeError):
            android_app.share_mime("image/*/png")

    def test_job_manifest_is_opt_in_and_binds_only_with_the_system_permission(
        self,
    ) -> None:
        template = (
            Path(__file__).with_name("android-manifest.xml").read_text(encoding="utf-8")
        )
        parser = android_app.build_parser("android-app")
        a = android_app.A
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            empty, _, _ = android_app.manifest_for(app, parser.parse_args([]), template)
            root, _, _ = android_app.manifest_for(
                app, parser.parse_args(["--background-jobs"]), template
            )
        path = f"application/service[@{a}name='{android_app.JOB_SERVICE}']"
        self.assertIsNone(empty.find(path))
        service = root.find(path)
        assert service is not None
        self.assertEqual(
            service.get(a + "permission"), "android.permission.BIND_JOB_SERVICE"
        )
        self.assertEqual(service.find("meta-data").get(a + "value"), "demo")
        self.assertCountEqual(
            [el.get(a + "name") for el in root.findall("uses-permission")],
            [
                "android.permission.RECEIVE_BOOT_COMPLETED",
                "android.permission.ACCESS_NETWORK_STATE",
            ],
        )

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
        self.assertIsNone(app_el.find(f"service[@{a}name='dev.hobel.HobelMediaService']"))

    def test_generated_manifest_delegates_camera_without_declaring_camera_permission(
        self,
    ) -> None:
        template = (Path(__file__).resolve().parent / "android-manifest.xml").read_text(
            encoding="utf-8"
        )
        args = android_app.build_parser("android-app").parse_args(
            ["--app-id", "com.example.notes"]
        )
        with tempfile.TemporaryDirectory() as tmp:
            root, _, _ = android_app.manifest_for(
                self.make_app(Path(tmp)), args, template
            )
        a = android_app.A
        self.assertEqual(root.findall("uses-permission"), [])
        provider = root.find(
            f"application/provider[@{a}name='dev.hobel.HobelCaptureProvider']"
        )
        self.assertIsNotNone(provider)
        assert provider is not None
        self.assertEqual(
            provider.get(a + "authorities"), "com.example.notes.hobel.capture"
        )
        self.assertEqual(provider.get(a + "exported"), "false")
        self.assertEqual(provider.get(a + "grantUriPermissions"), "true")

    def test_older_hobel_dependency_does_not_get_a_missing_provider(self) -> None:
        template = (Path(__file__).resolve().parent / "android-manifest.xml").read_text(
            encoding="utf-8"
        )
        args = android_app.build_parser("android-app").parse_args([])
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            app = replace(self.make_app(path), kotlin=path / "older-hobel")
            root, _, _ = android_app.manifest_for(app, args, template)
        self.assertIsNone(
            root.find(
                f"application/provider[@{android_app.A}name='{android_app.CAPTURE_PROVIDER}']"
            )
        )

    def test_connectivity_and_biometrics_flags_add_only_their_permissions(self) -> None:
        template = (Path(__file__).resolve().parent / "android-manifest.xml").read_text(
            encoding="utf-8"
        )
        args = android_app.build_parser("android-app").parse_args(
            ["--connectivity", "--biometrics", "--permission", "ACCESS_NETWORK_STATE"]
        )
        with tempfile.TemporaryDirectory() as tmp:
            root, _, _ = android_app.manifest_for(
                self.make_app(Path(tmp)), args, template
            )
        self.assertCountEqual(
            [el.get(android_app.A + "name") for el in root.findall("uses-permission")],
            [
                "android.permission.INTERNET",
                "android.permission.ACCESS_NETWORK_STATE",
                "android.permission.USE_BIOMETRIC",
            ],
        )

    def test_location_flag_merges_permissions_and_preserves_custom_capture_provider(
        self,
    ) -> None:
        template = (Path(__file__).resolve().parent / "android-manifest.xml").read_text(
            encoding="utf-8"
        )
        a = android_app.A
        args = android_app.build_parser("android-app").parse_args(
            [
                "--location",
                "--permission",
                "ACCESS_COARSE_LOCATION",
                "--app-id",
                "com.example.notes",
            ]
        )
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            app.manifest.with_name("AndroidManifest.xml").write_text(
                '<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.example.old">'
                '<application><provider android:name="dev.hobel.HobelCaptureProvider" '
                'android:authorities="com.example.old.hobel.capture" android:exported="false" '
                'android:grantUriPermissions="true" /></application></manifest>',
                encoding="utf-8",
            )
            root, _, _ = android_app.manifest_for(app, args, template)
        self.assertCountEqual(
            [el.get(a + "name") for el in root.findall("uses-permission")],
            [
                "android.permission.ACCESS_COARSE_LOCATION",
                "android.permission.ACCESS_FINE_LOCATION",
            ],
        )
        providers = root.findall(
            f"application/provider[@{a}name='dev.hobel.HobelCaptureProvider']"
        )
        self.assertEqual(len(providers), 1)
        self.assertEqual(
            providers[0].get(a + "authorities"), "com.example.notes.hobel.capture"
        )


if __name__ == "__main__":
    unittest.main()
