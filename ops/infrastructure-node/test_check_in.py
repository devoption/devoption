import contextlib
from http.server import BaseHTTPRequestHandler, HTTPServer
import importlib.util
import io
import json
from pathlib import Path
import stat
import tempfile
import threading
import unittest
from unittest.mock import patch
from urllib.error import HTTPError

spec = importlib.util.spec_from_file_location("node_check_in", Path(__file__).with_name("check-in.py"))
helper = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helper)
INVITATION = "dvi_" + "A" * 48
CREDENTIAL = "dvn_" + "B" * 48


class NodeHelperTests(unittest.TestCase):
    def test_enroll_writes_an_owner_only_file_without_printing_the_credential(self):
        with tempfile.TemporaryDirectory() as directory:
            destination = Path(directory) / "node.json"
            response = json.dumps({"node_id": 42, "credential": CREDENTIAL}).encode()
            url = "https://workspace.example.test/api/v1/infrastructure/nodes/42/enroll"
            output = io.StringIO()
            with patch.object(helper.sys.stdin, "isatty", return_value=True), \
                patch.object(helper.getpass, "getpass", return_value=INVITATION), \
                patch.object(helper, "send", return_value=response) as send, contextlib.redirect_stdout(output):
                helper.enroll(url, destination)
                send.assert_called_once_with(url, INVITATION, 201)
            self.assertNotIn(CREDENTIAL, output.getvalue())
            self.assertEqual(stat.S_IMODE(destination.stat().st_mode), 0o600)
            with self.assertRaises(ValueError):
                helper.enroll(url, destination)
            with patch.object(helper, "send", return_value=b"") as send:
                helper.check_in(destination)
                send.assert_called_once_with(url.removesuffix("enroll") + "check-in", CREDENTIAL, 204)
                destination.chmod(0o644)
                with self.assertRaises(ValueError):
                    helper.check_in(destination)

    def test_does_not_send_a_token_over_public_http_or_follow_a_redirect(self):
        with self.assertRaises(ValueError):
            helper.node_endpoint("http://workspace.example.test/api/v1/infrastructure/nodes/42/check-in", "check-in")

        paths = []

        class Redirect(BaseHTTPRequestHandler):
            def do_POST(self):
                paths.append(self.path)
                self.send_response(307)
                self.send_header("Location", "/unexpected")
                self.end_headers()

            def log_message(self, *_):
                pass

        with HTTPServer(("127.0.0.1", 0), Redirect) as server:
            thread = threading.Thread(target=server.serve_forever)
            thread.start()
            try:
                with self.assertRaises(HTTPError) as caught:
                    helper.send(f"http://127.0.0.1:{server.server_port}/check-in", CREDENTIAL, 204)
                caught.exception.close()
            finally:
                server.shutdown()
                thread.join()
        self.assertEqual(paths, ["/check-in"])


if __name__ == "__main__":
    unittest.main()
