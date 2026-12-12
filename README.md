# GamePilot — Windows gaming controls

GamePilot is a Windows desktop application built with Tauri 2, React, TypeScript, and Rust. It provides system telemetry, a game library, process-priority controls, Windows power-plan switching, and Pro Game Mode session controls. Hardware readings depend on the device, driver, and sensor support; unavailable readings are not inferred.

## Features and current limits

### Dashboard and hardware
- Live CPU and memory telemetry, process activity, and available hardware readings
- Sensor-dependent values can be unavailable on unsupported hardware or drivers
- Disk and network telemetry, full GPU-counter support, and FPS capture are not currently provided

### Game library and monitor
- Import installed Steam and Epic entries when their local manifests can be read
- Bounded scan of known game locations; other games can be added by selecting an executable
- Monitor supported game executable names and inspect running process metrics
- Search, favorites, tags, notes, launch options, and working-directory settings

### Performance controls
- Set process priority to Idle, Below Normal, Normal, Above Normal, or High
- Realtime priority is deliberately not offered
- Select installed Windows power plans
- Manual changes are backed up locally and restored only when the process identity and current value still match GamePilot's change

### Pro Game Mode
- Configure Keep / Ask / Close rules and a protected-process list
- Close requests use the normal Windows window-close message after preview and confirmation; they do not force-kill processes
- Priority and power-plan restoration is tracked as session state and can be retried when a restore fails

### Performance history and settings
- Start, end, and review benchmark sessions
- FPS capture, automated before/after metric snapshots, and export are not implemented yet
- Settings cover app behavior, telemetry, appearance, and Pro Game Mode options; some advanced controls remain unavailable

## Tech Stack

### Frontend
- **Tauri 2**, **React 18**, **TypeScript 5**, and **Vite**
- **Tailwind CSS**, **React Router**, **Recharts**, and **Lucide React**

### Backend
- **Rust** with **Tauri 2** IPC
- **rusqlite** for SQLite storage
- **sysinfo** and **windows-rs** for process and Windows system APIs
- A self-contained Windows x64 .NET sensor bridge using LibreHardwareMonitor

## Project Structure

```
GamePilot/
├── src/
│   ├── app/
│   ├── components/
│   │   ├── dashboard/
│   │   ├── hardware/
│   │   ├── process/
│   │   ├── controls/
│   │   ├── gamemode/
│   │   ├── benchmark/
│   │   └── ui/           # Shared components (Button, Card, Graph, Table, etc.)
│   ├── pages/            # 7 main pages
│   │   ├── Dashboard.tsx
│   │   ├── GameMonitor.tsx
│   │   ├── Hardware.tsx
│   │   ├── PerformanceControl.tsx
│   │   ├── ProGameMode.tsx
│   │   ├── PerformanceHistory.tsx
│   │   └── Settings.tsx
│   ├── hooks/            # Custom React hooks
│   ├── services/         # Tauri API wrappers
│   ├── types/            # TypeScript interfaces
│   ├── main.tsx
│   ├── App.tsx
│   └── index.css
├── src-tauri/
│   ├── src/
│   │   ├── main.rs
│   │   ├── commands/     # Tauri command handlers
│   │   │   ├── telemetry/
│   │   │   ├── process/
│   │   │   ├── power/
│   │   │   ├── game_detection/
│   │   │   ├── profiles/
│   │   │   └── mod.rs
│   │   ├── telemetry/    # System monitoring
│   │   ├── process/      # Process management
│   │   ├── power/        # Power plan management
│   │   ├── game_detection/ # Game scanning
│   │   ├── profiles/     # Profile & settings management
│   │   ├── storage/      # Database & migrations
│   │   └── windows/      # Windows API utilities
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── build.rs
├── package.json
├── tsconfig.json
├── tailwind.config.js
├── vite.config.ts
└── README.md
```

## Database Schema

The SQLite database includes tables for:
- `games` - Detected games
- `game_profiles` - Per-game optimization profiles
- `system_snapshots` - Hardware metrics over time
- `process_snapshots` - Process metrics over time
- `settings_backup` - Application settings
- `performance_sessions` - Benchmark sessions
- `hardware_devices` - Detected hardware
- `game_mode_profiles` - Pro Game Mode configurations
- `application_rules` - Pro Game Mode rules
- `protected_processes` - Protected process list
- `game_mode_sessions` - Game Mode session history
- `session_actions` - Actions taken during sessions

## Getting Started

### Prerequisites

- **Windows 10/11 x64** with WebView2 Runtime
- **Node.js 20+** and npm
- **Stable Rust toolchain** with the MSVC target (install via [rustup](https://rustup.rs/))
- **.NET 10 SDK** to build the sensor bridge during development and release builds; the published bridge is self-contained, so end users do not need the SDK
- **Visual Studio 2022 Build Tools** with the C++ workload

### Installation and local builds

Run these commands from the repository root in PowerShell:

```powershell
Set-Location GamePilot
npm ci
npm run tauri:dev
```

Build the Windows installers with:

```powershell
npm run tauri:build
```

Both the MSI and NSIS installers create a desktop shortcut during installation.

### Development commands

```powershell
npm run lint
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
npm run tauri:build
```

## Configuration

### Tailwind Theme (Dark Mode)

The app uses a custom dark theme configured in `tailwind.config.js`:

```js
colors: {
  bg: '#1a1a2e',           // Dark anthracite background
  bgSecondary: '#16213e',  // Secondary background
  bgCard: '#1f1f3a',       // Card background
  accent: '#00d4ff',       // Cyan/teal primary accent
  accentSecondary: '#00ff88', // Green secondary accent
  success: '#00ff88',      // Green
  warning: '#ffaa00',      // Orange
  error: '#ff4444',        // Red
  text: '#e8e8e8',         // Primary text
  textMuted: '#888888',    // Muted text
  border: '#2a2a4a',       // Border color
  borderLight: '#3a3a5a',  // Light border
}
```

### Tauri Configuration

Main configuration in `src-tauri/tauri.conf.json`:
- Window size: 1280x800 (min 1024x720)
- SQLite access is implemented in Rust with `rusqlite`
- Content Security Policy is enabled; the default window capability grants core APIs and the file-open dialog only

## Tauri Commands (IPC)

### System Info
- `get_system_info()` - System information available from Windows and the sensor bridge
- `get_cpu_usage()` - Live CPU telemetry
- `get_ram_usage()` - Live memory telemetry
- `get_gpu_usage()` - Windows GPU Engine counters when the driver/provider exposes them; otherwise returns an unavailable status
- `get_system_snapshot()` - Full system snapshot

### Process Management
- `get_process_list()` - Running processes with metrics
- `get_process_details(pid)` - Detailed process info
- `set_process_priority(pid, exe_path, start_time, priority)` - Revalidates process identity and safety before changing priority

### Power Management
- `get_power_plans()` - List power plans via PowerEnumerate
- `get_active_power_plan()` - Current power plan
- `set_power_plan(guid)` - PowerSetActiveScheme

### Game Detection
- `scan_games()` - Bounded scan of known locations for supported games
- `discover_library_games()` - Discover local Steam and Epic manifest entries
- `get_running_games()` - Currently running supported games

### Profiles & Settings
- `get_game_profiles(game_id?)` - Game optimization profiles
- `create/update/delete_game_profile()` - Profile CRUD
- `apply_game_profile(profile_id)` - Applies supported CPU priority and optional power plan to the exact running game executable; configured unsupported GPU/memory/network/launch settings are rejected rather than ignored
- `get/update_settings()` - Application settings

### Performance History
- `get_performance_history(limit, offset)` - Benchmark sessions
- `start/end_benchmark_session()` - Benchmark management

### Pro Game Mode
- `get/create/update/delete_game_mode_profiles()` - Profile CRUD
- `start/end_game_mode_session()` - Session management
- `get/create/update/delete_game_mode_rules()` - Rule CRUD
- `get/add/remove_protected_processes()` - Protected processes

## Windows API Usage

All Windows API calls are made from the Rust backend only. The frontend communicates via Tauri IPC.

Key Windows APIs used:
- **Process/Thread**: `OpenProcess`, `GetPriorityClass`, `SetPriorityClass`, `GetProcessMemoryInfo`
- **Power**: `PowerEnumerate`, `PowerGetActiveScheme`, `PowerSetActiveScheme`, `PowerReadFriendlyName`
- **System**: `GetSystemInfo`, `GlobalMemoryStatusEx`, `GetSystemTimes`, `GetPerformanceInfo`
- **PDH**: Windows GPU Engine counters when the driver exposes them
- **WMI**: Hardware detection (planned)

## Building for distribution

```powershell
npm run tauri:build
```

Windows bundles are written under `src-tauri/target/release/bundle/` (MSI and NSIS where supported). Builds are currently unsigned because no signing certificate is configured; Windows SmartScreen may show an unknown-publisher warning. This project has not yet been published to GitHub.

## License

MIT License - see LICENSE file for details.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests and linting
5. Submit a pull request

## Roadmap

### Phase 1 (Current) - Foundation ✅
- [x] Project setup with Tauri 2 + React + TypeScript
- [x] Database schema with migrations
- [x] All 7 pages with navigation
- [x] Tauri command stubs with proper error handling
- [x] Dark theme with Tailwind
- [x] Basic UI components

### Phase 2 - Core Features
- [ ] Real GPU monitoring via PDH
- [ ] Complete game detection with registry scanning
- [ ] Process priority persistence
- [ ] Power plan automation
- [ ] Benchmark execution and comparison

### Phase 3 - Pro Game Mode
- [ ] Rule engine with process monitoring
- [ ] Session automation
- [ ] Notification system
- [ ] Profile import/export

### Phase 4 - Polish
- [ ] System tray integration
- [ ] Global hotkeys
- [ ] Auto-updater
- [ ] Performance optimizations
- [ ] Documentation

## Support

For issues and feature requests, please use the GitHub issue tracker.