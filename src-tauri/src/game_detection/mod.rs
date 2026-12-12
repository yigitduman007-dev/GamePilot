use crate::error::Result as GamePilotResult;
use crate::process::ProcessManager;
use crate::storage::{models::*, Database};

pub mod launcher_discovery;
use rusqlite::params;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct GameDetector {
    db: Database,
    known_games: HashMap<String, KnownGame>,
}

#[derive(Debug, Clone)]
struct KnownGame {
    id: String,
    name: String,
    executable_names: Vec<String>,
    install_paths: Vec<String>,
    launcher: Option<String>,
}

impl GameDetector {
    pub fn new(db: &Database) -> GamePilotResult<Self> {
        let mut known_games = HashMap::new();

        // Add known games database
        Self::populate_known_games(&mut known_games);

        Ok(Self {
            db: db.clone(),
            known_games,
        })
    }

    fn populate_known_games(map: &mut HashMap<String, KnownGame>) {
        let games = vec![
            KnownGame {
                id: "valorant".to_string(),
                name: "Valorant".to_string(),
                executable_names: vec![
                    "valorant.exe".to_string(),
                    "valorant-win64-shipping.exe".to_string(),
                ],
                install_paths: vec!["Riot Games\\VALORANT".to_string()],
                launcher: Some("Riot Client".to_string()),
            },
            KnownGame {
                id: "league_of_legends".to_string(),
                name: "League of Legends".to_string(),
                executable_names: vec!["league of legends.exe".to_string()],
                install_paths: vec!["Riot Games\\League of Legends".to_string()],
                launcher: Some("Riot Client".to_string()),
            },
            KnownGame {
                id: "cs2".to_string(),
                name: "Counter-Strike 2".to_string(),
                executable_names: vec!["cs2.exe".to_string()],
                install_paths: vec![
                    "Steam\\steamapps\\common\\Counter-Strike Global Offensive".to_string()
                ],
                launcher: Some("Steam".to_string()),
            },
            KnownGame {
                id: "dota2".to_string(),
                name: "Dota 2".to_string(),
                executable_names: vec!["dota2.exe".to_string()],
                install_paths: vec!["Steam\\steamapps\\common\\dota 2 beta".to_string()],
                launcher: Some("Steam".to_string()),
            },
            KnownGame {
                id: "apex_legends".to_string(),
                name: "Apex Legends".to_string(),
                executable_names: vec!["r5apex.exe".to_string(), "apex.exe".to_string()],
                install_paths: vec![
                    "Origin Games\\Apex".to_string(),
                    "EA Games\\Apex Legends".to_string(),
                ],
                launcher: Some("EA App / Origin".to_string()),
            },
            KnownGame {
                id: "fortnite".to_string(),
                name: "Fortnite".to_string(),
                executable_names: vec!["fortniteclient-win64-shipping.exe".to_string()],
                install_paths: vec!["Epic Games\\Fortnite".to_string()],
                launcher: Some("Epic Games Launcher".to_string()),
            },
            KnownGame {
                id: "warzone".to_string(),
                name: "Call of Duty: Warzone".to_string(),
                executable_names: vec!["warzone.exe".to_string(), "cod.exe".to_string()],
                install_paths: vec!["Call of Duty Modern Warfare".to_string()],
                launcher: Some("Battle.net".to_string()),
            },
            KnownGame {
                id: "cyberpunk2077".to_string(),
                name: "Cyberpunk 2077".to_string(),
                executable_names: vec!["cyberpunk2077.exe".to_string()],
                install_paths: vec![
                    "GOG Games\\Cyberpunk 2077".to_string(),
                    "Steam\\steamapps\\common\\Cyberpunk 2077".to_string(),
                ],
                launcher: Some("GOG / Steam".to_string()),
            },
            KnownGame {
                id: "rdr2".to_string(),
                name: "Red Dead Redemption 2".to_string(),
                executable_names: vec!["rdr2.exe".to_string()],
                install_paths: vec!["Rockstar Games\\Red Dead Redemption 2".to_string()],
                launcher: Some("Rockstar Games Launcher".to_string()),
            },
            KnownGame {
                id: "gta5".to_string(),
                name: "Grand Theft Auto V".to_string(),
                executable_names: vec!["gta5.exe".to_string(), "gta_v.exe".to_string()],
                install_paths: vec![
                    "Rockstar Games\\Grand Theft Auto V".to_string(),
                    "Steam\\steamapps\\common\\Grand Theft Auto V".to_string(),
                ],
                launcher: Some("Rockstar / Steam".to_string()),
            },
            KnownGame {
                id: "elden_ring".to_string(),
                name: "Elden Ring".to_string(),
                executable_names: vec!["eldenring.exe".to_string()],
                install_paths: vec!["Steam\\steamapps\\common\\ELDEN RING".to_string()],
                launcher: Some("Steam".to_string()),
            },
            KnownGame {
                id: "minecraft".to_string(),
                name: "Minecraft".to_string(),
                executable_names: vec!["minecraft.exe".to_string()],
                install_paths: vec!["Microsoft\\Minecraft".to_string(), ".minecraft".to_string()],
                launcher: Some("Minecraft Launcher".to_string()),
            },
            KnownGame {
                id: "roblox".to_string(),
                name: "Roblox".to_string(),
                executable_names: vec![
                    "robloxplayer.exe".to_string(),
                    "robloxplayerbeta.exe".to_string(),
                ],
                install_paths: vec!["Roblox".to_string()],
                launcher: Some("Roblox Player".to_string()),
            },
        ];

        for game in games {
            for exe in &game.executable_names {
                map.insert(exe.to_lowercase(), game.clone());
            }
        }
    }

    pub async fn scan_installed_games(&self) -> GamePilotResult<GameDetectionResult> {
        const MAX_SCAN_DEPTH: usize = 3;
        const MAX_SCAN_DIRECTORIES: usize = 8_000;
        let mut games = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut visited_paths = std::collections::HashSet::new();
        let mut visited_directories = 0usize;

        // This is an explicit user-triggered scan; keep it bounded and skip reparse points.
        let search_paths = Self::get_search_paths();
        for base_path in &search_paths {
            for known in self.known_games.values() {
                for relative_path in &known.install_paths {
                    if visited_directories >= MAX_SCAN_DIRECTORIES {
                        break;
                    }
                    let candidate = base_path.join(relative_path);
                    Self::scan_directory(
                        &candidate,
                        0,
                        MAX_SCAN_DEPTH,
                        MAX_SCAN_DIRECTORIES,
                        &mut visited_directories,
                        &mut visited_paths,
                        &mut games,
                        &mut seen,
                        &self.known_games,
                    );
                }
            }
            Self::scan_directory(
                base_path,
                0,
                MAX_SCAN_DEPTH,
                MAX_SCAN_DIRECTORIES,
                &mut visited_directories,
                &mut visited_paths,
                &mut games,
                &mut seen,
                &self.known_games,
            );
            if visited_directories >= MAX_SCAN_DIRECTORIES {
                break;
            }
        }

        // Overlay live process details onto disk matches so running games are not reported idle.
        let process_manager = ProcessManager::new()?;
        let processes = process_manager.get_process_list().await?;

        for process in processes {
            Self::overlay_running_process(&mut games, &mut seen, &self.known_games, process);
        }

        // Store detected games in database
        let conn = self.db.get_conn();
        for game in &games {
            conn.execute(
                r#"
                INSERT INTO games (id, name, executable_name, executable_path, launcher, detection_method, last_detected_at, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, strftime('%s', 'now'))
                ON CONFLICT(id) DO UPDATE SET
                    executable_path = CASE WHEN games.detection_method = 'manual' THEN games.executable_path ELSE excluded.executable_path END,
                    launcher = COALESCE(games.launcher, excluded.launcher),
                    last_detected_at = excluded.last_detected_at,
                    detection_method = CASE WHEN games.detection_method = 'manual' THEN games.detection_method ELSE excluded.detection_method END
                "#,
                params![
                    game.id,
                    game.name,
                    game.executable_name,
                    game.executable_path,
                    self.known_games.get(&game.executable_name.to_lowercase()).and_then(|k| k.launcher.clone()),
                    "filesystem_scan",
                    chrono::Utc::now().timestamp(),
                ],
            )?;
        }

        Ok(GameDetectionResult { games })
    }

    fn scan_directory(
        dir: &Path,
        depth: usize,
        max_depth: usize,
        max_directories: usize,
        visited_directories: &mut usize,
        visited_paths: &mut std::collections::HashSet<PathBuf>,
        games: &mut Vec<DetectedGame>,
        seen: &mut std::collections::HashSet<String>,
        known_games: &HashMap<String, KnownGame>,
    ) {
        if depth > max_depth || *visited_directories >= max_directories {
            return;
        }
        let Ok(metadata) = std::fs::symlink_metadata(dir) else {
            return;
        };
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return;
        }
        let canonical = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        if !visited_paths.insert(canonical) {
            return;
        }
        *visited_directories += 1;

        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if *visited_directories >= max_directories {
                break;
            }
            let path = entry.path();
            let Ok(metadata) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if metadata.file_type().is_symlink() {
                continue;
            }
            if metadata.is_file() {
                if let Some(name) = path.file_name().and_then(|value| value.to_str()) {
                    if let Some(known) = known_games.get(&name.to_lowercase()) {
                        if seen.insert(known.id.clone()) {
                            games.push(DetectedGame {
                                id: known.id.clone(),
                                name: known.name.clone(),
                                executable_name: name.to_string(),
                                executable_path: path.to_string_lossy().to_string(),
                                pid: 0,
                                cpu_usage: 0.0,
                                ram_usage: 0,
                                is_running: false,
                            });
                        }
                    }
                }
            } else if metadata.is_dir() && depth < max_depth {
                Self::scan_directory(
                    &path,
                    depth + 1,
                    max_depth,
                    max_directories,
                    visited_directories,
                    visited_paths,
                    games,
                    seen,
                    known_games,
                );
            }
        }
    }

    fn overlay_running_process(
        games: &mut Vec<DetectedGame>,
        seen: &mut std::collections::HashSet<String>,
        known_games: &HashMap<String, KnownGame>,
        process: ProcessInfo,
    ) {
        let Some(executable_path) = process.exe_path else {
            return;
        };
        let Some(executable_name) = Path::new(&executable_path)
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
        else {
            return;
        };
        let Some(known) = known_games.get(&executable_name.to_lowercase()) else {
            return;
        };

        if let Some(existing) = games.iter_mut().find(|game| game.id == known.id) {
            existing.executable_name = executable_name;
            existing.executable_path = executable_path;
            existing.pid = process.pid;
            existing.cpu_usage = process.cpu_usage;
            existing.ram_usage = process.ram_usage;
            existing.is_running = true;
        } else {
            games.push(DetectedGame {
                id: known.id.clone(),
                name: known.name.clone(),
                executable_name,
                executable_path,
                pid: process.pid,
                cpu_usage: process.cpu_usage,
                ram_usage: process.ram_usage,
                is_running: true,
            });
        }
        seen.insert(known.id.clone());
    }

    fn get_search_paths() -> Vec<std::path::PathBuf> {
        let mut paths = Vec::new();

        if let Some(program_files) = std::env::var_os("PROGRAMFILES") {
            paths.push(PathBuf::from(program_files));
        }
        if let Some(program_files_x86) = std::env::var_os("PROGRAMFILES(X86)") {
            paths.push(PathBuf::from(program_files_x86));
        }
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            paths.push(PathBuf::from(local_app_data));
        }
        if let Some(home) = std::env::var_os("USERPROFILE") {
            paths.push(PathBuf::from(home).join("Games"));
        }

        // Steam library folders (common locations)
        paths.push(PathBuf::from(
            r"C:\Program Files (x86)\Steam\steamapps\common",
        ));
        paths.push(PathBuf::from(r"C:\Program Files\Steam\steamapps\common"));
        paths.push(PathBuf::from(r"D:\Steam\steamapps\common"));
        paths.push(PathBuf::from(r"E:\Steam\steamapps\common"));

        // Epic Games
        paths.push(PathBuf::from(r"C:\Program Files\Epic Games"));
        paths.push(PathBuf::from(r"D:\Epic Games"));
        paths.push(PathBuf::from(r"E:\Epic Games"));

        // GOG
        paths.push(PathBuf::from(r"C:\Program Files (x86)\GOG Galaxy\Games"));
        paths.push(PathBuf::from(r"C:\GOG Games"));

        // Battle.net
        paths.push(PathBuf::from(r"C:\Program Files (x86)\Battle.net"));
        paths.push(PathBuf::from(r"C:\Program Files\Battle.net"));

        // Riot Games
        paths.push(PathBuf::from(r"C:\Riot Games"));
        paths.push(PathBuf::from(r"D:\Riot Games"));

        // EA / Origin
        paths.push(PathBuf::from(r"C:\Program Files\EA Games"));
        paths.push(PathBuf::from(r"C:\Origin Games"));

        // Ubisoft
        paths.push(PathBuf::from(
            r"C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher",
        ));
        paths.push(PathBuf::from(
            r"C:\Program Files\Ubisoft\Ubisoft Game Launcher",
        ));

        paths
    }

    pub async fn get_running_games(&self) -> GamePilotResult<GameDetectionResult> {
        let process_manager = ProcessManager::new()?;
        self.get_running_games_with(&process_manager).await
    }

    pub async fn get_running_games_with(
        &self,
        process_manager: &ProcessManager,
    ) -> GamePilotResult<GameDetectionResult> {
        let processes = process_manager.get_process_list().await?;

        let mut games = Vec::new();

        for proc in processes {
            if proc.is_game {
                if let Some(exe_name) = proc
                    .exe_path
                    .as_ref()
                    .and_then(|p| Path::new(p).file_name())
                    .and_then(|n| n.to_str())
                {
                    let lower = exe_name.to_lowercase();
                    if let Some(known) = self.known_games.get(&lower) {
                        games.push(DetectedGame {
                            id: known.id.clone(),
                            name: known.name.clone(),
                            executable_name: exe_name.to_string(),
                            executable_path: proc.exe_path.unwrap_or_default(),
                            pid: proc.pid,
                            cpu_usage: proc.cpu_usage,
                            ram_usage: proc.ram_usage,
                            is_running: true,
                        });
                    } else {
                        // Preserve every PID so multiple instances can each be managed.
                        games.push(DetectedGame {
                            id: format!("unknown_{}", proc.pid),
                            name: proc.name.clone(),
                            executable_name: exe_name.to_string(),
                            executable_path: proc.exe_path.unwrap_or_default(),
                            pid: proc.pid,
                            cpu_usage: proc.cpu_usage,
                            ram_usage: proc.ram_usage,
                            is_running: true,
                        });
                    }
                }
            }
        }

        Ok(GameDetectionResult { games })
    }
}

#[cfg(test)]
mod tests {
    use super::{GameDetector, KnownGame};
    use crate::storage::models::{DetectedGame, ProcessInfo};
    use std::collections::{HashMap, HashSet};
    use std::fs;
    use std::path::PathBuf;

    fn sample_game() -> KnownGame {
        KnownGame {
            id: "sample_game".to_string(),
            name: "Sample Game".to_string(),
            executable_names: vec!["sample.exe".to_string()],
            install_paths: Vec::new(),
            launcher: None,
        }
    }

    fn unique_temp_dir() -> PathBuf {
        std::env::temp_dir()
            .join("gamepilot-scan-tests")
            .join(uuid::Uuid::new_v4().to_string())
    }

    #[test]
    fn bounded_scan_finds_nested_executable_but_stops_at_depth_limit() {
        let root = unique_temp_dir();
        let nested = root.join("one").join("two");
        let beyond_limit = nested.join("three");
        fs::create_dir_all(&beyond_limit).expect("create nested test directories");
        fs::write(nested.join("sample.exe"), b"fixture").expect("create nested executable");
        fs::write(beyond_limit.join("sample.exe"), b"fixture").expect("create deeper fixture");

        let known = sample_game();
        let known_games = known
            .executable_names
            .iter()
            .map(|name| (name.to_lowercase(), known.clone()))
            .collect::<HashMap<_, _>>();
        let mut games = Vec::new();
        let mut seen = HashSet::new();
        let mut visited_paths = HashSet::new();
        let mut visited_directories = 0;
        GameDetector::scan_directory(
            &root,
            0,
            2,
            100,
            &mut visited_directories,
            &mut visited_paths,
            &mut games,
            &mut seen,
            &known_games,
        );

        assert_eq!(games.len(), 1);
        assert_eq!(games[0].executable_name, "sample.exe");
        assert!(games[0].executable_path.ends_with("sample.exe"));
        assert!(!games[0].is_running);
        fs::remove_dir_all(root).expect("remove scan fixture");
    }

    #[test]
    fn bounded_scan_stops_at_directory_budget() {
        let root = unique_temp_dir();
        let nested = root.join("one").join("two");
        fs::create_dir_all(&nested).expect("create nested test directories");
        fs::write(nested.join("sample.exe"), b"fixture").expect("create nested executable");

        let known = sample_game();
        let known_games = known
            .executable_names
            .iter()
            .map(|name| (name.to_lowercase(), known.clone()))
            .collect::<HashMap<_, _>>();
        let mut games = Vec::new();
        let mut seen = HashSet::new();
        let mut visited_paths = HashSet::new();
        let mut visited_directories = 0;
        GameDetector::scan_directory(
            &root,
            0,
            3,
            2,
            &mut visited_directories,
            &mut visited_paths,
            &mut games,
            &mut seen,
            &known_games,
        );

        assert_eq!(visited_directories, 2);
        assert!(games.is_empty());
        fs::remove_dir_all(root).expect("remove scan fixture");
    }

    #[test]
    fn running_process_overlays_filesystem_match() {
        let known = sample_game();
        let known_games = known
            .executable_names
            .iter()
            .map(|name| (name.to_lowercase(), known.clone()))
            .collect::<HashMap<_, _>>();
        let mut games = vec![DetectedGame {
            id: known.id.clone(),
            name: known.name.clone(),
            executable_name: "sample.exe".to_string(),
            executable_path: r"C:\Games\sample.exe".to_string(),
            pid: 0,
            cpu_usage: 0.0,
            ram_usage: 0,
            is_running: false,
        }];
        let mut seen = HashSet::new();

        GameDetector::overlay_running_process(
            &mut games,
            &mut seen,
            &known_games,
            ProcessInfo {
                pid: 42,
                name: "sample.exe".to_string(),
                exe_path: Some(r"D:\Games\sample.exe".to_string()),
                start_time: 1,
                cpu_usage: 18.5,
                ram_usage: 1024,
                vram_usage: None,
                thread_count: None,
                handle_count: None,
                priority_class: Some("normal".to_string()),
                is_game: true,
            },
        );

        assert_eq!(games.len(), 1);
        assert_eq!(games[0].pid, 42);
        assert_eq!(games[0].executable_path, r"D:\Games\sample.exe");
        assert_eq!(games[0].cpu_usage, 18.5);
        assert!(games[0].is_running);
        assert!(seen.contains(&known.id));
    }
}
