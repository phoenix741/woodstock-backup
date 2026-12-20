To perform backups, you need to install an agent on your computer. Please download the agent
corresponding to your operating system.

After downloading, you will have a zip file containing the following:

- `woodstock-agent-x86_64-pc-windows-msvc.msi`: The installer.
- `config.yaml`: The configuration file for the agent.
- Certificates necessary for authentication.

Extract **the whole zip file** to a folder, then double-click the `.msi` file. The
installer imports the configuration placed next to it into
`C:\ProgramData\Woodstock`, installs the agent as a Windows service, opens the
firewall and schedules the automatic updates.

Once installed, delete the extracted folder: it holds the private keys of this
host.

## Configuration Options

The main configuration is done in the `config.yaml` file. Here are all the available options:

- `hostname`: The name that identifies this host on the server (defaults to system hostname)
- `bind`: The network address to bind to (default: "0.0.0.0:3657")
- `password`: Password for authentication with the server
- `secret`: The secret key for the client (defaults to a randomly generated 64-byte hexadecimal string)
- `backup_timeout`: Timeout for backup operations in seconds (default: 3600 seconds - 1 hour)
- `max_backup_seconds`: Maximum duration of a backup operation in seconds (default: 43200 seconds - 12 hours)
- `resolution_mode`: Connection method to the server - "Direct" (default), "Mdns" (if compiled with mDNS support), or "None"
- `mdns_interfaces`: Optional list of network interfaces to use for mDNS discovery
- `server`: Server address when using Direct mode (required if resolution_mode is Direct)
- `disable_restauration`: Set to true to disable restore capabilities for security reasons (default: false)
- `log_directory`: Directory where logs will be stored

You can also set the CLIENT_PATH environment variable to specify an alternative configuration directory.
