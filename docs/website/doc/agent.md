# Agent Installation

Woodstock Backup architecture relies on a central server communicating with agents installed on client machines. This page explains how to install and configure agents on different platforms.

## Overview

Woodstock Backup agents are responsible for:

- Analyzing local filesystems
- Creating filesystem snapshots when a supported backend is available
- Executing backup operations
- Restoring files (if enabled)
- Secure communication with the central server

## Snapshot-backed Backups

To improve consistency, the agent can read files from a snapshot instead of from the live filesystem.

Supported backends today:

- Linux: Btrfs snapshots
- Windows: VSS snapshots on local drive-letter volumes such as `C:\Data`

Current behavior:

- The agent automatically tries to create a snapshot when a compatible backend is available.
- If snapshot creation fails, the backup continues from the live filesystem and the agent logs the error.
- Snapshots are finalized after a successful backup, aborted during cleanup paths, and cleaned again on
   graceful shutdown or on the next authentication if a previous session left an orphaned snapshot.

Current limitations:

- Windows VSS support is limited to local drive-letter paths. UNC paths such as `\\server\share` cannot use VSS.
- Explicit per-job or per-share snapshot policy is not exposed yet in the server-side host configuration.

## Download

When you add a new host in the Woodstock Backup interface, the system automatically generates an installation package containing:

- `config.yaml`: The configuration file for the agent.
- Certificates needed for authentication.
- The Windows installer, or the agent executable, for your operating system (for some platforms).

Pre-built binaries and installers for all platforms are also published on the
[project's releases page](https://gogs.shadoware.org/ShadowareOrg/woodstock-backup/releases).

## Windows Installation

The Windows installer (`woodstock-agent-x86_64-pc-windows-msvc.msi`) installs the
agent as a service, opens the firewall and keeps the agent up to date.

The package downloaded from the server contains:

- `woodstock-agent-x86_64-pc-windows-msvc.msi`: the installer.
- `config.yaml`: the configuration file for this host.
- The certificates needed for authentication.

### Installation Steps

1. Extract **the whole package** to a folder. The installer imports the
   configuration and certificates placed next to it.
2. Double-click the `.msi` file, or run it silently from an administrator
   terminal:

   ```powershell
   msiexec /i C:\Downloads\myhost_client\woodstock-agent-x86_64-pc-windows-msvc.msi /quiet
   ```

3. Delete the extracted folder: it holds the private keys of this host.

The installer is not code signed, so Windows may show a warning. Smart App
Control, where it is turned on, may block the agent.

The installation is rolled back if the agent cannot start, typically because
the `.msi` was run without `config.yaml` and the certificates next to it.

| What | Where |
|------|-------|
| Programs | `C:\Program Files\Woodstock Backup` |
| Configuration, keys, logs | `C:\ProgramData\Woodstock` (administrators and SYSTEM only) |

An existing configuration is never overwritten. To change it, edit
`C:\ProgramData\Woodstock\config.yaml` as administrator, then restart the
"Woodstock Client Daemon" service.

### Upgrading from a zip installation (breaking change)

Earlier agents do **not** move to the installer by themselves: they stop finding
updates, and keep running the version they have. Install the first `.msi` by
hand, once per computer:

1. From an administrator terminal in the old folder, remove the old firewall
   rules: `.\ws_client_daemon.exe remove-fw-rule`.
2. Copy `config.yaml` and the `.pem` and `.key` files of the old folder next to
   the `.msi`.
3. Run the `.msi`. It replaces the old service.
4. Check that the host is backed up, then delete the old folder.

> **Warning**: if the old folder is `C:\ProgramData\woodstock` (Windows ignores
> case), it **is** the new data folder. Keep it, with its `config.yaml`,
> certificates and logs, and delete only `ws_client_daemon.exe`. Skip step 2.

The `auto_update` option of `config.yaml` no longer exists and is ignored. If you
had turned updates off, do it in the installer (see
[Automatic Updates](#automatic-updates)).

If `config.yaml` sets `log_directory`, check that it does not point to the old
folder.

On Linux and FreeBSD, the agent no longer updates itself either (breaking
change): use the `apt` or `pkg` packages, or replace the executable yourself.

### Automatic Updates

A scheduled task runs `ws_client_updater` once a day, and as soon as possible if
the computer was off. It is a program of its own: the agent only backs up and
restores.

- A stable version only moves to stable versions. A pre-release (alpha, beta)
  follows pre-releases until the next stable version.
- The SHA256 published with the release is checked before installing.
- The installation waits while a backup or a restore is running.
- If an installation fails, Windows restores the previous version. A version
  that failed three times is skipped.
- Logs are written to `C:\ProgramData\Woodstock\logs\updater.log.<date>`.

To turn automatic updates off, untick **Install updates automatically** in the
installer, or add `AUTOUPDATE=0` to a silent installation:

```powershell
msiexec /i C:\Downloads\myhost_client\woodstock-agent-x86_64-pc-windows-msvc.msi /quiet AUTOUPDATE=0
```

Later upgrades keep this choice. To change it without changing version, run the
`.msi` of the installed version with `REINSTALL=ALL` and `AUTOUPDATE=0` or
`AUTOUPDATE=1`:

```powershell
msiexec /i C:\Downloads\woodstock-agent-x86_64-pc-windows-msvc.msi /quiet REINSTALL=ALL AUTOUPDATE=1
```

### Uninstallation

Uninstall "Woodstock Client Daemon" from the Windows settings. The service, the
scheduled task and the firewall rule are removed; the configuration is kept.

To delete the configuration, keys and logs too, either run the `.msi` again,
choose **Remove** and tick the box, or run:

```powershell
msiexec /x C:\Downloads\woodstock-agent-x86_64-pc-windows-msvc.msi REMOVEDATA=1
```

### Without the installer

`woodstock-portable-x86_64-pc-windows-msvc.zip`, on the releases page, holds the
executables alone. Such an installation is **not updated automatically**. Run
`install-fw-rule` then `install-service`, with `--config-dir`, from an
administrator terminal.

## Linux Installation (Generic)

After downloading, you will have a zip file containing:

- `config.yaml`: The configuration file for the agent.
- `ws_client_daemon`: The executable for Linux.
- Certificates needed for authentication.

### Installation Steps

1. Extract the zip file contents to a folder of your choice. For example: `/opt/woodstock`.
2. Open a terminal with administrative privileges.
3. Navigate to the folder where you extracted the files:

```bash
cd /opt/woodstock
```

1. Make the daemon executable:

```bash
chmod +x ws_client_daemon
```

1. Create a systemd service file. Open a text editor with administrative privileges and create a file at `/etc/systemd/system/woodstock.service` with the following content:

```systemd
[Unit]
Description=Woodstock Backup Client
After=network.target

[Service]
ExecStart=/opt/woodstock/ws_client_daemon --config-dir /opt/woodstock
Restart=always
User=nobody
Group=nogroup

[Install]
WantedBy=multi-user.target
```

1. Reload the systemd daemon to recognize the new service and start it:

```bash
sudo systemctl daemon-reload
sudo systemctl enable woodstock.service
sudo systemctl start woodstock.service
```

The agent is now installed and running as a Linux service. It will automatically start with your computer and listen for instructions from the server.

## Linux Installation (Debian/Ubuntu)

After downloading, you will have a zip file containing:

- `config.yaml`: The configuration file for the agent.
- Certificates needed for authentication.

### Installation Steps

1. Extract the zip file contents to the `/etc/woodstock/` directory.
2. Open a terminal with administrative privileges.
3. Install the source package with the following commands:

```bash
sudo curl https://gogs.shadoware.org/api/packages/ShadowareOrg/debian/repository.key -o /etc/apt/keyrings/gitea-ShadowareOrg.asc
echo "deb [signed-by=/etc/apt/keyrings/gitea-ShadowareOrg.asc] https://gogs.shadoware.org/api/packages/ShadowareOrg/debian trixie main" | sudo tee -a /etc/apt/sources.list.d/gitea-shadowareorg.list
sudo apt update
```

1. Install the agent package:

```bash
sudo apt install woodstock-client
```

The agent is now installed and running as a Linux service. It will automatically start with your computer and listen for instructions from the server.

## Configuration

The main configuration is done in the `config.yaml` file. Here are all the available options:

| Option | Description | Default Value |
|--------|-------------|-------------------|
| `hostname` | The name that identifies this host on the server | System hostname |
| `bind` | The network address to bind to | "0.0.0.0:3657" |
| `password` | Password for authentication with the server | - |
| `secret` | The secret key for the client | Randomly generated 64-byte hexadecimal string |
| `backup_timeout` | Timeout for backup operations in seconds | 3600 (1 hour) |
| `max_backup_seconds` | Maximum duration of a backup operation in seconds | 43200 (12 hours) |
| `resolution_mode` | Connection method to the server - "Direct" (default), "Mdns" (if compiled with mDNS support), or "None" | "Direct" |
| `mdns_interfaces` | Optional list of network interfaces to use for mDNS discovery | - |
| `server` | Server address when using Direct mode (required if resolution_mode is Direct) | - |
| `disable_restauration` | Set to true to disable restore capabilities for security reasons | false |
| `xattr` | Set to true to enable backup of extended attributes on Linux and FreeBSD | false |
| `acl` | Set to true to enable backup of POSIX ACLs on Linux | false |
| `log_directory` | Directory where logs will be stored | Same as the configuration directory |
| `snapshot` | Snapshot preference flag in the client configuration schema | true |

> **Important**: `xattr` and `acl` default to `false` and the `config.yaml` shipped
> in the download bundle does not set them. Extended attributes and ACLs are
> therefore **not** backed up until you add them to the file yourself:
>
> ```yaml
> xattr: true
> acl: true    # Linux only; on FreeBSD this logs a warning at startup
> ```
>
> **Note**: snapshot support is already auto-detected by the current agent implementation. Keep `snapshot: true`.
> Explicit end-to-end disabling or per-job control is not fully wired yet.

You can also start the agent with the `--config-dir` parameter to specify an alternative configuration directory, or set the `CLIENT_PATH` environment variable.

## Command Line Options

The Woodstock Backup agent supports the following options:

| Option | Description |
|--------|-------------|
| `--config-dir <path>` | Specifies a custom configuration directory |
| `--version` | Displays the agent version |

Subcommands (availability depends on platform):

| Subcommand | Platform | Description |
|--------------|-----------|-------------|
| `install-service` | Windows | Installs the agent as a Windows service |
| `remove-service` | Windows | Removes the Windows service |
| `restart-service` | Windows | Restarts the Windows service |
| `run-service` | Windows | Runs the program as a Windows service |
| `install-fw-rule` | Windows | Creates necessary Windows firewall rules |
| `remove-fw-rule` | Windows | Removes Windows firewall rules |

## Troubleshooting

### Agent Unavailable

If the agent appears unavailable in the server interface:

1. Check that the service is running
   - Windows: Check Services Manager
   - Linux: `systemctl status woodstock.service`

2. Check log files in the configuration directory

3. Ensure certificates were properly installed

4. Verify that the firewall allows communications on necessary ports
   - TCP port 3657 (default)
   - UDP port 5353 (if mDNS is used)

### Snapshot Creation Fails

If backups on Windows or Linux do not use a snapshot:

1. Verify that the share path is on a supported local filesystem.
   - Windows VSS requires a local drive-letter path such as `C:\Data`.
   - UNC paths and network shares cannot be snapshotted through VSS.

2. Check the agent logs for messages similar to `Failed to create a snapshot for ...`.

3. On Windows, ensure the agent runs with sufficient privileges and that the VSS service is available.

4. If snapshot creation still fails, the backup should continue from the live filesystem.

### `ws_client_daemon.exe` Fails to Start with No Error Message (Windows)

If `ws_client_daemon.exe` exits immediately with status `0xC0000135` and no
message, the process could not load `VCRUNTIME140.dll`. Install the
[Visual C++ Redistributable 2015-2022 (x64)](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist).

### `config.yaml` Rejected with "missing field `password`" (Windows)

`Set-Content -Encoding utf8` in Windows PowerShell 5.1 writes a leading UTF-8
BOM by default. Older agent builds passed that BOM straight into the YAML
parser, which corrupted the first key and produced a confusing "missing
field" error even though the field was present in the file. Current builds
strip a leading BOM automatically; if you still hit this, re-save
`config.yaml` without a BOM (e.g. `Set-Content -Encoding ascii`) or upgrade
the agent.
