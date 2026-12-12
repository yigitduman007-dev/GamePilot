use crate::storage::models::GameDiscoveryCandidate;
use serde_json::Value as JsonValue;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const STEAM: &str = "Steam";
const EPIC: &str = "Epic Games";

pub fn discover_installed_games() -> Vec<GameDiscoveryCandidate> {
    let mut candidates = Vec::new();
    discover_steam(&mut candidates);
    discover_epic(&mut candidates);
    candidates.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    candidates
}

fn discover_steam(output: &mut Vec<GameDiscoveryCandidate>) {
    let mut libraries = HashSet::new();
    for root in steam_roots() {
        let Ok(root) = fs::canonicalize(root) else {
            continue;
        };
        libraries.insert(root.clone());
        let library_file = root.join("steamapps").join("libraryfolders.vdf");
        let Ok(contents) = fs::read_to_string(library_file) else {
            continue;
        };
        let Ok(document) = parse_vdf(&contents) else {
            continue;
        };
        if let Some(VdfValue::Object(folder_map)) = document.get("libraryfolders") {
            for value in folder_map.values() {
                let path = match value {
                    VdfValue::String(path) => Some(path.as_str()),
                    VdfValue::Object(details) => match details.get("path") {
                        Some(VdfValue::String(path)) => Some(path.as_str()),
                        _ => None,
                    },
                };
                if let Some(path) = path.filter(|path| !path.trim().is_empty()) {
                    let library = PathBuf::from(path.replace("\\\\", "\\"));
                    if let Ok(library) = fs::canonicalize(library) {
                        libraries.insert(library);
                    }
                }
            }
        }
    }

    let mut seen = HashSet::new();
    for library in libraries {
        let steamapps = library.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(app_id) = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| {
                    name.strip_prefix("appmanifest_")
                        .and_then(|value| value.strip_suffix(".acf"))
                })
                .filter(|value| {
                    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map(str::to_owned)
            else {
                continue;
            };
            if seen.contains(&app_id) {
                continue;
            }
            let Ok(contents) = fs::read_to_string(path) else {
                continue;
            };
            let Ok(document) = parse_vdf(&contents) else {
                continue;
            };
            let Some(VdfValue::Object(state)) = document.get("AppState") else {
                continue;
            };
            let Some(VdfValue::String(manifest_id)) = state.get("appid") else {
                continue;
            };
            let Some(VdfValue::String(name)) = state.get("name") else {
                continue;
            };
            let Some(VdfValue::String(install_dir)) = state.get("installdir") else {
                continue;
            };
            if manifest_id != &app_id
                || !steam_manifest_installed(state)
                || !valid_display_name(name)
                || !valid_segment(install_dir)
            {
                continue;
            }
            let Ok(install_path) = fs::canonicalize(steamapps.join("common").join(install_dir))
            else {
                continue;
            };
            if !install_path.is_dir() {
                continue;
            }
            seen.insert(app_id.clone());
            output.push(GameDiscoveryCandidate {
                id: format!("steam:{app_id}"),
                launcher: STEAM.to_string(),
                launcher_game_id: app_id,
                name: name.trim().to_string(),
                install_path: install_path.to_string_lossy().to_string(),
                executable_path: None,
                launch_target_kind: "steam_appid".to_string(),
            });
        }
    }
}

fn steam_manifest_installed(state: &BTreeMap<String, VdfValue>) -> bool {
    state
        .get("StateFlags")
        .and_then(|value| match value {
            VdfValue::String(value) => value.parse::<u32>().ok(),
            VdfValue::Object(_) => None,
        })
        .is_some_and(|flags| flags & 4 != 0)
}

fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(program_files) = std::env::var_os("PROGRAMFILES(X86)") {
        roots.push(PathBuf::from(program_files).join("Steam"));
    }
    if let Some(program_files) = std::env::var_os("PROGRAMFILES") {
        roots.push(PathBuf::from(program_files).join("Steam"));
    }
    if let Ok(key) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Software\\Valve\\Steam")
    {
        if let Ok(path) = key.get_value::<String, _>("SteamPath") {
            roots.push(PathBuf::from(path));
        }
    }
    roots
}

fn discover_epic(output: &mut Vec<GameDiscoveryCandidate>) {
    let Some(program_data) = std::env::var_os("PROGRAMDATA") else {
        return;
    };
    let manifests = PathBuf::from(program_data)
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let Ok(entries) = fs::read_dir(manifests) else {
        return;
    };
    let mut seen = HashSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("item") {
            continue;
        }
        let Ok(contents) = fs::read_to_string(path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<JsonValue>(&contents) else {
            continue;
        };
        let Some(app_name) = manifest.get("AppName").and_then(JsonValue::as_str) else {
            continue;
        };
        let Some(name) = manifest.get("DisplayName").and_then(JsonValue::as_str) else {
            continue;
        };
        let Some(install_location) = manifest.get("InstallLocation").and_then(JsonValue::as_str)
        else {
            continue;
        };
        if !valid_segment(app_name)
            || !valid_display_name(name)
            || !seen.insert(app_name.to_string())
        {
            continue;
        }
        let Ok(install_path) = fs::canonicalize(install_location) else {
            continue;
        };
        if !install_path.is_dir() {
            continue;
        }
        let executable_path = manifest
            .get("LaunchExecutable")
            .and_then(JsonValue::as_str)
            .and_then(|target| resolve_epic_executable(&install_path, target));
        let launch_target_kind = if executable_path.is_some() {
            "exe"
        } else {
            "manual_exe"
        };
        output.push(GameDiscoveryCandidate {
            id: format!("epic:{app_name}"),
            launcher: EPIC.to_string(),
            launcher_game_id: app_name.to_string(),
            name: name.trim().to_string(),
            install_path: install_path.to_string_lossy().to_string(),
            executable_path: executable_path.map(|path| path.to_string_lossy().to_string()),
            launch_target_kind: launch_target_kind.to_string(),
        });
    }
}

fn resolve_epic_executable(install_root: &Path, target: &str) -> Option<PathBuf> {
    if target.trim().is_empty() {
        return None;
    }
    let target_path = Path::new(target);
    let joined = if target_path.is_absolute() {
        target_path.to_path_buf()
    } else {
        install_root.join(target_path)
    };
    let canonical = fs::canonicalize(joined).ok()?;
    if !canonical.starts_with(install_root) || !canonical.is_file() {
        return None;
    }
    if !canonical
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
    {
        return None;
    }
    Some(canonical)
}

fn valid_display_name(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= 100
}

fn valid_segment(value: &str) -> bool {
    !value.trim().is_empty()
        && value.trim() != "."
        && value.trim() != ".."
        && !value
            .chars()
            .any(|character| matches!(character, '\\' | '/' | ':' | '\0'))
        && value.chars().count() <= 200
}

#[derive(Debug, PartialEq, Eq)]
enum VdfValue {
    String(String),
    Object(BTreeMap<String, VdfValue>),
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    String(String),
    Open,
    Close,
}

fn parse_vdf(input: &str) -> Result<BTreeMap<String, VdfValue>, String> {
    let tokens = tokenize_vdf(input)?;
    let mut index = 0;
    let root = parse_vdf_object(&tokens, &mut index, false)?;
    if index != tokens.len() {
        return Err("Unexpected content after VDF root".to_string());
    }
    Ok(root)
}

fn tokenize_vdf(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            character if character.is_whitespace() => {}
            '{' => tokens.push(Token::Open),
            '}' => tokens.push(Token::Close),
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                while chars.next().is_some_and(|value| value != '\n') {}
            }
            '"' => {
                let mut value = String::new();
                let mut closed = false;
                while let Some(character) = chars.next() {
                    match character {
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\\' => match chars.next() {
                            Some('"') => value.push('"'),
                            Some('\\') => value.push('\\'),
                            Some(other) => {
                                value.push('\\');
                                value.push(other);
                            }
                            None => return Err("Incomplete VDF escape".to_string()),
                        },
                        other => value.push(other),
                    }
                }
                if !closed {
                    return Err("Unterminated VDF string".to_string());
                }
                tokens.push(Token::String(value));
            }
            _ => return Err("VDF keys and values must be quoted".to_string()),
        }
    }
    Ok(tokens)
}

fn parse_vdf_object(
    tokens: &[Token],
    index: &mut usize,
    expect_close: bool,
) -> Result<BTreeMap<String, VdfValue>, String> {
    let mut object = BTreeMap::new();
    loop {
        match tokens.get(*index) {
            Some(Token::Close) if expect_close => {
                *index += 1;
                return Ok(object);
            }
            None if !expect_close => return Ok(object),
            None => return Err("Unclosed VDF object".to_string()),
            Some(Token::Close) => return Err("Unexpected closing VDF brace".to_string()),
            Some(Token::Open) => return Err("Expected VDF key".to_string()),
            Some(Token::String(key)) => {
                let key = key.clone();
                *index += 1;
                let value = match tokens.get(*index) {
                    Some(Token::String(value)) => {
                        *index += 1;
                        VdfValue::String(value.clone())
                    }
                    Some(Token::Open) => {
                        *index += 1;
                        VdfValue::Object(parse_vdf_object(tokens, index, true)?)
                    }
                    _ => return Err("Expected VDF value".to_string()),
                };
                object.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_vdf, resolve_epic_executable, steam_manifest_installed, VdfValue};

    #[test]
    fn parses_nested_values_and_escaped_quotes() {
        let parsed =
            parse_vdf(r#""root" { "path" "C:\\Games\\One" "nested" { "name" "A \"Title\"" } }"#)
                .expect("parse nested VDF");
        let Some(VdfValue::Object(root)) = parsed.get("root") else {
            panic!("root object missing");
        };
        assert_eq!(
            root.get("path"),
            Some(&VdfValue::String(r"C:\Games\One".to_string()))
        );
        let Some(VdfValue::Object(nested)) = root.get("nested") else {
            panic!("nested object missing");
        };
        assert_eq!(
            nested.get("name"),
            Some(&VdfValue::String("A \"Title\"".to_string()))
        );
    }

    #[test]
    fn rejects_malformed_vdf() {
        assert!(parse_vdf(r#""root" { "key" "value""#).is_err());
        assert!(parse_vdf(r#""root" "missing-value" }"#).is_err());
        assert!(parse_vdf(r#"unquoted { "key" "value" }"#).is_err());
    }

    #[test]
    fn vdf_keeps_nested_folder_paths() {
        let parsed =
            parse_vdf(r#""libraryfolders" { "0" { "path" "C:\\Steam" } "1" "D:\\Steam Library" }"#)
                .expect("parse library folders");
        let Some(VdfValue::Object(libraries)) = parsed.get("libraryfolders") else {
            panic!("library folders missing");
        };
        assert_eq!(libraries.len(), 2);
        assert!(
            matches!(libraries.get("1"), Some(VdfValue::String(value)) if value == r"D:\Steam Library")
        );
        assert!(
            matches!(libraries.get("0"), Some(VdfValue::Object(value)) if value.get("path") == Some(&VdfValue::String(r"C:\Steam".to_string())))
        );
    }

    #[test]
    fn steam_install_state_requires_fully_installed_flag() {
        let installed =
            parse_vdf(r#""AppState" { "StateFlags" "4" }"#).expect("parse installed state");
        let partial = parse_vdf(r#""AppState" { "StateFlags" "2" }"#).expect("parse partial state");
        let Some(VdfValue::Object(installed)) = installed.get("AppState") else {
            panic!("missing state");
        };
        let Some(VdfValue::Object(partial)) = partial.get("AppState") else {
            panic!("missing state");
        };
        assert!(steam_manifest_installed(installed));
        assert!(!steam_manifest_installed(partial));
    }

    #[test]
    fn epic_target_cannot_escape_install_root() {
        let root = std::env::temp_dir().join(format!("gamepilot-epic-{}", uuid::Uuid::new_v4()));
        let outside = root.with_extension("exe");
        std::fs::create_dir_all(&root).expect("create install root");
        let root = std::fs::canonicalize(root).expect("canonicalize install root");
        std::fs::write(&outside, b"outside").expect("create outside exe");
        let inside = root.join("Game.exe");
        std::fs::write(&inside, b"inside").expect("create installed exe");
        let escaped_target = format!("../{}", outside.file_name().unwrap().to_string_lossy());
        assert!(resolve_epic_executable(&root, &escaped_target).is_none());
        assert_eq!(
            resolve_epic_executable(&root, "Game.exe"),
            Some(std::fs::canonicalize(&inside).unwrap())
        );
        let _ = std::fs::remove_file(inside);
        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir(root);
    }
}
