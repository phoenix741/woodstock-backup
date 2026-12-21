# Client & Agent (`client-rs`)

The `client-rs` agent is a standalone binary designed to run on target machines. It prioritises minimal resource usage at rest and maximum performance during backups.

## Binaries

* **`ws_client_daemon`**: Main daemon — passive gRPC server waiting for orders from the `job_worker`.
* **`ws_client_console`**: Interactive local administration console.
* **`ws_client_updater`**: Updater of a Windows Host — short-lived program, separate from the agent.

## Agent Architecture

The agent operates in "passive gRPC server" mode. It listens on a configurable TCP port and waits for instructions from the central Woodstock server.

### Internal Components

1. **gRPC Server (`src/server.rs`)**
    * Implements the `WoodstockClientService` trait defined in `woodstock.proto`.
    * Exposed methods:
      * `ping()` — Connectivity check.
      * `authenticate()` — JWT authentication (signed token, sessions with configurable timeout).
      * `execute_command()` — Execute commands on the target machine.
      * `synchronize_file_list()` — Bidirectional streaming of file metadata (scan + change journal).
      * `get_chunk_hash()` — Request file hashes for deduplication.
      * `get_chunk()` — Stream data blocks to the `job_worker`.
      * `restore_file()` — Receive and restore files (bidirectional streaming).
      * `close_backup()` — Signal end of backup session.

2. **Authentication (`src/authentification.rs`)**
    * JWT session management with `HashMap<String, Arc<Mutex<ContextData>>>`.
    * Configurable token expiration validation, backup timeout, and maximum session duration.

3. **Snapshot Manager (`src/storage/snapshots/`)**
    * Before any file read operation, the agent attempts to create a consistent snapshot.
    * **Linux (Btrfs)**: `btrfs.rs` driver — Implemented. Creates a read-only snapshot via `btrfs subvolume snapshot`. Optional sudo support.
    * **Windows (VSS)**: `vss.rs` driver — Implemented. Supports local drive-letter volumes (e.g. `C:\`, `D:\`). UNC paths (`\\server\share`) are not supported.
    * **Linux (ZFS)**: Not yet implemented (planned).
    * `FileSystemAccessor` (`src/storage/accessor.rs`): Unified abstraction managing path redirections to the mounted snapshot.

4. **File Scanner (`src/scanner/`)**
    * `file_browser.rs`: Recursive directory traversal (with configurable inclusions/exclusions).
    * `file_reader.rs`: Content extraction and chunk hash computation.
    * `file_writer.rs`: File restoration with preservation of permissions and timestamps.
    * `metadata/`: Portable OS metadata abstraction:
      * `unix.rs`: POSIX permissions, ownership, timestamps.
      * `windows.rs`: Windows equivalents.
      * `acl/`: POSIX ACLs (Linux, feature `acl`) and Windows stub.
      * `xattr/`: Extended attributes (Linux, feature `xattr`) and Windows stub.

5. **Server Discovery (`src/resolve/`)**
    * `direct.rs`: Direct connection via IP address/hostname.
    * `mdns.rs`: Automatic discovery via **mDNS** (feature `mdns`, enabled by default).

6. **Activity (`src/activity.rs`)**
    * While requests are running, and ten minutes after the last one (or until `close_backup`), the agent holds a shared lock on `<config_dir>/agent.busy`, so that no update interrupts a backup or a restore.

## Windows Updates

The agent contains no update code ([ADR 0001](../adr/0001-windows-updates-through-msi-and-separate-updater.md)). A scheduled task runs `ws_client_updater` (`src/updater_main.rs`), which lives in `src/update/`:

* `release.rs` — choice of the release (stable or pre-release channel) and SHA256 verification.
* `runner.rs` — one run of the updater, over the `UpdateHost` trait (`windows.rs` implements it).
* `state.rs` — `updates/state.json`: daily check, postponement, failed versions (abandoned after three attempts).
* `version.rs` — MSI version of a Woodstock version (`ws_client_updater msi-version`, used by the CI).
* `commands.rs` — `msiexec` arguments and scheduled task definition.
* `config_import.rs` — import of the configuration placed next to the MSI.

The MSI (`wix/main.wxs`) calls the updater for `register-task`, `unregister-task` and `import-config`. Its `AUTOUPDATE` property (`1` by default, remembered in `HKLM\SOFTWARE\Woodstock Backup`) decides whether the scheduled task exists: the agent configuration has no update option. It is built with WiX 7 ([ADR 0002](../adr/0002-windows-installer-built-with-wix-7.md)), pinned in `.config/dotnet-tools.json`, and needs a .NET SDK. From `client-rs/`, after a release build for `x86_64-pc-windows-msvc`, in PowerShell:

```powershell
dotnet tool restore
$wix = (Get-Content ../.config/dotnet-tools.json -Raw | ConvertFrom-Json).tools.wix.version
dotnet wix extension add -acceptEula wix7 "WixToolset.Util.wixext/$wix" "WixToolset.Firewall.wixext/$wix" "WixToolset.UI.wixext/$wix"
$release = "../target/x86_64-pc-windows-msvc/release"
$msiVersion = & "$release/ws_client_updater.exe" msi-version 2.1.0
dotnet wix build -acceptEula wix7 wix/main.wxs -arch x64 -d "Version=$msiVersion" -d "CargoTargetBinDir=$release" -ext WixToolset.Util.wixext -ext WixToolset.Firewall.wixext -ext WixToolset.UI.wixext -pdbtype none -o ../target/wix/woodstock-agent-x86_64-pc-windows-msvc.msi
dotnet wix msi validate -acceptEula wix7 ../target/wix/woodstock-agent-x86_64-pc-windows-msvc.msi
```

`-acceptEula wix7` accepts the Open Source Maintenance Fee EULA of the WiX binaries: read it first (ADR 0002). Replace `2.1.0` with the version being built.

The names of the published files are a contract between `.gitea/workflows/on-release.yml`, `src/update/release.rs` and `server-rs/src/api/handlers/hosts.rs`.

## Secure Data Flow

When a file stream is requested by the server:

1. The server requests metadata via `synchronize_file_list` (streaming).
2. The server queries hashes with `get_chunk_hash` for deduplication.
3. For chunks absent from the Pool, the server calls `get_chunk`.
4. The agent opens the file on the snapshot (read-only via `FileSystemAccessor`).
5. The agent reads the data in blocks and streams it over the gRPC TLS channel.
6. Compression/decompression is handled server-side when writing to the Pool.

## Installation & Deployment

The agent is statically compiled (for Linux, using `musl`) with no external dependencies.
On Windows, the MSI installs it as a Windows Service (`src/service_host.rs` hosts it, `src/winserv.rs` manages it), with its data in `%ProgramData%\Woodstock` (`src/update/windows.rs`). The service reports `Running` only once the agent can serve, so that a failed start rolls an update back. On Linux, as a Systemd unit.

**Default Cargo features**: `mdns` (network discovery), `acl` (POSIX ACLs), `xattr` (extended attributes).
