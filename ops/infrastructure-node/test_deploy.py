import hashlib
import io
import json
from pathlib import Path
import platform
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import Mock, patch

import deploy


class NodeDeploymentTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def test_extracts_only_regular_bundle_files(self):
        good = self.root / "good"
        good.mkdir()
        header = b"\x7fELF\x02\x01" + bytes(12) + {"arm64": b"\xb7\x00", "aarch64": b"\xb7\x00", "x86_64": b"\x3e\x00"}[platform.machine()]
        with tarfile.open(self.root / "package", "w:gz") as archive:
            item = tarfile.TarInfo("./bin/app")
            item.size = len(header)
            archive.addfile(item, io.BytesIO(header))
        normalized = "aarch64" if platform.machine() == "arm64" else platform.machine()
        with patch.object(deploy.platform, "machine", return_value=normalized):
            deploy.extract_bundle(self.root / "package", good)
        self.assertEqual((good / "bin/app").read_bytes(), header)
        self.assertEqual((good / "bin/app").stat().st_mode & 0o777, 0o755)
        for variant, name in ((tarfile.SYMTYPE, "bin/link"), (tarfile.REGTYPE, "../outside")):
            with tarfile.open(self.root / "package", "w:gz") as archive:
                item = tarfile.TarInfo(name)
                item.type = variant
                item.linkname = "/etc/passwd"
                archive.addfile(item)
            with self.assertRaises(deploy.InvalidBundle):
                deploy.extract_bundle(self.root / "package", good)
        self.assertFalse((self.root / "outside").exists())

    def test_pinned_signer_and_exact_package_bytes(self):
        key = self.root / "fixture-key.pem"
        public = self.root / "pipeline-signer.pem"
        manifest = self.root / "fixture.json"
        signature = self.root / "fixture.sig"
        bundle = b"immutable fixture bytes"
        job = {"id": 11, "repository_id": 7, "run_id": 9, "digest": hashlib.sha256(bundle).hexdigest()}
        manifest.write_text(json.dumps({
            "schema": 1, "repository_id": 7, "run_id": 9,
            "outputs": [{"role": "package", "digest": job["digest"], "byte_count": len(bundle)}],
        }))
        for args in (
            ["genpkey", "-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-out", str(key)],
            ["pkey", "-in", str(key), "-pubout", "-out", str(public)],
            ["dgst", "-sha256", "-sign", str(key), "-out", str(signature), str(manifest)],
        ):
            subprocess.run(["/usr/bin/openssl", *args], check=True, capture_output=True)
        blobs = {"manifest": manifest.read_bytes(), "signature": signature.read_bytes(), "package": bundle}

        def download(_, role, dest):
            data = blobs[role]
            dest.write_bytes(data)
            return hashlib.sha256(data).hexdigest(), len(data)

        controller = Mock(download=download)
        with patch.object(deploy, "CONFIG", self.root):
            self.assertEqual(deploy.inspect_bundle(controller, job, self.root).read_bytes(), bundle)
            blobs["package"] = b"tampered fixture bytes"
            with self.assertRaises(deploy.InvalidBundle):
                deploy.inspect_bundle(controller, job, self.root)
            blobs["signature"] = b"invalid signature"
            with self.assertRaises(deploy.InvalidBundle):
                deploy.inspect_bundle(controller, job, self.root)

    def test_application_log_is_bounded_redacted_and_scoped_to_invocation(self):
        invocation = b"0123456789abcdef0123456789abcdef"
        unit = "devoption-app@7-0.service"
        rows = b"\n".join(json.dumps({"MESSAGE": "x" * 1000}).encode() for _ in range(45))
        rows += b"\n" + json.dumps({"MESSAGE": "APP_KEY=fixture-secret Bearer fixture-token"}).encode()
        with patch.object(deploy.subprocess, "run", side_effect=[Mock(stdout=invocation), Mock(stdout=rows)]) as run:
            output = deploy.application_log(unit, b"APP_KEY=fixture-secret")
        args = run.call_args_list[1].args[0]
        self.assertIn("_SYSTEMD_UNIT=" + unit, args)
        self.assertIn("_SYSTEMD_INVOCATION_ID=" + invocation.decode(), args)
        self.assertLessEqual(len(output.encode()), 8192)
        self.assertIn("APP_KEY=[redacted] Bearer [redacted]", output)
        self.assertNotIn("fixture-secret", output)
        self.assertNotIn("fixture-token", output)

    def runtime_fixture(self):
        runtime = deploy.Runtime.__new__(deploy.Runtime)
        runtime.repository = 7
        runtime.root = self.root
        runtime.active_file = self.root / "active.json"
        runtime.switch_file = self.root / "switch.json"
        runtime.socket = "fixture.socket"
        runtime.proxy = "fixture-proxy.service"
        runtime.ports = [21080, 21081]
        runtime.port = 21082
        runtime.health = "/up"
        (self.root / "releases").mkdir()
        return runtime

    def test_unhealthy_candidate_never_switches_the_stable_endpoint(self):
        runtime = self.runtime_fixture()
        old = {"id": 10, "slot": 0, "port": 21080}
        runtime.write_active(old)
        runtime.stage = Mock()
        runtime.cutover = Mock()
        controller = Mock()
        with patch.multiple(deploy, STATE=self.root, inspect_bundle=Mock(), healthy=Mock(return_value=False),
                            systemctl=Mock(), socket=Mock()):
            deploy.socket.socket.return_value.__enter__ = Mock()
            deploy.socket.socket.return_value.__exit__ = Mock(return_value=False)
            self.assertEqual(runtime.deploy(controller, {"id": 11}), "startup_failed")
            deploy.systemctl.assert_any_call("disable", "--now", runtime.unit(1), required=False)
            self.assertFalse(any(runtime.unit(0) in call.args for call in deploy.systemctl.call_args_list))
        self.assertEqual(runtime.active(), old)
        runtime.cutover.assert_not_called()
        controller.claim.assert_not_called()

    def test_switch_failure_restores_previous_route_and_preserves_old_unit(self):
        runtime = self.runtime_fixture()
        old = {"id": 10, "slot": 0, "port": 21080}
        candidate = {"id": 11, "slot": 1, "port": 21081}
        runtime.write_active(old)
        with patch.multiple(deploy, SYSTEMD=self.root, healthy=Mock(return_value=False), systemctl=Mock()):
            with self.assertRaises(RuntimeError):
                runtime.cutover(candidate, old)
            self.assertEqual(runtime.active(), old)
            self.assertFalse(runtime.switch_file.exists())
            deploy.systemctl.assert_called_with("try-restart", runtime.proxy)
            self.assertFalse(any(runtime.unit(0) in call.args for call in deploy.systemctl.call_args_list))

    def test_successful_switch_stops_old_unit_after_the_endpoint_passes(self):
        runtime = self.runtime_fixture()
        old = {"id": 10, "slot": 0, "port": 21080}
        candidate = {"id": 11, "slot": 1, "port": 21081}

        def health(*_):
            self.assertEqual(runtime.active(), candidate)
            self.assertTrue(runtime.switch_file.exists())
            self.assertFalse(any(runtime.unit(0) in call.args for call in deploy.systemctl.call_args_list))
            return True

        with patch.multiple(deploy, SYSTEMD=self.root, healthy=health, systemctl=Mock()):
            runtime.cutover(candidate, old)
            self.assertEqual(runtime.active(), candidate)
            self.assertFalse(runtime.switch_file.exists())
            deploy.systemctl.assert_called_with("disable", "--now", runtime.unit(0), required=False)


if __name__ == "__main__":
    unittest.main()
