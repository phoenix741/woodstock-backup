#!/usr/bin/env bats
# §5 Package upgrade — does a reinstall preserve local configuration?
#
# The mechanism being tested: dpkg only preserves local edits to files declared
# as conffiles; an ordinary file is overwritten on unpack. So the discriminating
# move is to *modify* /etc/woodstock/config.yaml and reinstall — with the
# conf-files declaration correct the edit survives, with the bug it used to have
# (pointing at config.yml, a file that never existed) it is silently lost.
#
# Asserting on a locally modified file matters: checking that the file merely
# still exists would pass either way.
#
# FreeBSD has no conffile concept; post-install.sh only copies the sample when
# config.yaml is absent, which is the equivalent guarantee.
#
# The reinstall itself is the shared precondition for every check below, not
# an assertion in its own right, so it runs once per client in setup_file.
# Windows goes through a real version change instead, see the end of the file.

load test_helper

_reinstall() {
    local client="$1"
    [[ "${client}" == "windows" ]] && return 0

    local cfg marker
    cfg="$(client_config_dir "${client}")/config.yaml"
    marker="e2e-upgrade-marker-$(date +%s%N)-${client}"
    state_set upgrade_marker "${client}" "${marker}"
    ssh_run "${client}" "printf '%s\n' '# ${marker}' >> ${cfg}" >/dev/null

    local pkg
    case "${client}" in
        debian)
            pkg="$(ssh_run debian "ls /tmp/packages/deb/woodstock-client_*.deb" 2>/dev/null | head -1)"
            state_set pkg_available "${client}" "$([[ -n "${pkg}" ]] && echo 1 || echo 0)"
            [[ -n "${pkg}" ]] || return 0
            if ssh_run debian "DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --reinstall '${pkg}'" \
                 > "${RUN_DIR}/upgrade-${client}.log" 2>&1; then
                state_set reinstall_ok "${client}" 1
            else
                state_set reinstall_ok "${client}" 0
                return 0
            fi
            ;;
        freebsd)
            pkg="$(ssh_run freebsd "ls /tmp/packages/pkg/woodstock-client-*.pkg" 2>/dev/null | head -1)"
            state_set pkg_available "${client}" "$([[ -n "${pkg}" ]] && echo 1 || echo 0)"
            [[ -n "${pkg}" ]] || return 0
            if ssh_run freebsd "env ASSUME_ALWAYS_YES=yes pkg add -f '${pkg}'" \
                 > "${RUN_DIR}/upgrade-${client}.log" 2>&1; then
                state_set reinstall_ok "${client}" 1
            else
                state_set reinstall_ok "${client}" 0
                return 0
            fi
            ;;
    esac

    # Leave the agent as the rest of the suite expects to find it.
    ssh_run "${client}" "$(client_restart_cmd "${client}")" >/dev/null 2>&1 || true
}

setup_file() {
    local client
    for client in ${CLIENTS}; do
        [[ "${client}" == "windows" ]] && continue
        _reinstall "${client}"
    done
}

@test "the client package is available for reinstall (debian)" {
    skip_unless_client debian
    [[ "$(state_get pkg_available debian 0)" == "1" ]]
}

@test "reinstall of debian client package" {
    skip_unless_client debian
    [[ "$(state_get reinstall_ok debian 0)" == "1" ]]
}

@test "modified configuration survives reinstall (debian)" {
    skip_unless_client debian
    [[ "$(state_get reinstall_ok debian 0)" == "1" ]] || skip "réinstallation non aboutie"
    run ssh_run debian "grep -qF '$(state_get upgrade_marker debian)' $(client_config_dir debian)/config.yaml"
    assert_success
}

# The certificates deployed at enrollment live in the same directory and are
# not owned by the package; losing them would break every later suite.
@test "the agent certificates are preserved (debian)" {
    skip_unless_client debian
    [[ "$(state_get reinstall_ok debian 0)" == "1" ]] || skip "réinstallation non aboutie"
    run ssh_run debian "test -s $(client_config_dir debian)/rootCA.pem"
    assert_success
}

@test "the agent restarts after reinstall (debian)" {
    skip_unless_client debian
    [[ "$(state_get reinstall_ok debian 0)" == "1" ]] || skip "réinstallation non aboutie"
    run retry 60 3 ssh_run debian "$(client_status_cmd debian)"
    assert_not_infra_failure
    assert_success
}

@test "the client package is available for reinstall (freebsd)" {
    skip_unless_client freebsd
    [[ "$(state_get pkg_available freebsd 0)" == "1" ]]
}

@test "reinstall of freebsd client package" {
    skip_unless_client freebsd
    [[ "$(state_get reinstall_ok freebsd 0)" == "1" ]]
}

@test "modified configuration survives reinstall (freebsd)" {
    skip_unless_client freebsd
    [[ "$(state_get reinstall_ok freebsd 0)" == "1" ]] || skip "réinstallation non aboutie"
    run ssh_run freebsd "grep -qF '$(state_get upgrade_marker freebsd)' $(client_config_dir freebsd)/config.yaml"
    assert_success
}

@test "the agent certificates are preserved (freebsd)" {
    skip_unless_client freebsd
    [[ "$(state_get reinstall_ok freebsd 0)" == "1" ]] || skip "réinstallation non aboutie"
    run ssh_run freebsd "test -s $(client_config_dir freebsd)/rootCA.pem"
    assert_success
}

@test "the agent restarts after reinstall (freebsd)" {
    skip_unless_client freebsd
    [[ "$(state_get reinstall_ok freebsd 0)" == "1" ]] || skip "réinstallation non aboutie"
    run retry 60 3 ssh_run freebsd "$(client_status_cmd freebsd)"
    assert_not_infra_failure
    assert_success
}

# The third §5 case — dpkg prompting when the shipped default changed too —
# needs a second .deb built locally with a bumped version and a different
# default config. Out of scope here: the harness installs the CI artifacts.
@test "dpkg merge prompt if delivered default also changes" {
    skip "exige un second paquet construit localement, non couvert par les artefacts CI"
}

# ─── Windows ─────────────────────────────────────────────────────────────────
# The upgrade the updater performs: a newer MSI handed to msiexec with the same
# options. The newer versions are derived from the MSI under test
# (provision/windows-msi.ps1), so they carry the same programs.
#
# Not covered: the updater finding and downloading a release, whose address is
# built into the program.

@test "the MSI upgrades the agent to a newer version (windows)" {
    skip_unless_client windows
    local marker="e2e-upgrade-marker-windows"
    run ssh_run windows "Add-Content -Path 'C:\\ProgramData\\Woodstock\\config.yaml' -Value '# ${marker}' -Encoding Ascii"
    assert_success

    run windows_msi -Action derive -Msi 'C:\enroll\agent.msi' -Out 'C:\enroll\newer.msi' -Bump 1
    assert_success
    state_set msi_newer windows "${output}"

    run windows_msi -Action install -Msi 'C:\enroll\newer.msi' -Log 'C:\enroll\upgrade.log'
    scp_from windows 'C:/enroll/upgrade.log' "${RUN_DIR}/logs/msi-upgrade.log" || true
    assert_not_infra_failure
    assert_success

    # A single entry: the old version is gone, not installed side by side.
    run windows_installed_versions
    assert_output "$(state_get msi_newer windows)"
    state_set msi_upgrade_ok windows 1
}

@test "the agent runs after the upgrade (windows)" {
    skip_unless_client windows
    [[ "$(state_get msi_upgrade_ok windows 0)" == "1" ]] || skip "upgrade failed"
    run retry 60 3 ssh_run windows "$(client_status_cmd windows)"
    assert_not_infra_failure
    assert_success
}

@test "the upgrade keeps the configuration and the certificates (windows)" {
    skip_unless_client windows
    [[ "$(state_get msi_upgrade_ok windows 0)" == "1" ]] || skip "upgrade failed"
    run ssh_run windows "if (-not (Select-String -Quiet -SimpleMatch 'e2e-upgrade-marker-windows' 'C:\\ProgramData\\Woodstock\\config.yaml')) { exit 1 }; if (-not (Test-Path 'C:\\ProgramData\\Woodstock\\rootCA.pem')) { exit 1 }"
    assert_success
}

@test "the upgrade remembers that automatic updates are off (windows)" {
    skip_unless_client windows
    [[ "$(state_get msi_upgrade_ok windows 0)" == "1" ]] || skip "upgrade failed"
    run ssh_run windows "if (Get-ScheduledTask -TaskName WoodstockClientUpdater -ErrorAction SilentlyContinue) { exit 1 }"
    assert_success
}

# The reason the MSI exists (docs/adr/0001): a release whose agent cannot start
# must leave the previous one in place and running.
@test "a release that cannot start is rolled back (windows)" {
    skip_unless_client windows
    [[ "$(state_get msi_upgrade_ok windows 0)" == "1" ]] || skip "upgrade failed"
    run windows_msi -Action derive -Msi 'C:\enroll\agent.msi' -Out 'C:\enroll\broken.msi' -Bump 2 -BreakService
    assert_success

    run windows_msi -Action install -Msi 'C:\enroll\broken.msi' -Log 'C:\enroll\rollback.log'
    scp_from windows 'C:/enroll/rollback.log' "${RUN_DIR}/logs/msi-rollback.log" || true
    assert_not_infra_failure
    # 1603 truncated to the 8 bits of an ssh exit status is ambiguous: read it.
    assert_output --partial "msiexec exit code: 1603"

    run windows_installed_versions
    assert_output "$(state_get msi_newer windows)"
}

@test "the previous agent runs again after the rollback (windows)" {
    skip_unless_client windows
    [[ "$(state_get msi_upgrade_ok windows 0)" == "1" ]] || skip "upgrade failed"
    run retry 60 3 ssh_run windows "$(client_status_cmd windows)"
    assert_not_infra_failure
    assert_success
    run ssh_run windows "(Get-CimInstance Win32_Service -Filter \"Name='woodstock_client_daemon'\").PathName"
    assert_output --partial "run-service"
    refute_output --partial "e2e-broken-release"
}
