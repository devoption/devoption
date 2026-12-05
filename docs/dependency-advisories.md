# Dependency advisories

The required CI lint job installs `cargo-audit` **0.23.0** with its published
lockfile and audits the workspace `Cargo.lock` against the current
[RustSec database](https://github.com/RustSec/advisory-db). It fails on
vulnerabilities and all informational/yanked warnings except the explicit IDs in
[the audit configuration](../.cargo/audit.toml). Database/index acquisition errors
also fail the job. No target filtering or severity threshold hides findings.
The existing required `Rust and repository checks` gate includes this lint job;
no repository settings change is needed.

Run the same check locally with network access:

```sh
cargo install cargo-audit --version 0.23.0 --locked
cargo audit --deny warnings
```

This audits the platform workspace lockfile, including transitive and target-only
dependencies. It does not audit hosted user repositories or the separate example
lockfiles. It detects published advisories, not every vulnerability or reachable
exploit. Existing signed release packets are historical immutable artifacts and
are not rewritten by a workspace dependency update.

## Review on 2026-12-03

Issue [#473](https://github.com/devoption/devoption/issues/473) was checked against
RustSec database commit `9afcb8773b181437b23d6cb3bed67e416adb0e66` and workspace
source `3177fd0`. The current report supersedes the issue's original count:
19 vulnerability matches, three informational warnings and one yanked package.
The following upgrades remove matches rather than suppressing their advisories.

| Dependency | Previous → selected | Advisory IDs |
| --- | --- | --- |
| Wasmtime, WASI and WASI-HTTP | 49.0.4 → 49.0.7 together | RUSTSEC-2026-0420, -0421, -0422, -0423, -0424, -0566, -0567, -0568, -0569, -0570, -0571, -0572, -0573, -0587 |
| pulldown-cmark | 0.13.4 → 0.13.6 | RUSTSEC-2026-0414, -0433 |
| url | 2.5.8 → 2.5.9 | RUSTSEC-2026-0592 |
| rustix | 1.1.5 → 1.1.6 | RUSTSEC-2026-0486 (unsound) |
| Tokio | 1.53.2 → 1.53.3 | RUSTSEC-2026-0386 (unsound) |
| curve25519-dalek (via kryptering) | 5.0.0 → 5.1.0 | RUSTSEC-2026-0620 |
| pin-project-lite | 0.2.17 → 0.2.19 | Previous version yanked; no advisory ID |

Wasmtime remains on the existing major version and feature set. New local and
managed-node release manifests record `wasmtime-49.0.7`; existing immutable
manifests retain their recorded identity. The cluster adapter pins the updated
broker digest; install the matching pair together, since mixed versions are refused.
This is a source dependency update, not evidence of an installed-server upgrade or deployment. No ctutils advisory
matched this database/lockfile pair.

## Review on 2026-12-04

Issue [#482](https://github.com/devoption/devoption/issues/482) was checked
against RustSec database commit
`7720381ba9643c278c87f0a39c94c5e129d1522d` and workspace source `4fa422c`.
Seventeen advisories published that day against Wasmtime and WASI-HTTP 49.0.7
(RUSTSEC-2026-0629, -0631 through -0643 and -0646 through -0648), including
two critical Cranelift issues (RUSTSEC-2026-0634, RUSTSEC-2026-0637), fail
the required audit on branches cut from current `main`.

| Dependency | Previous → selected | Advisory IDs |
| --- | --- | --- |
| Wasmtime, WASI and WASI-HTTP | 49.0.7 → 51.0.1 together | RUSTSEC-2026-0629, -0631 through -0643, -0646 through -0648 |

Patched releases exist on the 50.x (`>=50.0.4`) and 51.x (`>=51.0.1`) lines;
51.0.1 is the newest stable. The bump crosses major versions but keeps the
same feature set, the WASI 0.2.4 app contract and the guest binding pins. The
runtime worker adapts to the upstream `ForbiddenHeaderFilter` API without
changing its header policy. New local and managed-node release manifests
record `wasmtime-51.0.1`; existing immutable manifests retain their recorded
identity. The cluster adapter pins the updated broker digest; install the
matching pair together, since mixed versions are refused. No new audit
exceptions were added to [the audit configuration](../.cargo/audit.toml).
This is a source dependency update, not evidence of an installed-server
upgrade or deployment.

## Exceptions and follow-up

Both exceptions were reviewed **2026-12-03** and must be reconsidered by
**2027-01-03**, or sooner when the affected dependencies/toolchain change.
Review dates are a maintainer process; cargo-audit does not enforce expiration.
IDs are global cargo-audit exceptions, so review every resolved copy when updating
these dependencies, and remove obsolete exceptions.

- [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html):
  `chrono` 0.4.45 is unmaintained and has no patched version. It is pulled through
  `saml-rs 0.8.0 → bergshamra → bergshamra-keys → tsp-ltv → chrono` with the
  selected RustCrypto backend. Disabling saml-rs default features already avoids
  its default backend but does not remove this chain. Keep the maintenance
  warning explicit rather than claiming the crate is fixed. Recheck saml-rs and
  bergshamra-keys/tsp-ltv releases for removal/replacement of chrono; replacing the
  SAML/cryptographic stack is outside this maintenance change.
- [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html):
  `curve25519-dalek` 4.1.3 remains through bergshamra-keys' ed25519-dalek 2.2.0 and
  x25519-dalek 2.0.1. Its affected AVX-512 backend requires **nightly**, whereas
  this repository pins **stable 1.99.0**. The advisory explicitly lists stable
  compilation as a workaround for 4.1.3. The separate 5.x copy is upgraded to
  5.1.0, not covered by this backend justification. Recheck the parent libraries
  for a compatible upgrade; a nightly/toolchain change invalidates this rationale.
  This exception is not a claim that arbitrary downstream build flags/toolchains
  are safe.

For each future finding, verify RustSec's affected/patched ranges and dependency
path, prefer a compatible fixed version, and rerun the documented checks. An
exception needs a specific reason, affected version, review date and next action;
do not add blanket severity, platform or package exclusions to make CI pass.
