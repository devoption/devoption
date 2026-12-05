#!/usr/bin/env python3
"""Run a verified release bundle on a prepared Linux node."""
import argparse
import fcntl
import hashlib
import importlib.util
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import shutil
import socket
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit, urlunsplit
from urllib.request import ProxyHandler, Request, build_opener

spec = importlib.util.spec_from_file_location("node_check_in", Path(__file__).with_name("check-in.py"))
check_in = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_in)
APP_ROOT = Path("/var/lib/devoption-apps")
CONFIG = Path("/etc/devoption-node")
STATE = Path("/var/lib/devoption-deployer")
SYSTEMD = Path("/etc/systemd/system")
PACKAGE_MAX = 512 * 1024 * 1024
EXTRACT_MAX = 1024 * 1024 * 1024
LIMITS = {"package": PACKAGE_MAX, "manifest": 64 * 1024, "signature": 8 * 1024}


class InvalidBundle(ValueError):
    pass


def save(path, content, mode=0o600):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as temp:
        name = Path(temp.name)
        try:
            os.fchmod(temp.fileno(), mode)
            temp.write(content)
            temp.flush()
            os.fsync(temp.fileno())
            name.replace(path)
            directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
            try:
                os.fsync(directory)
            finally:
                os.close(directory)
        finally:
            name.unlink(missing_ok=True)


def read_private(path, limit, root_only):
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as handle:
        attr = os.fstat(handle.fileno())
        if not stat.S_ISREG(attr.st_mode) or attr.st_mode & 0o077 or (root_only and attr.st_uid != 0):
            raise ValueError("Use an owner-only private configuration file.")
        value = handle.read(limit + 1)
    if len(value) > limit:
        raise ValueError("Configuration file exceeds its size limit.")
    return value


class Controller:
    def __init__(self, check_url, credentials):
        parts, _ = check_in.node_endpoint(check_url, "check-in")
        config = json.loads(read_private(credentials, 4096, False))
        if config["url"] != check_url or not re.fullmatch(r"dvn_[A-Za-z0-9]{48}", config["credential"]):
            raise ValueError("The credential does not match this node and control plane.")
        self.token = config["credential"]
        self.root = urlunsplit(parts._replace(path=parts.path.removesuffix("/check-in") + "/deployments"))
        self.client = build_opener(ProxyHandler({}), check_in.NoRedirect())

    def request(self, path, method, payload=None):
        headers = {"Authorization": "Bearer " + self.token, "Accept": "application/json"}
        data = None
        if payload is not None:
            headers["Content-Type"] = "application/json"
            data = json.dumps(payload).encode()
        return self.client.open(Request(self.root + path, method=method, headers=headers, data=data), timeout=20)

    def claim(self):
        with self.request("/claim", "POST") as response:
            if response.status == 204:
                return None
            report = response.read(4097)
            if len(report) > 4096:
                raise ValueError("Invalid deployment response.")
            job = json.loads(report)
        for field in ("id", "repository_id", "run_id"):
            if type(job.get(field)) is not int or not 0 < job[field] < 2**63:
                raise ValueError("Invalid deployment identity.")
        if not re.fullmatch(r"[0-9a-f]{64}", job.get("digest", "")):
            raise ValueError("Invalid deployment digest.")
        return job

    def download(self, job, role, destination):
        digest = hashlib.sha256()
        deadline = time.monotonic() + 180
        length = 0
        with self.request(f"/{job['id']}/files/{role}", "GET") as response, destination.open("xb") as file:
            while data := response.read(64 * 1024):
                length += len(data)
                if length > LIMITS[role] or time.monotonic() > deadline:
                    raise InvalidBundle("Size or download time limit exceeded.")
                digest.update(data)
                file.write(data)
        return digest.hexdigest(), length

    def observe(self, sample):
        with self.request("/observations", "POST", sample) as response:
            if response.status != 204:
                raise ValueError("Unexpected response when recording observations.")

    def finish(self, job_id, outcome):
        with self.request(f"/{job_id}/result", "POST", {"outcome": outcome}) as response:
            if response.status != 204:
                raise ValueError("Unexpected response when recording the deployment.")


def inspect_bundle(controller, job, directory):
    paths = {role: directory / role for role in LIMITS}
    for role in ("manifest", "signature"):
        controller.download(job, role, paths[role])
    key = CONFIG / "pipeline-signer.pem"
    if not key.is_file() or subprocess.run(
        ["/usr/bin/openssl", "dgst", "-sha256", "-verify", str(key), "-signature",
         str(paths["signature"]), str(paths["manifest"])],
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=10,
    ).returncode:
        raise InvalidBundle("The release signature does not match the operator-pinned signer.")
    try:
        manifest = json.loads(paths["manifest"].read_bytes())
        roles = {"x86_64": "package-linux-amd64", "aarch64": "package-linux-arm64"}
        machine = platform.machine()
        expected_role = roles["aarch64" if machine == "arm64" else machine]
        outputs = manifest["outputs"]
        modern = any(item["role"] in roles.values() for item in outputs)
        matches = [item for item in outputs if item["role"] == (expected_role if modern else "package")]
        expected = matches[0]["byte_count"]
        if (manifest["schema"] != 1 or manifest["repository_id"] != job["repository_id"]
                or manifest["run_id"] != job["run_id"] or len(matches) != 1
                or matches[0]["digest"] != job["digest"] or type(expected) is not int
                or not 0 < expected <= PACKAGE_MAX):
            raise ValueError
    except (KeyError, IndexError, ValueError, TypeError) as exc:
        raise InvalidBundle("Signed release metadata does not match the assignment.") from exc
    if controller.download(job, "package", paths["package"]) != (job["digest"], expected):
        raise InvalidBundle("Application bundle digest or size mismatch.")
    return paths["package"]


def extract_bundle(package, directory):
    size = 0
    try:
        with tarfile.open(package, "r|gz") as bundle:
            for count, member in enumerate(bundle, start=1):
                name = PurePosixPath(member.name)
                if (count > 100_000 or name.is_absolute() or ".." in name.parts
                        or len(member.name) > 1024 or not (member.isdir() or member.type in (tarfile.REGTYPE, tarfile.AREGTYPE))
                        or member.sparse):
                    raise InvalidBundle("Unsupported entry in application bundle.")
                path = directory.joinpath(*name.parts)
                if member.isdir():
                    path.mkdir(parents=True, exist_ok=True, mode=0o755)
                    continue
                size += member.size
                if size > EXTRACT_MAX or not name.parts:
                    raise InvalidBundle("Application bundle exceeds unpacking limits.")
                path.parent.mkdir(parents=True, exist_ok=True, mode=0o755)
                with bundle.extractfile(member) as source, path.open("xb") as out:
                    shutil.copyfileobj(source, out, 64 * 1024)
                path.chmod(0o755 if name == PurePosixPath("bin/app") else 0o644)
        with (directory / "bin/app").open("rb") as executable:
            header = executable.read(20)
        machine = {"x86_64": 62, "aarch64": 183}.get(platform.machine())
        if (len(header) != 20 or header[:6] != b"\x7fELF\x02\x01"
                or int.from_bytes(header[18:20], "little") != machine):
            raise InvalidBundle("Bundle is not a matching native Linux application.")
    except (tarfile.TarError, EOFError, OSError) as exc:
        raise InvalidBundle("Could not extract the application bundle safely.") from exc


def systemctl(*args, required=True):
    result = subprocess.run(
        ["/usr/bin/systemctl", *args], check=False, stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=45,
    )
    if required and result.returncode:
        raise RuntimeError("systemd could not complete the service transition.")


def healthy(port, path, seconds=25):
    client = build_opener(ProxyHandler({}), check_in.NoRedirect())
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            with client.open(f"http://127.0.0.1:{port}{path}", timeout=2) as response:
                if response.status == 200:
                    return True
        except HTTPError as exc:
            exc.close()
        except OSError:
            pass
        time.sleep(0.5)
    return False


class Runtime:
    def __init__(self, repository):
        self.repository = repository
        self.root = APP_ROOT / str(repository)
        self.root.mkdir(mode=0o755, exist_ok=True)
        self.root.chmod(0o755)
        self.active_file = self.root / "active.json"
        self.switch_file = self.root / "switch.json"
        self.socket = f"devoption-app-{repository}.socket"
        self.proxy = f"devoption-app-proxy@{repository}.service"
        profile = CONFIG / "apps" / str(repository)
        settings = json.loads(read_private(profile.with_suffix(".json"), 4096, True))
        self.env = read_private(profile.with_suffix(".env"), 128 * 1024, True)
        self.port = settings["port"]
        self.ports = settings["candidate_ports"]
        self.health = settings.get("health_path", "/up")
        self.endpoint = observed_endpoint(settings.get("endpoint"))
        self.collect_logs = settings.get("application_logs") is True
        if (not isinstance(self.ports, list) or len(self.ports) != 2
                or any(type(port) is not int or not 1024 <= port <= 65535 for port in [self.port, *self.ports])
                or len(set([self.port, *self.ports])) != 3
                or not re.fullmatch(r"/[a-zA-Z0-9/_-]{0,120}", self.health)):
            raise ValueError("Invalid application profile.")

    def unit(self, slot):
        return f"devoption-app@{self.repository}-{slot}.service"

    def active(self):
        try:
            current = json.loads(self.active_file.read_bytes())
        except FileNotFoundError:
            return None
        if current["slot"] not in (0, 1) or current["port"] != self.ports[current["slot"]] or type(current["id"]) is not int:
            raise ValueError("The active slot does not match the profile.")
        return current

    def stage(self, job, package, slot):
        releases = self.root / "releases"
        releases.mkdir(mode=0o755, exist_ok=True)
        releases.chmod(0o755)
        release = releases / str(job["id"])
        systemctl("disable", "--now", self.unit(slot), required=False)
        if release.exists():
            shutil.rmtree(release)
        with tempfile.TemporaryDirectory(dir=releases) as temp:
            unpacked = Path(temp) / "app"
            unpacked.mkdir(mode=0o755)
            extract_bundle(package, unpacked)
            for base, _, _ in os.walk(unpacked):
                Path(base).chmod(0o755)
            unpacked.rename(release)
        slot_name = f"{self.repository}-{slot}"
        link = APP_ROOT / "slots" / slot_name
        stage = link.with_suffix(".next")
        stage.unlink(missing_ok=True)
        stage.symlink_to(release)
        stage.replace(link)
        env = self.env + f"\nSERVER_HOST=127.0.0.1\nSERVER_PORT={self.ports[slot]}\nAPP_DEBUG=false\nLOG_CHANNEL=stderr\n".encode()
        save(STATE / f"{slot_name}.env", env)

    def write_active(self, active):
        if active is None:
            self.active_file.unlink(missing_ok=True)
        else:
            save(self.active_file, json.dumps(active).encode(), 0o644)

    def cutover(self, candidate, old):
        socket_path = SYSTEMD / self.socket
        unit = ("[Unit]\nDescription=DevOption local application endpoint\n"
                f"[Socket]\nListenStream=127.0.0.1:{self.port}\nService={self.proxy}\n"
                "[Install]\nWantedBy=sockets.target\n").encode()
        if socket_path.exists() and socket_path.read_bytes() != unit:
            raise RuntimeError("Do not change the listen port of an existing application.")
        if not socket_path.exists():
            save(socket_path, unit, 0o644)
            systemctl("daemon-reload")
        save(self.switch_file, json.dumps({"old": old, "candidate": candidate}).encode())
        self.write_active(candidate)
        try:
            systemctl("enable", "--now", self.unit(candidate["slot"]))
            systemctl("enable", "--now", self.socket)
            systemctl("try-restart", self.proxy)
            if not healthy(self.port, self.health, 5):
                raise RuntimeError("The stable endpoint failed its post-switch health check.")
        except (RuntimeError, OSError, subprocess.TimeoutExpired):
            self.rollback(old)
            raise
        self.switch_file.unlink()
        if old is not None:
            systemctl("disable", "--now", self.unit(old["slot"]), required=False)
        retained = {str(candidate["id"]), str(old["id"]) if old else ""}
        for release in (self.root / "releases").iterdir():
            if release.name.isdecimal() and release.name not in retained:
                shutil.rmtree(release, ignore_errors=True)

    def rollback(self, old):
        self.write_active(old)
        if old is None:
            systemctl("disable", "--now", self.socket, required=False)
            systemctl("stop", self.proxy, required=False)
        else:
            systemctl("try-restart", self.proxy)
        self.switch_file.unlink(missing_ok=True)

    def recover(self):
        if self.switch_file.exists():
            interrupted = json.loads(self.switch_file.read_bytes())
            self.rollback(interrupted["old"])
            systemctl("disable", "--now", self.unit(interrupted["candidate"]["slot"]), required=False)

    def deploy(self, controller, job):
        self.recover()
        old = self.active()
        if old and old["id"] == job["id"]:
            if healthy(self.port, self.health, 5):
                systemctl("disable", "--now", self.unit(1 - old["slot"]), required=False)
                return "healthy"
            return "switch_failed"
        slot = 1 - old["slot"] if old else 0
        phase = "invalid_bundle"
        try:
            with tempfile.TemporaryDirectory(dir=STATE) as directory:
                package = inspect_bundle(controller, job, Path(directory))
                self.stage(job, package, slot)
            phase = "startup_failed"
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
                probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                probe.bind(("127.0.0.1", self.ports[slot]))
                probe.listen(1)
            systemctl("start", self.unit(slot))
            if not healthy(self.ports[slot], self.health):
                return phase
            systemctl("is-active", "--quiet", self.unit(slot))
            if controller.claim() != job:
                return "placement_changed"
            phase = "switch_failed"
            self.cutover({"id": job["id"], "slot": slot, "port": self.ports[slot]}, old)
            return "healthy"
        except InvalidBundle:
            return "invalid_bundle"
        except (URLError, TimeoutError):
            raise
        except (RuntimeError, OSError, subprocess.TimeoutExpired):
            return phase
        finally:
            active = self.active()
            if active is None or active["slot"] != slot:
                systemctl("disable", "--now", self.unit(slot), required=False)


def observed_endpoint(value):
    if not isinstance(value, str) or len(value) > 250 or any(ch.isspace() or ord(ch) < 32 for ch in value):
        return None
    try:
        parts = urlsplit(value)
        if not parts.hostname or parts.username is not None or parts.password is not None or parts.query or parts.fragment:
            return None
        _ = parts.port
        if parts.scheme == "https" or (parts.scheme == "http" and parts.hostname in ("localhost", "127.0.0.1", "::1")):
            return value
    except ValueError:
        pass
    return None


def node_resources():
    with Path("/proc/meminfo").open() as info:
        fields = {entry.partition(":")[0]: entry.partition(":")[2].strip() for entry in info}
    memory_total = int(fields["MemTotal"].split()[0]) * 1024
    memory_available = int(fields["MemAvailable"].split()[0]) * 1024
    disk = os.statvfs(APP_ROOT)
    return {
        "cpu_count": os.cpu_count() or 1,
        "load_millis": round(os.getloadavg()[0] * 1000),
        "memory_total": memory_total,
        "memory_used": memory_total - min(memory_available, memory_total),
        "disk_total": disk.f_blocks * disk.f_frsize,
        "disk_used": (disk.f_blocks - disk.f_bfree) * disk.f_frsize,
    }


def application_log(unit, private_env):
    def command(args):
        return subprocess.run(args, check=True, capture_output=True, timeout=4).stdout

    try:
        invocation = command(["/usr/bin/systemctl", "show", unit, "--value", "--property=InvocationID"]).strip()
        if not re.fullmatch(rb"[a-f0-9]{32}", invocation) or invocation == b"0" * 32:
            return ""
        rows = command(["/usr/bin/journalctl", "--quiet", "--no-pager", "--output=json", "--lines=40",
                        "_SYSTEMD_UNIT=" + unit, "_SYSTEMD_INVOCATION_ID=" + invocation.decode()])
    except (OSError, subprocess.SubprocessError):
        return ""
    sensitive = []
    for line in private_env.decode("utf-8", errors="replace").splitlines():
        key, sep, value = line.partition("=")
        value = value.strip().strip("'\"")
        if sep and len(value) >= 8 and re.search(r"(^|_)(KEY|TOKEN|PASSWORD|SECRET|CREDENTIALS?|DATABASE_URL|DSN)(_|$)", key):
            sensitive.append(value)
    messages = []
    for line in rows.splitlines()[-40:]:
        try:
            entry = json.loads(line)
            message = entry.get("MESSAGE") if isinstance(entry, dict) else None
        except (ValueError, TypeError):
            continue
        if not isinstance(message, str):
            continue
        for value in sorted(sensitive, key=len, reverse=True):
            message = message.replace(value, "[redacted]")
        message = re.sub(r"(?i)Bearer\s+[^\s,;]+", "Bearer [redacted]", message)
        message = "".join(ch if ch.isprintable() else " " for ch in message)
        messages.append(message[:1000])
    return "\n".join(messages).encode("utf-8")[-8192:].decode("utf-8", errors="ignore")


def report_observations(controller):
    try:
        sample = {"resources": node_resources(), "apps": []}
        for repo in sorted(APP_ROOT.iterdir()):
            if len(sample["apps"]) == 12:
                break
            if not repo.name.isdecimal() or not (repo / "active.json").exists():
                continue
            try:
                runtime = Runtime(int(repo.name))
                active = runtime.active()
                if active is None:
                    continue
                sample["apps"].append({
                    "deployment_id": active["id"],
                    "endpoint": runtime.endpoint,
                    "healthy": healthy(runtime.port, runtime.health, 2),
                    "logs": application_log(runtime.unit(active["slot"]), runtime.env) if runtime.collect_logs else None,
                })
            except (OSError, ValueError, KeyError, TypeError):
                continue
        controller.observe(sample)
    except HTTPError as exc:
        if exc.code != 404:
            print(f"Lab observations returned HTTP {exc.code}.", file=sys.stderr)
        exc.close()
    except (OSError, ValueError, KeyError, TypeError):
        print("Could not report deployment observations in this cycle.", file=sys.stderr)


def run(check_url, credentials):
    if os.geteuid() != 0:
        raise ValueError("Run the deployment worker as its prepared system service.")
    paths = [(APP_ROOT, 0o755), (APP_ROOT / "slots", 0o755), (STATE, 0o700)]
    for path, mode in paths:
        path.mkdir(mode=mode, exist_ok=True)
        path.chmod(mode)
    with (STATE / "lock").open("ab") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        for profile in APP_ROOT.iterdir():
            if profile.name.isdecimal() and (profile / "switch.json").exists():
                Runtime(int(profile.name)).recover()
        controller = Controller(check_url, credentials)
        receipt = STATE / "result.json"
        if receipt.exists():
            result = json.loads(receipt.read_bytes())
            try:
                controller.finish(result["id"], result["outcome"])
            except HTTPError as exc:
                if exc.code not in (404, 409):
                    raise
            receipt.unlink()
            return
        job = controller.claim()
        if job is None:
            report_observations(controller)
            return
        try:
            runtime = Runtime(job["repository_id"])
        except (OSError, ValueError, KeyError, TypeError):
            outcome = "profile_missing"
        else:
            outcome = runtime.deploy(controller, job)
        if outcome == "placement_changed":
            return  # Claim already recorded that this assignment is no longer eligible.
        save(receipt, json.dumps({"id": job["id"], "outcome": outcome}).encode())
        controller.finish(job["id"], outcome)
        receipt.unlink()
        print(f"Deployment #{job['id']}: {outcome}")


def proxy(repository):
    current = json.loads((APP_ROOT / str(repository) / "active.json").read_bytes())
    port = int(current["port"])
    if not 1024 <= port <= 65535:
        raise ValueError("Invalid application endpoint.")
    executable = "/usr/lib/systemd/systemd-socket-proxyd"
    os.execv(executable, [executable, f"127.0.0.1:{port}"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="mode", required=True)
    worker = sub.add_parser("run")
    worker.add_argument("--check-in-url", required=True)
    worker.add_argument("--credential-file", type=Path, required=True)
    listener = sub.add_parser("proxy")
    listener.add_argument("repository", type=int)
    args = parser.parse_args()
    try:
        if args.mode == "run":
            run(args.check_in_url, args.credential_file)
        else:
            proxy(args.repository)
    except HTTPError as exc:
        print(f"Lab deployment request returned HTTP {exc.code}.", file=sys.stderr)
        return 1
    except (OSError, ValueError, TypeError, KeyError, RuntimeError, subprocess.TimeoutExpired):
        print("The node could not complete deployment reconciliation. Check the service and root-owned configuration.",
              file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
