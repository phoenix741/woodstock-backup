# Windows updates through an MSI, applied by a separate Updater

On Windows, the Agent used to replace its own executable while running. On 2026-09-25 this left a Host without any executable: missed daily checks were replayed back to back, the restart did not wait for a 43 s shutdown, and the process ended while its executable had been moved away but not yet replaced. The Agent therefore no longer updates itself: a separate, short-lived Updater, run daily by a scheduled task, hands a new MSI to Windows Installer, which stops the service, replaces the files and rolls back on failure.

## Considered Options

- **Fix the self-replacement** (skip missed checks, wait for the real shutdown). Less work, but still no rollback, and the Agent keeps two responsibilities.
- **Inno Setup.** Simpler configuration import and version numbers, but no transactional rollback, which is what the incident lacked.
- **Automatic migration of existing Hosts to the MSI.** Rejected: the Agent would have to remove its own service before knowing whether the MSI installs, for a migration that happens only once.

## Consequences

- The MSI ships the Agent, the Updater and, later, the graphical interface at one version. The Updater exits once the installer is started, so the MSI can replace it too and no second updater is needed.
- Existing Windows Hosts must install the first MSI by hand. From that release on, published archives no longer contain `binaries` in their names, so that older Agents find nothing to install instead of repeating the incident.
- Windows Installer compares only three version fields, so the third one encodes the patch and the pre-release: `patch × 1000 + N` for alpha N, `+ 400 + N` for beta N, `+ 999` for a stable release. The installed programs list shows that number, not the real version.
- Programs live in `Program Files`; configuration, keys and logs live in `C:\ProgramData\Woodstock`, restricted to administrators and SYSTEM. An update never touches them.
- Packages are not code-signed, as no free certificate could be obtained. The Updater checks the published SHA-256, which detects corruption but not a compromised release server.
- Linux and FreeBSD Agents lose their built-in update as well and rely on the system packages.
