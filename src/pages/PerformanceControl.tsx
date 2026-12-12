// GamePilot Performance Control Page
import { useRef, useState } from 'react';
import { Link } from 'react-router-dom';
import { Cpu, Zap, SlidersHorizontal, Check, RefreshCw, Save, RotateCcw } from 'lucide-react';
import { Card } from '../components/ui/Card';
import { ProgressBar } from '../components/ui/ProgressBar';
import { useProcessList, useSetPriority, usePowerPlans, useActivePowerPlan, useSetPowerPlan } from '../hooks/useProcess';
import { useToast } from '../components/ui/Toast';
import type { ProcessInfo } from '../types';
import { api } from '../services/api';
import { clsx } from '../lib/utils';

const HIGH_PERFORMANCE_PLAN_GUID = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c';
const RECOVERY_STORAGE_KEY = 'gamepilot.performance-control-recovery.v1';

type PriorityRecovery = {
  pid: number;
  exePath: string;
  startTime: number;
  originalPriority: string;
  appliedPriority: string;
};

type PerformanceControlRecovery = {
  priorities: Record<string, PriorityRecovery>;
  powerPlan?: { originalGuid: string; appliedGuid: string };
};

function readRecovery(): PerformanceControlRecovery {
  try {
    const raw = window.localStorage.getItem(RECOVERY_STORAGE_KEY);
    if (!raw) return { priorities: {} };
    const parsed = JSON.parse(raw) as Partial<PerformanceControlRecovery>;
    const priorities = parsed.priorities && typeof parsed.priorities === 'object'
      ? Object.fromEntries(Object.entries(parsed.priorities).filter(([, value]) =>
          value && Number.isInteger(value.pid) && value.exePath && Number.isFinite(value.startTime)
          && value.originalPriority && value.appliedPriority))
      : {};
    const powerPlan = parsed.powerPlan?.originalGuid && parsed.powerPlan.appliedGuid
      ? parsed.powerPlan
      : undefined;
    return { priorities, powerPlan };
  } catch {
    return { priorities: {} };
  }
}

const PRIORITY_OPTIONS = [
  { value: 'idle', label: 'Boşta', desc: 'En düşük öncelik' },
  { value: 'below_normal', label: 'Normalin Altı', desc: 'Normalin altı' },
  { value: 'normal', label: 'Normal', desc: 'Varsayılan' },
  { value: 'above_normal', label: 'Normalin Üstü', desc: 'Normalin üstü' },
  { value: 'high', label: 'Yüksek', desc: 'Yüksek öncelik' },
];

export function PerformanceControl() {
  const { showToast } = useToast();
  const { data: processes, error: processError, refetch: refetchProc } = useProcessList(3000);
  const { execute: setPriority, loading: priorityLoading } = useSetPriority();
  const { data: powerPlans, loading: plansLoading, refetch: refetchPlans } = usePowerPlans();
  const { data: activePlan, refetch: refetchActivePlan } = useActivePowerPlan();
  const { execute: setPowerPlan, loading: setPlanLoading } = useSetPowerPlan();

  const [recovery, setRecovery] = useState<PerformanceControlRecovery>(readRecovery);
  const recoveryRef = useRef(recovery);
  const originalPriorities = new Map(
    Object.values(recovery.priorities).map(snapshot => [snapshot.pid, snapshot.originalPriority]),
  );
  const backupMade = Object.keys(recovery.priorities).length > 0 || Boolean(recovery.powerPlan);

  const persistRecovery = (next: PerformanceControlRecovery): boolean => {
    try {
      if (Object.keys(next.priorities).length === 0 && !next.powerPlan) {
        window.localStorage.removeItem(RECOVERY_STORAGE_KEY);
      } else {
        window.localStorage.setItem(RECOVERY_STORAGE_KEY, JSON.stringify(next));
      }
      recoveryRef.current = next;
      setRecovery(next);
      return true;
    } catch {
      showToast({ type: 'error', title: 'Yedek saklanamadı', message: 'Ayar değiştirilmedi; bu WebView yerel depolamasına erişilemiyor.' });
      return false;
    }
  };

  const handlePriorityChange = async (process: ProcessInfo, priority: string) => {
    if (!process.exe_path || !process.priority_class || process.priority_class === 'unknown') {
      showToast({ type: 'error', title: 'Öncelik değiştirilemedi', message: 'Süreç kimliği veya önceki önceliği doğrulanamadı.' });
      return;
    }
    const key = String(process.pid);
    const current = recoveryRef.current;
    const previous = current.priorities[key];
    const next: PerformanceControlRecovery = {
      ...current,
      priorities: {
        ...current.priorities,
        [key]: {
          pid: process.pid,
          exePath: process.exe_path,
          startTime: process.start_time,
          originalPriority: previous?.originalPriority ?? process.priority_class,
          appliedPriority: priority,
        },
      },
    };
    if (!persistRecovery(next)) return;
    try {
      await setPriority(process, priority);
      showToast({ type: 'success', title: 'Öncelik Değiştirildi', message: `${process.name} → ${priority}` });
      refetchProc();
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Bilinmeyen hata' });
    }
  };

  const handlePowerPlanChange = async (guid: string): Promise<boolean> => {
    if (!activePlan) {
      showToast({ type: 'error', title: 'Güç planı değiştirilemedi', message: 'Önce etkin planı okuyun; güvenli geri yükleme için yedek alınamadı.' });
      return false;
    }
    if (activePlan.guid === guid) return true;
    const current = recoveryRef.current;
    const next: PerformanceControlRecovery = {
      ...current,
      powerPlan: current.powerPlan
        ? { ...current.powerPlan, appliedGuid: guid }
        : { originalGuid: activePlan.guid, appliedGuid: guid },
    };
    if (!persistRecovery(next)) return false;
    try {
      await setPowerPlan(guid);
      await Promise.all([refetchPlans(), refetchActivePlan()]);
      showToast({ type: 'success', title: 'Güç Planı Değiştirildi', message: 'Windows etkin planı doğruladı' });
      return true;
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Bilinmeyen hata' });
      return false;
    }
  };

  const handleBackup = (): boolean => {
    if (!activePlan) {
      showToast({ type: 'error', title: 'Yedek alınamadı', message: 'Önce etkin güç planı yüklenmeli.' });
      return false;
    }
    const current = recoveryRef.current;
    const priorities = { ...current.priorities };
    for (const process of processes) {
      if (!process.exe_path || !process.priority_class || process.priority_class === 'unknown') continue;
      const key = String(process.pid);
      const previous = priorities[key];
      priorities[key] = {
        pid: process.pid,
        exePath: process.exe_path,
        startTime: process.start_time,
        originalPriority: previous?.originalPriority ?? process.priority_class,
        appliedPriority: process.priority_class,
      };
    }
    const next: PerformanceControlRecovery = {
      priorities,
      powerPlan: current.powerPlan
        ? { ...current.powerPlan, appliedGuid: activePlan.guid }
        : { originalGuid: activePlan.guid, appliedGuid: activePlan.guid },
    };
    if (!persistRecovery(next)) return false;
    showToast({ type: 'success', title: 'Yedek Alındı', message: 'Güç planı ve süreç öncelikleri kalıcı olarak saklandı.' });
    return true;
  };

  const handleRestore = async () => {
    const initial = recoveryRef.current;
    const pendingPriorities = { ...initial.priorities };
    let failures = 0;
    let restored = 0;

    for (const [key, snapshot] of Object.entries(initial.priorities)) {
      try {
        const currentProcess = await api.getProcessDetails(snapshot.pid);
        const normalizePath = (path: string) => path.replace(/\//g, '\\').replace(/\\+$/g, '').toLowerCase();
        const samePath = currentProcess.exe_path !== undefined
          && normalizePath(currentProcess.exe_path) === normalizePath(snapshot.exePath);
        if (!samePath || currentProcess.start_time !== snapshot.startTime
          || currentProcess.priority_class === snapshot.originalPriority
          || currentProcess.priority_class !== snapshot.appliedPriority) {
          delete pendingPriorities[key];
          continue;
        }
        await setPriority(currentProcess, snapshot.originalPriority);
        delete pendingPriorities[key];
        restored += 1;
      } catch (error) {
        const message = String(error).toLowerCase();
        if (message.includes('not found')) {
          delete pendingPriorities[key];
        } else {
          failures += 1;
        }
      }
    }

    let pendingPowerPlan = initial.powerPlan;
    if (pendingPowerPlan) {
      try {
        const currentPlan = await api.getActivePowerPlan();
        if (currentPlan.guid === pendingPowerPlan.originalGuid || currentPlan.guid !== pendingPowerPlan.appliedGuid) {
          pendingPowerPlan = undefined;
        } else {
          await setPowerPlan(pendingPowerPlan.originalGuid);
          pendingPowerPlan = undefined;
          restored += 1;
        }
      } catch {
        failures += 1;
      }
    }

    const next: PerformanceControlRecovery = { priorities: pendingPriorities, powerPlan: pendingPowerPlan };
    const saved = persistRecovery(next);
    await Promise.all([refetchProc(), refetchPlans(), refetchActivePlan()]);
    if (failures > 0 || !saved) {
      showToast({ type: 'warning', title: 'Geri yükleme bekliyor', message: `${failures} ayar geri yüklenemedi. Yedekler silinmedi; yeniden deneyebilirsin.` });
    } else {
      showToast({ type: 'success', title: 'Geri Yükleme Tamam', message: `${restored} ayar geri yüklendi; dışarıdan yapılan değişiklikler korundu.` });
    }
  };

  const handleGameOptimize = async () => {
    const highPerformancePlan = powerPlans.find(
      plan => plan.guid.replace(/[{}]/g, '').toLowerCase() === HIGH_PERFORMANCE_PLAN_GUID,
    );
    if (!highPerformancePlan) {
      showToast({ type: 'warning', title: 'Plan Bulunamadı', message: 'Yüksek performans planı bu bilgisayarda yüklü değil' });
      return;
    }
    if (!handleBackup()) return;
    const applied = await handlePowerPlanChange(highPerformancePlan.guid);
    if (applied) {
      showToast({ type: 'info', title: 'Oyun Modu', message: 'Yüksek performans planı etkinleştirildi' });
    }
  };

  const gameProcesses = processes.filter(p => p.is_game).sort((a, b) => b.cpu_usage - a.cpu_usage);
  const otherProcesses = processes.filter(p => !p.is_game && p.cpu_usage > 1).sort((a, b) => b.cpu_usage - a.cpu_usage);

  return (
    <div className="p-6 space-y-6 min-w-0">
      <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-text">Performans Kontrolü</h1>
          <p className="text-text-muted">Süreç öncelikleri ve güç planı yönetimi</p>
        </div>
        <Link to="/gamemode" className="btn-secondary text-sm">Pro Oyun Modu</Link>
        <div className="flex items-center gap-2 flex-wrap">
          <button onClick={handleBackup} disabled={backupMade} className="btn-secondary">
            <Save className="w-4 h-4 mr-2" /> Mevcut Ayarları Yedekle
          </button>
          <button onClick={handleRestore} disabled={!backupMade} className="btn-warning">
            <RotateCcw className="w-4 h-4 mr-2" /> Geri Yükle
          </button>
          <button onClick={handleGameOptimize} className="btn-success">
            <Zap className="w-4 h-4 mr-2" /> Oyun İçin Optimize Et
          </button>
        </div>
      </div>

      {processError && (
        <div role="alert" className="rounded-lg border border-error/30 bg-error/10 p-3 text-sm text-text">
          Süreç listesi kullanılamıyor: {processError}
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-2 xl:grid-cols-3 gap-6">
        <Card title="Güç Planı Yönetimi" subtitle={activePlan ? `Aktif: ${activePlan.name}` : 'Yükleniyor...'} className="lg:col-span-1">
          <div className="space-y-3">
            {plansLoading ? (
              <div className="flex justify-center py-8">
                <RefreshCw className="w-6 h-6 text-accent animate-spin" />
              </div>
            ) : (
              powerPlans.map(plan => (
                <div
                  key={plan.guid}
                  className={clsx(
                    'flex items-center justify-between p-3 rounded-lg border transition-all',
                    plan.is_active ? 'bg-accent/10 border-accent/30' : 'bg-bg-secondary border-border hover:border-accent/50'
                  )}
                >
                  <div className="flex items-center gap-3">
                    {plan.is_active && <Check className="w-5 h-5 text-accent" />}
                    <div>
                      <p className="font-medium text-text">{plan.name}</p>
                      <p className="text-xs text-text-muted">{plan.description}</p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    {plan.is_default && <span className="badge badge-info text-xs">Varsayılan</span>}
                    {plan.is_active ? (
                      <span className="badge badge-success text-xs">Aktif</span>
                    ) : (
                      <button
                        onClick={() => handlePowerPlanChange(plan.guid)}
                        disabled={setPlanLoading}
                        className="btn-secondary text-xs py-1 px-2"
                      >
                        Uygula
                      </button>
                    )}
                  </div>
                </div>
              ))
            )}
          </div>
        </Card>

        <Card title="Oyun Süreçleri" subtitle={`${gameProcesses.length} oyun tespit edildi`} className="lg:col-span-2">
          {gameProcesses.length === 0 ? (
            <div className="text-center py-8 text-text-muted">
              <Cpu className="w-12 h-12 mx-auto mb-4 text-border" />
              <p>Çalışan oyun bulunamadı</p>
              <p className="text-sm mt-1">Oyun başlatıldığında buraya görünecek</p>
            </div>
          ) : (
            <div className="space-y-3">
              {gameProcesses.map(proc => (
                <ProcessPriorityRow
                  key={proc.pid}
                  proc={proc}
                  onPriorityChange={handlePriorityChange}
                  loading={priorityLoading}
                  originalPriority={originalPriorities.get(proc.pid)}
                />
              ))}
            </div>
          )}
        </Card>

        <Card title="Diğer Yüksek CPU Süreçleri" subtitle="CPU kullanımı > 1%" className="lg:col-span-1">
          <div className="space-y-2 max-h-96 overflow-y-auto">
            {otherProcesses.slice(0, 20).map(proc => (
              <ProcessPriorityRow
                key={proc.pid}
                proc={proc}
                onPriorityChange={handlePriorityChange}
                loading={priorityLoading}
                originalPriority={originalPriorities.get(proc.pid)}
                compact
              />
            ))}
          </div>
        </Card>

        <Card title="Tüm Süreçler" subtitle={`${processes.length} süreç`} className="lg:col-span-2">
          <div className="table-container max-h-96 overflow-y-auto">
            <table className="table">
              <thead>
                <tr>
                  <th className="w-16">PID</th>
                  <th>İşlem</th>
                  <th className="w-24">CPU</th>
                  <th className="w-24">RAM</th>
                  <th className="w-28">Mevcut Öncelik</th>
                  <th className="w-36">Yeni öncelik</th>
                </tr>
              </thead>
              <tbody>
                {processes.slice(0, 50).map(proc => (
                  <tr key={proc.pid}>
                    <td className="font-mono text-sm">{proc.pid}</td>
                    <td className="truncate max-w-[200px] font-mono text-sm">{proc.name}</td>
                    <td>
                      <ProgressBar value={proc.cpu_usage} max={100} size="sm" showValue color={proc.cpu_usage > 80 ? 'error' : 'accent'} />
                    </td>
                    <td className="font-mono text-sm">{(proc.ram_usage / 1024 / 1024).toFixed(0)} MB</td>
                    <td>{proc.priority_class || '—'}</td>
                    <td>
                      <select
                        value={proc.priority_class?.toLowerCase() || 'normal'}
                        onChange={(e) => handlePriorityChange(proc, e.target.value)}
                        disabled={priorityLoading}
                        className="input py-1 text-sm"
                      >
                        {PRIORITY_OPTIONS.map(opt => (
                          <option key={opt.value} value={opt.value}>{opt.label}</option>
                        ))}
                      </select>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>
      </div>
    </div>
  );
}

interface ProcessPriorityRowProps {
  proc: ProcessInfo;
  onPriorityChange: (process: ProcessInfo, priority: string) => void;
  loading: boolean;
  originalPriority?: string;
  compact?: boolean;
}

function ProcessPriorityRow({ proc, onPriorityChange, loading, originalPriority, compact }: ProcessPriorityRowProps) {
  return (
    <div className={clsx('flex items-center justify-between p-3 rounded-lg bg-bg-secondary border border-border', compact && 'py-2')}>
      <div className="flex items-center gap-3 flex-1 min-w-0">
        <div className={clsx('w-8 h-8 rounded flex items-center justify-center', proc.is_game ? 'bg-accent/20' : 'bg-border/20')}>
          {proc.is_game ? <Cpu className="w-4 h-4 text-accent" /> : <SlidersHorizontal className="w-4 h-4 text-text-muted" />}
        </div>
        <div className="min-w-0">
          <p className="font-medium text-text truncate">{proc.name}</p>
          <p className="text-xs text-text-muted truncate">PID: {proc.pid} • CPU: {proc.cpu_usage.toFixed(1)}% • RAM: {(proc.ram_usage / 1024 / 1024).toFixed(0)} MB</p>
        </div>
      </div>
      <div className="flex items-center gap-2 ml-4">
        {originalPriority && originalPriority !== proc.priority_class && (
          <span className="badge badge-warning text-xs">Değişti: {originalPriority} → {proc.priority_class}</span>
        )}
        <select
          value={proc.priority_class?.toLowerCase() || 'normal'}
          onChange={(e) => onPriorityChange(proc, e.target.value)}
          disabled={loading}
          className={clsx('input py-1 text-sm w-auto', compact && 'w-32')}
        >
          {PRIORITY_OPTIONS.map(opt => (
            <option key={opt.value} value={opt.value}>{opt.label}</option>
          ))}
        </select>
      </div>
    </div>
  );
}