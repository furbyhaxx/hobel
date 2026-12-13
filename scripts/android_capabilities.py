"""Android launcher and alarm manifest and resource packaging."""

from __future__ import annotations

import argparse
import json
import re
import shutil
import xml.etree.ElementTree as ET
from pathlib import Path
from urllib.parse import urlsplit

A = "{http://schemas.android.com/apk/res/android}"
ACTIVITY = "dev.hobel.HobelActivity"
SHORTCUT_ACTIVITY = "dev.hobel.HobelShortcutActivity"
ALARM = "dev.hobel.alarms."


class AndroidError(Exception):
    """A packaging or development-tool failure with a user-facing explanation."""


def entry(value: str, fields: dict[str, str], flag: str) -> dict[str, str]:
    def unique(pairs: list[tuple[str, object]]) -> dict[str, object]:
        result = {}
        for key, item in pairs:
            if key in result:
                raise ValueError(f"duplicate field {key}")
            result[key] = item
        return result

    try:
        obj = json.loads(value, object_pairs_hook=unique)
    except ValueError as err:
        raise argparse.ArgumentTypeError(f"{flag}: invalid JSON: {err}") from err
    if not isinstance(obj, dict):
        raise argparse.ArgumentTypeError(
            f"{flag}: expected exactly {', '.join(fields)}"
        )
    unknown = sorted(set(obj) - set(fields))
    if unknown:
        raise argparse.ArgumentTypeError(f"{flag}.{unknown[0]}: unknown field")
    missing = sorted(set(fields) - set(obj))
    if missing:
        raise argparse.ArgumentTypeError(f"{flag}.{missing[0]}: missing field")
    for key, pattern in fields.items():
        if not isinstance(obj[key], str) or not re.fullmatch(pattern, obj[key]):
            raise argparse.ArgumentTypeError(
                f"{flag}.{key}: invalid value {obj[key]!r}"
            )
    return obj


def shortcut(value: str) -> dict[str, str]:
    return entry(
        value,
        {
            "id": r"[a-z][a-z0-9_]{0,47}",
            "label": r"@string/[a-z][a-z0-9_]*",
            "icon": r"@(?:drawable|mipmap)/[a-z][a-z0-9_]*",
            "url": r"\S+",
        },
        "--app-shortcut",
    )


def widget(value: str) -> dict[str, str]:
    return entry(
        value,
        {
            "id": r"[a-z][a-z0-9_]{0,47}",
            "label": r"@string/[a-z][a-z0-9_]*",
            "empty": r"@string/[a-z][a-z0-9_]*",
            "url": r"\S+",
        },
        "--home-widget",
    )


def view_filters(activity: ET.Element) -> list[ET.Element]:
    return [
        f
        for f in activity.findall("intent-filter")
        if f.find(f"action[@{A}name='android.intent.action.VIEW']") is not None
        and f.find(f"category[@{A}name='android.intent.category.DEFAULT']") is not None
        and f.find(f"category[@{A}name='android.intent.category.BROWSABLE']")
        is not None
    ]


def has_scheme(activity: ET.Element, scheme: str) -> bool:
    return any(
        d.get(A + "scheme") == scheme
        for f in activity.findall("intent-filter")
        if f.find(f"action[@{A}name='android.intent.action.VIEW']") is not None
        for d in f.findall("data")
    )


def route_matches(activity: ET.Element, url: str) -> bool:
    try:
        parsed = urlsplit(url)
        if not parsed.scheme or not parsed.netloc or parsed.username or parsed.password:
            return False
        host, port = parsed.hostname, parsed.port
    except ValueError:
        return False
    for filt in view_filters(activity):
        data = filt.findall("data")
        if not any(d.get(A + "scheme") == parsed.scheme for d in data):
            continue
        hosts = [d.get(A + "host") for d in data if d.get(A + "host") is not None]
        if hosts and not any(
            host == h or (h.startswith("*") and host and host.endswith(h[1:]))
            for h in hosts
        ):
            continue
        ports = [d.get(A + "port") for d in data if d.get(A + "port") is not None]
        if ports and str(port) not in ports:
            continue
        paths = [
            (k, d.get(A + k))
            for d in data
            for k in (
                "path",
                "pathPrefix",
                "pathPattern",
                "pathAdvancedPattern",
                "pathSuffix",
            )
            if d.get(A + k) is not None
        ]
        if paths and not any(
            (k == "path" and parsed.path == v)
            or (k == "pathPrefix" and parsed.path.startswith(v))
            or (k == "pathSuffix" and parsed.path.endswith(v))
            for k, v in paths
        ):
            continue
        return True
    return False


def ensure_element(
    parent: ET.Element, tag: str, name: str, attrs: dict[str, str]
) -> ET.Element:
    found = parent.findall(f"{tag}[@{A}name='{name}']")
    if len(found) > 1:
        raise AndroidError(f"conflicting duplicate {tag} {name}")
    if found:
        result = found[0]
        for key, value in attrs.items():
            if result.get(A + key) != value:
                raise AndroidError(
                    f"incompatible {tag} {name}: android:{key} must be {value!r}"
                )
    else:
        result = ET.SubElement(
            parent, tag, {A + "name": name, **{A + k: v for k, v in attrs.items()}}
        )
    return result


def metadata(parent: ET.Element, name: str, kind: str, value: str) -> None:
    node = ensure_element(parent, "meta-data", name, {kind: value})
    other = "value" if kind == "resource" else "resource"
    if node.get(A + other) is not None:
        raise AndroidError(f"incompatible metadata {name}: android:{other} is set")


def require_host(app, classes: list[str], flag: str) -> None:
    sources = "\n".join(
        path.read_text(encoding="utf-8") for path in app.kotlin.rglob("*.kt")
    )
    for name in classes:
        if not re.search(r"\bclass\s+" + re.escape(name) + r"\b", sources):
            raise AndroidError(
                f"{flag} requires a newer Hobel Android host: missing {name} in {app.kotlin}"
            )


def apply(root: ET.Element, app, args: argparse.Namespace, app_id: str) -> None:
    shortcuts, widgets = args.app_shortcut, args.home_widget
    for flag, entries in (("--app-shortcut", shortcuts), ("--home-widget", widgets)):
        ids = set()
        for obj in entries:
            if obj["id"] in ids:
                raise AndroidError(f"{flag}.id: duplicate {obj['id']!r}")
            ids.add(obj["id"])
    if args.exact_alarms and not args.alarms:
        raise AndroidError("--exact-alarms requires --alarms")
    if args.full_screen_alarms and not args.alarm_clock:
        raise AndroidError("--full-screen-alarms requires --alarm-clock")
    application = root.find("application")
    assert application is not None
    activity = application.find(f"activity[@{A}name='{ACTIVITY}']")
    if args.alarm_clock and (
        activity is None or not route_matches(activity, "hobel-alarm://show/example")
    ):
        raise AndroidError(
            "--alarm-clock requires a launcher VIEW filter for hobel-alarm://show/"
        )
    if shortcuts or widgets:
        if activity is None or not any(
            filt.find(f"action[@{A}name='android.intent.action.MAIN']") is not None
            and filt.find(f"category[@{A}name='android.intent.category.LAUNCHER']")
            is not None
            for filt in activity.findall("intent-filter")
        ):
            raise AndroidError(
                f"launcher entries require a MAIN/LAUNCHER {ACTIVITY} activity"
            )
        for flag, entries in (
            ("--app-shortcut", shortcuts),
            ("--home-widget", widgets),
        ):
            for obj in entries:
                if not route_matches(activity, obj["url"]) or (
                    args.scheme and urlsplit(obj["url"]).scheme != args.scheme
                ):
                    raise AndroidError(
                        f"{flag}.url: {obj['url']!r} is not handled by the launcher's VIEW filters"
                    )
    if shortcuts:
        require_host(app, ["HobelShortcutActivity"], "--app-shortcut")
        metadata(activity, "android.app.shortcuts", "resource", "@xml/hobel_shortcuts")
        forward = ensure_element(
            application,
            "activity",
            SHORTCUT_ACTIVITY,
            {
                "exported": "false",
                "taskAffinity": "",
                "excludeFromRecents": "true",
                "theme": "@android:style/Theme.NoDisplay",
            },
        )
        for obj in shortcuts:
            metadata(forward, "hobel.static." + obj["id"], "value", obj["url"])
    if widgets:
        require_host(app, ["HobelWidgetProvider"], "--home-widget")
        for obj in widgets:
            name = "dev.hobel.HobelWidget_" + obj["id"]
            receiver = ensure_element(
                application,
                "receiver",
                name,
                {"exported": "false", "label": obj["label"]},
            )
            metadata(
                receiver,
                "android.appwidget.provider",
                "resource",
                "@xml/hobel_widget_" + obj["id"],
            )
            metadata(receiver, "dev.hobel.widget.empty", "resource", obj["empty"])
            metadata(receiver, "dev.hobel.widget.url", "value", obj["url"])
            add_actions(
                receiver,
                [
                    "android.appwidget.action.APPWIDGET_UPDATE",
                    "android.intent.action.LOCALE_CHANGED",
                ],
            )
    enabled = args.alarms or args.alarm_clock
    if enabled:
        require_host(
            app,
            ["HobelAlarmBootReceiver", "HobelAlarmReceiver"],
            "--alarms/--alarm-clock",
        )
        permissions = ["POST_NOTIFICATIONS", "RECEIVE_BOOT_COMPLETED", "WAKE_LOCK"]
        if args.exact_alarms or args.alarm_clock:
            permissions.append("SCHEDULE_EXACT_ALARM")
        if args.alarm_clock:
            require_host(
                app,
                [
                    "HobelAlarmControlReceiver",
                    "HobelAlarmService",
                    "HobelAlarmActivity",
                ],
                "--alarm-clock",
            )
            permissions += [
                "VIBRATE",
                "FOREGROUND_SERVICE",
                "FOREGROUND_SERVICE_SYSTEM_EXEMPTED",
            ]
        if args.full_screen_alarms:
            permissions.append("USE_FULL_SCREEN_INTENT")
        for permission in permissions:
            name = "android.permission." + permission
            declarations = root.findall(f"uses-permission[@{A}name='{name}']")
            if len(declarations) > 1 or any(
                node.get(A + "maxSdkVersion") is not None for node in declarations
            ):
                raise AndroidError(
                    f"incompatible uses-permission {name}: duplicate or maxSdkVersion"
                )
            if not declarations:
                root.insert(0, ET.Element("uses-permission", {A + "name": name}))
        for key in ("alarms", "exact_alarms", "alarm_clock", "full_screen_alarms"):
            if getattr(args, key):
                metadata(application, "dev.hobel." + key, "value", "true")
        attrs = {"exported": "false", "directBootAware": "true"}
        boot = ensure_element(
            application, "receiver", ALARM + "HobelAlarmBootReceiver", attrs
        )
        add_actions(
            boot,
            [
                "android.intent.action.LOCKED_BOOT_COMPLETED",
                "android.intent.action.BOOT_COMPLETED",
                "android.intent.action.MY_PACKAGE_REPLACED",
                "android.intent.action.TIME_SET",
                "android.intent.action.TIMEZONE_CHANGED",
                "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED",
            ],
        )
        ensure_element(application, "receiver", ALARM + "HobelAlarmReceiver", attrs)
        if args.alarm_clock:
            ensure_element(
                application, "receiver", ALARM + "HobelAlarmControlReceiver", attrs
            )
            ensure_element(
                application,
                "service",
                ALARM + "HobelAlarmService",
                attrs | {"foregroundServiceType": "systemExempted"},
            )
            ensure_element(
                application,
                "activity",
                ALARM + "HobelAlarmActivity",
                attrs | {"taskAffinity": "", "excludeFromRecents": "true"},
            )


def add_actions(component: ET.Element, actions: list[str]) -> None:
    existing = {
        node.get(A + "name")
        for filt in component.findall("intent-filter")
        for node in filt.findall("action")
    }
    missing = [action for action in actions if action not in existing]
    if missing:
        filt = ET.SubElement(component, "intent-filter")
        for action in missing:
            ET.SubElement(filt, "action", {A + "name": action})


def resource_keys(path: Path, directory: str) -> set[tuple[str, str, str]]:
    kind = directory.split("-", 1)[0]
    if kind == "values" and path.suffix == ".xml":
        root = ET.parse(path).getroot()
        return {
            (directory, child.get("type", child.tag), child.get("name"))
            for child in root
            if child.get("name") is not None
        }
    return {(directory, kind, path.name.split(".", 1)[0])}


def stage_resources(
    app, args: argparse.Namespace, stage: Path, app_id: str, app_res: Path
) -> tuple[Path | None, list[Path]]:
    generated = stage / "capability-res"
    kotlin = []
    prefixes = []
    if args.home_widget:
        prefixes.append("hobel_widget_")
    if args.alarms or args.alarm_clock:
        prefixes.append("hobel_alarm_")
    host_res = app.kotlin.parent / "res"
    app_keys = {
        key
        for path in app_res.glob("*/*")
        if path.is_file()
        for key in resource_keys(path, path.parent.name)
    }
    for prefix in prefixes:
        files = (
            sorted(p for p in host_res.rglob(prefix + "*") if p.is_file())
            if host_res.is_dir()
            else []
        )
        if not files:
            raise AndroidError(f"missing {prefix} resources in Hobel host {host_res}")
        for file in files:
            relative = file.relative_to(host_res)
            dest = generated / relative
            if (app_res / relative).exists() or app_keys.intersection(
                resource_keys(file, file.parent.name)
            ):
                raise AndroidError(f"resource conflict: {app_res / relative}")
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(file, dest)

    if args.home_widget:
        for layout in ("hobel_widget_empty.xml", "hobel_widget_preview.xml"):
            if not (generated / "layout" / layout).is_file():
                raise AndroidError(
                    f"missing widget layout {layout} in Hobel host {host_res}"
                )

    def write_xml(name: str, element: ET.Element) -> None:
        path = generated / "xml" / name
        if (
            any(key[1:] == ("xml", name.removesuffix(".xml")) for key in app_keys)
            or path.exists()
        ):
            raise AndroidError(f"resource conflict: xml/{name}")
        path.parent.mkdir(parents=True, exist_ok=True)
        ET.ElementTree(element).write(path, encoding="utf-8", xml_declaration=True)

    if args.app_shortcut:
        root = ET.Element("shortcuts")
        for obj in args.app_shortcut:
            action = "hobel.static." + obj["id"]
            item = ET.SubElement(
                root,
                "shortcut",
                {
                    A + "shortcutId": action,
                    A + "shortcutShortLabel": obj["label"],
                    A + "icon": obj["icon"],
                },
            )
            ET.SubElement(
                item,
                "intent",
                {
                    A + "action": action,
                    A + "targetPackage": app_id,
                    A + "targetClass": SHORTCUT_ACTIVITY,
                },
            )
        write_xml("hobel_shortcuts.xml", root)
    for obj in args.home_widget:
        ident = obj["id"]
        write_xml(
            "hobel_widget_" + ident + ".xml",
            ET.Element(
                "appwidget-provider",
                {
                    A + "initialLayout": "@layout/hobel_widget_empty",
                    A + "previewLayout": "@layout/hobel_widget_preview",
                    A + "minWidth": "120dp",
                    A + "minHeight": "96dp",
                    A + "resizeMode": "horizontal|vertical",
                    A + "widgetCategory": "home_screen",
                    A + "updatePeriodMillis": "0",
                },
            ),
        )
        path = stage / ("HobelWidget_" + ident + ".kt")
        path.write_text(
            "package dev.hobel\nclass HobelWidget_"
            + ident
            + " : HobelWidgetProvider()\n",
            encoding="utf-8",
        )
        kotlin.append(path)
    return (generated if generated.is_dir() else None), kotlin
