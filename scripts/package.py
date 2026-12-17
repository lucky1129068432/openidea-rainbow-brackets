#!/usr/bin/env python3
"""Build and sign an OpenIDEA plugin package.

Requirements: Python 3.11+, `blake3`, `cryptography`
(install with `python -m pip install -r scripts/requirements.txt`).

The signing key is a base64-encoded 32-byte Ed25519 seed. It is looked up in
this order:
  1. `--key PATH`
  2. `OPENIDEA_KEY_FILE` environment variable
  3. `OPENIDEA_KEY_B64` environment variable (base64 seed, for CI secrets)
  4. `~/.openidea/lucky.key`

Never commit the signing key or put it in the repository.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import re
import tomllib
import zipfile
from pathlib import Path

import blake3
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

ROOT = Path(__file__).resolve().parents[1]
EXPECTED_PUBLIC_KEY = "oSepTjePsp7Yb3PrKFY1O4FpsYQfxFeVVxMPwy8g2bg="
SIGNATURE_VERSION = "openidea-plugin/1"


def fail(message: str) -> None:
    raise SystemExit(f"error: {message}")


def discover_digest_files(root: Path, manifest: dict) -> list[str]:
    """Return the files covered by the package digest, in sorted order.

    This mirrors the OpenIDEA host's package_files set for this plugin:
    the compiled Wasm, the description/change-notes markdown and their
    localized siblings, icon files, the settings schemas, files under locales/,
    and plugin.toml itself.
    README.md and LICENSE are stored in the archive but are not part of
    the digest.
    """
    files: set[str] = {"plugin.toml"}

    wasm = manifest.get("wasm")
    if not wasm:
        fail("plugin.toml must declare a `wasm` file")
    files.add(Path(wasm).as_posix())

    def add_markdown_set(key: str) -> None:
        value = manifest.get(key)
        if not value:
            return
        base = root / value
        if not base.is_file():
            fail(f"missing {key} file: {value}")
        files.add(Path(value).as_posix())
        stem, suffix = base.stem, base.suffix
        pattern = re.compile(
            rf"^{re.escape(stem)}\.[A-Za-z]{{2,3}}(?:-[A-Za-z0-9]+)*{re.escape(suffix)}$"
        )
        for candidate in base.parent.iterdir():
            if candidate.is_file() and candidate != base and pattern.match(candidate.name):
                files.add(candidate.relative_to(root).as_posix())

    add_markdown_set("description-file")
    add_markdown_set("change-notes-file")

    for key in ("icon", "icon-dark"):
        value = manifest.get(key)
        if not value:
            continue
        path = root / value
        if not path.is_file():
            fail(f"missing {key} file: {value}")
        files.add(Path(value).as_posix())

    settings = manifest.get("contributes", {}).get("settings", {})
    schemas: list[str] = []
    if settings.get("schema"):
        schemas.append(settings["schema"])
    for page in settings.get("pages", []):
        schema = page.get("schema")
        if not schema:
            fail("every settings page must declare a schema")
        schemas.append(schema)
    for schema in schemas:
        path = root / schema
        if not path.is_file():
            fail(f"missing settings schema file: {schema}")
        files.add(Path(schema).as_posix())

    locales = root / "locales"
    if locales.is_dir():
        for candidate in locales.rglob("*"):
            if candidate.is_file():
                files.add(candidate.relative_to(root).as_posix())

    ordered = sorted(files, key=lambda path: tuple(path.split("/")))
    for rel in ordered:
        if not (root / rel).is_file():
            fail(f"missing package file: {rel}")
    return ordered


def package_digest(root: Path, files: list[str]) -> str:
    hasher = blake3.blake3()
    for rel in files:
        hasher.update(rel.replace("\\", "/").encode("utf-8"))
        hasher.update(b"\x00")
        hasher.update((root / rel).read_bytes())
        hasher.update(b"\x00")
    return hasher.hexdigest()


def load_seed(key_path: str | None) -> bytes:
    if key_path:
        path = Path(key_path).expanduser()
        if not path.is_file():
            fail(f"signing key not found: {path}")
        raw = path.read_text(encoding="utf-8").strip()
    elif os.environ.get("OPENIDEA_KEY_FILE"):
        path = Path(os.environ["OPENIDEA_KEY_FILE"]).expanduser()
        if not path.is_file():
            fail(f"signing key not found: {path}")
        raw = path.read_text(encoding="utf-8").strip()
    elif os.environ.get("OPENIDEA_KEY_B64"):
        raw = os.environ["OPENIDEA_KEY_B64"].strip()
    else:
        path = Path.home() / ".openidea" / "lucky.key"
        if not path.is_file():
            fail(
                "signing key not found; pass --key PATH, set OPENIDEA_KEY_FILE/"
                "OPENIDEA_KEY_B64, or place it at ~/.openidea/lucky.key"
            )
        raw = path.read_text(encoding="utf-8").strip()

    try:
        seed = base64.b64decode(raw, validate=True)
    except Exception as exc:
        fail(f"signing key is not valid base64: {exc}")
    if len(seed) != 32:
        fail("signing key must be a base64-encoded 32-byte Ed25519 seed")
    return seed


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--key", help="path to the base64 Ed25519 signing key")
    parser.add_argument(
        "--output-dir",
        default=str(ROOT / "dist"),
        help="directory for the generated .oiplugin (default: dist/)",
    )
    args = parser.parse_args()

    manifest_path = ROOT / "plugin.toml"
    manifest = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
    plugin_id = manifest.get("id")
    version = manifest.get("version")
    if not plugin_id or not version:
        fail("plugin.toml must declare id and version")

    files = discover_digest_files(ROOT, manifest)
    digest = package_digest(ROOT, files)
    seed = load_seed(args.key)

    private_key = Ed25519PrivateKey.from_private_bytes(seed)
    public_key = private_key.public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )
    public_key_b64 = base64.b64encode(public_key).decode("ascii")
    if public_key_b64 != EXPECTED_PUBLIC_KEY:
        fail(
            "signing key does not match the registered publisher key "
            f"(expected {EXPECTED_PUBLIC_KEY}, got {public_key_b64})"
        )

    message = f"{SIGNATURE_VERSION}\n{plugin_id}\n{version}\n{digest}".encode("utf-8")
    signature = private_key.sign(message)
    signature_object = {
        "publisher": "lucky",
        "key": public_key_b64,
        "signature": base64.b64encode(signature).decode("ascii"),
    }

    archive_files = list(files)
    for extra in ("LICENSE", "README.md"):
        if (ROOT / extra).is_file():
            archive_files.append(extra)
    archive_files = sorted(set(archive_files), key=lambda path: tuple(path.split("/")))

    output_dir = Path(args.output_dir).expanduser().resolve()
    output_dir.mkdir(parents=True, exist_ok=True)
    output = output_dir / f"{plugin_id}-{version}.oiplugin"
    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        for rel in archive_files:
            archive.write(ROOT / rel, rel.replace("\\", "/"))
        archive.writestr(
            "SIGNATURE.json", json.dumps(signature_object, indent=2, ensure_ascii=False)
        )

    private_key.public_key().verify(signature, message)
    print(f"package: {output}")
    print(f"version: {version}")
    print(f"digest: {digest}")
    print(f"sha256: {hashlib.sha256(output.read_bytes()).hexdigest()}")
    print(f"size: {output.stat().st_size} bytes")
    print(f"public key: {public_key_b64}")
    print("signature verified")


if __name__ == "__main__":
    main()
