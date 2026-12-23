#!/usr/bin/env python3
"""Unit tests for scripts/android_app.py."""

from __future__ import annotations

import argparse
import json
from dataclasses import replace
import re
import shutil
import struct
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
import zlib
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import android_app
import android_icon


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
        kotlin = root / "host" / "java"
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

    def feature_host(self, app: android_app.AppCrate) -> None:
        source = app.kotlin / "dev/hobel/Features.kt"
        source.write_text(
            "\n".join(
                "class " + name
                for name in (
                    "HobelShortcutActivity",
                    "HobelWidgetProvider",
                    "HobelAlarmBootReceiver",
                    "HobelAlarmReceiver",
                    "HobelAlarmControlReceiver",
                    "HobelAlarmService",
                    "HobelAlarmActivity",
                )
            ),
            encoding="utf-8",
        )
        for name in (
            "layout/hobel_widget_empty.xml",
            "layout/hobel_widget_preview.xml",
            "raw/hobel_alarm_bell.ogg",
        ):
            path = app.kotlin.parent / "res" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("fixture", encoding="utf-8")

    def test_inspector_alias_is_protected_and_debug_only(self) -> None:
        template = Path(__file__).with_name("android-manifest.xml").read_text()
        a = android_app.A
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            parser = android_app.build_parser("android-app")
            release, _, _ = android_app.manifest_for(
                app, parser.parse_args(["--release"]), template
            )
            debug, _, _ = android_app.manifest_for(app, parser.parse_args([]), template)
            for root, enabled in ((release, False), (debug, True)):
                with self.subTest(debug=enabled):
                    application = root.find("application")
                    alias = application.find(
                        f"activity-alias[@{a}name='dev.hobel.HobelInspect']"
                    )
                    self.assertEqual(alias is not None, enabled)
                    self.assertEqual(application.get(a + "debuggable") == "true", enabled)
                    self.assertEqual(
                        root.find(f"uses-permission[@{a}name='android.permission.INTERNET']")
                        is not None,
                        enabled,
                    )
                    launcher = application.find(
                        f"activity[@{a}name='dev.hobel.HobelActivity']"
                    )
                    self.assertIsNotNone(launcher.find("intent-filter"))
                    self.assertIsNone(launcher.get(a + "permission"))
                    if alias is not None:
                        self.assertEqual(alias.get(a + "targetActivity"), android_app.ACTIVITY)
                        self.assertEqual(alias.get(a + "permission"), "android.permission.DUMP")
                        self.assertEqual(alias.get(a + "exported"), "true")
                        self.assertIsNone(alias.find("intent-filter"))

    def test_launcher_entries_manifest_and_staging(self) -> None:
        template = Path(__file__).with_name("android-manifest.xml").read_text()
        shortcut = {
            "id": "new",
            "label": "@string/new",
            "icon": "@drawable/new",
            "url": "demo://home/new?a=é&b=2",
        }
        widget = {
            "id": "sessions",
            "label": "@string/sessions",
            "empty": "@string/open",
            "url": "demo://home/list",
        }
        for app_id in ("dev.example.one", "org.example.two"):
            with self.subTest(app_id=app_id), tempfile.TemporaryDirectory() as tmp:
                app = self.make_app(Path(tmp))
                self.feature_host(app)
                args = android_app.build_parser("android-app").parse_args(
                    [
                        "--app-id",
                        app_id,
                        "--scheme",
                        "demo",
                        "--app-shortcut",
                        json.dumps(shortcut),
                        "--home-widget",
                        json.dumps(widget),
                    ]
                )
                root, final_id, _ = android_app.manifest_for(app, args, template)
                res, kotlin = android_app.capabilities.stage_resources(
                    app, args, Path(tmp), final_id, Path(tmp) / "res"
                )
                self.assertIsNotNone(res)
                shortcut_xml = ET.parse(res / "xml/hobel_shortcuts.xml").getroot()
                intent = shortcut_xml.find("shortcut/intent")
                self.assertEqual(intent.get(android_app.A + "targetPackage"), app_id)
                app_node = root.find("application")
                forward = app_node.find(
                    f"activity[@{android_app.A}name='dev.hobel.HobelShortcutActivity']"
                )
                self.assertEqual(
                    forward.find("meta-data").get(android_app.A + "value"),
                    shortcut["url"],
                )
                receiver = app_node.find(
                    f"receiver[@{android_app.A}name='dev.hobel.HobelWidget_sessions']"
                )
                self.assertEqual(
                    receiver.find(
                        f"meta-data[@{android_app.A}name='dev.hobel.widget.empty']"
                    ).get(android_app.A + "resource"),
                    "@string/open",
                )
                self.assertEqual(
                    ET.parse(res / "xml/hobel_widget_sessions.xml")
                    .getroot()
                    .get(android_app.A + "updatePeriodMillis"),
                    "0",
                )
                self.assertIn(
                    "class HobelWidget_sessions : HobelWidgetProvider()",
                    kotlin[0].read_text(),
                )
                self.assertTrue((res / "layout/hobel_widget_empty.xml").exists())
                self.assertFalse((res / "raw/hobel_alarm_bell.ogg").exists())

    def test_alarm_capabilities_and_validation(self) -> None:
        template = Path(__file__).with_name("android-manifest.xml").read_text()
        parser = android_app.build_parser("android-app")
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            self.feature_host(app)
            for flags, has_clock, has_exact, has_full in [
                ([], False, False, False),
                (["--alarms"], False, False, False),
                (["--alarms", "--exact-alarms"], False, True, False),
                (["--alarm-clock"], True, True, False),
                (
                    [
                        "--alarm-clock",
                        "--full-screen-alarms",
                        "--alarms",
                        "--exact-alarms",
                    ],
                    True,
                    True,
                    True,
                ),
            ]:
                with self.subTest(flags=flags):
                    args = parser.parse_args(flags)
                    root, _, _ = android_app.manifest_for(app, args, template)
                    names = [
                        el.get(android_app.A + "name")
                        for el in root.findall("uses-permission")
                    ]
                    self.assertEqual(
                        names.count("android.permission.SCHEDULE_EXACT_ALARM"),
                        int(has_exact),
                    )
                    self.assertEqual(
                        "android.permission.USE_FULL_SCREEN_INTENT" in names, has_full
                    )
                    self.assertEqual(
                        root.find(
                            f"application/service[@{android_app.A}name='dev.hobel.alarms.HobelAlarmService']"
                        )
                        is not None,
                        has_clock,
                    )
                    if flags:
                        self.assertIsNotNone(
                            root.find(
                                f"application/receiver[@{android_app.A}name='dev.hobel.alarms.HobelAlarmBootReceiver']"
                            )
                        )
                        self.assertEqual(
                            root.find(
                                f"application/meta-data[@{android_app.A}name='dev.hobel.alarm_clock']"
                            )
                            is not None,
                            has_clock,
                        )
            for flags in (["--exact-alarms"], ["--full-screen-alarms"]):
                with self.assertRaises(android_app.AndroidError):
                    android_app.manifest_for(app, parser.parse_args(flags), template)
            args = parser.parse_args(["--alarm-clock"])
            resources, generated = android_app.capabilities.stage_resources(
                app, args, Path(tmp), "dev.example.demo", Path(tmp) / "res"
            )
            self.assertTrue((resources / "raw/hobel_alarm_bell.ogg").exists())
            self.assertFalse((resources / "layout/hobel_widget_empty.xml").exists())
            self.assertEqual(generated, [])

            conflict = template.replace(
                "</application>",
                '<service android:name="dev.hobel.alarms.HobelAlarmService" android:exported="true" /></application>',
            )
            with self.assertRaisesRegex(android_app.AndroidError, "HobelAlarmService"):
                android_app.manifest_for(app, args, conflict)

    def test_rejects_invalid_and_conflicting_entries_and_old_hosts(self) -> None:
        template = Path(__file__).with_name("android-manifest.xml").read_text()
        parser = android_app.build_parser("android-app")
        shortcut = {
            "id": "new",
            "label": "@string/new",
            "icon": "@drawable/new",
            "url": "demo://home/new",
        }
        for change in ({"id": "Bad"}, {"label": "New"}, {"extra": "unknown"}):
            with self.assertRaises(argparse.ArgumentTypeError):
                android_app.capabilities.shortcut(json.dumps(shortcut | change))
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            opts = ["--scheme", "demo", "--app-shortcut", json.dumps(shortcut)]
            with self.assertRaisesRegex(android_app.AndroidError, "newer Hobel"):
                android_app.manifest_for(app, parser.parse_args(opts), template)
            self.feature_host(app)
            with self.assertRaisesRegex(android_app.AndroidError, "duplicate"):
                android_app.manifest_for(
                    app,
                    parser.parse_args(opts + ["--app-shortcut", json.dumps(shortcut)]),
                    template,
                )
            with self.assertRaisesRegex(android_app.AndroidError, "url"):
                android_app.manifest_for(
                    app,
                    parser.parse_args(
                        ["--scheme", "other", "--app-shortcut", json.dumps(shortcut)]
                    ),
                    template,
                )
            conflict = template.replace(
                "<intent-filter>",
                '<meta-data android:name="android.app.shortcuts" android:resource="@xml/other" /><intent-filter>',
                1,
            )
            with self.assertRaisesRegex(
                android_app.AndroidError, "android.app.shortcuts"
            ):
                android_app.manifest_for(app, parser.parse_args(opts), conflict)
            args = parser.parse_args(opts)
            path = Path(tmp) / "res/xml/hobel_shortcuts.xml"
            path.parent.mkdir(parents=True)
            path.touch()
            with self.assertRaisesRegex(android_app.AndroidError, "resource conflict"):
                android_app.capabilities.stage_resources(
                    app, args, Path(tmp), "dev.example.app", Path(tmp) / "res"
                )

    def test_existing_scheme_filter_is_not_widened_or_duplicated(self) -> None:
        template = Path(__file__).with_name("android-manifest.xml").read_text()
        extra = '<intent-filter><action android:name="android.intent.action.VIEW"/><category android:name="android.intent.category.DEFAULT"/><category android:name="android.intent.category.BROWSABLE"/><data android:scheme="demo" android:host="home"/></intent-filter>'
        template = template.replace("</activity>", extra + "</activity>")
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            self.feature_host(app)
            shortcut = {
                "id": "new",
                "label": "@string/new",
                "icon": "@drawable/new",
                "url": "demo://other/new",
            }
            args = android_app.build_parser("android-app").parse_args(
                ["--scheme", "demo", "--app-shortcut", json.dumps(shortcut)]
            )
            with self.assertRaisesRegex(android_app.AndroidError, "url"):
                android_app.manifest_for(app, args, template)
            shortcut["url"] = "demo://home/new"
            args = android_app.build_parser("android-app").parse_args(
                ["--scheme", "demo", "--app-shortcut", json.dumps(shortcut)]
            )
            root, _, _ = android_app.manifest_for(app, args, template)
            activity = root.find(
                f"application/activity[@{android_app.A}name='{android_app.ACTIVITY}']"
            )
            self.assertEqual(len(android_app.capabilities.view_filters(activity)), 1)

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
                "android.permission.INTERNET",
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
        self.assertIsNone(
            app_el.find(f"service[@{a}name='dev.hobel.HobelMediaService']")
        )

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
        self.assertIsNone(root.find(f"uses-permission[@{a}name='android.permission.CAMERA']"))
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

    def test_metadata_checks_generated_permissions_and_custom_sdk(self) -> None:
        template = (Path(__file__).resolve().parent / "android-manifest.xml").read_text(
            encoding="utf-8"
        )
        args = android_app.build_parser("android-app").parse_args(
            ["--hob-min-sdk", "29", "--connectivity", "--hob-deny-permission",
             "android.permission.ACCESS_NETWORK_STATE"]
        )
        with tempfile.TemporaryDirectory() as tmp:
            app = self.make_app(Path(tmp))
            with self.assertRaisesRegex(android_app.AndroidError, "conflicting Android permission"):
                android_app.manifest_for(app, args, template)
            args.hob_deny_permission = []
            root, _, api = android_app.manifest_for(app, args, template)
            self.assertEqual(api, 29)
            self.assertEqual(root.find("uses-sdk").get(android_app.A + "minSdkVersion"), "29")
            args.android_manifest = Path(tmp) / "custom.xml"
            args.android_manifest.write_text(template, encoding="utf-8")
            args.app_id = "org.example.app"
            with self.assertRaisesRegex(android_app.AndroidError, "below required"):
                android_app.manifest_for(app, args, template)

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


@unittest.skipUnless(shutil.which("java"), "needs a JDK")
class LauncherIconTests(unittest.TestCase):
    def stage(self, root: Path, pixel: Callable[[int, int], tuple[int, int, int, int]]) -> Path:
        def chunk(kind: bytes, data: bytes) -> bytes:
            return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

        rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(64)) for y in range(64))
        icon = root / "icon.png"
        icon.write_bytes(
            b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", 64, 64, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows))
            + chunk(b"IEND", b"")
        )
        return android_icon.stage_resources("java", icon, root)

    def background(self, resources: Path) -> str:
        text = (resources / "values" / "hobel_launcher.xml").read_text(encoding="utf-8")
        return re.findall(r"#[0-9A-F]{6}", text)[0]

    def test_a_filled_icon_reaches_the_launcher_shape_in_its_own_colour(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            mark = lambda x, y: (255, 255, 255, 255) if 24 <= x < 40 and 24 <= y < 40 else (16, 32, 48, 255)
            out = self.stage(Path(tmp), mark)
            self.assertEqual(self.background(out), "#102030")
            layer = (out / "mipmap-xxxhdpi" / "hobel_launcher_foreground.png").read_bytes()
            self.assertEqual(struct.unpack(">II", layer[16:24]), (432, 432))
            self.assertTrue((out / "mipmap-anydpi-v26" / "hobel_launcher.xml").is_file())

    def test_a_logo_on_transparency_sits_on_white(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            ring = lambda x, y: (200, 0, 0, 255 if 20 < abs(complex(x - 32, y - 32)) < 28 else 0)
            self.assertEqual(self.background(self.stage(Path(tmp), ring)), "#FFFFFF")

    def test_an_empty_icon_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(android_app.AndroidError):
                self.stage(Path(tmp), lambda x, y: (0, 0, 0, 0))


if __name__ == "__main__":
    unittest.main()
