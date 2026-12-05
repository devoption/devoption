#!/usr/bin/env python3
"""Enroll a prepared Linux node and report connectivity, without executing remote jobs."""

import argparse
import getpass
import ipaddress
import json
import os
from pathlib import Path
import re
import stat
import sys
import tempfile
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit, urlunsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

MAX_RESPONSE = 4096


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def node_endpoint(url, operation):
    parts = urlsplit(url)
    host = parts.hostname
    match = re.fullmatch(r"/api/v1/infrastructure/nodes/([1-9][0-9]*)/" + operation, parts.path)
    if not host or not match or parts.username or parts.password or parts.query or parts.fragment:
        raise ValueError("Use the node endpoint shown in the infrastructure console.")
    try:
        loopback = ipaddress.ip_address(host).is_loopback
    except ValueError:
        loopback = host == "localhost"
    if parts.scheme != "https" and not (parts.scheme == "http" and loopback):
        raise ValueError("Node access needs HTTPS unless the API is on local loopback.")
    return parts, int(match[1])


def send(url, secret, expected_status):
    request = Request(url, method="POST", headers={"Authorization": "Bearer " + secret, "Accept": "application/json"})
    client = build_opener(ProxyHandler({}), NoRedirect())
    with client.open(request, timeout=10) as response:
        if response.status != expected_status:
            raise ValueError(f"Unexpected response (HTTP {response.status}).")
        result = response.read(MAX_RESPONSE + 1)
        if len(result) > MAX_RESPONSE:
            raise ValueError("Unexpectedly large response.")
        return result


def enroll(url, destination):
    parts, node_id = node_endpoint(url, "enroll")
    if destination.exists() or destination.is_symlink():
        raise ValueError("Credential file already exists. Use a new file for rotation.")
    if not sys.stdin.isatty():
        raise ValueError("Run enrollment from an interactive terminal.")
    invitation = getpass.getpass("Enrollment invitation: ").strip()
    if not re.fullmatch(r"dvi_[A-Za-z0-9]{48}", invitation):
        raise ValueError("Invalid invitation format.")
    with tempfile.NamedTemporaryFile(mode="w", dir=destination.parent) as temp:
        response = json.loads(send(url, invitation, 201))
        if not isinstance(response, dict) or response.get("node_id") != node_id:
            raise ValueError("Unexpected node identity in enrollment response.")
        credential = response.get("credential")
        if not isinstance(credential, str) or not re.fullmatch(r"dvn_[A-Za-z0-9]{48}", credential):
            raise ValueError("Invalid enrollment response.")
        check_url = urlunsplit(parts._replace(path=parts.path.removesuffix("/enroll") + "/check-in"))
        json.dump({"url": check_url, "credential": credential}, temp)
        temp.flush()
        os.fsync(temp.fileno())
        os.link(temp.name, destination)
    print("Node enrolled. The credential was saved to the specified private file.")


def check_in(source):
    with os.fdopen(os.open(source, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "r") as handle:
        metadata = os.fstat(handle.fileno())
        if not stat.S_ISREG(metadata.st_mode) or metadata.st_uid != os.geteuid() or metadata.st_mode & 0o077:
            raise ValueError("Use a regular credential file owned by this account and readable only by its owner.")
        contents = handle.read(MAX_RESPONSE + 1)
        if len(contents) > MAX_RESPONSE:
            raise ValueError("Invalid credential file.")
        settings = json.loads(contents)
    if not isinstance(settings, dict) or not isinstance(settings.get("url"), str):
        raise ValueError("Invalid credential file.")
    node_endpoint(settings["url"], "check-in")
    credential = settings.get("credential")
    if not isinstance(credential, str) or not re.fullmatch(r"dvn_[A-Za-z0-9]{48}", credential):
        raise ValueError("Invalid node credential.")
    send(settings["url"], credential, 204)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    new = commands.add_parser("enroll")
    new.add_argument("--url", required=True)
    new.add_argument("--credential-file", required=True, type=Path)
    heartbeat = commands.add_parser("check-in")
    heartbeat.add_argument("--credential-file", required=True, type=Path)
    args = parser.parse_args()
    try:
        if args.command == "enroll":
            enroll(args.url, args.credential_file)
        else:
            check_in(args.credential_file)
    except HTTPError as error:
        print(f"Node endpoint rejected the request (HTTP {error.code}).", file=sys.stderr)
        error.close()
        return 1
    except (URLError, TimeoutError, OSError):
        print("Could not complete the node operation. Check connectivity, TLS, and file permissions.", file=sys.stderr)
        return 1
    except (ValueError, TypeError):
        print("Invalid node URL, credential, response, or local file.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
