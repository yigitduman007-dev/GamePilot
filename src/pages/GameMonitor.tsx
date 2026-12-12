// GamePilot Game Monitor Page
import { useEffect, useState } from 'react';
import { Search, RefreshCw, Monitor } from 'lucide-react';
import { Card } from '../components/ui/Card';
import { ProgressBar } from '../components/ui/ProgressBar';
import { useProcessList, useSetPriority } from '../hooks/useProcess';
import { api } from '../services/api';
import { useToast } from '../components/ui/Toast';
import type { DetectedGame, ProcessInfo } from '../types';
import { clsx } from '../lib/utils';

export function GameMonitor() {
  const { showToast } = useToast();
  const { data: processes, loading, error: processError, refetch } = useProcessList(2000);
  const { execute: setPriority, loading: priorityLoading } = useSetPriority();
  const [searchTerm, setSearchTerm] = useState('');
  const [filterGames, setFilterGames] = useState(false);
  const [games, setGames] = useState<DetectedGame[]>([]);
  const [gamesError, setGamesError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let inFlight = false;
    let timeout: ReturnType<typeof setTimeout> | undefined;
    const fetchGames = async () => {
      if (!active || document.hidden || inFlight) return;
      inFlight = true;
      try {
        const result = await api.getRunningGames();
        setGames(result.games);
        setGamesError(null);
      } catch (err) {
        setGamesError(err instanceof Error ? err.message : String(err));
      } finally {
        inFlight = false;
        if (active && !document.hidden) timeout = setTimeout(fetchGames, 5000);
      }
    };
    const onVisibilityChange = () => {
      if (document.hidden) {
        if (timeout !== undefined) clearTimeout(timeout);
      } else {
        if (timeout !== undefined) clearTimeout(timeout);
        void fetchGames();
      }
    };
    document.addEventListener('visibilitychange', onVisibilityChange);
    if (!document.hidden) void fetchGames();
    return () => {
      active = false;
      if (timeout !== undefined) clearTimeout(timeout);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, []);

  const filteredProcesses = processes
    .filter((p) => {
      if (searchTerm && !p.name.toLowerCase().includes(searchTerm.toLowerCase())) return false;
      if (filterGames && !p.is_game) return false;
      return true;
    })
    .sort((a, b) => b.cpu_usage - a.cpu_usage);

  const handlePriorityChange = async (process: ProcessInfo, priority: string) => {
    try {
      await setPriority(process, priority);
      showToast({ type: 'success', title: 'Öncelik değiştirildi', message: `${process.pid} kimlikli sürecin önceliği ${priority} olarak ayarlandı` });
      refetch();
    } catch (err) {
      showToast({ type: 'error', title: 'İşlem başarısız', message: err instanceof Error ? err.message : 'Bilinmeyen hata' });
    }
  };

  const getPriorityBadge = (priority?: string) => {
    if (!priority) return null;
    const colors: Record<string, string> = {
      'realtime': 'badge-error',
      'high': 'badge-error',
      above_normal: 'badge-warning',
      'normal': 'badge-info',
      below_normal: 'badge-info',
      'idle': 'badge-success',
    };
    return <span className={clsx('badge', colors[priority] || 'badge')}>{priority}</span>;
  };

  return (
    <div className="p-6 space-y-6 min-w-0">
      <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-text">Oyun İzleme</h1>
          <p className="text-text-muted">Çalışan süreçler ve oyun algılama</p>
        </div>
        <div className="flex items-center gap-4">
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={filterGames}
              onChange={(e) => setFilterGames(e.target.checked)}
              className="w-4 h-4 rounded border-border bg-bg-secondary text-accent focus:ring-accent"
            />
            <span className="text-sm text-text-muted">Yalnızca oyunlar</span>
          </label>
          <button onClick={refetch} disabled={loading} className="btn-secondary">
            <RefreshCw className={clsx('w-4 h-4 mr-2', loading && 'animate-spin')} />
            Yenile
          </button>
        </div>
      </div>

      {(processError || gamesError) && (
        <div role="alert" className="rounded-lg border border-error/30 bg-error/10 p-3 text-sm text-text">
          {processError && <p>Süreç listesi kullanılamıyor: {processError}</p>}
          {gamesError && <p>Oyun algılama kullanılamıyor: {gamesError}</p>}
        </div>
      )}

      {games.length > 0 && (
        <Card title="Algılanan oyunlar" subtitle={`Şu anda ${games.length} oyun çalışıyor`}>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            {games.map((game) => (
              <div key={game.id} className="card-hover p-4 flex items-center gap-4">
                <div className="w-12 h-12 rounded-lg bg-accent/10 flex items-center justify-center">
                  <Monitor className="w-6 h-6 text-accent" />
                </div>
                <div className="flex-1 min-w-0">
                  <p className="font-medium text-text truncate">{game.name}</p>
                  <p className="text-sm text-text-muted truncate">{game.executable_name}</p>
                  <div className="flex items-center gap-4 mt-2 text-xs text-text-muted">
                    <span>CPU: {game.cpu_usage.toFixed(1)}%</span>
                    <span>RAM: {(game.ram_usage / 1024 / 1024).toFixed(0)} MB</span>
                    <span>PID: {game.pid}</span>
                  </div>
                </div>
              </div>
            ))}
          </div>
        </Card>
      )}

      <Card title="Tüm süreçler" subtitle={`${processes.length} süreç`}>
        <div className="relative">
          <div className="flex items-center gap-4 mb-4">
            <div className="relative flex-1 max-w-md">
              <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-text-muted" />
              <input
                type="text"
                placeholder="Süreç ara..."
                value={searchTerm}
                onChange={(e) => setSearchTerm(e.target.value)}
                className="input pl-10"
              />
            </div>
          </div>

          <div className="table-container">
            <table className="table">
              <thead>
                <tr>
                  <th className="w-10">PID</th>
                  <th>Ad</th>
                  <th className="w-24">CPU</th>
                  <th className="w-24">RAM</th>
                  <th className="w-24">Öncelik</th>
                  <th className="w-12">Oyun</th>
                  <th className="w-32">İşlem</th>
                </tr>
              </thead>
              <tbody>
                {filteredProcesses.slice(0, 100).map((proc) => (
                  <tr key={proc.pid}>
                    <td className="font-mono text-sm">{proc.pid}</td>
                    <td>
                      <div className="flex items-center gap-2">
                        <span className="truncate max-w-[250px] font-mono text-sm">{proc.name}</span>
                        {proc.exe_path && (
                          <span className="text-xs text-text-muted truncate max-w-[200px]">{proc.exe_path}</span>
                        )}
                      </div>
                    </td>
                    <td>
                      <ProgressBar value={proc.cpu_usage} max={100} size="sm" showValue color={proc.cpu_usage > 80 ? 'error' : proc.cpu_usage > 50 ? 'warning' : 'accent'} />
                    </td>
                    <td className="font-mono text-sm">
                      {(proc.ram_usage / 1024 / 1024).toFixed(0)} MB
                    </td>
                    <td>{getPriorityBadge(proc.priority_class)}</td>
                    <td>
                      {proc.is_game ? (
                        <span className="badge badge-success">Yes</span>
                      ) : (
                        <span className="text-text-muted">Hayır</span>
                      )}
                    </td>
                    <td>
                      <select
                        value={proc.priority_class?.toLowerCase() || 'normal'}
                        onChange={(e) => handlePriorityChange(proc, e.target.value)}
                        disabled={priorityLoading}
                        className="input py-1 text-sm bg-bg border-border"
                      >
                        <option value="idle">Idle</option>
                        <option value="below_normal">Below Normal</option>
                        <option value="normal">Normal</option>
                        <option value="above_normal">Above Normal</option>
                        <option value="high">High</option>
                      </select>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </Card>
    </div>
  );
}