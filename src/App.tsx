// GamePilot Main App Component
import { Routes, Route, Outlet } from 'react-router-dom';
import { ToastProvider } from './components/ui/Toast';
import { Sidebar } from './components/ui/Sidebar';
import { Header } from './components/ui/Header';
import { Dashboard } from './pages/Dashboard';
import { GameMonitor } from './pages/GameMonitor';
import { GameLibrary } from './pages/GameLibrary';
import { Preparation } from './pages/Preparation';
import { Hardware } from './pages/Hardware';
import { PerformanceControl } from './pages/PerformanceControl';
import { ProGameMode } from './pages/ProGameMode';
import { PerformanceHistory } from './pages/PerformanceHistory';
import { Settings } from './pages/Settings';
import { TelemetrySettingsProvider, useSystemInfo } from './hooks/useTelemetry';
import { api } from './services/api';
import { useEffect, useState } from 'react';

type ThemePreference = 'dark' | 'light' | 'system';

function MainLayout() {
  const [themePreference, setThemePreference] = useState<ThemePreference>('dark');
  const { data: systemInfo } = useSystemInfo();
  const [activeGame, setActiveGame] = useState<string | null>(null);
  const [activeProfile, setActiveProfile] = useState<string | null>(null);

  useEffect(() => {
    api.getSettings()
      .then(settings => setThemePreference(settings.ui.theme as ThemePreference))
      .catch(() => {});
  }, []);

  useEffect(() => {
    const applyTheme = () => {
      const systemDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
      document.documentElement.dataset.theme = themePreference === 'system'
        ? (systemDark ? 'dark' : 'light')
        : themePreference;
    };
    applyTheme();
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    media.addEventListener('change', applyTheme);
    return () => media.removeEventListener('change', applyTheme);
  }, [themePreference]);

  useEffect(() => {
    const onThemeChange = (event: Event) => {
      const theme = (event as CustomEvent<ThemePreference>).detail;
      if (theme === 'dark' || theme === 'light' || theme === 'system') setThemePreference(theme);
    };
    window.addEventListener('gamepilot-theme-change', onThemeChange);
    return () => window.removeEventListener('gamepilot-theme-change', onThemeChange);
  }, []);

  useEffect(() => {
    let active = true;
    let inFlight = false;
    let timeout: ReturnType<typeof setTimeout> | undefined;
    const fetchGame = async () => {
      if (!active || document.hidden || inFlight) return;
      inFlight = true;
      try {
        const result = await api.getRunningGames();
        if (result.games.length > 0) setActiveGame(result.games[0].name);
      } catch {
        // Game-process detection is best-effort; the next visible poll retries.
      } finally {
        inFlight = false;
        if (active && !document.hidden) timeout = setTimeout(fetchGame, 10000);
      }
    };
    const onVisibilityChange = () => {
      if (document.hidden) {
        if (timeout !== undefined) clearTimeout(timeout);
      } else {
        if (timeout !== undefined) clearTimeout(timeout);
        void fetchGame();
      }
    };
    document.addEventListener('visibilitychange', onVisibilityChange);
    if (!document.hidden) void fetchGame();
    return () => {
      active = false;
      if (timeout !== undefined) clearTimeout(timeout);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, []);

  useEffect(() => {
    let mounted = true;
    let inFlight = false;
    let timeout: ReturnType<typeof setTimeout> | undefined;
    const fetchProfile = async () => {
      if (!mounted || document.hidden || inFlight) return;
      inFlight = true;
      try {
        const profiles = await api.getGameProfiles();
        const active = profiles.find(p => p.is_active);
        if (active) setActiveProfile(active.name);
      } catch {
        // Game-process detection is best-effort; the next visible poll retries.
      } finally {
        inFlight = false;
        if (mounted && !document.hidden) timeout = setTimeout(fetchProfile, 30000);
      }
    };
    const onVisibilityChange = () => {
      if (document.hidden) {
        if (timeout !== undefined) clearTimeout(timeout);
      } else {
        if (timeout !== undefined) clearTimeout(timeout);
        void fetchProfile();
      }
    };
    document.addEventListener('visibilitychange', onVisibilityChange);
    if (!document.hidden) void fetchProfile();
    return () => {
      mounted = false;
      if (timeout !== undefined) clearTimeout(timeout);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, []);

  return (
    <div className="min-h-screen bg-bg">
      <Sidebar />
      <Header systemInfo={systemInfo} activeGame={activeGame} activeProfile={activeProfile} />
      <main className="pt-16 pl-64 min-h-screen min-w-0">
        <Outlet />
      </main>
    </div>
  );
}

function App() {
  return (
    <ToastProvider>
      <TelemetrySettingsProvider>
      <Routes>
        <Route path="/" element={<MainLayout />}>
          <Route index element={<Dashboard />} />
          <Route path="monitor" element={<GameMonitor />} />
          <Route path="library" element={<GameLibrary />} />
          <Route path="prepare" element={<Preparation />} />
          <Route path="hardware" element={<Hardware />} />
          <Route path="control" element={<PerformanceControl />} />
          <Route path="gamemode" element={<ProGameMode />} />
          <Route path="history" element={<PerformanceHistory />} />
          <Route path="settings" element={<Settings />} />
        </Route>
      </Routes>
      </TelemetrySettingsProvider>
    </ToastProvider>
  );
}

export default App;