// GamePilot Performance History Page
import { useCallback, useEffect, useState } from 'react';
import { BarChart2, Play, Square, Trash2, Download, ChevronLeft, ChevronRight, AlertTriangle } from 'lucide-react';
import { Card } from '../components/ui/Card';
import { api } from '../services/api';
import { useToast } from '../components/ui/Toast';
import type { PerformanceSession } from '../types';
import { clsx } from '../lib/utils';

export function PerformanceHistory() {
  const { showToast } = useToast();
  const [sessions, setSessions] = useState<PerformanceSession[]>([]);
  const [activeTab, setActiveTab] = useState<'sessions' | 'snapshots' | 'benchmark'>('sessions');
  const [benchmarkSession, setBenchmarkSession] = useState<{ name: string; gameId?: string; profileId?: string }>({ name: '' });
  const [runningBenchmark, setRunningBenchmark] = useState<PerformanceSession | null>(null);
  const [page, setPage] = useState(0);
  const pageSize = 20;

  const loadSessions = useCallback(async () => {
    try {
      const data = await api.getPerformanceHistory(100, 0);
      setSessions(data);
      setRunningBenchmark(data.find(session => session.ended_at == null) ?? null);
    } catch (error) {
      showToast({ type: 'error', title: 'Geçmiş yüklenemedi', message: error instanceof Error ? error.message : 'Performans oturumları okunamadı.' });
    }
  }, [showToast]);

  useEffect(() => {
    void loadSessions();
  }, [loadSessions]);

  const handleStartBenchmark = async () => {
    if (!benchmarkSession.name.trim()) return;
    try {
      const session = await api.startBenchmarkSession(benchmarkSession.name, benchmarkSession.gameId, benchmarkSession.profileId);
      setRunningBenchmark(session);
      setBenchmarkSession({ name: '' });
      showToast({ type: 'success', title: 'Benchmark Başlatıldı', message: session.name });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Başlatılamadı' });
    }
  };

  const handleEndBenchmark = async () => {
    if (!runningBenchmark) return;
    try {
      const session = await api.endBenchmarkSession(runningBenchmark.id);
      setRunningBenchmark(null);
      loadSessions();
      showToast({ type: 'success', title: 'Benchmark Tamamlandı', message: session.name });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Bitirilemedi' });
    }
  };

  const handleDeleteSession = async (id: string) => {
    if (!confirm('Bu oturumu silmek istediğinizden emin misiniz?')) return;
    try {
      await api.deletePerformanceSession(id);
      setSessions(prev => prev.filter(s => s.id !== id));
      showToast({ type: 'success', title: 'Silindi', message: 'Oturum kaldırıldı' });
    } catch (error) {
      showToast({ type: 'error', title: 'Silinemedi', message: error instanceof Error ? error.message : 'Oturum kaldırılamadı.' });
    }
  };

  const formatDuration = (seconds?: number) => {
    if (!seconds) return '—';
    const h = Math.floor(seconds / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    const s = seconds % 60;
    return `${h > 0 ? `${h}h ` : ''}${m}m ${s}s`;
  };

  const formatDate = (timestamp: number) => new Date(timestamp * 1000).toLocaleString();

  const paginatedSessions = sessions.slice(page * pageSize, (page + 1) * pageSize);
  const totalPages = Math.ceil(sessions.length / pageSize);

  return (
    <div className="p-6 space-y-6 min-w-0">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-text flex items-center gap-2">
            <BarChart2 className="w-6 h-6 text-accent" />
            Performance History
          </h1>
          <p className="text-text-muted">Oturum geçmişi, benchmarklar ve sistem anlık görüntüleri</p>
        </div>
      </div>

      <div className="flex gap-2 border-b border-border mb-6">
        {(['sessions', 'snapshots', 'benchmark'] as const).map(tab => (
          <button
            key={tab}
            onClick={() => setActiveTab(tab)}
            className={clsx(
              'px-4 py-2 text-sm font-medium rounded-t-lg border-b-2 transition-all',
              activeTab === tab
                ? 'border-accent text-accent bg-accent/5'
                : 'border-transparent text-text-muted hover:text-text hover:bg-bg-secondary'
            )}
          >
            {tab === 'sessions' && 'Oturumlar'}
            {tab === 'snapshots' && 'Anlık Görüntüler'}
            {tab === 'benchmark' && 'Benchmark'}
          </button>
        ))}
      </div>

      {activeTab === 'sessions' && (
        <>
          {runningBenchmark && (
            <Card title="Çalışan Benchmark" subtitle={runningBenchmark.name} className="mb-6">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-4">
                  <div className="animate-pulse flex items-center gap-2 text-warning">
                    <span className="w-2 h-2 rounded-full bg-warning"></span>
                    <span>Kayıt devam ediyor...</span>
                  </div>
                  <span className="text-sm text-text-muted">{formatDate(runningBenchmark.started_at)}</span>
                </div>
                <button onClick={handleEndBenchmark} className="btn-error">
                  <Square className="w-4 h-4 mr-2" /> Durdur ve Kaydet
                </button>
              </div>
            </Card>
          )}

          <Card title="Performans Oturumları" subtitle={`${sessions.length} oturum`}>
            <div className="table-container">
              <table className="table">
                <thead>
                  <tr>
                    <th>Tarih</th>
                    <th>İsim</th>
                    <th>Oyun</th>
                    <th>Profil</th>
                    <th>Süre</th>
                    <th>Durum</th>
                    <th className="w-32">Eylemler</th>
                  </tr>
                </thead>
                <tbody>
                  {paginatedSessions.map(session => (
                    <tr key={session.id}>
                      <td className="font-mono text-sm">{formatDate(session.started_at)}</td>
                      <td className="font-medium">{session.name}</td>
                      <td>{session.game_id ? `Game ${session.game_id.slice(0,8)}` : '—'}</td>
                      <td>{session.profile_id ? `Profile ${session.profile_id.slice(0,8)}` : '—'}</td>
                      <td className="font-mono">{formatDuration(session.duration_seconds)}</td>
                      <td>
                        <span className={clsx('badge', session.ended_at ? 'badge-success' : 'badge-warning')}>
                          {session.ended_at ? 'Tamamlandı' : 'Devam Ediyor'}
                        </span>
                      </td>
                      <td>
                        <div className="flex items-center gap-1">
                          {session.metrics_before && (
                            <button className="p-1 text-text-muted hover:text-accent" title="Önceki Metrikler">
                              <Download className="w-4 h-4" />
                            </button>
                          )}
                          {session.metrics_after && (
                            <button className="p-1 text-text-muted hover:text-accent" title="Sonraki Metrikler">
                              <Download className="w-4 h-4" />
                            </button>
                          )}
                          <button onClick={() => handleDeleteSession(session.id)} disabled={runningBenchmark?.id === session.id} className="p-1 text-text-muted hover:text-error disabled:opacity-40" title={runningBenchmark?.id === session.id ? 'Devam eden oturum silinemez' : 'Sil'}>
                            <Trash2 className="w-4 h-4" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            {totalPages > 1 && (
              <div className="flex items-center justify-center gap-2 mt-4">
                <button onClick={() => setPage(p => Math.max(0, p - 1))} disabled={page === 0} className="btn-secondary text-sm">
                  <ChevronLeft className="w-4 h-4" />
                </button>
                <span className="text-text-muted px-4">{page + 1} / {totalPages}</span>
                <button onClick={() => setPage(p => Math.min(totalPages - 1, p + 1))} disabled={page >= totalPages - 1} className="btn-secondary text-sm">
                  <ChevronRight className="w-4 h-4" />
                </button>
              </div>
            )}
          </Card>
        </>
      )}

      {activeTab === 'snapshots' && (
        <Card title="Sistem Anlık Görüntüleri" subtitle="Otomatik toplanan metrikler">
          <div className="text-center py-12 text-text-muted">
            <BarChart2 className="w-12 h-12 mx-auto mb-4 text-border" />
            <p>Anlık görüntü listesi henüz uygulanmadı</p>
            <p className="text-sm mt-1">Dashboard ve Hardware sayfaları otomatik kayıt yapıyor</p>
          </div>
        </Card>
      )}

      {activeTab === 'benchmark' && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <Card title="Yeni Benchmark Başlat">
            <div className="space-y-4">
              <div>
                <label className="label">Benchmark Adı</label>
                <input
                  type="text"
                  placeholder="Örn: Cyberpunk 2077 - Ultra Ayarlar"
                  value={benchmarkSession.name}
                  onChange={e => setBenchmarkSession({...benchmarkSession, name: e.target.value})}
                  className="input"
                />
              </div>
              <div>
                <label className="label">Oyun (İsteğe bağlı)</label>
                <select value={benchmarkSession.gameId || ''} onChange={e => setBenchmarkSession({...benchmarkSession, gameId: e.target.value || undefined})} className="input">
                  <option value="">Seçilmedi</option>
                </select>
              </div>
              <div>
                <label className="label">Profil (İsteğe bağlı)</label>
                <select value={benchmarkSession.profileId || ''} onChange={e => setBenchmarkSession({...benchmarkSession, profileId: e.target.value || undefined})} className="input">
                  <option value="">Seçilmedi</option>
                </select>
              </div>
              <button onClick={handleStartBenchmark} disabled={runningBenchmark !== null || !benchmarkSession.name.trim()} className="btn-primary w-full">
                <Play className="w-4 h-4 mr-2" /> {runningBenchmark ? 'Benchmark Devam Ediyor' : 'Benchmark Başlat'}
              </button>
              <div className="p-3 bg-bg-secondary rounded-lg text-sm text-text-muted">
                <p className="font-medium mb-2">Benchmark Nasıl Çalışır?</p>
                <ul className="space-y-1 list-disc list-inside">
                  <li>Başlangıçta sistem anlık görüntüsü alınır</li>
                  <li>Oyun oynanırken metrikler toplanır</li>
                  <li>Durdurulduğunda final anlık görüntüsü alınır</li>
                  <li>Before/After karşılaştırması raporlanır</li>
                </ul>
              </div>
            </div>
          </Card>

          <Card title="Benchmark Kılavuzu" subtitle="Doğru ölçüm için">
            <div className="space-y-4 text-sm">
              <div className="p-3 bg-bg-secondary rounded-lg">
                <p className="font-medium text-text mb-2">Aynı Koşullar Sağlanmalı:</p>
                <ul className="space-y-1 list-disc list-inside text-text-muted">
                  <li>Aynı oyun sürümü ve yaması</li>
                  <li>Aynı çözünürlük ve grafik ayarları</li>
                  <li>Aynı test sahnesi / bölüm</li>
                  <li>Benzer süre (min. 5-10 dk)</li>
                  <li>Arka plan uygulamaları aynı</li>
                </ul>
              </div>
              <div className="p-3 bg-bg-secondary rounded-lg">
                <p className="font-medium text-text mb-2">Ölçülen Metrikler:</p>
                <ul className="space-y-1 list-disc list-inside text-text-muted">
                  <li>Ortalama FPS (gerektirir: overlay/fps counter)</li>
                  <li>%1 Low FPS</li>
                  <li>Frame time (ms)</li>
                  <li>CPU / GPU kullanım %</li>
                  <li>RAM / VRAM kullanım</li>
                  <li>Sıcaklıklar</li>
                </ul>
              </div>
              <div className="p-3 bg-warning/10 border border-warning/20 rounded-lg">
                <p className="font-medium text-warning mb-2 flex items-center gap-2">
                  <AlertTriangle className="w-4 h-4" />
                  Önemli
                </p>
                <p className="text-text-muted">FPS ve frametime ölçümü için güvenilir bir overlay (MSI Afterburner, Xbox Game Bar, CapFrameX) gereklidir. GamePilot şu an sadece sistem metriklerini (CPU/GPU/RAM) kaydeder. FPS entegrasyonu Phase 7&apos;de planlanmıştır.</p>
              </div>
            </div>
          </Card>
        </div>
      )}
    </div>
  );
}