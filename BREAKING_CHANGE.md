# Upgrading from 2.0.0 to 2.1.0

Read this before upgrading. The first section is mandatory for every installation.

Nothing changes in the storage format of the pool: existing backups stay readable.

## Before the release reaches your agents

**Agents no longer update themselves from 2.0.0 to 2.1.0.** They keep running 2.0.0 until you upgrade
them by hand, see [Agents](#agents). 2.1.0 does not start with an empty `secret` (`secret: ""` in
`config.yaml`): check this setting first.

## Every installation

### 1. Save what a rollback would need

2.1.0 writes new backup statuses (`Cancelled`) in `hosts/<hostname>/backup.yml`. 2.0.0 cannot read
them: it treats such a file as an empty list and can then overwrite it.

```bash
cd /var/lib/woodstock   # your BACKUP_PATH
tar czf ~/woodstock-2.0.0-metadata.tar.gz config hosts/*/backup.yml
```

To go back to 2.0.0: stop the services, restore these files, purge the job queues as in step 2
(2.0.0 cannot read the jobs of 2.1.0 either), then start 2.0.0. Backups made with 2.1.0 are no longer
listed once the old `backup.yml` files are restored.

### 2. Purge the job queues

The job queue library (apalis) changed its storage format. A 2.1.0 worker crashes on a job queued by
2.0.0: it fails with `Missing attempts in metadata` and restarts.

1. Wait for the running backups and restores to finish.
2. Stop **every** Woodstock service (API, client API, worker, scheduler). Keep Valkey/Redis running.
3. Delete the queues.

With Docker Compose:

```bash
docker compose exec -T valkey sh -c \
  'for q in schedule nightly backup interactive maintenance; do
     valkey-cli --scan --pattern "$q:*" | xargs -r valkey-cli del
   done'
```

With a local Valkey or Redis:

```bash
for q in schedule nightly backup interactive maintenance; do
  redis-cli --scan --pattern "$q:*" | xargs -r redis-cli del
done
```

Jobs that were still queued are lost. Scheduled backups are planned again by the scheduler. Start
again any restore or maintenance task you had queued by hand.

(If you come from a 2.1.0 alpha, add `archive` to the list.)

### 3. Upgrade all server services together

Upgrade the API, client API, worker and scheduler to 2.1.0 at the same time, then start them.

## Scheduler

The scheduler no longer wakes up on a cron to scan every host. It starts a backup when a host comes
online, or sleeps until the next deadline. See [Scheduler](docs/website/doc/scheduler.md).

- `wakeupSchedule` in `config/scheduler.yml` is now ignored. You can remove it.
- **A host that cannot announce itself must be flagged.** A fixed-IP host that never registers
  through mDNS or the client API would no longer be backed up. Add to its `<hostname>.yml`:

  ```yaml
  noOnlineDetection: true
  ```

- **Restart the `scheduler` service after a configuration change** (new host, schedule, archive
  profile).

## Agents

2.0.0 agents keep working with a 2.1.0 server: the protocol changes are additions only (checked on
the protocol definition, not on a mixed installation). Upgrade them to get, among other things,
correct snapshot handling when a backup is cancelled.

### Windows

The agent is now installed by an `.msi`, which also installs a separate program for automatic
updates. Install the first one by hand, once per computer: follow
[Upgrading from a zip installation](docs/website/doc/agent.md#upgrading-from-a-zip-installation-breaking-change).

### Automatic updates

- On Windows, choose them in the installer (`AUTOUPDATE=0` to refuse them).
- On Linux and FreeBSD, the agent no longer updates itself: use the `apt` or `pkg` packages.
- `auto_update` and `update_delay` in `config.yaml` are now ignored. You can remove them.

### Debian / Ubuntu packages

- The packages are renamed: `woodstock-client-rs` becomes `woodstock-client`, and
  `woodstock-cli-rs` becomes `woodstock-cli`. `apt upgrade` alone does not switch to the new name.
- The apt repository moved from `bookworm` to `trixie`. The `bookworm` one receives no more updates.
- The service is now `woodstock-client.service`.

```bash
sudo cp /etc/woodstock/config.yaml ~/woodstock-agent-config.yaml
# Edit your apt source for the ShadowareOrg repository: replace "bookworm" with "trixie"
sudo apt update
sudo apt install woodstock-client        # replaces woodstock-client-rs
sudo apt install woodstock-cli           # only if you had woodstock-cli-rs
# Check that /etc/woodstock/config.yaml still holds your settings; restore the copy if not
sudo systemctl enable --now woodstock-client
systemctl status woodstock-client
```

### Agent configuration

An empty `secret:` in `config.yaml` is now refused and the agent does not start. Remove the line to
get a random secret, or set a value.

## Docker images and builds

- The images are based on Debian `trixie` instead of `bookworm`.
- If you build the image yourself, the `FEATURES` build argument is replaced by `CARGO_ARGS`.
- Building from source now needs Rust 1.95 or later, and, for the web interface, Node 22.22.2+ or
  24.15+.
- The `docker-compose.yml` at the root of the repository is a development setup: it now turns
  authentication on (`OIDC_ENABLED=true`) against a test Keycloak. Do not copy it as is.

## New, optional

Nothing to do to keep the previous behaviour.

- **Login with OpenID Connect**, disabled by default. Once enabled, only admins see hosts that have
  no `owners`, and pool statistics, maintenance and archiving are admin-only. `/metrics` stays open.
  See [Authentication](docs/website/doc/authentication.md).
- **Blackout windows** for backups, see [Scheduler](docs/website/doc/scheduler.md).
- **Server packages** for Debian ([guide](docs/website/doc/installation-debian.md)) and FreeBSD
  ([guide](docs/website/doc/installation-freebsd.md)).

## Library upgrades and their consequences

| Upgrade | Consequence |
| ------- | ----------- |
| apalis 0.7 → 1.x | Queues must be purged (see above). `apalis-cron` is no longer used. |
| redis 0.32 → 1.x | None for users. The new 500 ms response timeout is disabled. |
| jsonwebtoken 12, rsa 0.10, sha3 0.12 | Empty agent `secret` refused. Existing keys and certificates stay valid. `sha3` no longer has its `asm` feature: pools using SHA3-256 may hash more slowly (not measured). |
| axum-server 0.9, utoipa 6, utoipa-swagger-ui 10, zip 9, async_zip | None expected. |
| self_update | Removed: agents no longer update themselves (see above). |
| cron 0.17 | None: cron expressions keep the same meaning. |
| sysinfo, fuser, mdns-sd, if-addrs, dns-lookup, nix, dirs, lru | Disk statistics and server uptime now report an error when the system cannot provide them. Building needs Rust 1.95. |
| windows, windows-sys 0.101, tracing-etw 0.3 | None expected. Compiled for Windows, not run on it. |
| Vite 8, unplugin-vue-markdown 32, markdown-it-prism 4 | None for users. |
| graphql-codegen 8 / client-preset 7, TypeScript 6, Node types 26 | Developers only. Regenerate with `npm run generate`. |
| npm-run-all2 9, @semantic-release/changelog 7 and git 11 | Developers and CI: Node 22.22.2+ or 24.15+. |

Not upgraded yet, because a dependency does not accept them: `@apollo/client` 4, `graphql` 17,
`mermaid` 13, TypeScript 7.
