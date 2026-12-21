//! Command lines and scheduled task the Updater hands to Windows.

use std::ffi::OsString;
use std::path::Path;

/// Name of the scheduled task running the Updater.
pub const TASK_NAME: &str = "WoodstockClientUpdater";

/// Arguments of `msiexec` for a silent installation. No property is passed:
/// the installer remembers its installation folder itself, which avoids the
/// particular quoting `msiexec` requires for `PROPERTY="value"`.
#[must_use]
pub fn msiexec_args(msi: &Path, log: &Path) -> Vec<OsString> {
    vec![
        "/i".into(),
        msi.into(),
        "/quiet".into(),
        "/norestart".into(),
        "/l*v".into(),
        log.into(),
    ]
}

/// Definition of the scheduled task: once a day at 03:00, caught up if the
/// computer was off, and repeated every hour so that a postponed update is
/// retried. The Updater itself checks the releases only once a day.
#[must_use]
pub fn task_definition(updater: &Path) -> String {
    let command = updater
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Keeps the Woodstock Backup agent up to date.</Description>
  </RegistrationInfo>
  <Triggers>
    <CalendarTrigger>
      <Repetition>
        <Interval>PT1H</Interval>
        <Duration>P1D</Duration>
      </Repetition>
      <StartBoundary>2025-01-01T03:00:00</StartBoundary>
      <ScheduleByDay>
        <DaysInterval>1</DaysInterval>
      </ScheduleByDay>
    </CalendarTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>S-1-5-18</UserId>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT1H</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>
    </Exec>
  </Actions>
</Task>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_spaces_stays_a_single_msiexec_argument() {
        let msi = Path::new(r"C:\Program Data\up dates\agent.msi");
        let args = msiexec_args(msi, Path::new(r"C:\Program Data\install.log"));

        assert_eq!(args[1], msi.as_os_str());
        assert_eq!(args.len(), 6);
    }

    #[test]
    fn the_task_runs_the_updater_from_a_path_with_spaces() {
        let task = task_definition(Path::new(r"C:\Program Files\A & B\ws_client_updater.exe"));

        assert!(
            task.contains(r"<Command>C:\Program Files\A &amp; B\ws_client_updater.exe</Command>")
        );
        assert!(task.contains("<StartWhenAvailable>true</StartWhenAvailable>"));
    }
}
