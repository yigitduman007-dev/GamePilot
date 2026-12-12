import { clsx } from 'clsx';

interface TelemetryMetaProps {
  source: string;
  status: string;
  updatedAt?: number | null;
  className?: string;
}

const STATUS_COPY: Record<string, string> = {
  available: 'Canlı ölçüm',
  starting: 'Desteklenen CPU sensörü aranıyor',
  stale: 'Son CPU ölçümü 5 saniyeden eski; canlı değer gösterilmiyor',
  sensor_unavailable: 'Uyumlu CPU sıcaklık sensörü bulunamadı',
  permission_denied: 'Sensör erişimi reddedildi; donanım veya sürücü izni gerekebilir',
  provider_unavailable: 'Sensör bileşeni başlatılamadı',
  provider_stopped: 'Sensör bileşeni durdu; yeniden denemek için GamePilot’u başlatın',
  provider_error: 'Sensör bileşeni geçersiz veri döndürdü',
  sample_unavailable: 'Windows geçerli GPU kullanım ölçümü döndürmedi',
  unavailable: 'Ölçüm kullanılamıyor',
  not_collected: 'Bu sürümde bu ölçüm toplanmıyor',
};

function formatAge(updatedAt?: number | null): string {
  if (!updatedAt || !Number.isFinite(updatedAt)) return 'Henüz başarılı ölçüm yok';

  const ageMs = Math.max(0, Date.now() - updatedAt);
  if (ageMs < 1500) return 'Az önce güncellendi';
  if (ageMs < 60_000) return `${Math.floor(ageMs / 1000)} sn önce güncellendi`;
  if (ageMs < 3_600_000) return `${Math.floor(ageMs / 60_000)} dk önce güncellendi`;
  return `${Math.floor(ageMs / 3_600_000)} sa önce güncellendi`;
}

export function TelemetryMeta({ source, status, updatedAt, className }: TelemetryMetaProps) {
  const label = STATUS_COPY[status] ?? `Durum: ${status.replace(/_/g, ' ')}`;
  const isLive = status === 'available';
  const isUnavailable = status !== 'available' && status !== 'starting';
  const dotColor = isLive ? 'bg-success' : isUnavailable ? 'bg-warning' : 'bg-text-muted';

  return (
    <div className={clsx('text-xs leading-5 text-text-muted', className)}>
      <p className={clsx('flex items-center gap-1.5', isLive ? 'text-success' : isUnavailable ? 'text-warning' : 'text-text-muted')}>
        <span className={clsx('w-1.5 h-1.5 shrink-0 rounded-full', dotColor)} aria-hidden="true" />
        <span>{label}</span>
      </p>
      <p className="truncate" title={source}>Kaynak: {source}</p>
      <p>{formatAge(updatedAt)}</p>
    </div>
  );
}
