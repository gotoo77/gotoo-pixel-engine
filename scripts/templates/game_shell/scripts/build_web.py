#!/usr/bin/env python3
"""Build the Web/WASM package (web/pkg) for this GPE game."""
from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def load_manifest() -> dict:
    return json.loads((ROOT / "gpe-game.json").read_text(encoding="utf-8"))


def run(command: list[str]) -> None:
    print("==> " + " ".join(command), flush=True)
    result = subprocess.run(command, cwd=ROOT, check=False)
    if result.returncode != 0:
        raise SystemExit(result.returncode)


def build(release: bool) -> Path:
    manifest = load_manifest()
    game_id = manifest["game_id"]
    crate_name = game_id.replace("-", "_")
    example = f"{crate_name}_web"
    lockfile = ROOT / "Cargo.lock"
    if not lockfile.is_file():
        print(
            "error: missing Cargo.lock; run 'cargo generate-lockfile' first",
            file=sys.stderr,
        )
        raise SystemExit(1)

    command = ["cargo", "build", "--locked"]
    if release:
        command.append("--release")
    command.extend(
        [
            "--target",
            "wasm32-unknown-unknown",
            "--example",
            example,
            "--features",
            "web",
        ]
    )
    run(command)

    profile = "release" if release else "debug"
    wasm = (
        ROOT
        / "target"
        / "wasm32-unknown-unknown"
        / profile
        / "examples"
        / f"{example}.wasm"
    )
    if not wasm.is_file():
        print(f"error: expected WASM artifact missing: {wasm}", file=sys.stderr)
        raise SystemExit(1)

    out_dir = ROOT / "web" / "pkg"
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    run(
        [
            "wasm-bindgen",
            "--target",
            "web",
            "--out-dir",
            str(out_dir),
            str(wasm),
        ]
    )
    print(f"Web package ready: {out_dir}", flush=True)
    return out_dir


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true")
    args = parser.parse_args()
    build(args.release)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
