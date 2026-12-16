#!/usr/bin/env python3
"""Verify an OpenIDEA .oiplugin archive and its publisher signature.

Usage:
    python scripts/verify.py [path/to/plugin.oiplugin]

Without an argument, verifies dist/<id>-<version>.oiplugin for the current
plugin.toml. Requires the same Python packages as scripts/package.py.
"""

from __future__ import annotations

import base64
import hashlib
import json
import tempfile
import tomllib
import zipfile
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

from package import (
    EXPECTED_PUBLIC_KEY,
    ROOT,
    SIGNATURE_VERSION,
    discover_digest_files,
    package_digest,
)


def fail(message: str) -> None:
    raise SystemExit(f"error: {message}")


def main() -> None:
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", nargs="?", help="path to the .oiplugin archive")
    args = parser.parse_args()

    if args.archive:
        archive = Path(args.archive).expanduser()
    else:
        manifest = tomllib.loads((ROOT / "plugin.toml").read_text(encoding="utf-8"))
        archive = ROOT / "dist" / f"{manifest['id']}-{manifest['version']}.oiplugin"
    if not archive.is_file():
        fail(f"archive not found: {archive}")

    with tempfile.TemporaryDirectory() as temp_dir:
        dest = Path(temp_dir)
        with zipfile.ZipFile(archive) as bundle:
            entries = bundle.namelist()
            bundle.extractall(dest)

        manifest = tomllib.loads((dest / "plugin.toml").read_text(encoding="utf-8"))
        digest_files = discover_digest_files(dest, manifest)
        digest = package_digest(dest, digest_files)

        signature_doc = json.loads((dest / "SIGNATURE.json").read_text(encoding="utf-8"))
        if signature_doc.get("publisher") != "lucky":
            fail(f"unexpected publisher: {signature_doc.get('publisher')!r}")
        if signature_doc.get("key") != EXPECTED_PUBLIC_KEY:
            fail("package is not signed by the registered publisher key")

        message = (
            f"{SIGNATURE_VERSION}\n{manifest['id']}\n{manifest['version']}\n{digest}"
        ).encode("utf-8")
        public_key = Ed25519PublicKey.from_public_bytes(
            base64.b64decode(signature_doc["key"])
        )
        try:
            public_key.verify(
                base64.b64decode(signature_doc["signature"]), message
            )
        except Exception as exc:
            fail(f"signature verification failed: {exc}")

        license_text = ""
        license_path = dest / "LICENSE"
        if license_path.is_file():
            license_text = license_path.read_text(encoding="utf-8")
        required_notices = {
            "MIT License": "MIT License",
            "Apache License 2.0": "Apache License",
            "OpenIDEA attribution": "Copyright 2026 OpenIDEA contributors",
        }
        missing = [
            label for label, needle in required_notices.items() if needle not in license_text
        ]
        if missing:
            fail("LICENSE is missing required notices: " + ", ".join(missing))

        print(f"archive: {archive}")
        print(f"entries: {sorted(entries)}")
        print(f"digest files: {digest_files}")
        print(f"digest: {digest}")
        print(f"signature: OK (publisher=lucky, key={EXPECTED_PUBLIC_KEY})")
        print("license notices: OK (MIT, Apache-2.0, OpenIDEA attribution)")
        print(f"sha256: {hashlib.sha256(archive.read_bytes()).hexdigest()}")
        print(f"size: {archive.stat().st_size} bytes")


if __name__ == "__main__":
    main()
