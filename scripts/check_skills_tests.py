#!/usr/bin/env python3
"""Unit tests for scripts/check_skills.py."""

from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_skills


def make_minimal_repo(tmp: Path) -> None:
    (tmp / "Cargo.toml").write_text(
        '[patch.crates-io]\nwinit = { path = "vendor/winit" }\n',
        encoding="utf-8",
    )
    (tmp / "crates/hobel-cli/src/args").mkdir(parents=True)
    (tmp / "crates/hobel-cli/src/args/mod.rs").write_text(
        'pub fn parse() { match first { "run" => (), "check" => (), other => () } }\n',
        encoding="utf-8",
    )
    (tmp / "crates/hobel-cli/src/config").mkdir(parents=True)
    (tmp / "crates/hobel-cli/src/config/parse.rs").write_text(
        "fn f() {\n"
        '  check_allowed_keys(doc, &["app"], "top-level", p)?;\n'
        '  check_allowed_keys(app, &["name", "capabilities"], "[app]", p)?;\n'
        '  check_allowed_keys(cap, &["location"], "[app.capabilities]", p)?;\n'
        "}\n",
        encoding="utf-8",
    )
    (tmp / ".agents/skills/hobel/references").mkdir(parents=True)
    (tmp / ".claude").mkdir(parents=True)
    os.symlink("../.agents/skills", tmp / ".claude/skills")
    (tmp / ".agents/skills/hobel/SKILL.md").write_text(
        "---\n"
        'name: "hobel"\n'
        'description: "Build Hobel apps. Use when writing a Hobel UI."\n'
        'license: "MIT"\n'
        "metadata:\n"
        '  verified: "2026-12-13"\n'
        "---\n\n"
        "# Hobel\n\n"
        "See [setup](./references/setup-and-cli.md).\n",
        encoding="utf-8",
    )
    (tmp / ".agents/skills/hobel/references/setup-and-cli.md").write_text(
        "# Setup\n\n"
        "Run `hobel run` and `hobel check`.\n\n"
        "```toml\n"
        "[patch.crates-io]\n"
        'winit = { git = "https://github.com/furbyhaxx/hobel", rev = "abc" }\n'
        "```\n\n"
        "```toml\n"
        "[app]\n"
        'name = "Demo"\n\n'
        "[app.capabilities]\n"
        "location = false\n"
        "```\n",
        encoding="utf-8",
    )


class CheckSkillsTests(unittest.TestCase):
    def test_valid_minimal_repo_passes(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_minimal_repo(root)
            self.assertEqual(check_skills.check_repo(root), [])

    def test_rejects_vendor_frontmatter_key(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_minimal_repo(root)
            p = root / ".agents/skills/hobel/SKILL.md"
            p.write_text(
                p.read_text(encoding="utf-8").replace(
                    'license: "MIT"\n', 'license: "MIT"\nhooks: "x"\n'
                ),
                encoding="utf-8",
            )
            problems = check_skills.check_repo(root)
            self.assertTrue(
                any(
                    "non-portable vendor frontmatter key `hooks`" in s for s in problems
                ),
                problems,
            )

    def test_rejects_name_directory_mismatch(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_minimal_repo(root)
            p = root / ".agents/skills/hobel/SKILL.md"
            p.write_text(
                p.read_text(encoding="utf-8").replace('name: "hobel"', 'name: "other"'),
                encoding="utf-8",
            )
            problems = check_skills.check_repo(root)
            self.assertTrue(
                any("must match directory" in s for s in problems), problems
            )

    def test_rejects_missing_patch_crate(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_minimal_repo(root)
            (root / "Cargo.toml").write_text(
                '[patch.crates-io]\nwinit = { path = "vendor/winit" }\nnaga = { path = "vendor/naga" }\n',
                encoding="utf-8",
            )
            problems = check_skills.check_repo(root)
            self.assertTrue(
                any("missing root patches: naga" in s for s in problems), problems
            )

    def test_rejects_unknown_and_missing_cli_subcommand(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_minimal_repo(root)
            setup = root / ".agents/skills/hobel/references/setup-and-cli.md"
            setup.write_text(
                setup.read_text(encoding="utf-8").replace(
                    "`hobel check`", "`hobel bogus`"
                ),
                encoding="utf-8",
            )
            problems = check_skills.check_repo(root)
            self.assertTrue(
                any("unknown CLI subcommand `hobel bogus`" in s for s in problems),
                problems,
            )
            self.assertTrue(
                any("undocumented hobel CLI subcommands: check" in s for s in problems),
                problems,
            )

    def test_rejects_unknown_and_missing_hobel_toml_capability(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_minimal_repo(root)
            setup = root / ".agents/skills/hobel/references/setup-and-cli.md"
            setup.write_text(
                setup.read_text(encoding="utf-8").replace(
                    "location = false", "fake_cap = true"
                ),
                encoding="utf-8",
            )
            problems = check_skills.check_repo(root)
            self.assertTrue(
                any("unknown Hobel.toml key `fake_cap`" in s for s in problems),
                problems,
            )
            self.assertTrue(
                any("missing keys: location" in s for s in problems), problems
            )

    def test_rejects_orphan_and_chained_references(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_minimal_repo(root)
            (root / ".agents/skills/hobel/references/orphan.md").write_text(
                "# Orphan\n", encoding="utf-8"
            )
            setup = root / ".agents/skills/hobel/references/setup-and-cli.md"
            setup.write_text(
                setup.read_text(encoding="utf-8") + "\nSee [orphan](./orphan.md).\n",
                encoding="utf-8",
            )
            problems = check_skills.check_repo(root)
            self.assertTrue(
                any("orphan reference file" in s for s in problems), problems
            )
            self.assertTrue(
                any("reference chains are disallowed" in s for s in problems), problems
            )

    def test_rejects_unrouted_satellite_skill(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_minimal_repo(root)
            sat = root / ".agents/skills/hobel-extra"
            sat.mkdir(parents=True)
            (sat / "SKILL.md").write_text(
                "---\n"
                'name: "hobel-extra"\n'
                'description: "Extra workflow. Use when doing extra Hobel work."\n'
                "metadata:\n"
                '  verified: "2026-12-13"\n'
                "---\n\n# Extra\n",
                encoding="utf-8",
            )
            problems = check_skills.check_repo(root)
            self.assertTrue(
                any(
                    "satellite skill `hobel-extra` is not routed" in s for s in problems
                ),
                problems,
            )


if __name__ == "__main__":
    unittest.main()
