#!/usr/bin/env python3
from __future__ import annotations

import argparse
import base64
from functools import partial
import http.server
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
from typing import Iterable

ROOT = Path(__file__).resolve().parents[1]
SHELL_TEMPLATE_ROOT = ROOT / "scripts" / "templates" / "game_shell"
GAME_ID_PATTERN = re.compile(r"^[a-z][a-z0-9]*(?:[-_][a-z0-9]+)*$")
GAME_NAME_PATTERN = re.compile(r"^[A-Za-z0-9][A-Za-z0-9 _.\-]{0,47}$")
ENGINE_REV_PATTERN = re.compile(r"^[0-9a-f]{40}$")
STARTERS = {
    "mover": "starter_mover_responds_to_semantic_actions",
    "counter": "starter_counter_responds_to_semantic_actions",
}
PAGES_STATIC_FILES = [
    "index.html",
    "smart_boy_hero.html",
    "smart_boy_hero_iso.html",
    "favicon.svg",
    "audio-unlock.js",
    "fullscreen.js",
    "diagnostics.js",
    "diagnostics-core.js",
    "diagnostics-report.js",
    "startup-trace.js",
    "startup-watchdog.js",
    "wasm-load-experiment.js",
]


class CommandFailed(RuntimeError):
    def __init__(self, returncode: int):
        super().__init__(f"command failed with exit code {returncode}")
        self.returncode = returncode


def display_command(command: Iterable[object]) -> str:
    return " ".join(str(part) for part in command)


def run(command: list[str]) -> None:
    print(f"==> {display_command(command)}", flush=True)
    result = subprocess.run(command, cwd=ROOT, check=False)
    if result.returncode != 0:
        raise CommandFailed(result.returncode)


def cargo_build_web(example: str, *, release: bool) -> Path:
    command = ["cargo", "build"]
    if release:
        command.append("--release")
    command.extend(["--target", "wasm32-unknown-unknown", "--example", example])
    run(command)
    profile = "release" if release else "debug"
    return ROOT / "target" / "wasm32-unknown-unknown" / profile / "examples" / f"{example}.wasm"


def wasm_bindgen(wasm: Path, out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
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


def check_rust_format() -> None:
    run(["cargo", "fmt", "--check"])


def command_fmt_check(_: argparse.Namespace) -> None:
    check_rust_format()
    print("==> OK")


def command_check(args: argparse.Namespace) -> None:
    run([sys.executable, str(ROOT / "scripts" / "check_separation.py")])
    check_rust_format()
    run(["cargo", "test", "--lib", "--bins", "--examples", "--tests"])
    run(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"])
    if args.print_lock_base64:
        lock = (ROOT / "Cargo.lock").read_bytes()
        print("==> CARGO_LOCK_BASE64_BEGIN")
        print(base64.b64encode(lock).decode("ascii"))
        print("==> CARGO_LOCK_BASE64_END")
    run(["git", "diff", "--check"])
    print("==> OK")


def command_check_web(_: argparse.Namespace) -> None:
    cargo_build_web("web_demo", release=False)
    print("==> OK")


def command_check_web_unit(_: argparse.Namespace) -> None:
    run(["npm", "test"])
    print("==> OK")


def command_check_web_browser(_: argparse.Namespace) -> None:
    generated = ROOT / "tests" / "browser" / "generated"
    if generated.exists():
        shutil.rmtree(generated)
    for example in ["web_demo", "gpe_ui_text_input_probe"]:
        wasm = cargo_build_web(example, release=False)
        wasm_bindgen(wasm, generated)
    run(["npm", "run", "test:browser"])
    print("==> OK")


def verify_pages_shell(dist: Path) -> None:
    required = [dist / name for name in PAGES_STATIC_FILES]
    missing = [path.name for path in required if not path.is_file()]
    if missing:
        raise RuntimeError(f"Pages shell missing required files: {', '.join(missing)}")

    diagnostics = (dist / "diagnostics.js").read_text(encoding="utf-8")
    if 'from "./diagnostics-core.js"' not in diagnostics:
        raise RuntimeError("Pages diagnostics.js does not import diagnostics-core.js")
    if 'from "./diagnostics-report.js"' not in diagnostics:
        raise RuntimeError("Pages diagnostics.js does not import diagnostics-report.js")
    if 'from "./startup-watchdog.js"' not in diagnostics:
        raise RuntimeError("Pages diagnostics.js does not import startup-watchdog.js")

    index = (dist / "index.html").read_text(encoding="utf-8")
    if 'from "./startup-trace.js"' not in index:
        raise RuntimeError("Pages index.html does not import startup-trace.js")
    if 'from "./wasm-load-experiment.js"' not in index:
        raise RuntimeError("Pages index.html does not import wasm-load-experiment.js")


def prepare_pages() -> Path:
    dist = ROOT / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    pkg = dist / "pkg"
    pkg.mkdir(parents=True)
    for name in PAGES_STATIC_FILES:
        shutil.copy2(ROOT / "web" / name, dist / name)
    verify_pages_shell(dist)
    return pkg


def command_build_web(args: argparse.Namespace) -> None:
    if args.pages:
        prepare_pages()
        print(f"==> Pages shell ready: {ROOT / 'dist'}")
        return

    cargo_build_web("web_demo", release=args.release)
    print("==> OK")


def command_serve_web(args: argparse.Namespace) -> None:
    directory = str(ROOT / "web")
    handler = partial(http.server.SimpleHTTPRequestHandler, directory=directory)
    server = http.server.ThreadingHTTPServer((args.bind, args.port), handler)
    print(f"==> Serving {directory} on http://{args.bind}:{args.port}")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


def command_install_hooks(_: argparse.Namespace) -> None:
    run(["git", "config", "core.hooksPath", ".githooks"])
    print("==> Git hooks installed from .githooks")


def slugify_game_name(name: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
    if not slug or not slug[0].isalpha():
        slug = "game-" + slug if slug else "game"
    return slug


def ensure_not_in_git_repository(target: Path) -> None:
    for candidate in (target, *target.parents):
        if (candidate / ".git").exists():
            raise RuntimeError(
                f"refusing to generate inside an existing Git repository: {candidate}"
            )


def render_template(text: str, replacements: dict[str, str]) -> str:
    for key, value in replacements.items():
        text = text.replace("{{" + key + "}}", value)
    if "{{" in text:
        raise RuntimeError("unresolved template placeholder remains")
    return text


def command_new_game(args: argparse.Namespace) -> None:
    name = args.name.strip()
    if not GAME_NAME_PATTERN.match(name):
        raise RuntimeError(
            "invalid --name: use 1-48 characters from letters, digits, spaces, '.', '_' or '-'"
        )
    if name != args.name:
        raise RuntimeError("invalid --name: leading or trailing whitespace is not allowed")
    game_id = args.id.strip() if args.id is not None else slugify_game_name(name)
    if not GAME_ID_PATTERN.match(game_id) or not (2 <= len(game_id) <= 40):
        raise RuntimeError(
            "invalid --id: use 2-40 lowercase letters/digits separated by '-' or '_', starting with a letter"
        )
    crate_name = game_id.replace("-", "_")
    if args.starter not in STARTERS:
        raise RuntimeError(f"unknown starter: {args.starter}")

    target = Path(args.target).expanduser()
    if not target.is_absolute():
        target = Path.cwd() / target
    target = target.resolve()
    if target.exists():
        raise RuntimeError(f"target already exists (refusing to overwrite): {target}")
    try:
        ensure_not_in_git_repository(target)
    except RuntimeError as error:
        raise RuntimeError(str(error)) from error

    if args.engine_path and (args.engine_git or args.engine_rev):
        raise RuntimeError("use either --engine-path or --engine-git/--engine-rev, not both")
    if bool(args.engine_git) != bool(args.engine_rev):
        raise RuntimeError("--engine-git and --engine-rev must be provided together")

    if args.engine_git:
        url = args.engine_git.strip()
        if not url or any(character.isspace() for character in url):
            raise RuntimeError("--engine-git must be a non-empty URL without whitespace")
        rev = args.engine_rev.strip()
        if not ENGINE_REV_PATTERN.match(rev):
            raise RuntimeError("--engine-rev must be a full 40-character lowercase Git commit SHA")
        gpe_dependency = f'{{ git = "{url}", rev = "{rev}", features = ["outline-fonts"] }}'
        engine_manifest = {
            "dependency": "git",
            "url": url,
            "rev": rev,
            "features": ["outline-fonts"],
        }
        engine_source_note = f"Git `{url}` épinglé au commit `{rev}`"
        engine_selection_help = (
            f"```toml\ngotoo-pixel-engine = {{ git = \"{url}\", rev = \"{rev}\", "
            "features = [\"outline-fonts\"] }\n```\n\n"
            "Pour changer de révision : modifier `rev` par un SHA complet de 40 caractères "
            "dans `Cargo.toml`, puis `cargo update -p gotoo-pixel-engine` (ou régénérer le "
            "projet avec `new-game --engine-git <url> --engine-rev <sha>`). "
            "Ne jamais utiliser une version publiée fictive."
        )
    else:
        engine_root = Path(args.engine_path).expanduser().resolve() if args.engine_path else ROOT
        if not (engine_root / "Cargo.toml").is_file():
            raise RuntimeError(
                f"engine path does not contain a Cargo.toml: {engine_root}"
            )
        engine_cargo = (engine_root / "Cargo.toml").read_text(encoding="utf-8")
        if 'name = "gotoo-pixel-engine"' not in engine_cargo:
            raise RuntimeError(
                f"engine path is not gotoo-pixel-engine: {engine_root}"
            )
        relative = Path(os.path.relpath(engine_root, target)).as_posix()
        gpe_dependency = f'{{ path = "{relative}", features = ["outline-fonts"] }}'
        engine_manifest = {
            "dependency": "path",
            "path": relative,
            "features": ["outline-fonts"],
        }
        engine_source_note = f"`path = \"{relative}\"` (checkout local de développement)"
        engine_selection_help = (
            "Le fichier généré utilise par défaut un chemin relatif local de développement :\n\n"
            "```toml\n"
            f"gotoo-pixel-engine = {{ path = \"{relative}\", features = [\"outline-fonts\"] }}\n"
            "```\n\n"
            "Pour une dépendance reproductible par Git, régénérer avec :\n\n"
            "```bash\n"
            "python3 scripts/dev.py new-game <dossier> --name \"...\" "
            "--engine-git https://github.com/gotoo77/gotoo-pixel-engine.git "
            "--engine-rev <sha-complet-40-caracteres>\n"
            "```\n\n"
            "ou remplacer l'entrée `gotoo-pixel-engine` de `Cargo.toml` par "
            "`{ git = \"https://github.com/gotoo77/gotoo-pixel-engine.git\", "
            "rev = \"<sha>\", features = [\"outline-fonts\"] }`, puis régénérer `Cargo.lock`."
        )

    replacements = {
        "game_id": game_id,
        "crate_name": crate_name,
        "game_name": name,
        "starter": args.starter,
        "gpe_dependency": gpe_dependency,
        "engine_manifest_json": json.dumps(engine_manifest, sort_keys=True),
        "engine_source_note": engine_source_note,
        "engine_selection_help": engine_selection_help,
        "business_test_name": STARTERS[args.starter],
    }

    starter_tests = render_template(
        (SHELL_TEMPLATE_ROOT / "starters" / args.starter / "tests.rs.tmpl").read_text(
            encoding="utf-8"
        ),
        replacements,
    )
    replacements["starter_tests"] = starter_tests.rstrip("\n")

    files = {
        "Cargo.toml.tmpl": "Cargo.toml",
        "gpe-game.json.tmpl": "gpe-game.json",
        "README.md.tmpl": "README.md",
        ".gitignore": ".gitignore",
        "src/lib.rs.tmpl": "src/lib.rs",
        "src/main.rs.tmpl": "src/main.rs",
        "examples/web.rs.tmpl": "examples/web.rs",
        "web/index.html.tmpl": "web/index.html",
        "scripts/gate.py": "scripts/gate.py",
        "scripts/build_web.py": "scripts/build_web.py",
        "scripts/serve_web.py": "scripts/serve_web.py",
        ".github/workflows/gpe-compliance.yml": ".github/workflows/gpe-compliance.yml",
    }

    parent = target.parent
    parent.mkdir(parents=True, exist_ok=True)
    staging = Path(tempfile.mkdtemp(prefix=f".{target.name}.tmp-", dir=parent))
    try:
        for template_relative, output_relative in files.items():
            source = SHELL_TEMPLATE_ROOT / template_relative
            destination = staging / output_relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            content = render_template(source.read_text(encoding="utf-8"), replacements)
            destination.write_text(content, encoding="utf-8", newline="\n")
        starter_game = SHELL_TEMPLATE_ROOT / "starters" / args.starter / "game.rs.tmpl"
        game_destination = staging / "src" / "game.rs"
        game_destination.write_text(
            render_template(starter_game.read_text(encoding="utf-8"), replacements),
            encoding="utf-8",
            newline="\n",
        )
        contract = SHELL_TEMPLATE_ROOT / "tests" / "contract.rs.tmpl"
        contract_destination = staging / "tests" / "contract.rs"
        contract_destination.parent.mkdir(parents=True, exist_ok=True)
        contract_destination.write_text(
            render_template(contract.read_text(encoding="utf-8"), replacements),
            encoding="utf-8",
            newline="\n",
        )
        for script in ("gate.py", "build_web.py", "serve_web.py"):
            (staging / "scripts" / script).chmod(0o755)
        if target.exists():
            raise RuntimeError(f"target already exists (refusing to overwrite): {target}")
        staging.rename(target)
    except Exception:
        if staging.exists():
            shutil.rmtree(staging, ignore_errors=True)
        raise

    if not args.no_lockfile:
        command = ["cargo", "generate-lockfile"]
        print(f"==> {display_command(command)} (in {target})", flush=True)
        result = subprocess.run(command, cwd=target, check=False)
        if result.returncode != 0:
            shutil.rmtree(target, ignore_errors=True)
            raise CommandFailed(result.returncode)

    print(f"Created GPE game project '{name}' ({game_id}) at {target}")
    print(f"  Native:   cd {target} && cargo run")
    print(f"  Gate:     cd {target} && python3 scripts/gate.py")
    print(f"  Web gate: cd {target} && python3 scripts/gate.py --web")


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(description="Portable GPE development commands")
    sub = root.add_subparsers(dest="command", required=True)

    check = sub.add_parser("check", help="run native format/tests/clippy validation")
    check.add_argument("--print-lock-base64", action="store_true")
    check.set_defaults(handler=command_check)

    fmt_check = sub.add_parser("fmt-check", help="check Rust formatting")
    fmt_check.set_defaults(handler=command_fmt_check)

    check_web = sub.add_parser("check-web", help="compile GPE Web/WASM engine demos")
    check_web.set_defaults(handler=command_check_web)

    check_web_unit = sub.add_parser("check-web-unit", help="run Vitest Web shell unit tests")
    check_web_unit.set_defaults(handler=command_check_web_unit)

    check_web_browser = sub.add_parser(
        "check-web-browser",
        help="run the real wasm-bindgen + winit Chromium smoke test",
    )
    check_web_browser.set_defaults(handler=command_check_web_browser)

    build_web = sub.add_parser("build-web", help="build/package GPE Web/WASM surfaces")
    build_web.add_argument("--release", action="store_true")
    build_web.add_argument(
        "--pages",
        action="store_true",
        help="assemble the Pages shell; game artifacts come from Arcade/standalone repositories",
    )
    build_web.set_defaults(handler=command_build_web)

    serve = sub.add_parser("serve-web", help="serve the local web directory")
    serve.add_argument("--bind", default="0.0.0.0")
    serve.add_argument("--port", type=int, default=8000)
    serve.set_defaults(handler=command_serve_web)

    install_hooks = sub.add_parser("install-hooks", help="configure versioned Git hooks")
    install_hooks.set_defaults(handler=command_install_hooks)

    new_game = sub.add_parser(
        "new-game",
        help="generate a standalone GPE game project backed by the shared game shell",
    )
    new_game.add_argument(
        "target",
        help="new project directory (must not exist and must be outside any Git repository)",
    )
    new_game.add_argument("--name", required=True, help="display name of the game")
    new_game.add_argument(
        "--id",
        default=None,
        help="stable game id / Cargo package name (default: slug derived from --name)",
    )
    new_game.add_argument(
        "--starter",
        choices=sorted(STARTERS),
        default="mover",
        help="minimal playable gameplay starter (default: mover)",
    )
    new_game.add_argument(
        "--engine-path",
        default=None,
        help="local gotoo-pixel-engine checkout to depend on (default: this repository)",
    )
    new_game.add_argument(
        "--engine-git",
        default=None,
        help="Git URL for gotoo-pixel-engine (requires --engine-rev)",
    )
    new_game.add_argument(
        "--engine-rev",
        default=None,
        help="full 40-character Git commit SHA for gotoo-pixel-engine",
    )
    new_game.add_argument(
        "--no-lockfile",
        action="store_true",
        help="skip 'cargo generate-lockfile' in the generated project",
    )
    new_game.set_defaults(handler=command_new_game)
    return root


def main() -> int:
    args = parser().parse_args()
    try:
        args.handler(args)
    except CommandFailed as error:
        return error.returncode
    except RuntimeError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
