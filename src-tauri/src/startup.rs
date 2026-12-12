use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "GamePilotProMode";
const BACKGROUND_ARGUMENT: &str = "--background";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartupPolicy {
    pub general_autostart: bool,
    pub pro_resume: bool,
}

impl StartupPolicy {
    pub fn should_register(self) -> bool {
        self.general_autostart || self.pro_resume
    }
}

fn create_run_key() -> Result<RegKey, String> {
    let current_user = RegKey::predef(HKEY_CURRENT_USER);
    current_user
        .create_subkey(RUN_KEY)
        .map(|(key, _)| key)
        .map_err(|error| format!("Could not open the current-user startup key: {error}"))
}

fn startup_command() -> Result<String, String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("Could not resolve GamePilot executable path: {error}"))?;
    Ok(format!(
        "\"{}\" {BACKGROUND_ARGUMENT}",
        executable.display()
    ))
}

fn is_owned_command(value: &str, expected: &str) -> bool {
    let value = value.trim();
    if value.eq_ignore_ascii_case(expected.trim()) {
        return true;
    }

    // An older GamePilot installation may have left this entry pointing to a
    // different build path. Only migrate the exact quoted executable/argument
    // shape owned by this app; never replace a foreign startup command.
    let Some(command) = value.strip_prefix('"') else {
        return false;
    };
    let Some(path_end) = command.find('"') else {
        return false;
    };
    let executable = &command[..path_end];
    let arguments = command[path_end + 1..].trim();
    arguments == BACKGROUND_ARGUMENT
        && std::path::Path::new(executable)
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("gamepilot.exe"))
}

fn desired_run_value(
    existing: Option<&str>,
    should_register: bool,
    expected: &str,
) -> Result<Option<String>, String> {
    match (existing, should_register) {
        (None, false) => Ok(None),
        (None, true) => Ok(Some(expected.to_string())),
        (Some(value), true) if is_owned_command(value, expected) => Ok(Some(expected.to_string())),
        (Some(value), false) if is_owned_command(value, expected) => Ok(None),
        (Some(_), true) => Err(
            "A different startup entry uses GamePilot's startup value; it was left unchanged"
                .to_string(),
        ),
        (Some(_), false) => Err(
            "GamePilot's startup value no longer matches this installation; it was left unchanged"
                .to_string(),
        ),
    }
}

/// Keep one per-user Run value for either General autostart or Pro Mode recovery.
pub fn reconcile_startup(policy: StartupPolicy) -> Result<(), String> {
    let expected = startup_command()?;
    let run = if policy.should_register() {
        Some(create_run_key()?)
    } else {
        match RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_WRITE)
        {
            Ok(run) => Some(run),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(format!(
                    "Could not open the current-user startup key: {error}"
                ))
            }
        }
    };
    let existing = match run.as_ref() {
        Some(run) => match run.get_value::<String, _>(VALUE_NAME) {
            Ok(value) => Some(value),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("Could not inspect GamePilot startup: {error}")),
        },
        None => None,
    };
    let desired = desired_run_value(existing.as_deref(), policy.should_register(), &expected)?;

    match (run, existing, desired) {
        (Some(run), None, Some(value)) => run
            .set_value(VALUE_NAME, &value)
            .map_err(|error| format!("Could not enable GamePilot startup: {error}")),
        (Some(run), Some(_), None) => run
            .delete_value(VALUE_NAME)
            .map_err(|error| format!("Could not remove GamePilot startup: {error}")),
        _ => Ok(()),
    }
}

pub fn has_pro_mode_startup() -> Result<bool, String> {
    let expected = startup_command()?;
    let current_user = RegKey::predef(HKEY_CURRENT_USER);
    let run = match current_user.open_subkey_with_flags(RUN_KEY, KEY_READ) {
        Ok(run) => run,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Could not inspect GamePilot startup: {error}")),
    };
    match run.get_value::<String, _>(VALUE_NAME) {
        Ok(value) => Ok(is_owned_command(&value, &expected)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Could not inspect GamePilot startup: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{desired_run_value, is_owned_command, StartupPolicy};

    #[test]
    fn startup_registration_is_the_union_of_general_and_pro_resume() {
        for (general_autostart, pro_resume, expected) in [
            (false, false, false),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ] {
            assert_eq!(
                StartupPolicy {
                    general_autostart,
                    pro_resume,
                }
                .should_register(),
                expected
            );
        }
    }

    #[test]
    fn disabling_one_startup_reason_preserves_the_other() {
        assert!(StartupPolicy {
            general_autostart: true,
            pro_resume: false,
        }
        .should_register());
        assert!(StartupPolicy {
            general_autostart: false,
            pro_resume: true,
        }
        .should_register());
    }

    #[test]
    fn run_value_reconciliation_is_idempotent_and_preserves_foreign_values() {
        let owned = r#""C:\\GamePilot\\gamepilot.exe" --background"#;
        assert_eq!(
            desired_run_value(None, true, owned).unwrap(),
            Some(owned.to_string())
        );
        assert_eq!(
            desired_run_value(Some(owned), true, owned).unwrap(),
            Some(owned.to_string())
        );
        assert_eq!(desired_run_value(Some(owned), false, owned).unwrap(), None);
        assert_eq!(desired_run_value(None, false, owned).unwrap(), None);
        assert!(desired_run_value(Some("other-app.exe"), false, owned).is_err());
        assert!(desired_run_value(Some("other-app.exe"), true, owned).is_err());
    }

    #[test]
    fn registry_value_must_match_owned_gamepilot_command_shape() {
        let command = r#""C:\Program Files\GamePilot\gamepilot.exe" --background"#;
        assert!(is_owned_command(command, command));
        assert!(is_owned_command(
            r#""D:\Old Build\gamepilot.exe" --background"#,
            command
        ));
        assert!(!is_owned_command(
            r#""C:\Other\optimizer.exe" --background"#,
            command
        ));
        assert!(!is_owned_command(
            r#""C:\Program Files\GamePilot\gamepilot.exe" --background --run-malicious"#,
            command
        ));
        assert!(!is_owned_command(
            r#"C:\Program Files\GamePilot\gamepilot.exe --background"#,
            command
        ));
    }

    #[test]
    fn stale_gamepilot_startup_path_is_migrated_or_removed() {
        let stale = r#""D:\Old Build\gamepilot.exe" --background"#;
        let current = r#""D:\New Build\gamepilot.exe" --background"#;
        assert_eq!(
            desired_run_value(Some(stale), true, current).unwrap(),
            Some(current.to_string())
        );
        assert_eq!(
            desired_run_value(Some(stale), false, current).unwrap(),
            None
        );
    }
}
