#!/usr/bin/env python3
"""Update the openidea-plugins fork branch and open/update a registry PR.

This is called by `.github/workflows/publish.yml`, but can also be run locally.
Required environment variables:
  REGISTRY_TOKEN   GitHub token with access to the fork and upstream PR creation
  VERSION          plugin version being published
  TAG              release tag, e.g. v0.1.1
  PKG_SHA256       64-char lowercase SHA-256 of the uploaded .oiplugin

Optional environment variables:
  PLUGIN_ID        default: lucky.rainbow-brackets
  PLUGIN_REPO      default: lucky1129068432/openidea-rainbow-brackets
  FORK_REPO        default: lucky1129068432/openidea-plugins
  UPSTREAM_REPO    default: l0ng-ai/openidea-plugins
  PUBLISHER        default: lucky
  OVERWRITE        true/false (default false)
"""

from __future__ import annotations

import base64
import json
import os
import re
import tomllib
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.github.com"


def fail(message: str) -> None:
    raise SystemExit(f"error: {message}")


def toml_string(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def api(
    method: str,
    path: str,
    token: str,
    payload: dict | None = None,
    allow_404: bool = False,
):
    url = path if path.startswith("http") else API + path
    data = None
    headers = {
        "Authorization": f"Bearer {token}",
        "Accept": "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "openidea-plugin-publisher",
    }
    if payload is not None:
        data = json.dumps(payload).encode("utf-8")
        headers["Content-Type"] = "application/json"

    request = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            body = response.read()
    except urllib.error.HTTPError as exc:
        detail = exc.read().decode("utf-8", errors="replace")
        if allow_404 and exc.code == 404:
            return None
        fail(f"{method} {path} -> HTTP {exc.code}: {detail}")
    except urllib.error.URLError as exc:
        fail(f"{method} {path} -> {exc}")

    if not body:
        return None
    try:
        return json.loads(body)
    except json.JSONDecodeError:
        return body.decode("utf-8")


def get_ref(repo: str, ref: str, token: str):
    encoded = urllib.parse.quote(ref, safe="/")
    return api("GET", f"/repos/{repo}/git/ref/{encoded}", token, allow_404=True)


def get_file(repo: str, path: str, ref: str, token: str):
    encoded_path = urllib.parse.quote(path, safe="/")
    encoded_ref = urllib.parse.quote(ref, safe="")
    data = api(
        "GET",
        f"/repos/{repo}/contents/{encoded_path}?ref={encoded_ref}",
        token,
        allow_404=True,
    )
    if data is None:
        return None, None
    if isinstance(data, list):
        fail(f"expected a file at {repo}:{path}, got a directory")
    content = base64.b64decode(data["content"]).decode("utf-8")
    return data, content


def update_versions_toml(
    text: str,
    version: str,
    package_url: str,
    sha256: str,
    overwrite: bool,
) -> str:
    """Append a version block, or replace the matching block when overwrite is true."""
    block_pattern = re.compile(r"(?ms)^\[\[versions\]\].*?(?=^\[\[versions\]\]|\Z)")
    matches = list(block_pattern.finditer(text))
    header = text[: matches[0].start()] if matches else text
    blocks = [match.group(0) for match in matches]

    new_block = (
        "[[versions]]\n"
        f"version = {toml_string(version)}\n"
        f"package = {toml_string(package_url)}\n"
        f"sha256 = {toml_string(sha256)}\n"
    )

    found = False
    updated_blocks: list[str] = []
    for block in blocks:
        version_match = re.search(r'(?m)^\s*version\s*=\s*"([^"]+)"\s*$', block)
        if version_match and version_match.group(1) == version:
            found = True
            if not overwrite:
                fail(
                    f"{version} is already listed in the registry; bump plugin.toml "
                    "version or enable overwrite for an unpublished/failed entry"
                )
            updated, package_count = re.subn(
                r'(?m)^(\s*package\s*=\s*)".*"\s*$',
                lambda match: match.group(1) + toml_string(package_url),
                block,
                count=1,
            )
            updated, sha_count = re.subn(
                r'(?m)^(\s*sha256\s*=\s*)".*"\s*$',
                lambda match: match.group(1) + toml_string(sha256),
                updated,
                count=1,
            )
            if package_count != 1 or sha_count != 1:
                fail(f"could not update the existing {version} registry entry")
            updated_blocks.append(updated)
        else:
            updated_blocks.append(block)

    if not found:
        updated_blocks.append(new_block)

    rebuilt = header.rstrip() + "\n"
    for block in updated_blocks:
        rebuilt += "\n" + block.strip() + "\n"

    parsed = tomllib.loads(rebuilt)
    versions = parsed.get("versions", [])
    if not any(
        entry.get("version") == version
        and entry.get("package") == package_url
        and entry.get("sha256") == sha256
        for entry in versions
    ):
        fail("registry TOML validation failed after update")
    return rebuilt


def main() -> None:
    token = os.environ.get("REGISTRY_TOKEN", "").strip()
    if not token:
        fail("REGISTRY_TOKEN is required")
    version = os.environ.get("VERSION", "").strip()
    tag = os.environ.get("TAG", "").strip()
    sha256 = os.environ.get("PKG_SHA256", "").strip()
    if not version or not tag or not sha256:
        fail("VERSION, TAG, and PKG_SHA256 are required")
    if not re.fullmatch(r"[0-9A-Za-z][0-9A-Za-z.+-]*", version):
        fail(f"unsafe version string: {version!r}")
    if not re.fullmatch(r"[0-9a-f]{64}", sha256):
        fail("PKG_SHA256 must be 64 lowercase hex characters")

    plugin_id = os.environ.get("PLUGIN_ID", "lucky.rainbow-brackets")
    plugin_repo = os.environ.get(
        "PLUGIN_REPO", "lucky1129068432/openidea-rainbow-brackets"
    )
    fork_repo = os.environ.get("FORK_REPO", "lucky1129068432/openidea-plugins")
    upstream_repo = os.environ.get("UPSTREAM_REPO", "l0ng-ai/openidea-plugins")
    publisher = os.environ.get("PUBLISHER", "lucky")
    overwrite = os.environ.get("OVERWRITE", "false").strip().lower() == "true"

    if "/" not in fork_repo or "/" not in upstream_repo:
        fail("FORK_REPO and UPSTREAM_REPO must be owner/repo")
    fork_owner = fork_repo.split("/", 1)[0]
    package_url = (
        f"https://github.com/{plugin_repo}/releases/download/{tag}/"
        f"{plugin_id}-{version}.oiplugin"
    )

    if api("GET", f"/repos/{fork_repo}", token, allow_404=True) is None:
        fail(f"fork repository not found: {fork_repo}")

    upstream_ref = get_ref(upstream_repo, "heads/main", token)
    if not upstream_ref:
        fail(f"upstream main branch not found: {upstream_repo}")
    base_sha = upstream_ref["object"]["sha"]

    branch = f"registry/{plugin_id}-v{version}"
    fork_ref = get_ref(fork_repo, f"heads/{branch}", token)
    if fork_ref is None:
        api(
            "POST",
            f"/repos/{fork_repo}/git/refs",
            token,
            {"ref": f"refs/heads/{branch}", "sha": base_sha},
        )
    else:
        api(
            "PATCH",
            f"/repos/{fork_repo}/git/refs/heads/{urllib.parse.quote(branch, safe='/')}",
            token,
            {"sha": base_sha, "force": True},
        )

    publisher_file, _ = get_file(
        fork_repo, f"publishers/{publisher}.toml", branch, token
    )
    if publisher_file is None:
        fail(f"publisher entry not found upstream: publishers/{publisher}.toml")

    plugin_path = f"plugins/{plugin_id}.toml"
    plugin_file, plugin_text = get_file(fork_repo, plugin_path, branch, token)
    if plugin_file is None:
        fail(
            f"plugin entry not found upstream: {plugin_path}; "
            "create it in openidea-plugins first"
        )

    new_text = update_versions_toml(
        plugin_text, version, package_url, sha256, overwrite
    )
    commit = api(
        "PUT",
        f"/repos/{fork_repo}/contents/{urllib.parse.quote(plugin_path, safe='/')}",
        token,
        {
            "message": f"{'Update' if overwrite else 'Add'} {plugin_id} {version}",
            "content": base64.b64encode(new_text.encode("utf-8")).decode("ascii"),
            "sha": plugin_file["sha"],
            "branch": branch,
        },
    )
    print(f"registry commit: {commit['commit']['html_url']}")

    query = urllib.parse.urlencode(
        {"head": f"{fork_owner}:{branch}", "state": "open"}
    )
    pulls = (
        api(
            "GET",
            f"/repos/{upstream_repo}/pulls?{query}",
            token,
            allow_404=True,
        )
        or []
    )
    if pulls:
        pr_url = pulls[0]["html_url"]
        print(f"registry PR already open: {pr_url}")
    else:
        title = f"Add {plugin_id} {version}"
        body = (
            f"Register `{plugin_id}` `{version}`.\n\n"
            f"- Package: {package_url}\n"
            f"- SHA-256: `{sha256}`\n"
        )
        pr = api(
            "POST",
            f"/repos/{upstream_repo}/pulls",
            token,
            {
                "title": title,
                "head": f"{fork_owner}:{branch}",
                "base": "main",
                "body": body,
            },
        )
        pr_url = pr["html_url"]
        print(f"registry PR created: {pr_url}")

    print(f"registry branch: {fork_repo}:{branch}")
    print(f"registry version: {version}")
    print(f"package: {package_url}")

    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_path:
        with open(summary_path, "a", encoding="utf-8") as handle:
            handle.write(
                "### OpenIDEA plugin registry\n\n"
                f"- Version: `{version}`\n"
                f"- Package SHA-256: `{sha256}`\n"
                f"- Registry PR: {pr_url}\n"
            )


if __name__ == "__main__":
    main()
