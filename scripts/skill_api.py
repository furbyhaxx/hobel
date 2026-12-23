#!/usr/bin/env python3
"""Writes the compact API index bundled with the `hobel` skill from the Rust sources.

    python3 scripts/skill_api.py            # write .agents/skills/hobel/references/api-index.md
    python3 scripts/skill_api.py --check    # exit 1 when it is stale (run by check_skills.py)
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / ".agents/skills/hobel/references/api-index.md"

KIT: list[tuple[str, list[str]]] = [
    ("Look", ["Brand", "Corners", "Kit"]),
    ("Screens", ["Adaptive", "WidthClass", "Scaffold", "NavigationBar", "NavDestination", "Screen", "Section", "ListGroup",
                 "ListTile", "StatTile", "ListDetail", "EmptyState"]),
    ("Controls", ["Button", "ButtonVariant", "ControlSize", "IconButton", "IconButtonVariant", "Switch", "Checkbox", "SegmentedControl", "Slider", "Chip", "ChipVariant", "Select",
                  "TextInput", "TextArea", "Field", "NumberField", "RadioGroup", "RadioItem", "DateField", "DateFieldState",
                  "TimeField", "TimeFieldState", "ProgressButton"]),
    ("Over the screen", ["Modal", "Dialog", "BottomSheet", "Menu", "MenuItem", "Popover", "Tooltip", "ToastQueue", "ToastNotice", "NoticeIntent"]),
    ("Data and status", ["Badge", "BadgeVariant", "Avatar", "Progress", "ProgressCircle", "Spinner", "Skeleton", "LineChart",
                         "BarChart", "Table", "TableColumn", "Accordion", "Divider"]),
    ("Touch gestures", ["SwipeActionRow", "PullToRefresh", "SheetDetent"]),
]
CORE: list[tuple[str, list[str]]] = [
    ("Core", ["AppSpec", "App", "AppHandle", "Tx", "Cx", "TextEdit", "Prefs", "Color", "TextStyle", "GridTrack", "TestApp"]),
    ("Pictures and sound", ["ImageCache", "Image", "SurfaceFit", "Player", "PlayerState", "MediaSource", "MediaRequest",
                            "MediaControls", "MediaMetadata", "MediaAction", "MediaPlaybackStatus"]),
]
KIT_FIELDS = {"Palette": "k.c", "Type": "k.ty", "Radius": "k.radius", "StateColors": "k.c.success/warning/danger/info"}
SKIP = re.compile(r"_tx_any$|_with$|^build_with|^from_env$|part_style|legacy|deprecated")
DEF = re.compile(r"^pub (?:struct|enum) (\w+)", re.M)


def sources(*crates: str) -> list[tuple[Path, str]]:
    out = []
    for crate in crates:
        for p in sorted((ROOT / "crates" / crate / "src").rglob("*.rs")):
            if "tests" not in p.name and "/tests/" not in p.as_posix():
                out.append((p, p.read_text(encoding="utf-8")))
    return out


def block(text: str, start: int) -> str:
    i = text.index("{", start)
    depth = 0
    for j in range(i, len(text)):
        if text[j] == "{":
            depth += 1
        elif text[j] == "}":
            depth -= 1
            if depth == 0:
                return text[i + 1 : j]
    return text[i + 1 :]


def doc_above(text: str, at: int) -> str:
    lines: list[str] = []
    for line in reversed(text[:at].rstrip("\n").split("\n")):
        s = line.strip()
        if s.startswith("///"):
            lines.append(s[3:].strip())
        elif s.startswith("#[") or s.startswith(")]"):
            continue
        else:
            break
    para = []
    for s in reversed(lines):
        if not s:
            break
        para.append(s)
    doc = re.sub(r"\[(`[^`]+`)\](?:\([^)]*\))?", r"\1", " ".join(para))
    m = re.match(r"(.+?[.:])(?:\s|$)", doc)
    return (m.group(1) if m else doc).strip().replace("crate::", "")


def split_args(args: str) -> list[str]:
    out, depth, cur = [], 0, ""
    for ch in args:
        if ch in "(<[":
            depth += 1
        elif ch in ")>]" and not cur.endswith("-"):
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    return [a.strip() for a in [*out, cur] if a.strip()]


def short(ty: str) -> str:
    ty = re.sub(r"\s+", " ", ty).replace("crate::", "").replace("hobel::", "")
    ty = re.sub(r"impl Into<String>|impl AsRef<str>|&'static str", "str", ty)
    ty = re.sub(r"impl Into<([^<>]+(?:<[^<>]*>)?)>", r"\1", ty)
    ty = re.sub(r"impl IntoIterator<Item = (\w+)>", r"[\1]", ty)
    ty = re.sub(r"impl (?:Fn|FnMut|FnOnce)(\([^)]*\)(?: -> [\w<>]+)?)(?: \+ [\w' +]+)?", r"fn\1", ty)
    ty = ty.replace("'static ", "").replace("std::time::", "")
    return re.sub(r"^fn\(&mut S\)$", "|s|", re.sub(r"^fn\(&mut S, &mut Tx\)$", "|s, tx|", ty))


FN = re.compile(r"((?:^[ \t]*(?:///|#\[)[^\n]*\n)*)^    pub (?:const )?fn (\w+)(?:<([^{};]*?)>)?\(", re.M)


def methods(name: str, files: list[tuple[Path, str]]) -> list[tuple[str, str, bool]]:
    found: dict[str, tuple[str, str, bool]] = {}
    head = re.compile(r"^impl(?:<[^{]*?>)? " + name + r"(?:<[^{]*?>)?\s*(?:where[^{]*)?\{", re.M)
    for _, text in files:
        for m in head.finditer(text):
            body = block(text, m.start())
            for f in FN.finditer(body):
                attrs, fn = f.group(1), f.group(2)
                if "deprecated" in attrs or "doc(hidden)" in attrs or SKIP.search(fn) or fn in found:
                    continue
                depth, j = 1, f.end()
                while depth and j < len(body):
                    depth += {"(": 1, ")": -1}.get(body[j], 0)
                    j += 1
                args = split_args(re.sub(r"//[^\n]*", "", body[f.end() : j - 1]))
                bounds = dict(re.findall(r"(\w+): IntoIterator<Item = (\([^)]*\)|\w+)>", f.group(3) or ""))
                has_self = bool(args) and re.fullmatch(r"(?:mut )?&?(?:mut )?self", args[0]) is not None
                shown = []
                for a in args[1:] if has_self else args:
                    n, _, t = a.partition(":")
                    t = short(t.strip())
                    if t in bounds:
                        t = f"[{bounds[t]}]"
                    shown.append(t if t.startswith("|") else f"{n.strip().removeprefix('mut ')}: {t}")
                ret = re.match(r"\s*->\s*([^{]+?)\s*(?:where[^{]*)?\{", body[j:])
                r = short(ret.group(1)) if ret else ""
                r = f" -> {r}" if r and r not in ("Self", name, f"{name}<S>") else ""
                found[fn] = (fn, f"({', '.join(shown)}){r}", has_self)
    return list(found.values())


def type_entry(name: str, files: list[tuple[Path, str]], limit: re.Pattern[str] | None = None) -> str:
    where = next(((t, m) for _, t in files for m in DEF.finditer(t) if m.group(1) == name), None)
    if where is None:
        raise SystemExit(f"skill_api.py: no public type `{name}`; fix the lists at the top of the script")
    text, m = where
    doc = doc_above(text, m.start())
    line = f"- **`{name}`**" + (f": {doc}" if doc else "")
    if name == "AppSpec":
        public = re.findall(r"^    pub (\w+):", block(text, m.start()), re.M)
        line += " Fields: `" + "` `".join(public) + "`."
    if text[m.start() :].startswith("pub enum"):
        body = re.sub(r"//[^\n]*|#\[[^\]]*\]", "", block(text, m.start()))
        names = [re.match(r"\w+", v) for v in split_args(body.replace("{", "(").replace("}", ")"))]
        line += " `" + " | ".join(n.group(0) for n in names if n) + "`"
    ms = [x for x in methods(name, files) if limit is None or limit.search(x[0])]
    news = [f"{name}::{n}{sig}" for n, sig, slf in ms if not slf]
    rest = [f".{n}{sig}" for n, sig, slf in ms if slf]
    if news:
        line += "\n  `" + "`, `".join(news) + "`"
    if rest:
        line += "\n  `" + "` `".join(rest) + "`"
    return line


def fields(name: str, files: list[tuple[Path, str]]) -> str:
    text, m = next((t, m) for _, t in files for m in DEF.finditer(t) if m.group(1) == name)
    names = re.findall(r"^    pub (\w+):", block(text, m.start()), re.M)
    if name == "Palette":
        names = names[: names.index("surface_base")]
    return f"- `{KIT_FIELDS[name]}.*`: `" + "` `".join(names) + "`"


EL_GROUPS: list[tuple[str, str]] = [
    ("Size", r"^(w|h|size|w_full|h_full|w_frac|min_w|min_h|max_w|max_w_frac|max_h|grow|shrink|aspect_ratio)$"),
    ("Space", r"^(padding|px|py|pt|pb|pl|pr|m|mt|mb|ml|mr|mx|my|gap|row_gap|col_gap)$"),
    ("Flex and grid", r"^(center|center_x|center_y|items_\w+|justify_\w+|flex_wrap|grid_columns|grid_cell|child|children|self_\w+)$"),
    ("Position", r"^(absolute|pin|above|below|z|z_index)$"),
    ("Paint", r"^(fill|gradient|radius|corners|continuous_corners|border|border_sides|box_shadow|opacity|layer_opacity|clip|clip_rounded|backdrop_blur|scroll_edge_fade)$"),
    ("Text", r"^(font|color|truncate|wrap|align|max_lines|selectable|tabular\w*)$"),
    ("Input", r"^(on_press|on_press_tx|on_double_press|on_long_press\w*|on_context_menu\w*|on_hover\w*|hover|hover_fill|press|press_fill|cursor|focusable|focus_ring|disabled|on_escape|on_swipe\w*|hit_outset|window_drag|help|on_visible)$"),
    ("Scroll and rows", r"^(scroll|scroll_x|virtual_rows|virtual_cols|virtual_grid|virtual_items|virtual_sections|stick_bottom)$"),
    ("Motion", r"^(motion|transition|transition_motion|animate_layout|matched|press_motion|scale|offset|rotate)$"),
    ("Identity and accessibility", r"^(key|role|label|description|checked|expanded|selected|a11y_hidden|live_region|modal)$"),
    ("Media", r"^(pixels|pixels_fit|image\w*|shape|canvas)$"),
]


def el_entry(files: list[tuple[Path, str]]) -> list[str]:
    ms = {n: sig for n, sig, slf in methods("El", files) if slf}
    out = []
    for title, pat in EL_GROUPS:
        hits = [f".{n}{ms[n]}" for n in ms if re.search(pat, n)]
        out.append(f"- {title}: `" + "` `".join(hits) + "`")
    return out


LIMITS = {
    "Kit": r"^(panel|icon_badge|icon_badge_in|interactive|focus_ring|alpha|elevate|scroll_bar|neutral|for_cx|from_palette)$",
    "App": r"^(new|on_ready|on_back|app_id|handle|run|on_quit|on_open_url\w*|on_lifecycle\w*|titlebar|commands)$",
    "AppHandle": r"^(update|update_if|wake|set_color_scheme|watch_dev_reload)$",
    "Tx": r"^(instant|animate|focus|focused|announce|copy|clipboard_text|open_url|wake_after|wake_at|clock|live_only|scroll_to\w*|quit|close|haptic\w*|set_color_scheme|share\w*|open_file\w*|save_file\w*)$",
    "Cx": r"^(window_size|safe_area|keyboard_inset|touch_controls|system_dark|system_text_scale|is_reduced_motion|layout_size|push_overlay|extend_overlays|system_languages|now|clock)$",
    "TextEdit": r"^(new|single_line|multi_line|set_text|text|clear|select_all|placeholder|is_empty)$",
    "Color": r"^(alpha|mix|from_oklab|luminance)$",
    "TextStyle": r"^(new|lh|tracking|mono|weight|italic|tabular\w*)$",
    "TestApp": r"^(new|phone|tablet|dark|click|tap_key|tap_text|type_text|press_key|press_back|settle|advance|state|state_mut|query|find_text|find_key|a11y_issues|pump_and_settle)$",
}


def limit(name: str) -> re.Pattern[str] | None:
    return re.compile(LIMITS[name]) if name in LIMITS else None


def render() -> str:
    kit = sources("hobel-kit")
    core = sources("hobel", "hobel-core", "hobel-edit", "hobel-text", "hobel-image", "hobel-media")
    icons = (ROOT / "crates/hobel-icons/src/lib.rs").read_text(encoding="utf-8")
    groups: dict[str, list[str]] = {}
    for m in re.finditer(r"^pub use (\w+)::([A-Z0-9_]+);", icons, re.M):
        groups.setdefault(m.group(1), []).append(m.group(2))
    out = [
        "# API index",
        "",
        "Generated by `scripts/skill_api.py` from this Hobel revision: look names up here instead of searching the framework's source. `|s|` is a closure over your state (`|s: &mut State| ..`), `|s, tx|` also takes `&mut Tx`, `str` is anything that converts to a `String`. Builders end in `.build(&k)` unless shown otherwise; many controls have an `on_*_tx` twin.",
        "",
        "## Tokens on `Kit` (`use hobel_kit::Kit`)",
        "",
        *(fields(n, kit) for n in KIT_FIELDS),
        "- Text styles to reach for: `k.ty.display()` `k.ty.title()` `k.ty.heading()` `k.ty.body` `k.ty.body_medium` `k.ty.ui` `k.ty.small` `k.ty.caption()` `k.ty.mono`",
        "",
    ]
    for title, names in KIT:
        out += [f"## {title} (`hobel_kit`)", "", *(type_entry(n, kit, limit(n)) for n in names), ""]
    out += [
        "## `El` (`hobel`)",
        "",
        "Constructors: `el()` `row()` `col()` `text(str)` `icon(&ICON, size)` `spacer()` `hairline(color)`.",
        "",
        *el_entry(core),
        "",
    ]
    for title, names in CORE:
        out += [f"## {title} (`hobel`)", ""]
        out += [type_entry(n, core, limit(n)) for n in names]
        out.append("")
    out += ["## App directories (`use hobel::dirs::AppDirs`)", "", type_entry("AppDirs", core), ""]
    out += ["## Icons (`hobel_icons`)", ""]
    out += [f"- {g}: `" + "` `".join(sorted(names)) + "`" for g, names in sorted(groups.items())]
    return "\n".join(out).rstrip() + "\n"


def main() -> int:
    text = render()
    if "--check" in sys.argv[1:]:
        if not OUT.is_file() or OUT.read_text(encoding="utf-8") != text:
            print(f"{OUT.relative_to(ROOT)} is stale: run `python3 scripts/skill_api.py`", file=sys.stderr)
            return 1
        return 0
    OUT.write_text(text, encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)} ({len(text)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
