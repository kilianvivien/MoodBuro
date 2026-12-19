"""Release contract tests; no network or signing secrets required."""
import importlib.util
import json
import plistlib
import tempfile
import unittest
from pathlib import Path
from unittest.mock import call, patch

spec = importlib.util.spec_from_file_location("release", Path(__file__).with_name("release.py"))
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)

local_spec = importlib.util.spec_from_file_location("release_local", Path(__file__).with_name("release-local.py"))
local_release = importlib.util.module_from_spec(local_spec)
local_spec.loader.exec_module(local_release)


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        for name in ["package.json", "apps/shell/package.json", "src-tauri/tauri.conf.json"]:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps({"version": "0.2.0-beta.2"}))
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion="0.2.0-beta.2"\n')
        self.patch = patch.object(release, "ROOT", self.root)
        self.patch.start()
        self.addCleanup(self.patch.stop)

    def test_release_preserves_native_file_handlers(self):
        tauri = Path(__file__).resolve().parents[1] / "src-tauri"
        bundle = json.loads((tauri / "tauri.alpha.conf.json").read_text())["bundle"]
        packaged = plistlib.loads((tauri / bundle["macOS"]["infoPlist"]).read_bytes())
        development = plistlib.loads((tauri / "Info.plist").read_bytes())
        for key in ("NSServices", "CFBundleDocumentTypes", "CFBundleURLTypes"):
            self.assertEqual(packaged[key], development[key])

    def test_versions_and_channel(self):
        self.assertEqual(release.validate("v0.2.0-beta.2"), "0.2.0-beta.2")
        for tag in ["v0.2.0-alpha.1", "v0.2.0-beta.1", "v0.0.0-beta.1", "v0.1.0-beta.1"]:
            with self.assertRaises(ValueError):
                release.validate(tag)

    def test_stable_release_matches_manifests_and_has_its_own_feed(self):
        for name in ["package.json", "apps/shell/package.json", "src-tauri/tauri.conf.json"]:
            (self.root / name).write_text('{"version":"0.2.0"}')
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion="0.2.0"\n')
        self.assertEqual(release.validate("v0.2.0"), "0.2.0")
        self.assertEqual(release.manifest_name("v0.2.0"), "latest.json")
        self.assertEqual(release.manifest_name("v0.2.1-beta.1"), "beta.json")
        previous = self.root / "previous.json"
        previous.write_text('{"version":"0.2.0-beta.10"}')
        release.forward_only("v0.2.0", previous)
        previous.write_text('{"version":"0.2.0"}')
        for tag in ["v0.2.0", "v0.1.9", "v0.2.0-beta.11"]:
            with self.assertRaises(ValueError):
                release.forward_only(tag, previous)

    def test_feed_only_advances(self):
        previous = self.root / "previous.json"
        previous.write_text('{"version":"0.2.0-beta.2"}')
        release.forward_only("v0.2.0-beta.10", previous)
        for tag in ["v0.2.0-beta.1", "v0.2.0-beta.2", "v0.1.9-beta.3"]:
            with self.assertRaises(ValueError):
                release.forward_only(tag, previous)

    def test_manifest_uses_signed_archive_for_both_architectures(self):
        bundle = self.root / "bundle"
        (bundle / "macos").mkdir(parents=True)
        (bundle / "dmg").mkdir()
        (bundle / "macos/MoodBuro.app.tar.gz").write_bytes(b"fixture archive")
        (bundle / "dmg/MoodBuro_0.2.0-beta.2_universal.dmg").write_bytes(b"fixture dmg")
        (bundle / "dmg/MoodBuro_0.2.0-beta.1_universal.dmg").write_bytes(b"older build")
        sig = bundle / "macos/MoodBuro.app.tar.gz.sig"
        sig.write_text("signature-content\n")
        output = self.root / "output"
        release.collect("v0.2.0-beta.2", bundle, output)
        manifest = json.loads((output / "beta.json").read_text())
        platforms = manifest["platforms"]
        self.assertEqual(set(platforms), {"darwin-aarch64", "darwin-x86_64"})
        self.assertEqual(platforms["darwin-aarch64"]["signature"], "signature-content")
        self.assertIn("/v0.2.0-beta.2/MoodBuro.app.tar.gz", platforms["darwin-x86_64"]["url"])
        self.assertEqual(len((output / "SHA256SUMS.txt").read_text().splitlines()), 4)
        sig.write_text("")
        with self.assertRaises(ValueError):
            release.collect("v0.2.0-beta.2", bundle, output)


class LocalReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.tag = "v0.4.2"
        self.revision = "a" * 40
        self.remote = {}
        self.published_stable = "v0.4.1"
        self.published_beta = None
        self.verify_staged = local_release.verify_staged
        self.start_patch("verify_staged", side_effect=self.staged_assets)
        self.start_patch("remote_releases", return_value=self.remote)
        self.start_patch("output", side_effect=self.read_remote)
        self.gh = self.start_patch("gh")
        status = patch.object(local_release, "print", create=True)
        status.start()
        self.addCleanup(status.stop)

    def start_patch(self, name, **options):
        mock = patch.object(local_release, name, **options)
        self.addCleanup(mock.stop)
        return mock.start()

    def staged_assets(self, _tag, _directory):
        return self.revision, {"notes": "Release notes"}, self.hashes()

    def hashes(self):
        return {name: "a" * 64 for name in local_release.asset_names(self.tag)}

    def read_remote(self, *args):
        if args[:3] == ("gh", "repo", "view"):
            return "PUBLIC"
        if args[:2] == ("gh", "api") and args[2].endswith("/releases/latest"):
            return self.published_stable
        if args[:4] == ("gh", "release", "download", "beta-feed"):
            return json.dumps({"version": self.published_beta})
        raise AssertionError(f"Unexpected command: {args}")

    def assets(self):
        return [{"name": name, "digest": f"sha256:{digest}"} for name, digest in self.hashes().items()]

    def release(self, publish=False):
        local_release.release_to_github(self.tag, self.directory, publish)

    def test_upload_creates_draft_without_publishing(self):
        self.release()
        create, upload = self.gh.call_args_list
        self.assertEqual(create.args[:2], ("create", self.tag))
        self.assertIn("--draft", create.args)
        self.assertIn("--latest=false", create.args)
        self.assertEqual(upload, call("upload", self.tag, *(self.directory / name for name in self.hashes())))

    def test_resume_only_uploads_missing_assets_and_refuses_a_mismatch(self):
        assets = self.assets()
        self.remote[self.tag] = {"draft": True, "assets": assets[:-1]}
        self.release()
        self.gh.assert_called_once_with("upload", self.tag, self.directory / assets[-1]["name"])
        self.gh.reset_mock()
        assets[0]["digest"] = "sha256:different"
        with self.assertRaisesRegex(ValueError, "differs"):
            self.release()
        self.gh.assert_not_called()

    def test_stable_publish_requires_complete_assets_and_a_newer_version(self):
        assets = self.assets()
        self.remote[self.tag] = {"draft": True, "assets": assets[:-1]}
        with self.assertRaisesRegex(ValueError, "Upload all"):
            self.release(publish=True)
        self.remote[self.tag]["assets"] = assets
        self.published_stable = self.tag
        with self.assertRaisesRegex(ValueError, "newer"):
            self.release(publish=True)
        self.gh.assert_not_called()
        self.published_stable = "v0.4.1"
        self.release(publish=True)
        self.gh.assert_called_once_with("edit", self.tag, "--draft=false", "--prerelease=false", "--latest=true")

    def test_beta_publish_resumes_after_the_prerelease_goes_live(self):
        self.tag = "v0.4.2-beta.2"
        self.remote[self.tag] = {"draft": False, "prerelease": True, "assets": self.assets()}
        self.release(publish=True)
        self.assertEqual(self.gh.call_args.args[:6],
                         ("create", "beta-feed", self.directory / "beta.json", "--prerelease", "--latest=false", "--target"))

    def test_beta_feed_can_only_advance(self):
        self.tag = "v0.4.2-beta.2"
        self.remote[self.tag] = {"draft": True, "assets": self.assets()}
        self.remote["beta-feed"] = {"draft": False, "prerelease": True,
                                    "assets": [{"name": "beta.json", "digest": "sha256:previous"}]}
        self.published_beta = "0.4.2-beta.3"
        with self.assertRaisesRegex(ValueError, "only advance"):
            self.release(publish=True)
        self.gh.assert_not_called()
        self.published_beta = "0.4.2-beta.1"
        self.release(publish=True)
        self.assertEqual(self.gh.call_args_list, [
            call("edit", self.tag, "--draft=false", "--prerelease=true", "--latest=false"),
            call("upload", "beta-feed", self.directory / "beta.json", "--clobber"),
        ])

    def test_beta_feed_resumes_an_interrupted_first_upload(self):
        self.tag = "v0.4.2-beta.2"
        self.remote[self.tag] = {"draft": False, "prerelease": True, "assets": self.assets()}
        self.remote["beta-feed"] = {"draft": True, "prerelease": True, "assets": []}
        self.release(publish=True)
        self.assertEqual(self.gh.call_args_list, [
            call("upload", "beta-feed", self.directory / "beta.json"),
            call("edit", "beta-feed", "--draft=false", "--prerelease=true", "--latest=false"),
        ])

    def test_local_only_build_cannot_be_uploaded(self):
        (self.directory / ".source").write_text("local-only")
        with patch.object(local_release, "verify_staged", new=self.verify_staged):
            with self.assertRaisesRegex(ValueError, "clean commit"):
                self.release()
        self.gh.assert_not_called()


if __name__ == "__main__":
    unittest.main()
