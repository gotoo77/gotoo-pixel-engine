#!/usr/bin/env python3
"""GPE game-shell compliance gate (contract v0).

The gate reads the project's declared contract manifest, executes the real
behavioral contract tests and the full Cargo test suite, and checks that every
declared contract test actually ran and passed. A manifest alone is never a
PASS.

Usage:
    python3 scripts/gate.py          # native contract + full test suite
    python3 scripts/gate.py --web    # also build the Web/WASM package
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXPECTED_CONTRACT = "gpe-game-shell"
EXPECTED_CONTRACT_VERSION = 0
VALID_PROFILES = {"standard", "specialized"}
GAME_ID_PATTERN = re.compile(r"^[a-z][a-z0-9]*(?:[-_][a-z0-9]+)*$")
PASSED_TEST_PATTERN = re.compile(r"^test ([A-Za-z0-9_:]+) \.\.\. ok$")
FAILED_TEST_PATTERN = re.compile(r"^test ([A-Za-z0-9_:]+) \.\.\. FAILED$")


class GateFailure(RuntimeError):
    pass


def fail(message: str) -> None:
    raise GateFailure(message)


def load_manifest() -> dict:
    path = ROOT / "gpe-game.json"
    if not path.is_file():
        fail("missing gpe-game.json (GPE game-shell contract manifest)")
    try:
        manifest = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        fail(f"invalid gpe-game.json: {error}")
    if not isinstance(manifest, dict):
        fail("gpe-game.json must contain a JSON object")
    if manifest.get("contract") != EXPECTED_CONTRACT:
        fail(
            f"unsupported contract {manifest.get('contract')!r}; "
            f"expected {EXPECTED_CONTRACT!r}"
        )
    if manifest.get("contract_version") != EXPECTED_CONTRACT_VERSION:
        fail(
            f"unsupported contract_version {manifest.get('contract_version')!r}; "
            f"this gate implements v{EXPECTED_CONTRACT_VERSION}"
        )
    profile = manifest.get("profile")
    if profile not in VALID_PROFILES:
        fail(
            f"unknown profile {profile!r}; expected one of {sorted(VALID_PROFILES)}"
        )
    if profile == "specialized":
        justification = manifest.get("profile_justification")
        if not isinstance(justification, str) or not justification.strip():
            fail(
                "specialized profile requires a non-empty profile_justification; "
                "the standard contract is never silently waived"
            )
    game_id = manifest.get("game_id")
    if not isinstance(game_id, str) or not GAME_ID_PATTERN.match(game_id):
        fail(f"invalid game_id {game_id!r}")
    required = manifest.get("required_tests")
    if (
        not isinstance(required, list)
        or not required
        or not all(isinstance(name, str) and name.strip() for name in required)
    ):
        fail("manifest.required_tests must be a non-empty list of test names")
    business = manifest.get("business_tests", [])
    if not isinstance(business, list) or not all(
        isinstance(name, str) and name.strip() for name in business
    ):
        fail("manifest.business_tests must be a list of test names")
    return manifest


def run_command(command: list[str], *, capture: bool = False) -> subprocess.CompletedProcess:
    print("==> " + " ".join(command), flush=True)
    if capture:
        result = subprocess.run(
            command,
            cwd=ROOT,
            check=False,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
        )
        if result.stdout:
            print(result.stdout, end="" if result.stdout.endswith("\n") else "\n", flush=True)
        return result
    return subprocess.run(command, cwd=ROOT, check=False)


def run_test_suite(manifest: dict) -> None:
    lockfile = ROOT / "Cargo.lock"
    if not lockfile.is_file():
        fail(
            "missing Cargo.lock; run 'cargo generate-lockfile' "
            "(or regenerate the project with lockfile enabled)"
        )
    result = run_command(["cargo", "test", "--locked"], capture=True)
    if result.returncode != 0:
        fail(f"cargo test failed with exit code {result.returncode}")
    passed = set()
    failed = set()
    for line in result.stdout.splitlines():
        stripped = line.strip()
        match = PASSED_TEST_PATTERN.match(stripped)
        if match:
            passed.add(match.group(1))
        match = FAILED_TEST_PATTERN.match(stripped)
        if match:
            failed.add(match.group(1))
    if failed:
        fail(f"tests reported as FAILED: {', '.join(sorted(failed))}")
    required = list(manifest["required_tests"]) + list(manifest.get("business_tests", []))
    missing = [name for name in required if name not in passed]
    if missing:
        fail(
            "declared contract tests did not run and pass: " + ", ".join(missing)
        )
    print(
        f"==> TESTS: {len(passed)} passed; {len(required)} declared contract/business tests verified",
        flush=True,
    )


def run_web_build() -> None:
    result = run_command([sys.executable, str(ROOT / "scripts" / "build_web.py")])
    if result.returncode != 0:
        fail(f"Web/WASM build failed with exit code {result.returncode}")
    pkg = ROOT / "web" / "pkg"
    wasm_files = list(pkg.glob("*.wasm")) if pkg.is_dir() else []
    js_files = list(pkg.glob("*.js")) if pkg.is_dir() else []
    if not wasm_files or not js_files:
        fail("Web/WASM build produced no wasm-bindgen package in web/pkg")
    print("==> WEB/WASM BUILD: ok", flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--web",
        action="store_true",
        help="also build the Web/WASM package after native checks",
    )
    args = parser.parse_args()
    try:
        manifest = load_manifest()
        run_test_suite(manifest)
        if args.web:
            run_web_build()
    except GateFailure as error:
        print("GPE GAME SHELL CONTRACT v0: FAIL", flush=True)
        print(f"reason: {error}", file=sys.stderr, flush=True)
        return 1
    print(
        f"GPE GAME SHELL CONTRACT v0 ({manifest['profile']}): PASS",
        flush=True,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
