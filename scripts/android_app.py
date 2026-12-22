#!/usr/bin/env python3
"""Build and sign Hobel APKs and Android App Bundles with the Android SDK."""

from __future__ import annotations

import argparse
import contextlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import TypedDict
from zipfile import ZIP_DEFLATED, ZipFile

import android_capabilities as capabilities
import android_reload

RELOAD_SESSION: tuple[int, str] | None = None
from android_capabilities import AndroidError
from check_android_so import verify_android_so

ABIS = {"arm64-v8a": "aarch64-linux-android", "x86_64": "x86_64-linux-android"}
MIN_API = 26
SDK_INSTALL = 'sdkmanager "platforms;android-35" "build-tools;36.0.0" "ndk;28.2.13676358" platform-tools'
ANDROID_NS = "http://schemas.android.com/apk/res/android"
A = f"{{{ANDROID_NS}}}"
ACTIVITY = "dev.hobel.HobelActivity"
INSPECT_ALIAS = "dev.hobel.HobelInspect"
JOB_SERVICE = "dev.hobel.HobelJobService"
CLIPBOARD = "dev.hobel.HobelClipboardProvider"
CAPTURE_PROVIDER = "dev.hobel.HobelCaptureProvider"
MEDIA_SERVICE = "dev.hobel.HobelMediaService"
MEDIA_PLAYBACK_PERMISSIONS = (
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK",
)
BUILD_TOOLS = ("aapt2", "d8", "zipalign", "apksigner")
NDK_TOOLS = ("llvm-ar", "llvm-nm", "llvm-readelf", "llvm-strip")
ET.register_namespace("android", ANDROID_NS)


@dataclass(frozen=True)
class Check:
    label: str
    value: Path | str | None
    hint: str

    def require(self) -> str:
        if self.value is None:
            raise AndroidError(f"missing {self.label}; {self.hint}")
        return str(self.value)

    def print(self) -> bool:
        if self.value is None:
            print(f"  missing {self.label}: {self.hint}")
            return False
        print(f"  ok {self.label}: {self.value}")
        return True


def setting(*names: str) -> str | None:
    return next((value for name in names if (value := os.environ.get(name))), None)


def installed_dirs(root: Path | None, prefix: str = "") -> list[Path]:
    if root is None or not root.is_dir():
        return []
    dirs = (
        path
        for path in root.iterdir()
        if path.is_dir() and path.name.startswith(prefix)
    )
    return sorted(
        dirs,
        key=lambda path: tuple(int(n) for n in re.findall(r"\d+", path.name)),
        reverse=True,
    )


def executable(path: Path | None) -> Path | None:
    if path is not None and os.name == "nt":
        return next((p for ext in (".exe", ".bat", ".cmd")
                     if (p := Path(str(path) + ext)).is_file()), None)
    return (
        path
        if path is not None and path.is_file() and os.access(path, os.X_OK)
        else None
    )


def kotlin_stdlib(kotlinc: str | None) -> Path | None:
    if kotlinc is None:
        return None
    prefix = Path(kotlinc).resolve().parent.parent
    home = setting("KOTLIN_HOME")
    homes = [prefix, prefix / "libexec", prefix / "share" / "kotlin"]
    if home:
        homes.insert(0, Path(home).expanduser().resolve())
    return next(
        (
            jar
            for path in homes
            if (jar := path / "lib" / "kotlin-stdlib.jar").is_file()
        ),
        None,
    )


class Toolchain:
    def __init__(self) -> None:
        sdk_env = setting("ANDROID_HOME", "ANDROID_SDK_ROOT")
        self.sdk = Path(sdk_env).expanduser().resolve() if sdk_env else None
        if self.sdk is not None and not self.sdk.is_dir():
            self.sdk = None
        sdk = self.sdk
        self.platform = next(
            (
                path / "android.jar"
                for path in installed_dirs(
                    sdk / "platforms" if sdk else None, "android-"
                )
                if path.name.removeprefix("android-").isdigit()
                and int(path.name.removeprefix("android-")) >= 35
                and (path / "android.jar").is_file()
            ),
            None,
        )
        self.tools = next(
            (
                path
                for path in installed_dirs(sdk / "build-tools" if sdk else None)
                if path.name.split(".", 1)[0].isdigit()
                and int(path.name.split(".", 1)[0]) >= 35
                and all(executable(path / name) for name in BUILD_TOOLS)
            ),
            None,
        )
        ndk_env = setting("ANDROID_NDK_LATEST_HOME", "ANDROID_NDK_HOME")
        ndks = (
            [Path(ndk_env).expanduser().resolve()]
            if ndk_env
            else installed_dirs(sdk / "ndk" if sdk else None)
        )
        host = {"Linux": "linux-x86_64", "Darwin": "darwin-x86_64", "Windows": "windows-x86_64"}.get(
            platform.system()
        )
        ndk_bins = (
            root / "toolchains" / "llvm" / "prebuilt" / host / "bin"
            for root in ndks
            if host
        )
        ndk_tools = (
            *NDK_TOOLS,
            *(f"{target}{MIN_API}-clang" for target in ABIS.values()),
        )
        self.ndk = next(
            (
                path
                for path in ndk_bins
                if all(executable(path / name) for name in ndk_tools)
            ),
            None,
        )
        self.adb = executable(
            sdk / "platform-tools" / "adb" if sdk else None
        ) or shutil.which("adb")
        self.kotlinc = shutil.which("kotlinc")
        self.kotlin_stdlib = kotlin_stdlib(self.kotlinc)
        java_home = setting("JAVA_HOME")
        jdk = Path(java_home).expanduser().resolve() / "bin" if java_home else None
        self.jdk = {
            name: (executable(jdk / name) if jdk else shutil.which(name))
            for name in ("java", "javac", "keytool", "jarsigner")
        }

    def sdk_checks(self) -> tuple[Check, ...]:
        return (
            Check(
                "Android SDK",
                self.sdk,
                "install the Android SDK and set ANDROID_HOME to its directory",
            ),
            Check("Android platform (API 35+)", self.platform, f"run {SDK_INSTALL}"),
            Check("Android build-tools (35+)", self.tools, f"run {SDK_INSTALL}"),
            Check(
                "Android NDK compiler tools",
                self.ndk,
                f"run {SDK_INSTALL} or set ANDROID_NDK_HOME",
            ),
        )

    def adb_check(self) -> Check:
        return Check(
            "adb", self.adb, f"run {SDK_INSTALL} or add SDK platform-tools to PATH"
        )

    def kotlin_check(self) -> Check:
        if self.kotlinc is None:
            return Check(
                "kotlinc",
                None,
                "install the Kotlin command-line compiler and add its bin directory to PATH",
            )
        if self.kotlin_stdlib is None:
            return Check(
                "Kotlin standard library",
                None,
                "set KOTLIN_HOME to the Kotlin compiler directory containing lib/kotlin-stdlib.jar",
            )
        return Check("kotlinc", self.kotlinc, "")

    def jdk_check(self) -> Check:
        label = "JDK (java, javac, keytool, jarsigner)"
        hint = "install JDK 17 or later and set JAVA_HOME to it"
        javac = self.jdk["javac"]
        if javac is None or not all(self.jdk.values()):
            return Check(label, None, hint)
        result = subprocess.run(
            [javac, "-version"], capture_output=True, text=True, check=False
        )
        version = re.search(r"\bjavac\s+(\d+)[^\s]*", result.stdout + result.stderr)
        if result.returncode or version is None:
            return Check(
                label, None, f"could not read the version from {javac}; {hint}"
            )
        if int(version[1]) < 17:
            return Check(label, None, f"found javac {version[1]}; {hint}")
        return Check(label, f"{self.jdk['java']} ({version[0]})", "")


def rust_targets(cwd: Path) -> set[str]:
    rustup = shutil.which("rustup")
    if rustup is None:
        return set()
    result = subprocess.run(
        [rustup, "target", "list", "--installed"],
        cwd=cwd,
        capture_output=True,
        text=True,
    )
    return set(result.stdout.splitlines()) if result.returncode == 0 else set()


def target_check(target: str, installed: set[str]) -> Check:
    return Check(
        f"Rust target {target}",
        target if target in installed else None,
        f"run rustup target add {target} (install rustup first if needed)",
    )


def doctor(toolchain: Toolchain, cwd: Path) -> int:
    print("Android toolchain:")
    installed = rust_targets(cwd)
    checks = [
        *toolchain.sdk_checks(),
        toolchain.adb_check(),
        toolchain.kotlin_check(),
        toolchain.jdk_check(),
        *(target_check(target, installed) for target in ABIS.values()),
    ]
    return int(not all([check.print() for check in checks]))


def command(
    argv: Sequence[str | Path],
    *,
    cwd: Path | None = None,
    env: dict[str, str] | None = None,
    capture: bool = False,
    label: str | None = None,
) -> str:
    if os.name == "nt" and isinstance(argv[0], Path) and not argv[0].suffix:
        argv = [executable(argv[0]) or argv[0], *argv[1:]]
    result = subprocess.run(
        argv,
        cwd=cwd,
        env=env,
        check=False,
        text=True,
        stdout=subprocess.PIPE if capture else None,
    )
    if result.returncode:
        raise AndroidError(
            f"{label or Path(argv[0]).name} failed (exit {result.returncode})"
        )
    return result.stdout if capture else ""


def device(toolchain: Toolchain, serial: str | None) -> list[str]:
    adb = toolchain.adb_check().require()
    serial = serial or setting("ANDROID_SERIAL")
    if not serial:
        serials = [
            line.split()[0]
            for line in command([adb, "devices"], capture=True).splitlines()
            if len(line.split()) == 2 and line.split()[1] == "device"
        ]
        if not serials:
            raise AndroidError(
                "no ready Android device; start an emulator or connect a device with USB debugging, then run `hobel devices`"
            )
        if len(serials) > 1:
            raise AndroidError(
                f"multiple Android devices ({', '.join(serials)}); pass -s SERIAL or set ANDROID_SERIAL"
            )
        serial = serials[0]
    adb_device = [adb, "-s", serial]
    command(
        [*adb_device, "get-state"],
        capture=True,
        label=f"query for Android device {serial}; run `hobel devices` to see available devices",
    )
    return adb_device


class CargoTarget(TypedDict):
    name: str
    crate_types: list[str]


class CargoPackage(TypedDict):
    id: str
    name: str
    version: str
    manifest_path: str
    targets: list[CargoTarget]


@dataclass(frozen=True)
class AppCrate:
    manifest: Path
    target_dir: Path
    package: CargoPackage
    lib: str
    kotlin: Path


def cargo_metadata(cargo: str, cwd: Path, args: Sequence[str | Path]) -> dict:
    return json.loads(
        command(
            [cargo, "metadata", "--format-version", "1", *args],
            cwd=cwd,
            capture=True,
            label="cargo metadata",
        )
    )


def cdylib(package: CargoPackage) -> str | None:
    return next(
        (
            target["name"]
            for target in package["targets"]
            if "cdylib" in target["crate_types"]
        ),
        None,
    )


def app_crate(
    cargo: str, args: argparse.Namespace, target: str, features: list[str]
) -> AppCrate:
    path = (
        args.crate
        or args.manifest_path
        or setting("HOBEL_ANDROID_DEFAULT_MANIFEST")
        or Path.cwd()
    )
    path = Path(path).resolve()
    manifest = path / "Cargo.toml" if path.is_dir() else path
    if not manifest.is_file():
        raise AndroidError(
            f"Cargo.toml not found: {manifest}. Pass the app directory or --manifest-path"
        )
    meta = cargo_metadata(
        cargo, manifest.parent, ["--no-deps", "--manifest-path", manifest]
    )
    packages: list[CargoPackage] = meta["packages"]
    local = [
        package for package in packages if Path(package["manifest_path"]) == manifest
    ]
    if args.package:
        matches = [package for package in packages if package["name"] == args.package]
    else:
        matches = local or [
            package for package in packages if cdylib(package) is not None
        ]
    if len(matches) != 1:
        names = ", ".join(
            package["name"] for package in packages if cdylib(package) is not None
        )
        raise AndroidError(
            f"select one Android Cargo package with --package NAME (cdylib packages: {names or 'none'})"
        )
    package = matches[0]
    lib = cdylib(package)
    if lib is None:
        raise AndroidError(
            f'{package["name"]} has no cdylib target; add [lib] with crate-type = ["cdylib"] and use hobel::android_main!'
        )
    manifest = Path(package["manifest_path"])
    meta = cargo_metadata(
        cargo,
        manifest.parent,
        ["--manifest-path", manifest, "--filter-platform", target, *features],
    )
    nodes = {node["id"]: node["dependencies"] for node in meta["resolve"]["nodes"]}
    hobel = {pkg["id"]: pkg for pkg in meta["packages"] if pkg["name"] == "hobel"}
    frontier = {package["id"]}
    visited: set[str] = set()
    while frontier:
        matches = frontier.intersection(hobel)
        if matches:
            if len(matches) > 1:
                raise AndroidError(
                    "this app depends on multiple Hobel revisions; use one Hobel revision for Rust and Kotlin"
                )
            kotlin = (
                Path(hobel[matches.pop()]["manifest_path"]).parent
                / "android"
                / "src"
                / "main"
                / "java"
            )
            if not (kotlin / "dev" / "hobel" / "HobelActivity.kt").is_file():
                raise AndroidError(
                    f"Hobel Kotlin host not found in the app's Hobel dependency: {kotlin}"
                )
            return AppCrate(
                manifest, Path(meta["target_directory"]), package, lib, kotlin
            )
        visited.update(frontier)
        frontier = {dep for key in frontier for dep in nodes[key] if dep not in visited}
    raise AndroidError(f"{package['name']} does not depend on Hobel for {target}")


def rust_library(
    cargo: str,
    app: AppCrate,
    target: str,
    ndk: Path,
    stage: Path,
    abi: str,
    profile: str,
    features: list[str],
) -> Path:
    clang = executable(ndk / f"{target}{MIN_API}-clang") or ndk / f"{target}{MIN_API}-clang"
    target_env = target.replace("-", "_")
    env = os.environ | {
        f"CC_{target_env}": str(clang),
        f"AR_{target_env}": str(executable(ndk / "llvm-ar") or ndk / "llvm-ar"),
        f"CARGO_TARGET_{target_env.upper()}_LINKER": str(clang),
    }
    print(f"Building {app.package['name']} ({target}, {profile})…", flush=True)
    argv: list[str | Path] = [
        cargo,
        "build",
        "--manifest-path",
        app.manifest,
        "--lib",
        "--target",
        target,
        "--message-format=json-render-diagnostics",
        *features,
    ]
    if profile == "release":
        argv.append("--release")
    elif profile == "debug":
        # Unoptimized opt-level=0 Rust layout/shaping/wgpu on a phone makes dev APKs sluggish;
        # optimize dependencies at opt-level=2 while keeping fast incremental builds and line tables
        # for the app crate (opt out with --unoptimized-dev).
        argv.extend(
            [
                "--config",
                'profile.dev.package."*".opt-level=2',
                "--config",
                "profile.dev.opt-level=1",
            ]
        )
    output = command(
        argv,
        cwd=app.manifest.parent,
        env=env,
        capture=True,
        label=f"cargo build for {target}",
    )
    libraries = [
        Path(filename)
        for line in output.splitlines()
        if line.startswith("{")
        if (msg := json.loads(line))["reason"] == "compiler-artifact"
        and msg["package_id"] == app.package["id"]
        and msg["target"]["name"] == app.lib
        for filename in msg["filenames"]
        if filename.endswith(".so")
    ]
    if len(libraries) != 1:
        raise AndroidError(
            f"Cargo did not report one shared library for {app.lib} ({target})"
        )
    destination = stage / "lib" / abi / f"lib{app.lib}.so"
    destination.parent.mkdir(parents=True)
    if profile == "release":
        command(
            [ndk / "llvm-strip", "--strip-unneeded", "-o", destination, libraries[0]]
        )
    else:
        # Cargo can return the same artifact across profiles with custom build settings; never strip it in place.
        shutil.copyfile(libraries[0], destination)
    errors, _, _ = verify_android_so(
        destination,
        str(clang),
        str(ndk / "llvm-nm"),
        str(ndk / "llvm-readelf"),
        ["JNI_OnLoad"],
    )
    if errors:
        raise AndroidError(
            f"{destination.name} ({abi}) is not loadable on Android:\n  "
            + "\n  ".join(errors)
        )
    print(
        f"Verified {abi}/{destination.name} (JNI_OnLoad and ELF dependencies)",
        flush=True,
    )
    return destination


def enable_debug_inspector(root: ET.Element, application: ET.Element) -> None:
    if any(
        child.get(A + "name") == INSPECT_ALIAS
        for child in application
        if child.tag in ("activity", "activity-alias")
    ):
        raise AndroidError(f"{INSPECT_ALIAS} is reserved for Hobel debug APKs")
    application.attrib.setdefault(A + "debuggable", "true")
    internet = "android.permission.INTERNET"
    permission = root.find(f"uses-permission[@{A}name='{internet}']")
    if permission is None:
        permission = ET.Element("uses-permission", {A + "name": internet})
        root.insert(list(root).index(application), permission)
    permission.attrib.pop(A + "maxSdkVersion", None)
    ET.SubElement(
        application,
        "activity-alias",
        {
            A + "name": INSPECT_ALIAS,
            A + "targetActivity": ACTIVITY,
            A + "exported": "true",
            A + "permission": "android.permission.DUMP",
        },
    )


def manifest_for(
    app: AppCrate, args: argparse.Namespace, template: str
) -> tuple[ET.Element, str, int]:
    supplied = args.android_manifest or app.manifest.with_name("AndroidManifest.xml")
    if args.android_manifest or supplied.is_file():
        root = ET.parse(supplied).getroot()
    else:
        root = ET.fromstring(template)
        root.set(
            "package", f"dev.hobel.app_{app.package['name'].lower().replace('-', '_')}"
        )
        root.set(A + "versionName", app.package["version"])
    old_id = root.get("package")
    app_id = args.app_id or old_id
    if not app_id or not re.fullmatch(
        r"[A-Za-z][A-Za-z0-9_]*(?:\.[A-Za-z][A-Za-z0-9_]*)+", app_id
    ):
        raise AndroidError(
            "invalid or missing Android application ID; pass --app-id com.example.my_app"
        )
    root.set("package", app_id)
    sdk = root.find("uses-sdk")
    if sdk is None:
        sdk = ET.SubElement(root, "uses-sdk")
    api = int(sdk.get(A + "minSdkVersion", str(MIN_API)))
    if api < MIN_API:
        raise AndroidError(
            f"Hobel requires minSdkVersion >= {MIN_API}; update {supplied}"
        )
    required = getattr(args, "hob_min_sdk", None)
    if required is not None:
        if required < MIN_API:
            raise AndroidError(f"Hobel requires min_sdk >= {MIN_API}")
        if supplied.is_file() and required > api:
            raise AndroidError(f"manifest minSdkVersion {api} is below required min_sdk {required}")
        api = max(api, required)
    sdk.set(A + "minSdkVersion", str(api))
    sdk.attrib.setdefault(A + "targetSdkVersion", "35")
    application = root.find("application")
    if application is None:
        raise AndroidError(f"no <application> in {supplied}")
    extensions = "androidx.window.extensions"
    if application.find(f"uses-library[@{A}name='{extensions}']") is None:
        ET.SubElement(
            application, "uses-library", {A + "name": extensions, A + "required": "false"}
        )
    if args.name is not None or application.get(A + "label") in (
        None,
        "__HOBEL_LABEL__",
    ):
        application.set(A + "label", args.name or app.package["name"])
    root.set(
        A + "versionCode", str(args.version_code or root.get(A + "versionCode", "1"))
    )
    root.set(
        A + "versionName",
        args.version_name or root.get(A + "versionName", app.package["version"]),
    )
    if args.icon:
        application.set(A + "icon", "@mipmap/hobel_launcher")
        application.set(A + "roundIcon", "@mipmap/hobel_launcher")
    activity = application.find(f"activity[@{A}name='{ACTIVITY}']")
    if (
        activity is not None
        and not args.release
        and application.get(A + "debuggable") != "false"
    ):
        enable_debug_inspector(root, application)
    if activity is not None:
        meta = activity.find(f"meta-data[@{A}name='dev.hobel.lib_name']")
        if meta is None:
            meta = ET.SubElement(
                activity, "meta-data", {A + "name": "dev.hobel.lib_name"}
            )
        meta.set(A + "value", app.lib)
    for scheme in dict.fromkeys(
        [
            *([args.scheme] if args.scheme else []),
            *(["hobel-alarm"] if args.alarm_clock else []),
        ]
    ):
        if activity is None:
            raise AndroidError(
                f"scheme {scheme} requires a {ACTIVITY} entry in {supplied}"
            )
        activity.set(A + "launchMode", "singleTask")
        if capabilities.has_scheme(activity, scheme):
            continue
        intent = ET.SubElement(activity, "intent-filter")
        ET.SubElement(intent, "action", {A + "name": "android.intent.action.VIEW"})
        for category in ("DEFAULT", "BROWSABLE"):
            ET.SubElement(
                intent, "category", {A + "name": f"android.intent.category.{category}"}
            )
        ET.SubElement(intent, "data", {A + "scheme": scheme})
    if activity is not None:
        queries = root.find("queries")
        service_action = "android.support.customtabs.action.CustomTabsService"
        query = f"intent/action[@{A}name='{service_action}']"
        if queries is None:
            queries = ET.Element("queries")
            root.insert(list(root).index(application), queries)
        if queries.find(query) is None:
            ET.SubElement(
                ET.SubElement(queries, "intent"), "action", {A + "name": service_action}
            )
    if args.share_target:
        if activity is None:
            raise AndroidError(
                f"--share-target requires a {ACTIVITY} entry in {supplied}"
            )
        activity.set(A + "exported", "true")
        activity.set(A + "launchMode", "singleTask")
        types = dict.fromkeys(
            mime
            for value in args.share_target
            for mime in (
                ("text/plain", "image/*") if value == "text/plain" else (value,)
            )
        )
        for action in ("SEND", "SEND_MULTIPLE"):
            intent = ET.SubElement(activity, "intent-filter")
            ET.SubElement(
                intent, "action", {A + "name": f"android.intent.action.{action}"}
            )
            ET.SubElement(
                intent, "category", {A + "name": "android.intent.category.DEFAULT"}
            )
            for mime in types:
                ET.SubElement(intent, "data", {A + "mimeType": mime})
    if (
        app.kotlin / "dev/hobel/HobelCaptureProvider.kt"
    ).is_file() and application.find(
        f"provider[@{A}name='{CAPTURE_PROVIDER}']"
    ) is None:
        ET.SubElement(
            application,
            "provider",
            {
                A + "name": CAPTURE_PROVIDER,
                A + "authorities": "${applicationId}.hobel.capture",
                A + "exported": "false",
                A + "grantUriPermissions": "true",
            },
        )
    permissions = list(args.permission)
    if args.location:
        permissions.extend(("ACCESS_COARSE_LOCATION", "ACCESS_FINE_LOCATION"))
    if args.connectivity:
        permissions.extend(("INTERNET", "ACCESS_NETWORK_STATE"))
    if args.biometrics:
        permissions.append("USE_BIOMETRIC")
    if args.background_jobs:
        permissions.extend(("RECEIVE_BOOT_COMPLETED", "ACCESS_NETWORK_STATE"))
        job = application.find(f"service[@{A}name='{JOB_SERVICE}']")
        if job is None:
            job = ET.SubElement(application, "service", {A + "name": JOB_SERVICE})
        job.set(A + "exported", "true")
        job.set(A + "permission", "android.permission.BIND_JOB_SERVICE")
        library = job.find(f"meta-data[@{A}name='dev.hobel.lib_name']")
        if library is None:
            library = ET.SubElement(
                job, "meta-data", {A + "name": "dev.hobel.lib_name"}
            )
        library.set(A + "value", app.lib)
    for permission in permissions:
        name = permission if "." in permission else f"android.permission.{permission}"
        if root.find(f"uses-permission[@{A}name='{name}']") is None:
            root.insert(0, ET.Element("uses-permission", {A + "name": name}))
    if getattr(args, "media_playback", False):
        for name in MEDIA_PLAYBACK_PERMISSIONS:
            if root.find(f"uses-permission[@{A}name='{name}']") is None:
                root.insert(0, ET.Element("uses-permission", {A + "name": name}))
        if application.find(f"service[@{A}name='{MEDIA_SERVICE}']") is None:
            ET.SubElement(
                application,
                "service",
                {
                    A + "name": MEDIA_SERVICE,
                    A + "exported": "false",
                    A + "foregroundServiceType": "mediaPlayback",
                },
            )
    capabilities.apply(root, app, args, app_id)
    for element in root.iter():
        for key, value in element.attrib.items():
            if "${applicationId}" in value:
                element.set(key, value.replace("${applicationId}", app_id))
            elif key == A + "authorities" and (element.get(A + "name"), value) in (
                (CLIPBOARD, f"{old_id}.hobel.clipboard"),
                (CAPTURE_PROVIDER, f"{old_id}.hobel.capture"),
            ):
                element.set(key, f"{app_id}.{value.removeprefix(f'{old_id}.')}")
    denied = set(getattr(args, "hob_deny_permission", ()))
    for item in root:
        if item.tag in ("uses-permission", "uses-permission-sdk-23") and item.get(A + "name") in denied:
            raise AndroidError(f"conflicting Android permission {item.get(A + 'name')}")
    return root, app_id, api


ICON_GENERATOR = """
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.nio.file.Path;
import javax.imageio.ImageIO;

class HobelIcon {
    public static void main(String[] args) throws Exception {
        var image = ImageIO.read(Path.of(args[0]).toFile());
        if (image == null) throw new IllegalArgumentException("Invalid launcher icon PNG: " + args[0]);
        String[] names = {"ldpi", "mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"};
        int[] sizes = {36, 48, 72, 96, 144, 192};
        for (int i = 0; i < names.length; i++) {
            int size = sizes[i];
            double ratio = (double) size / Math.max(image.getWidth(), image.getHeight());
            int w = Math.max(1, (int) Math.round(image.getWidth() * ratio));
            int h = Math.max(1, (int) Math.round(image.getHeight() * ratio));
            var scaled = new BufferedImage(size, size, BufferedImage.TYPE_INT_ARGB);
            var graphics = scaled.createGraphics();
            graphics.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BICUBIC);
            graphics.drawImage(image, (size - w) / 2, (size - h) / 2, w, h, null);
            graphics.dispose();
            var dir = Path.of(args[1], "mipmap-" + names[i]);
            java.nio.file.Files.createDirectories(dir);
            ImageIO.write(scaled, "png", dir.resolve("hobel_launcher.png").toFile());
        }
    }
}
"""


def extra_kotlin_sources(app: AppCrate, args: argparse.Namespace) -> list[Path]:
    roots: list[Path] = []
    default_dir = app.manifest.parent / "android" / "src"
    if default_dir.is_dir():
        roots.append(default_dir.resolve())
    for raw in getattr(args, "kotlin_src", None) or []:
        path = Path(raw).expanduser().resolve()
        if not path.is_dir():
            raise AndroidError(f"--kotlin-src directory not found: {path}")
        if path not in roots:
            roots.append(path)
    sources: list[Path] = []
    for root in roots:
        sources.extend(sorted(root.rglob("*.kt")))
    return sources


def gradle_jars(stage: Path, coordinates: Sequence[str]) -> list[Path]:
    """Resolve only JVM libraries. Android resource archives need an Android Gradle project."""
    if not coordinates:
        return []
    gradle = shutil.which("gradle")
    if not gradle:
        raise AndroidError("package.metadata.hobel.android.gradle requires gradle on PATH")
    project = stage / "gradle-jars"
    project.mkdir()
    (project / "settings.gradle").write_text("rootProject.name = 'hobellibs'", encoding="utf-8")
    # Coordinates stay in a data file, never interpolated into the build script.
    (project / "modules.txt").write_text("\n".join(coordinates), encoding="utf-8")
    (project / "build.gradle").write_text(
        """
repositories { google(); mavenCentral() }
configurations {
    bridges {
        resolutionStrategy.failOnVersionConflict()
        exclude group: 'org.jetbrains.kotlin', module: 'kotlin-stdlib'
    }
}
dependencies {
    file('modules.txt').readLines('UTF-8').each { spec -> add('bridges', spec) }
}
tasks.register('collectJars', Copy) {
    from configurations.bridges
    into 'libs'
    duplicatesStrategy = DuplicatesStrategy.FAIL
}
""", encoding="utf-8")
    command([gradle, "--quiet", "collectJars"], cwd=project)
    jars = sorted((project / "libs").glob("*"))
    if not jars or any(p.suffix != ".jar" for p in jars):
        raise AndroidError("Gradle bridge dependencies must resolve to JARs. AAR resources require an Android Gradle app.")
    return jars


def compile_host(
    toolchain: Toolchain,
    app: AppCrate,
    stage: Path,
    api: int,
    extra_kotlin: Sequence[Path] = (),
    jars: Sequence[Path] = (),
) -> list[Path]:
    kotlinc = Path(toolchain.kotlin_check().require())
    stdlib = toolchain.kotlin_stdlib
    assert (
        stdlib is not None
        and toolchain.platform is not None
        and toolchain.tools is not None
    )
    classes, dex = stage / "host.jar", stage / "dex"
    dex.mkdir()
    sources = [*sorted(app.kotlin.rglob("*.kt")), *extra_kotlin]
    if extra_kotlin:
        print(
            f"Compiling the Hobel Kotlin host (+{len(extra_kotlin)} app Kotlin file(s))…",
            flush=True,
        )
    else:
        print("Compiling the Hobel Kotlin host…", flush=True)
    command(
        [
            kotlinc,
            "-cp",
            os.pathsep.join(map(str, (toolchain.platform, *jars))),
            "-jvm-target",
            "11",
            "-d",
            classes,
            *sources,
        ],
        label="Kotlin host compilation",
    )
    command(
        [
            toolchain.tools / "d8",
            "--lib",
            toolchain.platform,
            "--min-api",
            str(api),
            "--output",
            dex,
            classes,
            stdlib,
            *jars,
        ],
        label="Kotlin host dex compilation",
    )
    return sorted(dex.glob("classes*.dex"))


@dataclass(frozen=True)
class Signing:
    store: Path
    alias: str
    env: dict[str, str]


def signing(toolchain: Toolchain, args: argparse.Namespace) -> Signing:
    store = args.ks or setting("HOBEL_ANDROID_KS")
    alias = args.ks_alias or setting("HOBEL_ANDROID_KS_ALIAS")
    env_password = os.environ.pop("HOBEL_ANDROID_KS_PASS", None)
    env_key_password = os.environ.pop("HOBEL_ANDROID_KEY_PASS", None)
    password = args.ks_pass if args.ks_pass is not None else env_password
    key_password = args.key_pass if args.key_pass is not None else env_key_password
    if store:
        path = Path(store).expanduser().resolve()
        if not path.is_file():
            raise AndroidError(f"keystore not found: {path}")
        if not alias or password is None:
            raise AndroidError(
                "custom signing requires --ks-alias and --ks-pass (or HOBEL_ANDROID_KS_ALIAS and HOBEL_ANDROID_KS_PASS)"
            )
    else:
        if any(value is not None for value in (alias, password, key_password)):
            raise AndroidError("signing options require --ks or HOBEL_ANDROID_KS")
        path = Path.home() / ".android" / "debug.keystore"
        alias, password = "androiddebugkey", "android"
        if not path.is_file():
            path.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.TemporaryDirectory(
                prefix=".hobel-keystore-", dir=path.parent
            ) as temp:
                generated = Path(temp) / path.name
                command(
                    [
                        str(toolchain.jdk["keytool"]),
                        "-genkeypair",
                        "-noprompt",
                        "-keystore",
                        generated,
                        "-storetype",
                        "JKS",
                        "-storepass",
                        password,
                        "-keypass",
                        password,
                        "-alias",
                        alias,
                        "-keyalg",
                        "RSA",
                        "-keysize",
                        "2048",
                        "-validity",
                        "10000",
                        "-dname",
                        "CN=Android Debug,O=Android,C=US",
                    ]
                )
                generated.chmod(0o600)
                # Another build may have created the key while keytool was running.
                with contextlib.suppress(FileExistsError):
                    os.link(generated, path)
        if args.release:
            print(
                "warning: release binary signed with the Android debug key; supply --ks for distribution",
                file=sys.stderr,
            )
    return Signing(
        path,
        alias,
        os.environ
        | {"HOBEL_SIGN_STORE": password, "HOBEL_SIGN_KEY": key_password or password},
    )


def bundletool(toolchain: Toolchain) -> list[str]:
    jar = setting("BUNDLETOOL_JAR")
    if jar:
        path = Path(jar).expanduser().resolve()
        if path.is_file():
            return [str(toolchain.jdk["java"]), "-jar", str(path)]
        raise AndroidError(f"BUNDLETOOL_JAR does not point to a file: {path}")
    binary = shutil.which("bundletool")
    if binary is None:
        raise AndroidError(
            "--aab requires bundletool; add bundletool to PATH or set BUNDLETOOL_JAR to a bundletool-all.jar from https://github.com/google/bundletool/releases"
        )
    return [binary]


def package_app(
    toolchain: Toolchain,
    stage: Path,
    manifest: Path,
    res_args: list[str | Path],
    dex: list[Path],
    libs: list[Path],
    key: Signing,
    bundle: list[str] | None,
    alarm_clock: bool,
) -> tuple[Path, Path | None]:
    assert toolchain.platform is not None and toolchain.tools is not None
    tools = toolchain.tools
    link = [
        tools / "aapt2",
        "link",
        "-I",
        toolchain.platform,
        "--manifest",
        manifest,
        *res_args,
    ]
    raw, aligned, apk = (
        stage / name for name in ("raw.apk", "aligned.apk", "signed.apk")
    )
    command([*link, "-o", raw])
    with ZipFile(raw, "a") as archive:
        for file in dex:
            archive.write(file, file.name)
        for lib in libs:
            archive.write(lib, lib.relative_to(stage).as_posix())
    command([tools / "zipalign", "-P", "16", "-f", "4", raw, aligned])
    command(
        [
            tools / "apksigner",
            "sign",
            "--ks",
            key.store,
            "--ks-key-alias",
            key.alias,
            "--ks-pass",
            "env:HOBEL_SIGN_STORE",
            "--key-pass",
            "env:HOBEL_SIGN_KEY",
            "--v4-signing-enabled",
            "false",
            "--out",
            apk,
            aligned,
        ],
        env=key.env,
    )
    command([tools / "apksigner", "verify", apk])
    if bundle is None:
        return apk, None
    proto, base, aab = (
        stage / name for name in ("proto.apk", "base.zip", "signed.aab")
    )
    command([*link, "--proto-format", "-o", proto])
    with ZipFile(proto) as src, ZipFile(base, "w", compression=ZIP_DEFLATED) as dst:
        for name in src.namelist():
            dest = (
                "manifest/AndroidManifest.xml"
                if name == "AndroidManifest.xml"
                else name
            )
            dst.writestr(dest, src.read(name))
        for file in dex:
            dst.write(file, f"dex/{file.name}")
        for lib in libs:
            dst.write(lib, lib.relative_to(stage).as_posix())
    config = stage / "BundleConfig.json"
    options = {
        "optimizations": {
            "uncompressNativeLibraries": {
                "enabled": True,
                "alignment": "PAGE_ALIGNMENT_16K",
            }
        }
    }
    if alarm_clock:
        # MediaPlayer needs a seekable descriptor for the bundled bell and app tones.
        options["compression"] = {"uncompressedGlob": ["res/raw*/*"]}
    config.write_text(json.dumps(options), encoding="utf-8")
    command(
        [
            *bundle,
            "build-bundle",
            f"--modules={base}",
            f"--config={config}",
            f"--output={aab}",
        ]
    )
    jarsigner = str(toolchain.jdk["jarsigner"])
    command(
        [
            jarsigner,
            "-keystore",
            key.store,
            "-storepass:env",
            "HOBEL_SIGN_STORE",
            "-keypass:env",
            "HOBEL_SIGN_KEY",
            aab,
            key.alias,
        ],
        env=key.env,
    )
    command([*bundle, "validate", f"--bundle={aab}"])
    return apk, aab


def build(args: argparse.Namespace, toolchain: Toolchain, template: str) -> None:
    for check in (
        *toolchain.sdk_checks(),
        toolchain.kotlin_check(),
        toolchain.jdk_check(),
    ):
        check.require()
    bundle = bundletool(toolchain) if args.aab else None
    key = signing(toolchain, args)
    adb = (
        device(toolchain, args.serial)
        if args.install or args.launch or args.logcat
        else None
    )
    abi = args.abi or setting("HOBEL_ANDROID_DEFAULT_ABI")
    if abi is None and adb:
        offered = (
            command([*adb, "shell", "getprop", "ro.product.cpu.abilist"], capture=True)
            .strip()
            .split(",")
        )
        abi = next((name for name in offered if name in ABIS), None)
        if abi is None:
            raise AndroidError(
                f"device does not support a Hobel ABI ({', '.join(ABIS)})"
            )
    abi = abi or "arm64-v8a"
    names = list(ABIS) if abi == "all" else [abi]
    cargo = setting("CARGO") or shutil.which("cargo")
    if not cargo:
        raise AndroidError(
            "cargo not found; install Rust with rustup and add Cargo to PATH"
        )
    features = [arg for feature in args.features for arg in ("--features", feature)]
    if args.no_default_features:
        features.append("--no-default-features")
    app = app_crate(cargo, args, ABIS[names[0]], features)
    installed = rust_targets(app.manifest.parent)
    for name in names:
        target_check(ABIS[name], installed).require()
    manifest, app_id, api = manifest_for(app, args, template)
    profile = (
        "release"
        if args.release
        else ("debug-unoptimized" if args.unoptimized_dev or setting("HOBEL_ANDROID_UNOPTIMIZED_DEV") == "1" else "debug")
    )
    out = args.out or app.target_dir / "android" / app.package["name"] / abi
    if args.out is None and args.release:
        out /= "release"
    out = out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    basename = f"{app.package['name']}-{abi}"
    apk_out = out / f"{basename}.apk"
    with tempfile.TemporaryDirectory(prefix=".hobel-android-", dir=out) as tmp:
        assert toolchain.ndk is not None and toolchain.tools is not None
        stage = Path(tmp)
        manifest_path = stage / "AndroidManifest.xml"
        ET.ElementTree(manifest).write(
            manifest_path, encoding="utf-8", xml_declaration=True
        )
        res_args: list[str | Path] = []
        if getattr(args, "hob_assets", None):
            res_args.extend(["-A", args.hob_assets])
        resources: list[Path] = []
        app_res = (
            args.android_manifest or app.manifest.with_name("AndroidManifest.xml")
        ).with_name("res")
        if app_res.is_dir():
            resources.append(app_res)
        capability_res, generated_kotlin = capabilities.stage_resources(
            app, args, stage, app_id, app_res
        )
        if capability_res is not None:
            resources.append(capability_res)
        if args.icon:
            src, icons = stage / "HobelIcon.java", stage / "icons"
            src.write_text(ICON_GENERATOR, encoding="utf-8")
            command(
                [
                    str(toolchain.jdk["java"]),
                    "-Djava.awt.headless=true",
                    src,
                    args.icon,
                    icons,
                ],
                label="launcher icon generation",
            )
            resources.append(icons)
        for index, directory in enumerate(resources):
            compiled = stage / f"res-{index}.zip"
            command(
                [
                    toolchain.tools / "aapt2",
                    "compile",
                    "--dir",
                    directory,
                    "-o",
                    compiled,
                ]
            )
            res_args.extend(["-R", compiled])
        if resources:
            res_args.append("--auto-add-overlay")
        libs = [
            rust_library(
                cargo, app, ABIS[name], toolchain.ndk, stage, name, profile, features
            )
            for name in names
        ]
        extra_kotlin = [*extra_kotlin_sources(app, args), *generated_kotlin]
        jars = gradle_jars(stage, getattr(args, "hob_gradle", ()))
        dex = compile_host(toolchain, app, stage, api, extra_kotlin, jars)
        print(f"Packaging {app_id} ({', '.join(names)})…", flush=True)
        apk, aab = package_app(
            toolchain,
            stage,
            manifest_path,
            res_args,
            dex,
            libs,
            key,
            bundle,
            args.alarm_clock,
        )
        if aab:
            aab_out = out / f"{basename}.aab"
            aab.replace(aab_out)
            print(f"Built AAB: {aab_out}", flush=True)
        apk.replace(apk_out)
    print(f"Built APK: {apk_out}", flush=True)
    if adb and args.launch and RELOAD_SESSION and not args.release:
        if manifest.find(f"application/activity-alias[@{A}name='{INSPECT_ALIAS}']") is None:
            raise AndroidError("live reload needs the debug HobelActivity alias")
        android_reload.run(adb, app_id, apk_out, *RELOAD_SESSION)
        return
    if adb and args.install:
        command(
            [*adb, "install", "-r", apk_out],
            label="adb install -r (check the device, its ABI, and the previous build's signing key)",
        )
    if adb and args.launch:
        # An implicit MAIN/LAUNCHER `am start -p` doesn't resolve on Android 17 images; name the
        # launcher component the package manager resolves, as the home screen does.
        resolved = command(
            [
                *adb,
                "shell",
                "cmd",
                "package",
                "resolve-activity",
                "--brief",
                "-a",
                "android.intent.action.MAIN",
                "-c",
                "android.intent.category.LAUNCHER",
                app_id,
            ],
            capture=True,
            label=f"resolve {app_id} launcher activity",
        )
        component = next(
            (line.strip() for line in reversed(resolved.splitlines()) if "/" in line),
            None,
        )
        if component is None:
            raise AndroidError(
                f"{app_id} has no launcher activity (MAIN/LAUNCHER intent filter)"
            )
        command(
            [*adb, "shell", "am", "start", "-W", "-n", component],
            label=f"launch {app_id}",
        )
    if adb and args.logcat:
        command([*adb, "logcat", "-s", "Hobel"])


def version_code(value: str) -> int:
    code = int(value)
    if not 1 <= code <= 2_100_000_000:
        raise argparse.ArgumentTypeError("must be between 1 and 2100000000")
    return code


def scheme_name(value: str) -> str:
    if not re.fullmatch(r"[a-z][a-z0-9+.-]*", value):
        raise argparse.ArgumentTypeError(
            "use a lowercase URI scheme without ':' (for example, myapp)"
        )
    return value


def permission_name(value: str) -> str:
    if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*", value):
        raise argparse.ArgumentTypeError(
            "use a permission name such as RECORD_AUDIO or android.permission.RECORD_AUDIO"
        )
    return value


def add_serial(parser: argparse.ArgumentParser) -> None:
    parser.add_argument(
        "-s", "--serial", help="ADB device serial (overrides ANDROID_SERIAL)"
    )


def share_mime(value: str) -> str:
    token = r"[a-zA-Z0-9!#$%&'+.^_`|~-]+"
    if not re.fullmatch(rf"(?:{token}/(?:{token}|\*)|\*/\*)", value):
        raise argparse.ArgumentTypeError(
            "expected a MIME type such as text/plain or image/*"
        )
    return value.lower()


def build_parser(prog: str) -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog=prog,
        description=__doc__,
        allow_abbrev=False,
        epilog=f"Examples: {prog} my-app --abi all --release; {prog} --manifest-path my-app/Cargo.toml --install --launch",
    )
    parser.add_argument(
        "crate",
        type=Path,
        nargs="?",
        help="app directory or Cargo.toml (default: current directory)",
    )
    parser.add_argument(
        "--manifest-path", type=Path, help="Cargo.toml for the app or its workspace"
    )
    parser.add_argument("-p", "--package", help="app package in a Cargo workspace")
    parser.add_argument(
        "--android-manifest",
        type=Path,
        help="custom AndroidManifest.xml (default: next to Cargo.toml, or generated)",
    )
    parser.add_argument("--hob-assets", type=Path, help=argparse.SUPPRESS)
    parser.add_argument("--hob-min-sdk", type=int, help=argparse.SUPPRESS)
    parser.add_argument("--hob-deny-permission", type=permission_name, action="append", default=[], help=argparse.SUPPRESS)
    parser.add_argument("--hob-gradle", action="append", default=[], help=argparse.SUPPRESS)
    parser.add_argument(
        "--kotlin-src",
        type=Path,
        action="append",
        default=[],
        help="additional Kotlin source directory to compile alongside dev.hobel.* (repeatable; <crate>/android/src is also included automatically)",
    )
    parser.add_argument(
        "--abi",
        choices=[*ABIS, "all"],
        help="all builds both 64-bit ABIs; default: connected device ABI, or arm64-v8a",
    )
    parser.add_argument(
        "--release",
        action="store_true",
        help="build and strip an optimized release binary",
    )
    parser.add_argument(
        "--unoptimized-dev",
        action="store_true",
        help="keep opt-level=0 for dev builds instead of optimizing dependencies for mobile speed",
    )
    parser.add_argument("--app-id", help="application ID (e.g. com.example.my_app)")
    parser.add_argument("--name", help="launcher display name")
    parser.add_argument(
        "--version-code", type=version_code, help="integer Android update version"
    )
    parser.add_argument("--version-name", help="human-readable app version")
    parser.add_argument(
        "--icon", type=Path, help="PNG launcher icon (generates ldpi through xxxhdpi)"
    )
    parser.add_argument(
        "--scheme",
        type=scheme_name,
        help="custom deep-link URI scheme for HobelActivity",
    )
    parser.add_argument(
        "--app-shortcut",
        type=capabilities.shortcut,
        action="append",
        default=[],
        metavar="JSON",
        help='static launcher shortcut JSON: {"id":"new","label":"@string/new","icon":"@drawable/new","url":"myapp://home/new"} (repeatable; requires a matching VIEW scheme)',
    )
    parser.add_argument(
        "--home-widget",
        type=capabilities.widget,
        action="append",
        default=[],
        metavar="JSON",
        help='home widget JSON: {"id":"sessions","label":"@string/sessions","empty":"@string/open","url":"myapp://home/list"} (repeatable; requires a matching VIEW scheme)',
    )
    parser.add_argument(
        "--alarms", action="store_true", help="enable scheduled notification reminders"
    )
    parser.add_argument(
        "--exact-alarms",
        action="store_true",
        help="enable exact reminders (requires --alarms)",
    )
    parser.add_argument(
        "--alarm-clock",
        action="store_true",
        help="enable independent exact alarm clocks and Direct Boot ringing",
    )
    parser.add_argument(
        "--full-screen-alarms",
        action="store_true",
        help="request full-screen alarm presentation (requires --alarm-clock)",
    )
    parser.add_argument(
        "--share-target",
        nargs="?",
        const="text/plain",
        type=share_mime,
        action="append",
        default=[],
        metavar="MIME",
        help="make HobelActivity a share target (repeatable; no value or text/plain enables text/plain and image/*)",
    )
    parser.add_argument(
        "--background-jobs",
        action="store_true",
        help="declare the Android job service and its reboot and network permissions",
    )
    parser.add_argument(
        "--permission",
        type=permission_name,
        action="append",
        default=[],
        help="declare an Android permission (repeatable)",
    )
    parser.add_argument(
        "--location",
        action="store_true",
        help="declare coarse and fine foreground location permissions",
    )
    parser.add_argument(
        "--connectivity",
        action="store_true",
        help="declare the network-state permission for connectivity monitoring",
    )
    parser.add_argument(
        "--biometrics",
        action="store_true",
        help="declare the biometric authentication permission",
    )
    parser.add_argument(
        "--media-playback",
        action="store_true",
        help="declare foreground media playback permissions and dev.hobel.HobelMediaService in the manifest",
    )
    parser.add_argument(
        "--ks",
        type=Path,
        help="signing keystore (or HOBEL_ANDROID_KS; default: ~/.android/debug.keystore)",
    )
    parser.add_argument(
        "--ks-alias", help="signing key alias (or HOBEL_ANDROID_KS_ALIAS)"
    )
    parser.add_argument(
        "--ks-pass",
        help="keystore password (set HOBEL_ANDROID_KS_PASS instead to keep it out of shell history)",
    )
    parser.add_argument(
        "--key-pass", help="key password, if different (prefer HOBEL_ANDROID_KEY_PASS)"
    )
    parser.add_argument(
        "--aab",
        action="store_true",
        help="also build a signed App Bundle (bundletool or BUNDLETOOL_JAR)",
    )
    parser.add_argument(
        "--out",
        type=Path,
        help="output directory (default: Cargo target dir under android/)",
    )
    parser.add_argument(
        "-F",
        "--features",
        action="append",
        default=[],
        help="Cargo features (repeatable)",
    )
    parser.add_argument(
        "--no-default-features",
        action="store_true",
        help="disable the app's default Cargo features",
    )
    parser.add_argument(
        "--install", action="store_true", help="install the APK, keeping app data"
    )
    parser.add_argument(
        "--launch",
        action="store_true",
        help="start the launcher activity on the selected device",
    )
    parser.add_argument(
        "--logcat",
        action="store_true",
        help="stream the Hobel log after packaging (Ctrl+C to stop)",
    )
    add_serial(parser)
    return parser


def main(argv: Sequence[str], template: str) -> int:
    prog, mode, *rest = argv
    label = prog
    if prog == "hobel":
        label = {
            "run": "hobel run -d android",
            "build": "hobel build aab" if "--aab" in rest else "hobel build apk",
            "devices": "hobel devices",
            "logcat": "hobel logs",
            "doctor": "hobel doctor --android",
        }[mode]
    try:
        if mode == "doctor":
            return doctor(Toolchain(), Path(rest[0]) if rest else Path.cwd())
        if mode in ("devices", "logcat"):
            parser = argparse.ArgumentParser(
                prog=label,
                allow_abbrev=False,
                description="List Android devices"
                if mode == "devices"
                else "Stream device logs (default: Hobel tag)",
            )
            if mode == "logcat":
                add_serial(parser)
                parser.epilog = "Example: hobel logs -d emulator-5554 -- -d -s Hobel"
            options, sep, extra = rest, [], []
            if "--" in rest and mode == "logcat":
                index = rest.index("--")
                options, sep, extra = (
                    rest[:index],
                    rest[index : index + 1],
                    rest[index + 1 :],
                )
            args = parser.parse_args(options)
            toolchain = Toolchain()
            if mode == "devices":
                command([toolchain.adb_check().require(), "devices", "-l"])
            else:
                command(
                    [
                        *device(toolchain, args.serial),
                        "logcat",
                        *(extra if sep else ["-s", "Hobel"]),
                    ]
                )
            return 0
        parser = build_parser(label)
        args = parser.parse_args(rest)
        if args.crate and args.manifest_path:
            parser.error("pass either a crate path or --manifest-path, not both")
        if args.icon and (
            args.icon.suffix.lower() != ".png" or not args.icon.is_file()
        ):
            parser.error(f"--icon needs an existing PNG file: {args.icon}")
        if mode == "run":
            args.install = args.launch = True
        build(args, Toolchain(), template)
        return 0
    except KeyboardInterrupt:
        return 130
    except (AndroidError, ET.ParseError, OSError, RuntimeError, ValueError) as err:
        print(f"{label}: {err}", file=sys.stderr)
        return 1


def script_main() -> int:
    template = (
        Path(__file__).with_name("android-manifest.xml").read_text(encoding="utf-8")
    )
    return main(["android-app", "build", *sys.argv[1:]], template)


if __name__ == "__main__":
    raise SystemExit(script_main())
