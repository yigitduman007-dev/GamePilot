// GamePilot Hardware Page
import { Cpu, Database, Thermometer, RefreshCw } from 'lucide-react';
import { Card } from '../components/ui/Card';
import { ProgressBar, CircularProgress } from '../components/ui/ProgressBar';
import { MetricCard } from '../components/ui/MetricCard';
import { TelemetryMeta } from '../components/ui/TelemetryMeta';
import { useSystemInfo, useCpuUsage, useRamUsage, useGpuUsage, useSystemSnapshot } from '../hooks/useTelemetry';
import { formatBytes } from '../lib/utils';

export function Hardware() {
  const { data: systemInfo, loading: sysLoading, refetch: refetchSys } = useSystemInfo();
  const { data: cpu } = useCpuUsage();
  const { data: ram } = useRamUsage();
  const { data: gpu } = useGpuUsage();
  const { data: snapshot } = useSystemSnapshot();

  return (
    <div className="p-6 space-y-6 min-w-0">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-text">Donanım İzleme</h1>
          <p className="text-text-muted">Ayrıntılı donanım performans ölçümleri</p>
        </div>
        <button onClick={refetchSys} disabled={sysLoading} className="btn-secondary">
          <RefreshCw className={sysLoading ? 'w-4 h-4 mr-2 animate-spin' : 'w-4 h-4 mr-2'} />
          Yenile
        </button>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-4">
        <MetricCard
          label="CPU kullanımı"
          value={cpu?.usage_status === 'available' ? cpu.usage.toFixed(1) : 'N/A'}
          unit="%"
          icon={<Cpu className="w-6 h-6" />}
          detail={<TelemetryMeta source={cpu?.usage_source ?? 'Windows system telemetry'} status={cpu?.usage_status ?? 'unavailable'} updatedAt={cpu?.usage_updated_at} />}
        />
        <MetricCard
          label="RAM kullanımı"
          value={ram?.status === 'available' ? ram.usage_percent.toFixed(1) : 'N/A'}
          unit="%"
          icon={<Database className="w-6 h-6" />}
          detail={<TelemetryMeta source={ram?.source ?? 'Windows system memory'} status={ram?.status ?? 'unavailable'} updatedAt={ram?.updated_at} />}
        />
        <MetricCard
          label="GPU kullanımı"
          value={gpu?.usage_status === 'available' ? gpu.usage?.toFixed(1) ?? 'N/A' : 'N/A'}
          unit="%"
          icon={<Cpu className="w-6 h-6" />}
          detail={<TelemetryMeta source={gpu?.usage_source ?? 'Windows Performance Counters (GPU Engine / PDH)'} status={gpu?.usage_status ?? 'unavailable'} updatedAt={gpu?.usage_updated_at} />}
        />
        <MetricCard
          label="CPU sıcaklığı"
          value={cpu?.temperature_status === 'available' && typeof cpu.temperature === 'number' ? cpu.temperature.toFixed(0) : 'N/A'}
          unit="°C"
          icon={<Thermometer className="w-6 h-6" />}
          detail={<TelemetryMeta source={cpu?.temperature_sensor ?? 'LibreHardwareMonitor'} status={cpu?.temperature_status ?? 'starting'} updatedAt={cpu?.temperature_sampled_at} />}
        />
      </div>

      <div className="grid grid-cols-1 gap-6 xl:grid-cols-2">
        <Card title="Sistem uyumluluk bilgileri" subtitle="Algılanan donanım ve işletim sistemi; FPS veya oyun uyumluluğu tahmini değildir.">
          <div className="grid grid-cols-1 gap-3 text-sm sm:grid-cols-2">
            <div><p className="text-text-muted">İşlemci</p><p className="font-mono text-text">{systemInfo?.cpu_name || 'Kullanılamıyor'}</p><p className="text-xs text-text-muted">{systemInfo ? `${systemInfo.cpu_cores} çekirdek / ${systemInfo.cpu_threads} izlek` : ''}</p></div>
            <div><p className="text-text-muted">Ekran kartı</p><p className="font-mono text-text">{systemInfo?.gpu_name || 'Kullanılamıyor'}</p><p className="text-xs text-text-muted">VRAM: {systemInfo?.gpu_vram ? formatBytes(systemInfo.gpu_vram) : 'Kapasite okunamadı'}</p></div>
            <div><p className="text-text-muted">Bellek</p><p className="font-mono text-text">{systemInfo ? formatBytes(systemInfo.total_memory) : 'Kullanılamıyor'}</p></div>
            <div><p className="text-text-muted">Windows</p><p className="font-mono text-text">{systemInfo?.os_version || 'Sürüm okunamadı'}</p><p className="text-xs text-text-muted">Derleme: {systemInfo?.os_build || 'Kullanılamıyor'}</p></div>
            <div className="sm:col-span-2"><p className="text-text-muted">GPU sürücü sürümü</p><p className="text-text">Bu sürümde toplanmıyor</p></div>
          </div>
        </Card>
        <Card title="Sensör ve ölçüm durumu" subtitle="Değer bulunmaması, sensörün arızalı olduğu anlamına gelmeyebilir.">
          <div className="space-y-3">
            <TelemetryMeta source={cpu?.temperature_sensor ?? 'LibreHardwareMonitor'} status={cpu?.temperature_status ?? 'starting'} updatedAt={cpu?.temperature_sampled_at} />
            <TelemetryMeta source={gpu?.usage_source ?? 'Windows GPU Engine / PDH'} status={gpu?.usage_status ?? 'unavailable'} updatedAt={gpu?.usage_updated_at} />
            <TelemetryMeta source="GPU sıcaklık sensörü" status={gpu?.temperature_status ?? 'not_collected'} />
            <TelemetryMeta source="GPU bellek kullanım ölçümü" status={gpu?.vram_usage_status ?? 'not_collected'} />
          </div>
        </Card>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 xl:grid-cols-3 gap-6">
        <Card title="CPU ayrıntıları" subtitle={systemInfo?.cpu_name} className="lg:col-span-2 xl:col-span-1">
          <div className="space-y-6">
            <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
              <div className="text-center p-4 bg-bg-secondary rounded-lg">
                <CircularProgress
                  value={cpu?.usage ?? 0}
                  size={80}
                  strokeWidth={6}
                  color={cpu && cpu.usage > 80 ? 'error' : cpu && cpu.usage > 50 ? 'warning' : 'accent'}
                />
                <p className="text-sm text-text-muted mt-2">Toplam kullanım</p>
              </div>
              <div className="text-center p-4 bg-bg-secondary rounded-lg">
                <p className="text-2xl font-bold text-text">{systemInfo?.cpu_cores ?? '—'}</p>
                <p className="text-sm text-text-muted">Physical Cores</p>
              </div>
              <div className="text-center p-4 bg-bg-secondary rounded-lg">
                <p className="text-2xl font-bold text-text">{systemInfo?.cpu_threads ?? '—'}</p>
                <p className="text-sm text-text-muted">Logical Threads</p>
              </div>
              <div className="text-center p-4 bg-bg-secondary rounded-lg">
                <p className="text-2xl font-bold text-text">{cpu?.frequency.toFixed(0) ?? '—'} MHz</p>
                <p className="text-sm text-text-muted">Current Frequency</p>
              </div>
            </div>

            {cpu && cpu.cores.length > 0 && (
              <div>
                <h4 className="font-medium text-text mb-4">Per-Core Usage</h4>
                <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-8 gap-3">
                  {cpu.cores.map((coreUsage, i) => (
                    <div key={i} className="text-center">
                      <CircularProgress
                        value={coreUsage}
                        size={50}
                        strokeWidth={4}
                        color={coreUsage > 80 ? 'error' : coreUsage > 50 ? 'warning' : 'accent'}
                        showValue={false}
                      >
                        <span className="text-xs text-text-muted">Core {i}</span>
                      </CircularProgress>
                      <p className="text-xs font-mono text-text mt-1">{coreUsage.toFixed(1)}%</p>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {typeof cpu?.temperature === 'number' && cpu.temperature_status === 'available' ? (
              <div className="flex items-center gap-4 p-4 bg-bg-secondary rounded-lg">
                <Thermometer className="w-6 h-6 text-warning" />
                <div className="min-w-0">
                  <p className="text-text-muted">CPU Temperature</p>
                  <p className="text-xl font-bold text-text">{cpu.temperature.toFixed(1)}°C</p>
                  <TelemetryMeta
                    source={cpu.temperature_sensor ? `LibreHardwareMonitor / ${cpu.temperature_sensor}` : 'LibreHardwareMonitor'}
                    status={cpu.temperature_status}
                    updatedAt={cpu.temperature_sampled_at}
                  />
                </div>
              </div>
            ) : (
              <div role="status" className="flex items-center gap-3 p-3 rounded-lg border border-border bg-bg-secondary text-sm text-text-muted">
                <Thermometer className="w-5 h-5 shrink-0" />
                <TelemetryMeta
                  source={cpu?.temperature_sensor ?? 'LibreHardwareMonitor'}
                  status={cpu?.temperature_status ?? 'starting'}
                  updatedAt={cpu?.temperature_sampled_at}
                />
              </div>
            )}
          </div>
        </Card>

        <Card title="Memory Details" subtitle="System RAM">
          <div className="space-y-4">
            {ram && (
              <>
                <div className="grid grid-cols-2 gap-4">
                  <div className="text-center p-4 bg-bg-secondary rounded-lg">
                    <p className="text-2xl font-bold text-text">{formatBytes(ram.total)}</p>
                    <p className="text-sm text-text-muted">Total</p>
                  </div>
                  <div className="text-center p-4 bg-bg-secondary rounded-lg">
                    <p className="text-2xl font-bold text-text">{formatBytes(ram.available)}</p>
                    <p className="text-sm text-text-muted">Available</p>
                  </div>
                </div>
                <ProgressBar value={ram.usage_percent} color={ram.usage_percent > 85 ? 'error' : ram.usage_percent > 70 ? 'warning' : 'accent'} label="Memory Usage" unit="%" />
                <div className="grid grid-cols-2 gap-4 text-sm">
                  <div className="flex justify-between">
                    <span className="text-text-muted">Used</span>
                    <span className="font-mono text-text">{formatBytes(ram.used)}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-text-muted">Free</span>
                    <span className="font-mono text-text">{formatBytes(ram.available)}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-text-muted">Cached</span>
                    <span className="font-mono text-text">{(ram.total - ram.used - ram.available) / 1024 / 1024 > 0 ? formatBytes(ram.total - ram.used - ram.available) : 'N/A'}</span>
                  </div>
                </div>
              </>
            )}
          </div>
        </Card>

        <Card title="GPU Details" subtitle={systemInfo?.gpu_name ?? 'No GPU detected'}>
          <div className="space-y-4">
            {gpu && (
              <>
                {gpu.usage_status === 'available' && gpu.usage !== undefined ? (
                  <div className="text-center p-4 bg-bg-secondary rounded-lg">
                    <CircularProgress
                      value={gpu.usage}
                      size={80}
                      strokeWidth={6}
                      color={gpu.usage > 80 ? 'error' : gpu.usage > 50 ? 'warning' : 'accent'}
                    />
                    <p className="text-sm text-text-muted mt-2">GPU Usage</p>
                    <TelemetryMeta source={gpu.usage_source} status={gpu.usage_status} updatedAt={gpu.usage_updated_at} className="mt-2 text-left" />
                  </div>
                ) : (
                  <TelemetryMeta source={gpu.usage_source} status={gpu.usage_status} updatedAt={gpu.usage_updated_at} />
                )}

                <div className="grid gap-3 border-t border-border pt-3">
                  <TelemetryMeta source="GPU temperature telemetry" status={gpu.temperature_status} />
                  <TelemetryMeta source="GPU memory-usage telemetry" status={gpu.vram_usage_status} />
                </div>

                {gpu.vram_total && gpu.vram_used !== undefined && (
                  <>
                    <h4 className="font-medium text-text">VRAM</h4>
                    <ProgressBar
                      value={gpu.vram_used}
                      max={gpu.vram_total}
                      color="accent"
                      label="VRAM Usage"
                      unit="%"
                    />
                    <div className="grid grid-cols-2 gap-4 text-sm">
                      <div className="flex justify-between">
                        <span className="text-text-muted">Total</span>
                        <span className="font-mono text-text">{formatBytes(gpu.vram_total)}</span>
                      </div>
                      <div className="flex justify-between">
                        <span className="text-text-muted">Used</span>
                        <span className="font-mono text-text">{formatBytes(gpu.vram_used)}</span>
                      </div>
                      <div className="flex justify-between">
                        <span className="text-text-muted">Free</span>
                        <span className="font-mono text-text">{formatBytes(gpu.vram_total - gpu.vram_used)}</span>
                      </div>
                    </div>
                  </>
                )}

                {typeof gpu.temperature === 'number' && (
                  <div className="flex items-center gap-4 p-4 bg-bg-secondary rounded-lg">
                    <Thermometer className="w-6 h-6 text-warning" />
                    <div>
                      <p className="text-text-muted">GPU Temperature</p>
                      <p className="text-xl font-bold text-text">{gpu.temperature.toFixed(1)}°C</p>
                    </div>
                  </div>
                )}

                {gpu.frequency !== undefined && (
                  <div className="flex items-center gap-4 p-4 bg-bg-secondary rounded-lg">
                    <Cpu className="w-6 h-6 text-accent" />
                    <div>
                      <p className="text-text-muted">GPU Frequency</p>
                      <p className="text-xl font-bold text-text">{gpu.frequency.toFixed(0)} MHz</p>
                    </div>
                  </div>
                )}
              </>
            )}
            {!gpu && (
              <div className="text-center py-8 text-text-muted">
                <Cpu className="w-12 h-12 mx-auto mb-4 text-border" />
                <p>GPU monitoring not available</p>
                <p className="text-sm mt-1">Requires compatible GPU drivers</p>
              </div>
            )}
          </div>
        </Card>
      </div>

      {snapshot && (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-4">
          <Card title="Disk I/O" subtitle="Read / Write speeds">
            <TelemetryMeta source="No disk I/O collector" status="not_collected" />
          </Card>

          <Card title="Network I/O" subtitle="Download / Upload speeds">
            <TelemetryMeta source="No network I/O collector" status="not_collected" />
          </Card>

          <Card title="System Load" subtitle="Overall utilization">
            <div className="space-y-3">
              <ProgressBar value={cpu?.usage ?? 0} color={cpu && cpu.usage > 80 ? 'error' : 'accent'} label="CPU Load" unit="%" />
              <ProgressBar value={ram?.usage_percent ?? 0} color={ram && ram.usage_percent > 85 ? 'error' : 'accent'} label="RAM Load" unit="%" />
              {gpu?.usage !== undefined && (
                <ProgressBar value={gpu.usage} color={gpu.usage > 80 ? 'error' : 'accent'} label="GPU Load" unit="%" />
              )}
            </div>
          </Card>

          <Card title="Snapshot Time" subtitle="Last updated">
            <p className="font-mono text-lg text-text">{new Date(snapshot.timestamp * 1000).toLocaleString()}</p>
          </Card>
        </div>
      )}
    </div>
  );
}