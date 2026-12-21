#!/usr/bin/env bats
# The Windows agent as its MSI installs it (client-rs/wix/main.wxs).
#
# 30-certs runs the MSI, next to the enrollment bundle: without configuration
# the service cannot start and the installation is rolled back. It also checks
# that the agent then runs, listens and registers. What is left here is what the
# MSI put in place.

load test_helper

@test "the MSI installs without error (windows)" {
    skip_unless_client windows
    run cat "${RUN_DIR}/msi-install.txt"
    assert_output --partial "msiexec exit code: 0"
    run windows_installed_versions
    assert_output --regexp '^[0-9]+\.[0-9]+\.[0-9]+$'
}

@test "the agent and the updater are deployed under Program Files (windows)" {
    skip_unless_client windows
    run ssh_run windows "if (-not ((Test-Path 'C:\\Program Files\\Woodstock Backup\\ws_client_daemon.exe') -and (Test-Path 'C:\\Program Files\\Woodstock Backup\\ws_client_updater.exe'))) { exit 1 }"
    assert_success
}

# The C runtime is linked statically: a missing DLL shows here as an exit code.
@test "the updater starts on a bare Windows (windows)" {
    skip_unless_client windows
    run ssh_run windows "& 'C:\\Program Files\\Woodstock Backup\\ws_client_updater.exe' msi-version 2.1.0"
    assert_output "2.1.999"
}

@test "the console is deployed and starts (windows)" {
    skip_unless_client windows
    run ssh_run windows "& 'C:\\Program Files\\Woodstock Backup\\ws_client_console.exe' --version"
    assert_success
    assert_output --partial "2."
}

@test "the MSI imports the configuration placed next to it (windows)" {
    skip_unless_client windows
    run ssh_run windows "if ((Get-FileHash 'C:\\enroll\\rootCA.pem').Hash -ne (Get-FileHash 'C:\\ProgramData\\Woodstock\\rootCA.pem').Hash) { exit 1 }; if (-not (Test-Path 'C:\\ProgramData\\Woodstock\\config.yaml')) { exit 1 }"
    assert_success
}

# The folder holds the private keys of the host. The access list is compared by
# identifier, as names are localised: SYSTEM and the administrators only.
@test "the configuration is restricted to administrators and SYSTEM (windows)" {
    skip_unless_client windows
    run ssh_run windows "Get-Item 'C:\\ProgramData\\Woodstock', 'C:\\ProgramData\\Woodstock\\*.key' | ForEach-Object { (Get-Acl \$_.FullName).GetAccessRules(\$true, \$true, [Security.Principal.SecurityIdentifier]).IdentityReference.Value } | Sort-Object -Unique"
    assert_output "$(printf 'S-1-5-18\nS-1-5-32-544')"
}

@test "the service starts automatically (windows)" {
    skip_unless_client windows
    run ssh_run windows "(Get-Service woodstock_client_daemon).StartType"
    assert_output "Automatic"
}

# LocalSystem, like the root the Unix agents run as: the agent has to read
# arbitrary files and drive VSS.
@test "the service runs as LocalSystem (windows)" {
    skip_unless_client windows
    run ssh_run windows "(Get-CimInstance Win32_Service -Filter \"Name='woodstock_client_daemon'\").StartName"
    assert_output --partial "LocalSystem"
}

@test "the service points to the correct configuration directory (windows)" {
    skip_unless_client windows
    run ssh_run windows "(Get-CimInstance Win32_Service -Filter \"Name='woodstock_client_daemon'\").PathName"
    assert_output --partial 'ProgramData\Woodstock'
}

# Without it the server's gRPC connection is dropped before the agent sees it.
@test "the firewall rule exists (windows)" {
    skip_unless_client windows
    run ssh_run windows "if (-not (Get-NetFirewallRule -DisplayName 'Woodstock Client Daemon')) { exit 1 }"
    assert_success
}

@test "AUTOUPDATE=0 installs no scheduled task (windows)" {
    skip_unless_client windows
    run ssh_run windows "if (Get-ScheduledTask -TaskName WoodstockClientUpdater -ErrorAction SilentlyContinue) { exit 1 }"
    assert_success
}
