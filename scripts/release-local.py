"""Build a signed universal MoodBuro release, then optionally upload and publish it."""

import argparse
import base64
import fcntl
import hashlib
import json
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from release import ROOT, REPO, collect, manifest_name, updater_platforms, validate, version_order

TARGET = ROOT / "target"
RELEASES = TARGET / "releases"
ARCHIVE = "MoodBuro.app.tar.gz"
SIGNATURE = ARCHIVE + ".sig"
CHECKSUMS = "SHA256SUMS.txt"


def run(*args, **kwargs):
    subprocess.run(args, cwd=ROOT, check=True, **kwargs)


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def asset_names(tag):
    return [f"MoodBuro_{tag[1:]}_universal.dmg", ARCHIVE, SIGNATURE, manifest_name(tag), CHECKSUMS]


def clean_commit():
    if not output("git", "status", "--porcelain", "--untracked-files=normal"):
        return output("git", "rev-parse", "HEAD")
    return None


def verify_signature(directory, public_key):
    with tempfile.TemporaryDirectory() as temp:
        key = Path(temp) / "key.pub"
        signature = Path(temp) / "archive.minisig"
        # Tauri wraps the Minisign text for use in its JSON config and feeds.
        key.write_bytes(base64.b64decode(public_key, validate=True))
        signature.write_bytes(base64.b64decode((directory / SIGNATURE).read_text().strip(), validate=True))
        run("minisign", "-V", "-p", key, "-x", signature, "-m", directory / ARCHIVE)


def build(tag, directory):
    if sys.platform != "darwin" or not shutil.which("minisign"):
        raise ValueError("Building a release requires macOS and Minisign (brew install minisign).")
    private_key = os.environ.get("TAURI_SIGNING_PRIVATE_KEY") or str(ROOT / ".env.updater.key")
    public_key = os.environ.get("MOODBURO_UPDATE_PUBLIC_KEY") or (ROOT / ".env.updater.key.pub").read_text()
    public_key = public_key.strip()
    if not os.environ.get("TAURI_SIGNING_PRIVATE_KEY") and not Path(private_key).is_file():
        raise ValueError("Use the existing .env.updater.key or set TAURI_SIGNING_PRIVATE_KEY.")
    if not public_key:
        raise ValueError("The existing MoodBuro updater public key is required.")

    commit = clean_commit()
    run(sys.executable, "scripts/test-release.py")
    run("pnpm", "install", "--frozen-lockfile")
    run(sys.executable, "scripts/vendor-inspcal-engine.py", "--check")
    run(sys.executable, "scripts/prepare-inspcal-pdfium.py")
    minimum_macos = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text())["bundle"]["macOS"]["minimumSystemVersion"]
    env = dict(os.environ, TAURI_SIGNING_PRIVATE_KEY=private_key, MOODBURO_UPDATE_PUBLIC_KEY=public_key,
               CARGO_TARGET_DIR=str(TARGET), MACOSX_DEPLOYMENT_TARGET=minimum_macos)
    with tempfile.TemporaryDirectory(dir=RELEASES) as temp:
        config = Path(temp) / "updater.json"
        config.write_text(json.dumps({"bundle": {"createUpdaterArtifacts": True},
                                      "plugins": {"updater": {"pubkey": public_key}}}))
        run("pnpm", "tauri", "build", "--ci", "--target", "universal-apple-darwin", "--bundles", "app,dmg",
            "--config", "src-tauri/tauri.alpha.conf.json", "--config", config, "--", "--locked", env=env)
        bundle = TARGET / "universal-apple-darwin/release/bundle"
        app = bundle / "macos/MoodBuro.app"
        binary = app / "Contents/MacOS/moodburo"
        with (app / "Contents/Info.plist").open("rb") as plist:
            if plistlib.load(plist)["CFBundleShortVersionString"] != tag[1:]:
                raise ValueError("Built app version does not match the release tag.")
        run("codesign", "--verify", "--deep", "--strict", app)
        if set(output("lipo", "-archs", binary).split()) != {"arm64", "x86_64"}:
            raise ValueError("The app must contain both Apple Silicon and Intel slices.")
        run(binary, "--inspcal-self-check")
        notes = ROOT / f".github/release-notes/{tag}.md"
        staged = Path(temp) / "assets"
        collect(tag, bundle, staged, notes if notes.is_file() else None)
        run("hdiutil", "verify", staged / asset_names(tag)[0])
        verify_signature(staged, public_key)

        # A dirty build is useful for local testing, but cannot be uploaded under a tag.
        revision = commit if commit == clean_commit() else None
        directory.mkdir(exist_ok=True)
        (directory / ".source").unlink(missing_ok=True)
        for name in asset_names(tag):
            (staged / name).replace(directory / name)
        (directory / ".source").write_text(revision or "local-only")
    print(f"Staged {tag} in {directory.relative_to(ROOT)}.")
    if not revision:
        print("Local test build. Rebuild from a clean commit before uploading.")


def gh(*args):
    run("gh", "release", *args, "--repo", REPO)


def remote_releases():
    pages = json.loads(output("gh", "api", "--paginate", "--slurp", f"repos/{REPO}/releases?per_page=100"))
    return {entry["tag_name"]: entry for page in pages for entry in page}


def verify_staged(tag, directory):
    revision = (directory / ".source").read_text().strip()
    local_tag = f"refs/tags/{tag}"
    if revision == "local-only" or output("git", "rev-parse", "--verify", f"{local_tag}^{{commit}}") != revision:
        raise ValueError("Build from the clean commit pointed to by the release tag.")
    refs = {}
    for line in output("git", "ls-remote", "--tags", f"https://github.com/{REPO}.git",
                       local_tag, local_tag + "^{}").splitlines():
        commit, ref = line.split()
        refs[ref] = commit
    if refs.get(local_tag + "^{}", refs.get(local_tag)) != revision:
        raise ValueError(f"Push {tag} to {REPO} before uploading.")

    manifest = json.loads((directory / manifest_name(tag)).read_text())
    signature = (directory / SIGNATURE).read_text().strip()
    if manifest["version"] != tag[1:] or manifest["platforms"] != updater_platforms(tag, ARCHIVE, signature):
        raise ValueError("The update manifest does not describe these release assets.")
    hashes = {name: digest(directory / name) for name in asset_names(tag)}
    checksums = "".join(f"{hashes[name]}  {name}\n" for name in sorted(hashes.keys() - {CHECKSUMS}))
    if (directory / CHECKSUMS).read_text() != checksums:
        raise ValueError("The staged assets no longer match their checksums. Rebuild the release.")
    key = output("gh", "api", f"repos/{REPO}/actions/variables/MOODBURO_UPDATE_PUBLIC_KEY", "--jq", ".value")
    verify_signature(directory, key)
    return revision, manifest, hashes


def missing_assets(remote, hashes):
    assets = {asset["name"]: asset for asset in remote["assets"]}
    for name in assets:
        if name not in hashes or assets[name].get("digest") != f"sha256:{hashes[name]}":
            raise ValueError(f"The existing release asset {name} differs from the staged build.")
    return [name for name in hashes if name not in assets]


def release_to_github(tag, directory, publish):
    if output("gh", "repo", "view", REPO, "--json", "visibility", "--jq", ".visibility") != "PUBLIC":
        raise ValueError("Installed copies need a public release feed.")
    revision, manifest, hashes = verify_staged(tag, directory)
    releases = remote_releases()
    remote = releases.get(tag)
    beta = manifest_name(tag) == "beta.json"
    beta_feed = releases.get("beta-feed") if beta else None
    previous_beta = next((asset for asset in (beta_feed or {}).get("assets", []) if asset["name"] == "beta.json"), None)
    if beta_feed and not beta_feed["prerelease"]:
        raise ValueError("beta-feed must be a GitHub prerelease.")
    if previous_beta and previous_beta.get("digest") != f"sha256:{hashes['beta.json']}":
        previous = json.loads(output("gh", "release", "download", "beta-feed", "--repo", REPO,
                                     "--pattern", "beta.json", "--output", "-"))
        if version_order(tag) <= version_order(previous["version"]):
            raise ValueError("The beta feed may only advance to a newer version.")
    if not beta:
        latest = output("gh", "api", f"repos/{REPO}/releases/latest", "--jq", ".tag_name")
        if version_order(tag) <= version_order(latest):
            raise ValueError(f"{tag} must be newer than the latest stable release ({latest}).")

    channel = "--prerelease=true" if beta else "--prerelease=false"
    if not publish:
        if remote and not remote["draft"]:
            raise ValueError(f"{tag} is already published.")
        names = missing_assets(remote, hashes) if remote else list(hashes)
        if not remote:
            # Create an empty draft first so a partial upload can be resumed safely.
            with tempfile.TemporaryDirectory() as temp:
                notes = Path(temp) / "notes.md"
                notes.write_text(manifest["notes"])
                gh("create", tag, "--verify-tag", "--draft", channel, "--latest=false",
                   "--title", f"MoodBuro {tag[1:]}", "--notes-file", notes)
        if names:
            gh("upload", tag, *(directory / name for name in names))
        print(f"All assets are on the GitHub draft for {tag}.")
        return

    if not remote or missing_assets(remote, hashes):
        raise ValueError("Upload all staged assets to the draft before publishing.")
    if remote["draft"]:
        gh("edit", tag, "--draft=false", channel, "--latest=false" if beta else "--latest=true")
    elif not beta or not remote["prerelease"]:
        raise ValueError(f"{tag} is already published.")
    if beta and not beta_feed:
        gh("create", "beta-feed", directory / "beta.json", "--prerelease", "--latest=false",
           "--target", revision, "--title", "Beta update feed",
           "--notes", "Signed beta update manifest. Install a versioned beta DMG for first use.")
    elif beta:
        if not previous_beta:
            gh("upload", "beta-feed", directory / "beta.json")
        elif previous_beta.get("digest") != f"sha256:{hashes['beta.json']}":
            gh("upload", "beta-feed", directory / "beta.json", "--clobber")
        if beta_feed["draft"]:
            gh("edit", "beta-feed", "--draft=false", "--prerelease=true", "--latest=false")
    print(f"Published {tag} at https://github.com/{REPO}/releases/tag/{tag}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_mutually_exclusive_group()
    commands.add_argument("--upload", action="store_true", help="upload staged assets to a GitHub draft")
    commands.add_argument("--publish", action="store_true", help="publish the verified draft and advance its feed")
    args = parser.parse_args()
    tag = "v" + json.loads((ROOT / "package.json").read_text())["version"]
    try:
        validate(tag)
        RELEASES.mkdir(parents=True, exist_ok=True)
        with (RELEASES / ".lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            directory = RELEASES / tag
            if args.upload or args.publish:
                release_to_github(tag, directory, args.publish)
            else:
                build(tag, directory)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"release: {error}\n")


if __name__ == "__main__":
    main()
