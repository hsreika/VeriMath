"""Exercise release integrity gates without changing a repository or contacting a registry."""
import hashlib
from io import BytesIO
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from urllib.error import HTTPError

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import check_registry_release as registry
import check_release_draft as draft
import check_site_pins
import stage_release as stage

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "benchmarks"))
import first_verdict


class PublicSampleChecks(unittest.TestCase):
    @staticmethod
    def unavailable():
        return HTTPError("https://example.org", 503, "unavailable", {}, BytesIO())

    def test_last_transient_retry_keeps_the_release_and_digest(self):
        sample = b"pinned data\n"
        attempts = [self.unavailable(), self.unavailable(), BytesIO(sample)]
        with patch.object(first_verdict, "sleep"), \
                patch.object(first_verdict, "urlopen", side_effect=attempts) as get, \
                patch.object(first_verdict, "SAMPLE_SHA256", hashlib.sha256(sample).hexdigest()):
            self.assertEqual(first_verdict.public_sample(), sample)
        first, retry, last = get.call_args_list
        self.assertEqual(first, retry)
        self.assertEqual(first.args[0], f"{first_verdict.SAMPLE_RELEASE}/{first_verdict.SAMPLE}")
        request = last.args[0]
        self.assertEqual(request.get_header("Accept"), "application/vnd.github.raw+json")
        self.assertTrue(request.full_url.endswith(
            f"/contents/examples/{first_verdict.SAMPLE}?ref={first_verdict.SAMPLE_TAG}"))

    def test_never_retry_a_bad_digest_or_missing_file(self):
        for errors in ([], [self.unavailable(), self.unavailable()]):
            with patch.object(first_verdict, "sleep"), \
                    patch.object(first_verdict, "urlopen", side_effect=[*errors, BytesIO(b"wrong")]) as get:
                with self.assertRaisesRegex(ValueError, "SHA-256"):
                    first_verdict.public_sample()
                self.assertEqual(get.call_count, len(errors) + 1)
        missing = HTTPError("https://example.org", 404, "missing", {}, BytesIO())
        with patch.object(first_verdict, "urlopen", side_effect=missing) as get:
            with self.assertRaises(HTTPError):
                first_verdict.public_sample()
            get.assert_called_once()


class PublicationChecks(unittest.TestCase):
    def setUp(self):
        self.args = SimpleNamespace(sha="a" * 40, version="0.2.0", branch="main", verify_run=1, node_run=2, release_id=3)
        receipts = []
        self.files = {}
        for run, group in enumerate(stage.expected_artifacts("0.2.0").values(), 1):
            for source in sorted(group):
                name = stage.release_filename(source, "0.2.0")
                data = name.encode()
                self.files[name] = data
                receipts.append(dict(file=name, sha256=hashlib.sha256(data).hexdigest(), bytes=len(data),
                                     artifact_id=len(receipts) + 100, workflow_run=run))
        self.manifest = dict(commit=self.args.sha, version="0.2.0", repo=stage.REPOSITORY,
                             artifacts=sorted(receipts, key=lambda r: r["file"]))
        self.files.update(stage.metadata_files(self.manifest))
        self.assets = [dict(name=n, id=i, state="uploaded", size=len(data), digest="sha256:" + hashlib.sha256(data).hexdigest())
                       for i, (n, data) in enumerate(self.files.items())]
        self.release = dict(draft=True, immutable=False, prerelease=False, tag_name="v0.2.0",
                            target_commitish=self.args.sha, assets=self.assets)
        self.tag = {"ref": "refs/tags/v0.2.0", "object": {"type": "commit", "sha": self.args.sha}}

    def api(self, path, **kwargs):
        if path in ("releases/3", "releases/tags/v0.2.0"):
            return self.release
        if path == "releases/3/assets?per_page=100":
            return self.assets
        if path.startswith("releases/assets/"):
            asset = self.assets[int(path.rsplit("/", 1)[1])]
            return self.files[asset["name"]]
        if path == "git/matching-refs/tags/v0.2.0":
            return [self.tag]
        if path == "git/ref/tags/v0.2.0":
            return self.tag
        self.fail(f"Unexpected API request: {path}")

    def test_draft_downloads(self):
        with patch.object(draft, "api", self.api), patch.object(draft, "build_manifest", return_value=self.manifest):
            draft.verify(self.args)
            self.files["SHA256SUMS.txt"] += b"x"
            with self.assertRaisesRegex(ValueError, "Downloaded draft bytes"):
                draft.verify(self.args)
            self.assets.pop()
            with self.assertRaisesRegex(ValueError, "Missing assets"):
                draft.verify(self.args)
            self.tag["object"]["sha"] = "b" * 40
            with self.assertRaisesRegex(ValueError, "tag"):
                draft.verify(self.args)
            self.release["draft"] = False
            with self.assertRaisesRegex(ValueError, "unpublished"):
                draft.verify(self.args)

    def test_registry_requires_immutable_main_release(self):
        with patch.object(registry, "api", self.api), patch.object(registry, "check_run") as check:
            with self.assertRaisesRegex(ValueError, "immutable"):
                registry.published_manifest(self.args)
            self.release.update(draft=False, immutable=True)
            self.assertEqual(registry.published_manifest(self.args), self.manifest)
            self.assertEqual([c.args[1:] for c in check.call_args_list], [("ci.yml", 1), ("node.yml", 2)])
            self.assets[0]["digest"] = "sha256:" + "0" * 64
            with self.assertRaisesRegex(ValueError, "mismatch"):
                registry.published_manifest(self.args)
        for target, count in (("pypi", 13), ("npm", 1), ("crates-io", 1)):
            files = registry.registry_files(target, "0.2.0")
            self.assertEqual(len(files), count)
            self.assertTrue(files <= self.files.keys())

    def test_pins(self):
        pins = dict(documentation="0.2.0", registry="0.2.0", browser="0.2.0", module_sha256="a"*64, checker_sha256="b"*64)
        self.assertTrue(check_site_pins.ready(pins, "0.2.0"))
        self.assertFalse(check_site_pins.ready(pins, "0.10.0"))
        for change, version in (({"browser": "0.1.1"}, "0.2.0"), ({}, "0.1.1"), ({"module_sha256": ""}, "0.2.0")):
            with self.assertRaises(ValueError):
                check_site_pins.ready(pins | change, version)


if __name__ == "__main__":
    unittest.main()
