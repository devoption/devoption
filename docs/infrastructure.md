# Application infrastructure

Open **Admin → Infrastructure** to create an application cluster. The catalog is independent of the machine hosting DevOption and the workers running builds. It does not create cloud resources or install software on hosts.

## Ownership and placement

- **Shared** clusters are closed by default. A system administrator grants access to a specific project or to projects owned by a specific organization. Organization grants match the owning organization and do not extend automatically to child organizations.
- **Organization-owned** clusters are available only to projects owned by that organization.
- **Project-owned** clusters are available only to the owning project.

Project managers can open **Deployment targets** from their project and see eligible clusters, not the other projects, grants, or node identities on shared infrastructure. A grant does not give project managers permission to change a cluster or enroll nodes. No fallback placement is implied.

Clusters can start with one node and have more added later. This deployment workflow supports exactly one non-revoked node per target. Node counts do not indicate scheduling, failover, or replicated storage.

## Enroll a prepared node

1. In a cluster, add the node with its Linux architecture. Adding a node creates only a catalog record.
2. Select **Issue invitation**. The invitation is tied to that node ID, shown once, and valid for 15 minutes. Use it only on the prepared host.
3. On the host, run the command shown with the invitation using the repository's [node helper](../ops/infrastructure-node/check-in.py). Enter the invitation at the prompt, not as a command-line argument:

   ```sh
   python3 check-in.py enroll --url https://workspace.example.com/api/v1/infrastructure/nodes/123/enroll --credential-file ./devoption-node.json
   python3 check-in.py check-in --credential-file ./devoption-node.json
   ```

   Use a private directory owned by the node's service account. The helper writes a new owner-only file and refuses to replace credentials. Configure a local timer to run the check-in command every minute. The helper does not install or run a service by itself.

The API requires HTTPS, except for requests to loopback in local development. The helper verifies the server certificate and does not follow redirects. The server consumes the invitation on enrollment and returns a 30-day credential for that node alone. It stores hashes, not the raw credentials. The check-in endpoint accepts no host-supplied readiness or inventory fields. A recent authenticated check-in means **Connected**, not that the node is ready to run workloads.

To rotate a credential, issue a new invitation and enroll into a new file. Once redeemed, the old credential no longer works. Point the timer to the new file. **Revoke** invalidates the current credential and any outstanding invitation. If an enrollment response is lost, issue a new invitation instead of reusing the old one.

Cluster creation, placement grant changes, node registration, invitation issuance, enrollment, and revocation are recorded in the activity feed. Check-ins update connectivity only. The feed never records invitations or credentials. This is a catalog and check-in protocol, not a command channel.


## Deploy an application release

A repository manager can open **Releases**, select a published release with a promoted signed Linux application bundle, and select a target under **Deployments**. The target needs exactly one connected node with a recently polling deployment service and an architecture matching the existing bundle. A publish or a merge never starts a deployment. The platform picks the matching ARM64 or x86-64 package and queues its exact signed digest, without a rebuild. Older releases with one package are available only on a matching node. Library crates and releases without a package cannot be deployed.

### Prepare the deployment service

On an enrolled Linux systemd node with Python 3, OpenSSL, and `/usr/lib/systemd/systemd-socket-proxyd`, copy the helpers and units from `ops/infrastructure-node`. These commands are run on the prepared node from an operator-reviewed copy of that directory:

```sh
sudo install -d -m 0755 /usr/local/lib/devoption-node /var/lib/devoption-apps
sudo install -d -m 0700 /etc/devoption-node /etc/devoption-node/apps
sudo install -m 0644 check-in.py deploy.py /usr/local/lib/devoption-node/
sudo install -m 0644 systemd/*.service systemd/*.timer /etc/systemd/system/
```

Obtain the existing pipeline worker's public signing key through a trusted operator channel and install it at `/etc/devoption-node/pipeline-signer.pem`. The worker verifies the signed provenance with this pinned key, checks the package digest and size, and rejects unsafe archive entries or an incompatible executable. Do not use a key downloaded along with the release as the trust anchor.

Create a root-owned, mode `0600` file at `/etc/devoption-node/deployment.env`. Set the check-in URL to the exact enrolled node URL and the credential file to the existing private file. If the local Lab uses a private CA, scope its trust to this service using `SSL_CERT_FILE`.

```ini
DEVOPTION_CHECK_IN_URL=https://workspace.example.com/api/v1/infrastructure/nodes/123/check-in
DEVOPTION_NODE_CREDENTIAL_FILE=/var/lib/devoption-node/credentials.json
```

For each allowed application on the node, create two root-owned, mode `0600` files. Use the numeric **repository ID** shown in **Deployments**, not the project ID.

- `/etc/devoption-node/apps/REPOSITORY_ID.json` holds a stable loopback port and two unused loopback candidate ports, all distinct and reserved for this repository. For example, `{"port":8080,"candidate_ports":[8081,8082],"health_path":"/up"}`.
- `/etc/devoption-node/apps/REPOSITORY_ID.env` holds app-only runtime configuration. The service starts `bin/app` without arguments and supplies the Laravel Rust loopback host and candidate port. Prepare application keys, external database access, and any necessary migrations separately. The release files are read-only to the app and the deployer does not run migrations.

With the per-app configuration in place, start polling independently of the check-in timer:

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now devoption-node-deploy.timer
```

Deploy from the release page. When the candidate's health endpoint returns 200, the node switches the stable local endpoint and verifies it before stopping the previous service. If startup fails, the previous service is left in place. A failed switch restores the previous route. Start an older release from its release page to redeploy it. A node restart retries an interrupted assignment with the same release digest. If the node is offline, Lab cannot inspect or stop a service running there.

Use a separate reverse proxy for public DNS/TLS if required. The deployment endpoint is loopback-only by default. The release page shows deployment progress, observed health, and an optional tail from the active application service. For the complete journal on the host, use `journalctl -u devoption-app@REPOSITORY_ID-0.service -u devoption-app@REPOSITORY_ID-1.service`. The worker starts only signed application bundles for the locally configured repositories, not arbitrary commands. This is a trusted workload MVP with no multi-node scheduling, persistent application storage management, or automatic credential rotation.


### Observe a running deployment

The release page shows the node, architecture, pipeline, exact package digest, and health of the active deployment. **Admin → Infrastructure → cluster** shows each node's one-minute load, CPU count, memory and app-volume use. Samples update while the deployment worker is idle. They are snapshots, not a historical monitoring system. A stale or superseded deployment does not get an active app link.

On the node, add an optional `"endpoint"` to the existing app JSON profile to display **Open deployed app**. Use an HTTPS URL you control, or loopback HTTP for local development. For example, `"endpoint":"http://127.0.0.1:8080/"` works for someone with a loopback tunnel to the node. Registering the URL does not create a listener, DNS entry, TLS certificate, or tunnel.

Set `"application_logs": true` in the same profile to share the latest output from this application's current systemd invocation. Lab keeps one bounded snapshot per deployment (up to 40 lines / 8 KiB), not the host journal. Only repository managers with current access to the target see it. The node masks familiar credential values from that application's environment and bearer token strings. Only opt in when the app's logging is suitable for sharing. Restarting the app is not necessary to change these observation settings.

### Preview environments (planned)

Start with an explicit **Create preview** action from a passing branch or merge-request pipeline. Reuse its signed bundle by digest, even though the candidate is not a versioned release. Give each preview its own workload slot and URL, configurable expiry, and resource limits. Preview health and logs should use the same views as release deployments, with the branch or merge request visible in place of the release version. Use isolated preview configuration and storage, and clean up the service, route, and preview resources on expiry or merge-request closure. Preview environments must not share production credentials or become the production release target.
