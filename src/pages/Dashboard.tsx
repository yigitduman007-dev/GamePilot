// GamePilot Dashboard Page
import { useState } from 'react';
import { Link } from 'react-router-dom';
import { Cpu, Database, Thermometer, AlertTriangle, RefreshCw } from 'lucide-react';
import { MetricCard } from '../components/ui/MetricCard';
import { ProgressBar, CircularProgress } from '../components/ui/ProgressBar';
import { Card } from '../components/ui/Card';
import { TelemetryMeta } from '../components/ui/TelemetryMeta';
import { DecorativeCube } from '../components/ui/DecorativeCube';
import { ProGameModeSwitch } from '../components/ui/ProGameModeSwitch';
import { useSystemInfo, useCpuUsage, useRamUsage, useGpuUsage, useSystemSnapshot } from '../hooks/useTelemetry';
import { api } from '../services/api';
import { useToast } from '../components/ui/Toast';
import { clsx, formatBytes } from '../lib/utils';

export function Dashboard() {
  const { showToast } = useToast();
  const { data: systemInfo, loading: sysLoading, error: sysError, refetch: refetchSys } = useSystemInfo();
  const { data: cpu, loading: cpuLoading } = useCpuUsage();
  const { data: ram, loading: ramLoading } = useRamUsage();
  const { data: gpu, loading: gpuLoading } = useGpuUsage();
  const { data: snapshot } = useSystemSnapshot();

  const [refreshing, setRefreshing] = useState(false);

  const handleOpenTaskManager = async () => {
    try {
      await api.openTaskManager();
      showToast({ type: 'success', title: 'Görev Yöneticisi açıldı', message: 'Windows Görev Yöneticisi çalışıyor.' });
    } catch (err) {
      showToast({ type: 'error', title: 'Görev Yöneticisi açılamadı', message: err instanceof Error ? err.message : 'Windows Görev Yöneticisi başlatılamadı.' });
    }
  };

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      await refetchSys();
      showToast({ type: 'success', title: 'Yenilendi', message: 'Sistem bilgileri güncellendi' });
    } catch {
      showToast({ type: 'error', title: 'Hata', message: 'Yenileme başarısız oldu' });
    } finally {
      setRefreshing(false);
    }
  };

  if (sysLoading || cpuLoading || ramLoading || gpuLoading) {
    return (
      <div className="flex items-center justify-center h-full">
        <div className="text-center">
          <RefreshCw className="w-8 h-8 text-accent animate-spin mx-auto mb-4" />
          <p className="text-text-muted">Panel yükleniyor...</p>
        </div>
      </div>
    );
  }

  if (sysError) {
    return (
      <div className="flex items-center justify-center h-full text-center">
        <AlertTriangle className="w-12 h-12 text-warning mx-auto mb-4" />
        <p className="text-text-muted">Sistem bilgisi yüklenemedi: {sysError}</p>
        <button onClick={handleRefresh} className="btn-primary mt-4">Tekrar dene</button>
      </div>
    );
  }

  return (
    <div className="p-6 space-y-6 min-w-0">
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <h1 className="text-2xl font-bold text-text">GamePilot</h1>
          <p className="text-text-muted">Oyun öncesi sistem durumun</p>
        </div>
        <div className="flex shrink-0 items-center gap-3">
          <DecorativeCube />
          <button onClick={handleRefresh} disabled={refreshing} className="btn-secondary">
            <RefreshCw className={clsx('w-4 h-4 mr-2', refreshing && 'animate-spin')} />
            Yenile
          </button>
        </div>
      </div>

      <ProGameModeSwitch />

      <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-4">
        <MetricCard
          label="İşlemci Kullanımı"
          value={cpu?.usage_status === 'available' ? cpu.usage.toFixed(1) : 'N/A'}
          unit="%"
          icon={<Cpu className="w-6 h-6" />}
          detail={<TelemetryMeta source={cpu?.usage_source ?? 'Windows system telemetry'} status={cpu?.usage_status ?? 'unavailable'} updatedAt={cpu?.usage_updated_at} />}
        />
        <MetricCard
          label="Bellek Kullanımı"
          value={ram?.status === 'available' ? ram.usage_percent.toFixed(1) : 'N/A'}
          unit="%"
          icon={<Database className="w-6 h-6" />}
          detail={<TelemetryMeta source={ram?.source ?? 'Windows system memory'} status={ram?.status ?? 'unavailable'} updatedAt={ram?.updated_at} />}
        />
        <MetricCard
          label="Ekran Kartı Kullanımı"
          value={gpu?.usage_status === 'available' ? gpu.usage?.toFixed(1) ?? 'N/A' : 'N/A'}
          unit="%"
          icon={<Cpu className="w-6 h-6" />}
          detail={<TelemetryMeta source={gpu?.usage_source ?? 'Windows Performance Counters (GPU Engine / PDH)'} status={gpu?.usage_status ?? 'unavailable'} updatedAt={gpu?.usage_updated_at} />}
        />
        <MetricCard
          label="İşlemci Sıcaklığı"
          value={cpu?.temperature_status === 'available' && typeof cpu.temperature === 'number' ? cpu.temperature.toFixed(0) : 'N/A'}
          unit="°C"
          icon={<Thermometer className="w-6 h-6" />}
          detail={<TelemetryMeta source={cpu?.temperature_sensor ? `LibreHardwareMonitor / ${cpu.temperature_sensor}` : 'LibreHardwareMonitor'} status={cpu?.temperature_status ?? 'starting'} updatedAt={cpu?.temperature_sampled_at} />}
        />
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 xl:grid-cols-3 gap-6">
        <Card title="İşlemci ayrıntıları" subtitle="İşlemci bilgileri ve çekirdek kullanımı" className="lg:col-span-2 xl:col-span-1">
          <div className="space-y-4">
            {systemInfo && (
              <div className="grid grid-cols-2 gap-4 text-sm">
                <div>
                  <p className="text-text-muted">Model</p>
                  <p className="font-mono text-text truncate">{systemInfo.cpu_name}</p>
                </div>
                <div>
                  <p className="text-text-muted">Çekirdek / İzlek</p>
                  <p className="font-mono text-text">{systemInfo.cpu_cores} / {systemInfo.cpu_threads}</p>
                </div>
                <div>
                  <p className="text-text-muted">Frekans</p>
                  <p className="font-mono text-text">{cpu?.frequency.toFixed(0) ?? '—'} MHz</p>
                </div>
                <div>
                  <p className="text-text-muted">Sıcaklık</p>
                  <p className="font-mono text-text">{cpu?.temperature?.toFixed(1) ?? 'N/A'}°C</p>
                </div>
              </div>
            )}

            {cpu && cpu.cores.length > 0 && (
              <div>
                <p className="text-sm font-medium text-text-muted mb-3">Çekirdek kullanımı</p>
                <div className="grid grid-cols-2 md:grid-cols-4 gap-2">
                  {cpu.cores.slice(0, 16).map((coreUsage, i) => (
                    <div key={i} className="text-center">
                      <CircularProgress
                        value={coreUsage}
                        size={50}
                        strokeWidth={4}
                        color={coreUsage > 80 ? 'error' : coreUsage > 50 ? 'warning' : 'accent'}
                        showValue={false}
                      >
                        <span className="text-xs text-text-muted">Çekirdek {i}</span>
                      </CircularProgress>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </Card>

        <Card title="Bellek ayrıntıları" subtitle="RAM kullanım dökümü" className="lg:col-span-1">
          <div className="space-y-4">
            {ram && (
              <>
                <div className="grid grid-cols-2 gap-4 text-sm">
                  <div>
                    <p className="text-text-muted">Toplam</p>
                    <p className="font-mono text-text">{formatBytes(ram.total)}</p>
                  </div>
                  <div>
                    <p className="text-text-muted">Kullanılan</p>
                    <p className="font-mono text-text">{formatBytes(ram.used)}</p>
                  </div>
                  <div>
                    <p className="text-text-muted">Kullanılabilir</p>
                    <p className="font-mono text-text">{formatBytes(ram.available)}</p>
                  </div>
                  <div>
                    <p className="text-text-muted">Kullanım</p>
                    <p className="font-mono text-text">{ram.usage_percent.toFixed(1)}%</p>
                  </div>
                </div>
                <ProgressBar value={ram.usage_percent} color={ram.usage_percent > 85 ? 'error' : ram.usage_percent > 70 ? 'warning' : 'accent'} label="Bellek kullanımı" unit="%" />
              </>
            )}

            {gpu && gpu.vram_total && (
              <>
                <hr className="border-border" />
                <p className="text-sm font-medium text-text">VRAM</p>
                <div className="grid grid-cols-2 gap-4 text-sm">
                  <div>
                    <p className="text-text-muted">Toplam</p>
                    <p className="font-mono text-text">{formatBytes(gpu.vram_total)}</p>
                  </div>
                  <div>
                    <p className="text-text-muted">Kullanılan</p>
                    <p className="font-mono text-text">{gpu.vram_used ? formatBytes(gpu.vram_used) : 'N/A'}</p>
                  </div>
                </div>
                {gpu.vram_used && gpu.vram_total && (
                  <ProgressBar
                    value={gpu.vram_used}
                    max={gpu.vram_total}
                    color="accent"
                    label="VRAM kullanımı"
                    unit="%"
                  />
                )}
              </>
            )}
          </div>
        </Card>

        <Card title="Sistem bilgileri" subtitle="Donanım ve işletim sistemi ayrıntıları">
          <div className="space-y-3 text-sm">
            {systemInfo && (
              <>
                <div className="flex justify-between">
                  <span className="text-text-muted">İşletim sistemi</span>
                  <span className="font-mono text-text">{systemInfo.os_version} ({systemInfo.os_build})</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-text-muted">GPU</span>
                  <span className="font-mono text-text truncate max-w-[200px]">{systemInfo.gpu_name ?? 'N/A'}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-text-muted">GPU VRAM</span>
                  <span className="font-mono text-text">{systemInfo.gpu_vram ? formatBytes(systemInfo.gpu_vram) : 'N/A'}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-text-muted">Toplam RAM</span>
                  <span className="font-mono text-text">{formatBytes(systemInfo.total_memory)}</span>
                </div>
              </>
            )}

            <hr className="border-border" />

            <p className="text-sm font-medium text-text">Hızlı işlemler</p>
            <div className="flex flex-wrap gap-2">
              <button onClick={handleOpenTaskManager} className="btn-secondary text-sm py-2">Görev Yöneticisi&apos;ni aç</button>
              <Link to="/hardware" className="btn-secondary text-sm py-2">Donanım ayrıntıları</Link>
              <Link to="/history" className="btn-secondary text-sm py-2">Performans geçmişi</Link>
            </div>
          </div>
        </Card>
      </div>

      {snapshot && (
        <Card title="Son örnek" subtitle={`${new Date(snapshot.timestamp * 1000).toLocaleTimeString()} saatinde kaydedildi`}>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4 text-sm">
            <div>
              <p className="text-text-muted mb-1">Disk girdi/çıktısı</p>
              <TelemetryMeta source="No disk I/O collector" status="not_collected" />
            </div>
            <div>
              <p className="text-text-muted mb-1">Ağ girdi/çıktısı</p>
              <TelemetryMeta source="No network I/O collector" status="not_collected" />
            </div>
          </div>
        </Card>
      )}
    </div>
  );
}