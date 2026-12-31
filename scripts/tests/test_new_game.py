#!/usr/bin/env python3
"""Behavioral tests for `python3 scripts/dev.py new-game`."""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
DEV = ROOT / "scripts" / "dev.py"
ENGINE_REV = "9ea92c068795f4e924b4cb9dd50cbb9ff13d3ef5"
ENGINE_URL = "https://github.com/gotoo77/gotoo-pixel-engine.git"


class NewGameGeneratorTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="gpe-new-game-test-", dir="/tmp"))

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_generator(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            [sys.executable, str(DEV), "new-game", *args],
            cwd=self.tmp,
            text=True,
            capture_output=True,
            check=False,
        )

    def files(self, root: Path) -> dict[str, str]:
        result = {}
        for path in sorted(root.rglob("*")):
            if path.is_file():
                result[path.relative_to(root).as_posix()] = path.read_text(encoding="utf-8")
        return result

    def test_generates_standalone_project_with_relative_engine_path(self) -> None:
        target = self.tmp / "demo-a"
        result = self.run_generator(
            str(target), "--name", "Mover Demo", "--id", "demo-mover",
            "--starter", "mover", "--no-lockfile",
        )
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        expected_files = {
            ".github/workflows/gpe-compliance.yml",
            ".gitignore",
            "Cargo.toml",
            "README.md",
            "examples/web.rs",
            "gpe-game.json",
            "scripts/build_web.py",
            "scripts/gate.py",
            "scripts/serve_web.py",
            "src/game.rs",
            "src/lib.rs",
            "src/main.rs",
            "tests/contract.rs",
            "web/index.html",
        }
        self.assertEqual(set(self.files(target)), expected_files)
        cargo = (target / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn('name = "demo-mover"', cargo)
        self.assertIn('features = ["outline-fonts"]', cargo)
        self.assertNotIn(f'path = "{ROOT.resolve()}"', cargo)
        manifest = json.loads((target / "gpe-game.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest["contract"], "gpe-game-shell")
        self.assertEqual(manifest["contract_version"], 0)
        self.assertEqual(manifest["profile"], "standard")
        self.assertEqual(manifest["game_id"], "demo-mover")
        self.assertEqual(manifest["engine"]["dependency"], "path")
        relative = Path(manifest["engine"]["path"])
        self.assertFalse(relative.is_absolute())
        self.assertEqual((target / relative).resolve(), ROOT.resolve())
        readme = (target / "README.md").read_text(encoding="utf-8")
        self.assertIn("python3 scripts/gate.py", readme)
        self.assertIn("cargo run", readme)
        self.assertTrue(os.access(target / "scripts" / "gate.py", os.X_OK))

    def test_starters_produce_distinct_games_and_actions(self) -> None:
        mover = self.tmp / "mover"
        counter = self.tmp / "counter"
        self.assertEqual(
            self.run_generator(str(mover), "--name", "Mover", "--id", "demo-mover", "--starter", "mover", "--no-lockfile").returncode,
            0,
        )
        self.assertEqual(
            self.run_generator(str(counter), "--name", "Counter", "--id", "demo-counter", "--starter", "counter", "--no-lockfile").returncode,
            0,
        )
        mover_game = (mover / "src" / "game.rs").read_text(encoding="utf-8")
        counter_game = (counter / "src" / "game.rs").read_text(encoding="utf-8")
        self.assertIn("STAMP", mover_game)
        self.assertIn("RESET", counter_game)
        self.assertNotEqual(mover_game, counter_game)
        mover_manifest = json.loads((mover / "gpe-game.json").read_text(encoding="utf-8"))
        counter_manifest = json.loads((counter / "gpe-game.json").read_text(encoding="utf-8"))
        self.assertEqual(mover_manifest["starter"], "mover")
        self.assertEqual(counter_manifest["starter"], "counter")
        self.assertEqual(
            mover_manifest["business_tests"],
            ["starter_mover_responds_to_semantic_actions"],
        )
        self.assertEqual(
            counter_manifest["business_tests"],
            ["starter_counter_responds_to_semantic_actions"],
        )
        self.assertNotEqual(mover_manifest["game_id"], counter_manifest["game_id"])

    def test_generation_is_deterministic(self) -> None:
        first = self.tmp / "first"
        second = self.tmp / "second"
        for target in (first, second):
            result = self.run_generator(
                str(target), "--name", "Deterministic Demo", "--id", "deterministic-demo",
                "--starter", "counter", "--no-lockfile",
            )
            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        self.assertEqual(self.files(first), self.files(second))

    def test_refuses_to_overwrite_existing_directory(self) -> None:
        target = self.tmp / "existing"
        target.mkdir()
        sentinel = target / "KEEP.txt"
        sentinel.write_text("untouched", encoding="utf-8")
        result = self.run_generator(str(target), "--name", "Existing", "--no-lockfile")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("refusing to overwrite", result.stderr)
        self.assertEqual(sentinel.read_text(encoding="utf-8"), "untouched")
        self.assertEqual(sorted(p.name for p in target.iterdir()), ["KEEP.txt"])

    def test_refuses_to_generate_inside_existing_git_repository(self) -> None:
        target = ROOT / "tmp-generated-must-not-exist"
        self.assertFalse(target.exists())
        result = self.run_generator(str(target), "--name", "Inside Repo", "--no-lockfile")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Git repository", result.stderr)
        self.assertFalse(target.exists())

    def test_rejects_invalid_names_and_ids_without_creating_target(self) -> None:
        cases = [
            (["--name", "Bad/Name"], "demo-bad"),
            (["--name", "Bad ID", "--id", "BadID"], "bad-id"),
            (["--name", "Bad ID", "--id", "1leading"], "leading"),
            (["--name", "Bad ID", "--id", "a"], "short"),
            (["--name", " "], "empty-name"),
        ]
        for index, (extra, name) in enumerate(cases):
            target = self.tmp / f"invalid-{index}-{name}"
            result = self.run_generator(str(target), *extra, "--no-lockfile")
            self.assertNotEqual(result.returncode, 0, f"case {extra} unexpectedly succeeded")
            self.assertFalse(target.exists(), f"case {extra} created {target}")

    def test_git_pin_mode_requires_full_sha_and_renders_reproducible_dependency(self) -> None:
        bad = self.run_generator(
            str(self.tmp / "bad-pin"),
            "--name", "Bad Pin",
            "--engine-git", ENGINE_URL,
            "--engine-rev", "9ea92c0",
            "--no-lockfile",
        )
        self.assertNotEqual(bad.returncode, 0)
        self.assertIn("40-character", bad.stderr)
        self.assertFalse((self.tmp / "bad-pin").exists())

        missing_rev = self.run_generator(
            str(self.tmp / "missing-rev"),
            "--name", "Missing Rev",
            "--engine-git", ENGINE_URL,
            "--no-lockfile",
        )
        self.assertNotEqual(missing_rev.returncode, 0)
        self.assertIn("--engine-rev", missing_rev.stderr)

        both = self.run_generator(
            str(self.tmp / "both"),
            "--name", "Both Sources",
            "--engine-path", str(ROOT),
            "--engine-git", ENGINE_URL,
            "--engine-rev", ENGINE_REV,
            "--no-lockfile",
        )
        self.assertNotEqual(both.returncode, 0)
        self.assertIn("either --engine-path", both.stderr)

        target = self.tmp / "git-pin"
        result = self.run_generator(
            str(target),
            "--name", "Git Pin Demo",
            "--id", "git-pin-demo",
            "--engine-git", ENGINE_URL,
            "--engine-rev", ENGINE_REV,
            "--no-lockfile",
        )
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        cargo = (target / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn(f'git = "{ENGINE_URL}"', cargo)
        self.assertIn(f'rev = "{ENGINE_REV}"', cargo)
        self.assertNotIn("path =", cargo.split("[dependencies]")[1].split("[features]")[0])
        manifest = json.loads((target / "gpe-game.json").read_text(encoding="utf-8"))
        self.assertEqual(
            manifest["engine"],
            {
                "dependency": "git",
                "features": ["outline-fonts"],
                "rev": ENGINE_REV,
                "url": ENGINE_URL,
            },
        )

    def test_cli_help_documents_new_game(self) -> None:
        result = subprocess.run(
            [sys.executable, str(DEV), "--help"],
            cwd=self.tmp,
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0)
        self.assertIn("new-game", result.stdout)


if __name__ == "__main__":
    unittest.main()
