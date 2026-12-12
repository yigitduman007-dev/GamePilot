// GamePilot Header Component
import { Cpu, Database, AlertTriangle, CheckCircle } from 'lucide-react';
import type { SystemInfo } from '../../types';

interface HeaderProps {
  systemInfo?: SystemInfo | null;
  activeGame?: string | null;
  activeProfile?: string | null;
}

export function Header({ systemInfo, activeGame, activeProfile }: HeaderProps) {
  return (
    <header className="fixed left-64 right-0 top-0 h-16 bg-bg-card/80 backdrop-blur-sm border-b border-border z-30 flex items-center justify-between gap-3 px-4 md:px-6">
      <div className="flex items-center gap-3 md:gap-6 min-w-0">
        <h1 className="text-lg font-semibold text-text shrink-0">GamePilot</h1>

        {activeGame && (
          <div className="flex items-center gap-2 px-2 sm:px-3 py-1 bg-accent/10 border border-accent/20 rounded-lg min-w-0 max-w-[42vw]">
            <span className="hidden sm:inline text-xs font-medium text-accent shrink-0">Çalışan oyun:</span>
            <span className="text-sm font-mono text-text truncate" title={activeGame}>{activeGame}</span>
          </div>
        )}
      </div>

      <div className="flex items-center gap-2 sm:gap-4 shrink-0">
        {systemInfo && (
          <>
            <div className="hidden xl:flex items-center gap-2 text-sm text-text-muted min-w-0 max-w-40" title={systemInfo.cpu_name}>
              <Cpu className="w-4 h-4 shrink-0" />
              <span className="truncate">{systemInfo.cpu_name}</span>
            </div>
            <div className="hidden sm:flex items-center gap-2 text-sm text-text-muted">
              <Database className="w-4 h-4 shrink-0" />
              <span>{formatBytes(systemInfo.total_memory)} RAM</span>
            </div>
            {systemInfo.gpu_name && (
              <div className="hidden xl:flex items-center gap-2 text-sm text-text-muted min-w-0 max-w-40" title={systemInfo.gpu_name}>
                <Cpu className="w-4 h-4 shrink-0" />
                <span className="truncate">{systemInfo.gpu_name}</span>
              </div>
            )}
          </>
        )}

        <div
          className={`flex items-center gap-2 px-2 sm:px-3 py-1 rounded-lg ${activeProfile ? 'bg-success/10 border border-success/20' : 'bg-warning/10 border border-warning/20'}`}
          title={activeProfile ? `Etkin profil: ${activeProfile}` : 'Etkin profil yok'}
          aria-label={activeProfile ? `Etkin profil: ${activeProfile}` : 'Etkin profil yok'}
        >
          {activeProfile ? <CheckCircle className="w-4 h-4 text-success" aria-hidden="true" /> : <AlertTriangle className="w-4 h-4 text-warning" aria-hidden="true" />}
          <span className={`hidden xl:inline max-w-40 truncate text-sm font-medium ${activeProfile ? 'text-success' : 'text-warning'}`}>
            {activeProfile || 'Profil yok'}
          </span>
        </div>
      </div>
    </header>
  );
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
}