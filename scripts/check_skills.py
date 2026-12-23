#!/usr/bin/env python3
"""Validate .agents/skills/hobel* against the Agent Skills spec and live Hobel sources.

Usage: check_skills.py [repo-root]
Exit 0 when clean, 1 with one line per problem on stderr.
Stdlib only; Python 3.11+.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

SKILL_NAME_RE = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
ALLOWED_FRONTMATTER = {"name", "description", "license", "compatibility", "metadata"}
VENDOR_FRONTMATTER = {
    "allowed-tools",
    "disallowed-tools",
    "hooks",
    "paths",
    "globs",
    "context",
    "model",
    "effort",
    "agent",
    "background",
    "user-invocable",
    "disable-model-invocation",
    "alwaysApply",
    "when_to_use",
    "icon",
    "color",
    "hide",
    "enabled",
}
ALLOWED_SUBDIRS = {"references", "scripts", "assets", "evals"}
HUB_LINE_CAP = 500
SATELLITE_LINE_CAP = 300
DESCRIPTION_MAX = 1024
COMPATIBILITY_MAX = 500

TRIGGER_PHRASE_RE = re.compile(
    r"\b(use (whenever|when|on top of|for)|trigger|when (the user|building|designing|editing|styling))\b",
    re.IGNORECASE,
)
MD_LINK_RE = re.compile(r"\[[^\]]*\]\(([^)]+)\)")
HOBEL_CMD_RE = re.compile(r"\bhobel\s+([a-z][a-z0-9-]*)\b")
FENCE_START_RE = re.compile(r"^```([^\s`]*)\s*$")
TOP_KEY_RE = re.compile(r"^([A-Za-z0-9_-]+):(?:\s+(.*))?$")
REPO_PATH_RE = re.compile(
    r"`((?:crates|examples|scripts|themes|vendor)/[A-Za-z0-9_.\-/]+(?<!/)|(?:ANDROID|IOS|WEB|ARCHITECTURE|PLAN|README)\.md)`"
)
# Build hygiene regex dynamically so this script never triggers the repo hygiene scan itself.
HYGIENE_RE = re.compile(
    "|".join(
        [
            "/" + "Users" + "/",
            "/" + "private" + "/" + "var" + "/",
            r"\." + "ts" + r"\." + "net",
            "ses" + r"_[A-Za-z0-9]{20}",
            r"curl\s+[^|\n]+\|\s*(?:ba)?sh\b",
            r"\bchmod\s+777\b",
        ]
    )
)


def unquote(value: str) -> str:
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in ('"', "'"):
        return value[1:-1]
    return value


def parse_frontmatter(text: str) -> tuple[dict[str, str], dict[str, str], str] | None:
    """Return (top_fields, metadata_map, body) or None if frontmatter is malformed."""
    lines = text.splitlines()
    if len(lines) < 3 or lines[0].strip() != "---":
        return None
    try:
        end = lines.index("---", 1)
    except ValueError:
        return None
    fields: dict[str, str] = {}
    metadata: dict[str, str] = {}
    in_metadata = False
    for raw in lines[1:end]:
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if in_metadata and (raw.startswith("  ") or raw.startswith("\t")):
            m = TOP_KEY_RE.match(stripped)
            if m:
                metadata[m.group(1)] = unquote(m.group(2) or "")
            continue
        m = TOP_KEY_RE.match(raw)
        if not m:
            return None
        key, val = m.group(1), m.group(2) or ""
        fields[key] = unquote(val)
        in_metadata = key == "metadata"
    body = "\n".join(lines[end + 1 :])
    return fields, metadata, body


def extract_fenced_blocks(text: str) -> list[tuple[str, str, int]]:
    """Return list of (lang, content, start_line_1based) for fenced code blocks."""
    blocks: list[tuple[str, str, int]] = []
    in_fence = False
    lang = ""
    start_line = 0
    buf: list[str] = []
    for idx, line in enumerate(text.splitlines(), start=1):
        if not in_fence:
            m = FENCE_START_RE.match(line.strip())
            if m:
                in_fence = True
                lang = m.group(1)
                start_line = idx + 1
                buf = []
        else:
            if line.strip() == "```":
                blocks.append((lang, "\n".join(buf), start_line))
                in_fence = False
            else:
                buf.append(line)
    return blocks


def parse_root_patches(root: Path) -> set[str]:
    cargo_toml = root / "Cargo.toml"
    if not cargo_toml.is_file():
        return set()
    data = tomllib.loads(cargo_toml.read_text(encoding="utf-8"))
    return set(data.get("patch", {}).get("crates-io", {}).keys())


def parse_cli_subcommands(root: Path) -> set[str]:
    args_mod = root / "crates/hobel-cli/src/args/mod.rs"
    if not args_mod.is_file():
        return set()
    text = args_mod.read_text(encoding="utf-8")
    # Locate `match first {` inside pub fn parse(...)
    idx = text.find("match first {")
    if idx < 0:
        return set()
    end = text.find("other =>", idx)
    chunk = text[idx : end if end > idx else len(text)]
    cmds: set[str] = set()
    for m in re.finditer(r'"([a-z][a-z0-9-]*)"', chunk):
        cmds.add(m.group(1))
    return cmds


def parse_hobel_toml_keys(root: Path) -> dict[str, set[str]]:
    """Extract allowed keys per section from crates/hobel-cli/src/config/parse.rs and android.rs."""
    result: dict[str, set[str]] = {}
    for rel in (
        "crates/hobel-cli/src/config/parse.rs",
        "crates/hobel-cli/src/config/android.rs",
    ):
        path = root / rel
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        for m in re.finditer(
            r"check_allowed_keys\(\s*[^,]+,\s*&\[([^\]]+)\],\s*([^,]+),",
            text,
            re.DOTALL,
        ):
            keys = set(re.findall(r'"([a-z0-9_]+)"', m.group(1)))
            sec_raw = m.group(2).strip().strip('"')
            if sec_raw.startswith("[") and sec_raw.endswith("]"):
                sec = sec_raw[1:-1]
            elif sec_raw == "top-level":
                sec = ""
            elif "shortcuts" in text[max(0, m.start() - 200) : m.start()]:
                sec = "build.android.shortcuts"
            elif "widgets" in text[max(0, m.start() - 200) : m.start()]:
                sec = "build.android.widgets"
            elif "flavors" in text[max(0, m.start() - 200) : m.start()]:
                sec = "flavors.*"
            else:
                continue
            result.setdefault(sec, set()).update(keys)
    return result


def check_hygiene(rel: Path, text: str, problems: list[str]) -> None:
    for line_no, line in enumerate(text.splitlines(), start=1):
        scrubbed = line.replace("host.example.ts.net", "")
        if HYGIENE_RE.search(scrubbed):
            problems.append(
                f"{rel}:{line_no}: disallowed path/host/secret/shell pattern"
            )


def check_relative_links(
    skill_dir: Path,
    md_path: Path,
    rel: Path,
    body: str,
    is_ref: bool,
    problems: list[str],
) -> set[Path]:
    linked: set[Path] = set()
    for match in MD_LINK_RE.finditer(body):
        target = match.group(1).strip()
        if not target or target.startswith(("http://", "https://", "mailto:", "#")):
            continue
        target_no_frag = target.split("#", 1)[0]
        if not target_no_frag:
            continue
        if target_no_frag.startswith("/"):
            problems.append(f"{rel}: absolute link `{target}` is not portable")
            continue
        resolved = (md_path.parent / target_no_frag).resolve()
        try:
            resolved.relative_to(skill_dir.resolve())
        except ValueError:
            problems.append(
                f"{rel}: link `{target}` escapes skill directory `{skill_dir.name}`"
            )
            continue
        if not resolved.exists():
            problems.append(f"{rel}: broken relative link `{target}`")
            continue
        if is_ref and resolved.parent == (skill_dir / "references").resolve():
            problems.append(
                f"{rel}: reference chains are disallowed (`{target}`); link from SKILL.md only"
            )
        linked.add(resolved)
    return linked


def check_repo_paths(root: Path, rel: Path, text: str, problems: list[str]) -> None:
    # Strip fenced code blocks so illustrative app paths (e.g. examples inside snippets) aren't false positives.
    lines = text.splitlines()
    in_fence = False
    for line_no, line in enumerate(lines, start=1):
        if line.strip().startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        for m in REPO_PATH_RE.finditer(line):
            candidate = m.group(1).rstrip(".,;:")
            if "*" in candidate or "<" in candidate or "{" in candidate:
                continue
            if not (root / candidate).exists():
                problems.append(
                    f"{rel}:{line_no}: referenced repo path `{candidate}` does not exist"
                )


def check_hobel_cli_commands(
    rel: Path,
    text: str,
    valid_cmds: set[str],
    cited_cmds: set[str],
    problems: list[str],
) -> None:
    if not valid_cmds:
        return
    # Skip prose like "hobel app" or "hobel skill" only when not in code/backticks or command lines.
    ignore_prose = {
        "app",
        "apps",
        "core",
        "crate",
        "crates",
        "dev",
        "docs",
        "fluent",
        "fx",
        "git",
        "guide",
        "hub",
        "kit",
        "light",
        "media",
        "mobile",
        "motion",
        "notify",
        "performance",
        "repo",
        "repository",
        "rev",
        "revision",
        "runtime",
        "skill",
        "skills",
        "stack",
        "target",
        "text",
        "ui",
        "views",
        "web",
        "workspace",
        "on",
        "is",
        "runs",
        "ships",
        "uses",
        "does",
        "gives",
        "hands",
        "keeps",
        "marks",
        "maintains",
        "already",
        "dependency",
        "feature",
        "framework",
        "graphics",
        "layout",
        "architecture",
        "conventions",
        "state",
        "setup",
        "verification",
        "desktop",
        "android",
        "ios",
        "wear",
        "and",
        "or",
        "for",
        "in",
        "to",
        "with",
        "from",
        "without",
        "alone",
        "only",
        "itself",
        "rounded",
        "element",
        "elements",
        "rounded-rect",
        "checkout",
        "cli",
        "paint",
        "window",
        "windows",
        "audit",  # real subcommand, checked below
    }
    # Check inside fenced shell blocks and backticked inline code spans.
    code_segments: list[tuple[int, str]] = []
    lines = text.splitlines()
    in_fence = False
    fence_lang = ""
    for line_no, line in enumerate(lines, start=1):
        stripped = line.strip()
        if not in_fence:
            m = FENCE_START_RE.match(stripped)
            if m:
                in_fence = True
                fence_lang = m.group(1)
                continue
            for inline in re.findall(r"`([^`]+)`", line):
                code_segments.append((line_no, inline))
        else:
            if stripped == "```":
                in_fence = False
                fence_lang = ""
                continue
            if fence_lang in ("", "sh", "bash", "shell", "zsh"):
                code_segments.append((line_no, line))

    for line_no, seg in code_segments:
        # Ignore comments after `#` in shell lines and ignore `hobel::...` / `hobel-cli` / `hobel_kit`.
        cmd_part = seg.split("#", 1)[0]
        for m in HOBEL_CMD_RE.finditer(cmd_part):
            start = m.start()
            if start > 0 and cmd_part[start - 1] in ("-", "_", ":", "/", "."):
                continue
            sub = m.group(1)
            if sub in ("hobel", "cargo"):
                continue
            if sub in valid_cmds:
                cited_cmds.add(sub)
            elif sub not in ignore_prose:
                problems.append(
                    f"{rel}:{line_no}: unknown CLI subcommand `hobel {sub}`"
                )


def check_patches_block(root: Path, setup_ref: Path, problems: list[str]) -> None:
    expected = parse_root_patches(root)
    if not expected or not setup_ref.is_file():
        return
    text = setup_ref.read_text(encoding="utf-8")
    rel = setup_ref.relative_to(root)
    found: set[str] = set()
    for lang, block, line_no in extract_fenced_blocks(text):
        if lang != "toml" or "[patch.crates-io]" not in block:
            continue
        try:
            parsed = tomllib.loads(block)
        except tomllib.TOMLDecodeError as exc:
            problems.append(
                f"{rel}:{line_no}: invalid TOML in [patch.crates-io] block: {exc}"
            )
            return
        found.update(parsed.get("patch", {}).get("crates-io", {}).keys())
    missing = sorted(expected - found)
    extra = sorted(found - expected)
    if missing:
        problems.append(
            f"{rel}: [patch.crates-io] block is missing root patches: {', '.join(missing)}"
        )
    if extra:
        problems.append(
            f"{rel}: [patch.crates-io] block lists unknown patches: {', '.join(extra)}"
        )


def check_hobel_toml_block(root: Path, setup_ref: Path, problems: list[str]) -> None:
    schema = parse_hobel_toml_keys(root)
    if not schema or not setup_ref.is_file():
        return
    text = setup_ref.read_text(encoding="utf-8")
    rel = setup_ref.relative_to(root)
    parsed_any = False
    for lang, block, line_no in extract_fenced_blocks(text):
        if lang != "toml" or "[app]" not in block or "[app.capabilities]" not in block:
            continue
        parsed_any = True
        try:
            doc = tomllib.loads(block)
        except tomllib.TOMLDecodeError as exc:
            problems.append(f"{rel}:{line_no}: invalid Hobel.toml example: {exc}")
            return
        check_toml_table(doc, "", schema, rel, line_no, problems)
        # Ensure every real [app.capabilities] key is documented in the example.
        doc_caps = set(doc.get("app", {}).get("capabilities", {}).keys())
        real_caps = schema.get("app.capabilities", set())
        missing_caps = sorted(real_caps - doc_caps)
        if missing_caps:
            problems.append(
                f"{rel}:{line_no}: [app.capabilities] example is missing keys: {', '.join(missing_caps)}"
            )
    if not parsed_any:
        problems.append(f"{rel}: missing full Hobel.toml TOML example block")


def check_toml_table(
    table: dict,
    prefix: str,
    schema: dict[str, set[str]],
    rel: Path,
    line_no: int,
    problems: list[str],
) -> None:
    if prefix in schema:
        allowed = schema[prefix]
        for key in table:
            if key not in allowed:
                sec = f"[{prefix}]" if prefix else "top-level"
                problems.append(
                    f"{rel}:{line_no}: unknown Hobel.toml key `{key}` in {sec}"
                )
    for key, val in table.items():
        child = f"{prefix}.{key}" if prefix else key
        if isinstance(val, dict):
            if prefix == "flavors":
                check_toml_table(val, "flavors.*", schema, rel, line_no, problems)
            elif child != "flavors.*.define" and not prefix.endswith(".define"):
                check_toml_table(val, child, schema, rel, line_no, problems)
        elif isinstance(val, list) and val and all(isinstance(x, dict) for x in val):
            for entry in val:
                check_toml_table(entry, child, schema, rel, line_no, problems)


def check_repo(root: Path) -> list[str]:
    problems: list[str] = []
    skills_root = root / ".agents/skills"
    if not skills_root.is_dir():
        return [f"{skills_root.relative_to(root)}: missing canonical skills directory"]

    # Check .claude/skills symlink parity.
    claude_link = root / ".claude/skills"
    if not claude_link.is_symlink():
        problems.append(
            ".claude/skills: must be a relative symlink to ../.agents/skills"
        )
    else:
        target = os.readlink(claude_link).replace(os.sep, "/")
        if target != "../.agents/skills":
            problems.append(
                f".claude/skills: symlink target is `{target}`, expected `../.agents/skills`"
            )

    skill_dirs = sorted(p for p in skills_root.iterdir() if p.is_dir())
    if not skill_dirs:
        problems.append(".agents/skills: no skills found")
        return problems

    valid_cmds = parse_cli_subcommands(root)
    cited_cmds: set[str] = set()
    discovered_names: set[str] = set()
    hub_body = ""
    hub_rel = Path(".agents/skills/hobel/SKILL.md")

    for skill_dir in skill_dirs:
        skill_md = skill_dir / "SKILL.md"
        rel = skill_md.relative_to(root)
        if not skill_md.is_file():
            problems.append(f"{skill_dir.relative_to(root)}: missing SKILL.md")
            continue

        # Check allowed subdirectories.
        for child in sorted(skill_dir.iterdir()):
            if child.is_dir() and child.name not in ALLOWED_SUBDIRS:
                problems.append(
                    f"{child.relative_to(root)}: unexpected skill subdirectory `{child.name}` "
                    f"(allowed: {', '.join(sorted(ALLOWED_SUBDIRS))})"
                )

        text = skill_md.read_text(encoding="utf-8")
        line_count = len(text.splitlines())
        is_hub = skill_dir.name == "hobel"
        cap = HUB_LINE_CAP if is_hub else SATELLITE_LINE_CAP
        if line_count > cap:
            problems.append(f"{rel}: {line_count} lines exceeds cap of {cap}")

        parsed = parse_frontmatter(text)
        if parsed is None:
            problems.append(f"{rel}: missing or malformed YAML frontmatter")
            continue
        fields, metadata, body = parsed

        unknown_keys = set(fields.keys()) - ALLOWED_FRONTMATTER
        for k in sorted(unknown_keys):
            if k in VENDOR_FRONTMATTER:
                problems.append(
                    f"{rel}: non-portable vendor frontmatter key `{k}` is disallowed in canonical skills"
                )
            else:
                problems.append(f"{rel}: unrecognized frontmatter key `{k}`")

        name = fields.get("name", "")
        if not name or len(name) > 64 or not SKILL_NAME_RE.match(name):
            problems.append(
                f"{rel}: invalid `name` `{name}` (must match ^[a-z0-9]+(-[a-z0-9]+)*$, 1..64 chars)"
            )
        elif name != skill_dir.name:
            problems.append(
                f"{rel}: frontmatter `name` (`{name}`) must match directory `{skill_dir.name}`"
            )
        else:
            discovered_names.add(name)

        desc = fields.get("description", "")
        if not desc:
            problems.append(f"{rel}: missing required `description`")
        elif len(desc) > DESCRIPTION_MAX:
            problems.append(
                f"{rel}: `description` length {len(desc)} exceeds {DESCRIPTION_MAX} chars"
            )
        elif not TRIGGER_PHRASE_RE.search(desc):
            problems.append(
                f"{rel}: `description` must state explicit trigger conditions ('Use when...' / 'Use whenever...')"
            )

        compat = fields.get("compatibility", "")
        if len(compat) > COMPATIBILITY_MAX:
            problems.append(
                f"{rel}: `compatibility` length {len(compat)} exceeds {COMPATIBILITY_MAX} chars"
            )

        if not metadata.get("verified"):
            problems.append(f"{rel}: metadata.verified date is required")

        check_hygiene(rel, text, problems)
        check_repo_paths(root, rel, text, problems)
        check_hobel_cli_commands(rel, text, valid_cmds, cited_cmds, problems)
        linked_refs = check_relative_links(
            skill_dir, skill_md, rel, body, is_ref=False, problems=problems
        )

        # Check all reference files are linked from SKILL.md and themselves clean.
        refs_dir = skill_dir / "references"
        if refs_dir.is_dir():
            for ref_file in sorted(refs_dir.rglob("*.md")):
                ref_rel = ref_file.relative_to(root)
                if ref_file.parent != refs_dir:
                    problems.append(
                        f"{ref_rel}: references must be flat (one level under references/)"
                    )
                if ref_file.resolve() not in linked_refs:
                    problems.append(
                        f"{ref_rel}: orphan reference file not linked from {rel}"
                    )
                ref_text = ref_file.read_text(encoding="utf-8")
                check_hygiene(ref_rel, ref_text, problems)
                check_repo_paths(root, ref_rel, ref_text, problems)
                check_hobel_cli_commands(
                    ref_rel, ref_text, valid_cmds, cited_cmds, problems
                )
                check_relative_links(
                    skill_dir,
                    ref_file,
                    ref_rel,
                    ref_text,
                    is_ref=True,
                    problems=problems,
                )

        if is_hub:
            hub_body = text
            hub_rel = rel

    # Hub <-> satellite cross-link verification.
    if "hobel" not in discovered_names:
        problems.append(".agents/skills/hobel: primary hub skill `hobel` is missing")
    else:
        satellites = sorted(n for n in discovered_names if n.startswith("hobel-"))
        for sat in satellites:
            if sat not in hub_body:
                problems.append(
                    f"{hub_rel}: satellite skill `{sat}` is not routed from hobel/SKILL.md"
                )
        for mentioned in sorted(set(re.findall(r"\bhobel-[a-z0-9-]+\b", hub_body))):
            if mentioned in (
                "hobel-cli",
                "hobel-kit",
                "hobel-core",
                "hobel-motion",
                "hobel-taffy",
                "hobel-gpu",
                "hobel-image",
                "hobel-text",
                "hobel-edit",
                "hobel-spell",
                "hobel-media",
                "hobel-staging",
                "hobel-highlights",
                "hobel-mermaid",
                "hobel-i18n",
                "hobel-notify",
                "hobel-fx",
                "hobel-light",
                "hobel-ref",
                "hobel-mac",
                "hobel-perf",
                "hobel-knobs",
                "hobel-register",
                "hobel-script",
                "hobel-theme-opencode",
                "hobel-skill-check",
                "hobel-review",
            ):
                continue
            if mentioned not in discovered_names:
                problems.append(
                    f"{hub_rel}: mentions unknown satellite skill `{mentioned}`"
                )

    # Cross-check live repo truth against hub setup reference.
    setup_ref = skills_root / "hobel/references/setup-and-cli.md"
    check_patches_block(root, setup_ref, problems)
    check_hobel_toml_block(root, setup_ref, problems)

    # Ensure every primary hobel-cli subcommand is documented somewhere in the skill family.
    missing_cmds = sorted(valid_cmds - cited_cmds)
    if missing_cmds:
        problems.append(
            f".agents/skills/hobel/references/setup-and-cli.md: undocumented hobel CLI subcommands: {', '.join(missing_cmds)}"
        )

    return problems


def main(argv: list[str]) -> int:
    root = Path(argv[1]).resolve() if len(argv) > 1 else Path.cwd().resolve()
    problems = check_repo(root)
    index = subprocess.run(
        [sys.executable, str(root / "scripts/skill_api.py"), "--check"],
        capture_output=True,
        text=True,
        check=False,
    )
    if index.returncode:
        problems.append((index.stdout + index.stderr).strip())
    for problem in problems:
        print(problem, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
