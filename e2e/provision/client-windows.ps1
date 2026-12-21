# Guest-side: turn a bare Windows VM into a Woodstock client.
#
# The agent itself is not installed here: its MSI rolls back when the service
# cannot start, which needs the enrollment bundle. tests/30-certs.bats installs
# it with the bundle next to it, as a user does.
#
# No Visual C++ redistributable either: the agent links the C runtime
# statically, and this VM is where that gets checked on a bare Windows.
#
# The lab NIC is configured here, every boot, by MAC — not baked into the
# image (see the "=== lab NIC ===" section below for why the image can't do
# this itself under Packer).
#
# Environment:
#   LAB_IP     static address to assign to the lab NIC
#   HOSTNAME_  name to report to the server (must match hosts.yml)

$ErrorActionPreference = 'Stop'

$hostName = $env:HOSTNAME_
if (-not $hostName) { throw 'HOSTNAME_ is required' }

$dataDir    = 'C:\e2e'
$toolsDir   = 'C:\e2e-tools'

Write-Host '=== clock ==='
# QEMU presents the RTC in UTC, but the image installed itself on the default
# Pacific timezone, so Windows read that UTC value as Pacific local time and its
# own idea of UTC ended up SEVEN HOURS ahead. Every token the server issued then
# looked expired to the agent:
#
#   ERROR woodstock_client_rs::server: Failed to authenticate: ExpiredSignature
#
# The agent retries authentication before it binds, so the symptom is not just a
# failed backup: nothing ever listens on 3657 either. Both assertions failed
# from this single cause.
#
# Two steps, and both are needed. Set-TimeZone alone fixes nothing: Windows
# stores the system time in UTC and derives local time from the zone, so
# changing the zone moves the displayed local time and leaves the wrong UTC
# untouched. Set-Date is what actually corrects it. Setting the zone to UTC as
# well is what keeps it correct across a reboot, since the RTC it re-reads is
# UTC.
Set-TimeZone -Id 'UTC'
if ($env:HOST_UTC) {
    $t = [DateTime]::ParseExact($env:HOST_UTC, 'yyyy-MM-ddTHH:mm:ssZ',
                                [Globalization.CultureInfo]::InvariantCulture,
                                [Globalization.DateTimeStyles]::AdjustToUniversal -bor
                                [Globalization.DateTimeStyles]::AssumeUniversal)
    Set-Date -Date $t.ToLocalTime() | Out-Null
}
Write-Host "guest UTC is now $((Get-Date).ToUniversalTime().ToString('yyyy-MM-dd HH:mm:ss'))"

Write-Host '=== lab NIC ==='
# NOT already configured, despite what this file used to assume: that was
# true for images/build-windows.sh (its own qemu invocation included the lab
# NIC at build time, matching what setup.ps1's MAC-based Get-NetAdapter
# lookup expected to find), but is not true of images/packer/windows/ —
# Packer's own build VM only ever has the one NIC it manages for its own
# communicator, so setup.ps1's lab-NIC block silently finds nothing
# ("WARNING: no lab NIC found" in every build transcript) and never runs.
# vm_start (lib/qemu.sh) only attaches the second, lab-segment NIC at
# *runtime* — so this is where its static IP has to be set, every boot, not
# once at image build time.
#
# DHCP has to be disabled before the static IP goes on, not after: left
# enabled (the default), the DHCP client keeps retrying in the background on
# this interface — there is no DHCP server on the multicast lab segment, so
# it falls back to an APIPA 169.254.x.x address and never installs the
# on-link route the static IP's /24 needs. Confirmed empirically: with DHCP
# left on, Get-NetRoute showed only broadcast/multicast/APIPA routes on this
# interface, no 10.66.0.0/24 route, and the agent's registration POST to the
# server went out the *other* NIC's default route instead — wrong
# destination, silently, not a timeout.
$lab = Get-NetAdapter | Where-Object { $_.MacAddress -like '52-54-00-E2-E1-*' }
if ($lab) {
    Set-NetIPInterface -InterfaceIndex $lab.ifIndex -Dhcp Disabled
    Get-NetIPAddress -InterfaceIndex $lab.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Remove-NetIPAddress -Confirm:$false -ErrorAction SilentlyContinue
    New-NetIPAddress -InterfaceIndex $lab.ifIndex -IPAddress $env:LAB_IP `
        -PrefixLength 24 -ErrorAction SilentlyContinue | Out-Null
    Set-NetFirewallProfile -Profile Domain,Public,Private -Enabled True
    Write-Host "lab interface $($lab.Name) = $($env:LAB_IP)"
} else {
    Write-Warning 'no lab NIC found'
}

Write-Host '=== hostname ==='
# Renaming needs a reboot to take effect in Windows itself, but the agent
# reports the name from config.yaml, which is what the server matches on.
if ((Get-CimInstance Win32_ComputerSystem).Name -ne $hostName) {
    Rename-Computer -NewName $hostName -Force -ErrorAction SilentlyContinue
}

Write-Host '=== no OneDrive ==='
# It updates itself after the first logon and writes hundreds of MB under
# C:\Users, which is backed up: the second backup would no longer be small.
Get-ScheduledTask -TaskName 'OneDrive*' -ErrorAction SilentlyContinue |
    Unregister-ScheduledTask -Confirm:$false -ErrorAction SilentlyContinue
Get-Service -Name 'OneDrive*' -ErrorAction SilentlyContinue |
    Set-Service -StartupType Disabled -ErrorAction SilentlyContinue
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' `
    -Name 'OneDrive*' -ErrorAction SilentlyContinue
Get-Process -Name 'OneDrive*', 'FileCoAuth' -ErrorAction SilentlyContinue |
    Stop-Process -Force -ErrorAction SilentlyContinue

Write-Host '=== generate the data to back up ==='
New-Item -ItemType Directory -Force -Path $toolsDir | Out-Null
Copy-Item 'C:\packages\gen-testdata.ps1'  $toolsDir -Force
Copy-Item 'C:\packages\gen-checksums.ps1' $toolsDir -Force
& (Join-Path $toolsDir 'gen-testdata.ps1') $dataDir

Write-Host '=== ready ==='
