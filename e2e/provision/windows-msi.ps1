# Guest-side helper around the agent MSI: install, uninstall, derive a newer one.
#
# ASCII only: PowerShell 5.1 reads a .ps1 without BOM as ANSI.
#
#   -Action install   -Msi <path> [-Options 'AUTOUPDATE=0'] -Log <path>
#   -Action uninstall [-Options 'REMOVEDATA=1'] -Log <path>
#   -Action derive    -Msi <path> -Out <path> -Bump <n> [-BreakService]
#
# install and uninstall exit with the exit code of msiexec.
param(
    [Parameter(Mandatory)][ValidateSet('install', 'uninstall', 'derive')][string]$Action,
    [string]$Msi,
    [string]$Options = '',
    [string]$Log,
    [string]$Out,
    [int]$Bump = 1,
    [switch]$BreakService
)
$ErrorActionPreference = 'Stop'

function Invoke-Msiexec([string]$Arguments) {
    # Same options as the updater (client-rs/src/update/commands.rs).
    $p = Start-Process msiexec.exe -ArgumentList "$Arguments /quiet /norestart /l*v `"$Log`" $Options" -Wait -PassThru
    Write-Output "msiexec exit code: $($p.ExitCode)"
    exit $p.ExitCode
}

# The Windows Installer objects carry no type information PowerShell can use.
function Invoke-Com($Object, [string]$Kind, [string]$Name, [object[]]$Arguments) {
    $Object.GetType().InvokeMember($Name, $Kind, $null, $Object, $Arguments)
}

function Update-Rows($Database, [string]$Query, [scriptblock]$Change) {
    $view = Invoke-Com $Database 'InvokeMethod' 'OpenView' @($Query)
    Invoke-Com $view 'InvokeMethod' 'Execute' $null | Out-Null
    $record = Invoke-Com $view 'InvokeMethod' 'Fetch' $null
    if (-not $record) { throw "no row for: $Query" }
    & $Change $record
    # 4 = msiViewModifyReplace, the only mode able to change a primary key.
    Invoke-Com $view 'InvokeMethod' 'Modify' @(4, $record) | Out-Null
    Invoke-Com $view 'InvokeMethod' 'Close' $null | Out-Null
}

function New-DerivedMsi {
    # What Windows Installer needs to see another, newer release: a new product,
    # a higher version, and upgrade bounds following that version. The files stay
    # those of the MSI under test.
    Copy-Item $Msi $Out -Force
    Set-ItemProperty $Out -Name IsReadOnly -Value $false
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $db = Invoke-Com $installer 'InvokeMethod' 'OpenDatabase' @($Out, 1)

    $view = Invoke-Com $db 'InvokeMethod' 'OpenView' @("SELECT ``Value`` FROM ``Property`` WHERE ``Property`` = 'ProductVersion'")
    Invoke-Com $view 'InvokeMethod' 'Execute' $null | Out-Null
    $current = Invoke-Com (Invoke-Com $view 'InvokeMethod' 'Fetch' $null) 'GetProperty' 'StringData' @(1)
    Invoke-Com $view 'InvokeMethod' 'Close' $null | Out-Null
    $v = [version]$current
    $next = "$($v.Major).$($v.Minor).$($v.Build + $Bump)"

    $properties = @{
        ProductVersion = $next
        ProductCode    = [guid]::NewGuid().ToString('B').ToUpper()
    }
    foreach ($name in $properties.Keys) {
        $value = $properties[$name]
        Update-Rows $db "SELECT ``Property``, ``Value`` FROM ``Property`` WHERE ``Property`` = '$name'" {
            param($r) Invoke-Com $r 'SetProperty' 'StringData' @(2, $value) | Out-Null
        }
    }

    $columns = '`UpgradeCode`, `VersionMin`, `VersionMax`, `Language`, `Attributes`, `Remove`, `ActionProperty`'
    Update-Rows $db "SELECT $columns FROM ``Upgrade`` WHERE ``ActionProperty`` = 'WIX_UPGRADE_DETECTED'" {
        param($r) Invoke-Com $r 'SetProperty' 'StringData' @(3, $next) | Out-Null
    }
    Update-Rows $db "SELECT $columns FROM ``Upgrade`` WHERE ``ActionProperty`` = 'WIX_DOWNGRADE_DETECTED'" {
        param($r) Invoke-Com $r 'SetProperty' 'StringData' @(2, $next) | Out-Null
    }

    if ($BreakService) {
        # The agent exits at once on an unknown option: a release that cannot start.
        Update-Rows $db 'SELECT `ServiceInstall`, `Arguments` FROM `ServiceInstall`' {
            param($r) Invoke-Com $r 'SetProperty' 'StringData' @(2, '--e2e-broken-release') | Out-Null
        }
    }

    # Package code: Windows Installer caches packages by it.
    $summary = Invoke-Com $db 'GetProperty' 'SummaryInformation' @(1)
    Invoke-Com $summary 'SetProperty' 'Property' @(9, [guid]::NewGuid().ToString('B').ToUpper()) | Out-Null
    Invoke-Com $summary 'InvokeMethod' 'Persist' $null | Out-Null
    Invoke-Com $db 'InvokeMethod' 'Commit' $null | Out-Null
    Write-Output $next
}

switch ($Action) {
    'install' { Invoke-Msiexec "/i `"$Msi`"" }
    'uninstall' {
        $product = @(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*' |
            Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq 'Woodstock Client Daemon' })
        if ($product.Count -ne 1) { throw "expected one installed product, found $($product.Count)" }
        Invoke-Msiexec "/x $($product[0].PSChildName)"
    }
    'derive' { New-DerivedMsi }
}
