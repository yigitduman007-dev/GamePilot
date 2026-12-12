// GamePilot Settings Page
import { useCallback, useEffect, useState } from 'react';
import { Save, RefreshCw, Trash2, Download, Upload, Info, Monitor, Cpu, Zap, Palette, Globe, HardDrive, Shield } from 'lucide-react';
import { Card } from '../components/ui/Card';
import { ProgressBar } from '../components/ui/ProgressBar';
import { api } from '../services/api';
import { useToast } from '../components/ui/Toast';
import type { Settings } from '../types';
import { clsx } from '../lib/utils';

const CUBE_MOTION_STORAGE_KEY = 'gamepilot.ui.decorative-cube-motion';

function readCubeMotionPreference() {
  try {
    return window.localStorage.getItem(CUBE_MOTION_STORAGE_KEY) !== 'off';
  } catch {
    return true;
  }
}

export function Settings() {
  const { showToast } = useToast();
  const [settings, setSettings] = useState<Settings | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [activeTab, setActiveTab] = useState<'general' | 'telemetry' | 'gamemode' | 'ui' | 'advanced'>('general');
  const [cubeMotionEnabled, setCubeMotionEnabled] = useState(readCubeMotionPreference);

  const loadSettings = useCallback(async () => {
    setLoading(true);
    try {
      const data = await api.getSettings();
      setSettings(data);
    } catch {
      showToast({ type: 'error', title: 'Hata', message: 'Ayarlar yüklenemedi' });
    } finally {
      setLoading(false);
    }
  }, [showToast]);

  useEffect(() => {
    void loadSettings();
  }, [loadSettings]);

  const handleSave = async () => {
    if (!settings) return;
    setSaving(true);
    try {
      const settingsToSave = {
        ...settings,
        telemetry: {
          ...settings.telemetry,
          interval_ms: Math.max(1000, settings.telemetry.interval_ms),
        },
      };
      const updated = await api.updateSettings(settingsToSave);
      setSettings(updated);
      window.dispatchEvent(new CustomEvent('gamepilot-telemetry-interval-change', {
        detail: updated.telemetry.interval_ms,
      }));
      showToast({ type: 'success', title: 'Kaydedildi', message: 'Ayarlar güncellendi' });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Kaydedilemedi' });
    } finally {
      setSaving(false);
    }
  };

  const handleReset = () => {
    if (confirm('Tüm ayarları varsayılana sıfırlamak istediğinizden emin misiniz?')) {
      setSettings({
        general: { start_minimized: false, start_with_windows: false, check_updates: true, language: 'en' },
        telemetry: { interval_ms: 1000, history_retention_days: 30, enable_gpu_monitoring: true, enable_network_monitoring: false },
        game_mode: { enable_notifications: true, auto_activate_on_game_launch: true, restore_on_game_exit: true },
        ui: { theme: 'dark', compact_mode: false, show_temperatures: true, graph_refresh_rate: 1000 },
      });
      showToast({ type: 'info', title: 'Sıfırlandı', message: 'Varsayılan ayarlar yüklendi (henüz kaydedilmedi)' });
    }
  };

  const handleExport = () => {
    if (!settings) return;
    const blob = new Blob([JSON.stringify(settings, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `gamepilot-settings-${new Date().toISOString().split('T')[0]}.json`;
    a.click();
    URL.revokeObjectURL(url);
    showToast({ type: 'success', title: 'Dışa Aktarıldı', message: 'Ayarlar dosyası indirildi' });
  };

  const handleImport = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = (event) => {
      try {
        const imported = JSON.parse(event.target?.result as string);
        setSettings(prev => prev ? { ...prev, ...imported } : imported);
        showToast({ type: 'success', title: 'İçe Aktarıldı', message: 'Ayarlar yüklendi (henüz kaydedilmedi)' });
      } catch {
        showToast({ type: 'error', title: 'Hata', message: 'Geçersiz dosya formatı' });
      }
    };
    reader.readAsText(file);
    e.target.value = '';
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center h-[calc(100vh-100px)]">
        <RefreshCw className="w-8 h-8 text-accent animate-spin" />
      </div>
    );
  }

  return (
    <div className="p-6 space-y-6 min-w-0">
      <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-text flex items-center gap-2">
            <Monitor className="w-6 h-6 text-accent" />
            Ayarlar
          </h1>
          <p className="text-text-muted">Uygulama yapılandırması</p>
        </div>
        <div className="flex flex-wrap items-center justify-end gap-2">
          <button onClick={handleExport} className="btn-secondary">
            <Download className="w-4 h-4 mr-2" /> Dışa Aktar
          </button>
          <label className="btn-secondary cursor-pointer">
            <Upload className="w-4 h-4 mr-2" /> İçe Aktar
            <input type="file" accept=".json" onChange={handleImport} className="hidden" />
          </label>
          <button onClick={handleReset} className="btn-warning">
            <RefreshCw className="w-4 h-4 mr-2" /> Varsayılana Sıfırla
          </button>
          <button onClick={handleSave} disabled={saving} className="btn-primary">
            <Save className="w-4 h-4 mr-2" /> {saving ? 'Kaydediliyor...' : 'Kaydet'}
          </button>
        </div>
      </div>

      <div className="flex gap-2 overflow-x-auto border-b border-border mb-6 pb-1">
        {(['general', 'telemetry', 'gamemode', 'ui', 'advanced'] as const).map(tab => (
          <button
            key={tab}
            onClick={() => setActiveTab(tab)}
            className={clsx(
              'shrink-0 whitespace-nowrap px-4 py-2 text-sm font-medium rounded-t-lg border-b-2 transition-all',
              activeTab === tab
                ? 'border-accent text-accent bg-accent/5'
                : 'border-transparent text-text-muted hover:text-text hover:bg-bg-secondary'
            )}
          >
            {tab === 'general' && <><Globe className="w-4 h-4 mr-1" />Genel</>}
            {tab === 'telemetry' && <><Cpu className="w-4 h-4 mr-1" />Telemetri</>}
            {tab === 'gamemode' && <><Zap className="w-4 h-4 mr-1" />Pro Game Mode</>}
            {tab === 'ui' && <><Palette className="w-4 h-4 mr-1" />Arayüz</>}
            {tab === 'advanced' && <><Shield className="w-4 h-4 mr-1" />Gelişmiş</>}
          </button>
        ))}
      </div>

      {activeTab === 'general' && settings && (
        <Card title="Genel Ayarlar" subtitle="Uygulama davranışı" icon={<Globe className="w-5 h-5" />}>
          <div className="space-y-6">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Uygulamayı Minimize Başlat</p>
                  <p className="text-sm text-text-muted">Windows ile otomatik başlatma açıksa tepside başlat</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.general.start_minimized}
                    onChange={e => setSettings({...settings!, general: {...settings!.general, start_minimized: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>

              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Windows ile Başlat</p>
                  <p className="text-sm text-text-muted">Windows oturumu açıldığında GamePilot’u otomatik başlat</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.general.start_with_windows}
                    onChange={e => setSettings({...settings!, general: {...settings!.general, start_with_windows: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>

              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Güncellemeleri Kontrol Et</p>
                  <p className="text-sm text-text-muted">Başlangıçta yeni sürüm olup olmadığını kontrol et</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.general.check_updates}
                    onChange={e => setSettings({...settings!, general: {...settings!.general, check_updates: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>

              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Dil</p>
                  <p className="text-sm text-text-muted">Arayüz dili (yeniden başlatma gerekebilir)</p>
                </div>
                <select
                  value={settings.general.language}
                  onChange={e => setSettings({...settings!, general: {...settings!.general, language: e.target.value}})}
                  className="input w-auto"
                >
                  <option value="en">English</option>
                  <option value="tr">Türkçe</option>
                </select>
              </div>
            </div>
          </div>
        </Card>
      )}

      {activeTab === 'telemetry' && settings && (
        <Card title="Telemetri Ayarları" subtitle="İzleme aralıkları ve veri saklama" icon={<Cpu className="w-5 h-5" />}>
          <div className="space-y-6">
            <div>
              <label className="label">Örnekleme Aralığı (ms)</label>
              <div className="flex items-center gap-4">
                <input
                  type="number"
                  min="1000"
                  max="10000"
                  step="500"
                  value={settings.telemetry.interval_ms}
                  onChange={e => setSettings({...settings!, telemetry: {...settings!.telemetry, interval_ms: parseInt(e.target.value) || 1000}})}
                  className="input w-32"
                />
                <span className="text-text-muted">Daha düşük = daha fazla CPU, daha yüksek = daha az detay</span>
              </div>
              <ProgressBar value={settings.telemetry.interval_ms} max={10000} color="accent" label="Aralık" unit="ms" />
            </div>

            <div>
              <label className="label">Geçmiş Veri Saklama (gün)</label>
              <div className="flex items-center gap-4">
                <input
                  type="number"
                  min="1"
                  max="365"
                  value={settings.telemetry.history_retention_days}
                  onChange={e => setSettings({...settings!, telemetry: {...settings!.telemetry, history_retention_days: parseInt(e.target.value) || 30}})}
                  className="input w-32"
                />
                <span className="text-text-muted">Eski veriler otomatik temizlenir</span>
              </div>
              <ProgressBar value={settings.telemetry.history_retention_days} max={365} color="accent" label="Saklama" unit="gün" />
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">GPU İzleme</p>
                  <p className="text-sm text-text-muted">GPU kullanım, VRAM ve sıcaklık verilerini topla</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.telemetry.enable_gpu_monitoring}
                    onChange={e => setSettings({...settings!, telemetry: {...settings!.telemetry, enable_gpu_monitoring: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>

              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Ağ İzleme</p>
                  <p className="text-sm text-text-muted">İndirme/yükleme hızlarını izle</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.telemetry.enable_network_monitoring}
                    onChange={e => setSettings({...settings!, telemetry: {...settings!.telemetry, enable_network_monitoring: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>
            </div>

            <div className="p-4 bg-info/10 border border-info/20 rounded-lg">
              <p className="font-medium text-accent flex items-center gap-2">
                <Info className="w-4 h-4" />
                Performans Notu
              </p>
              <p className="text-sm text-text-muted mt-1">GamePilot kendisi minimum CPU/RAM kullanır. 1000ms (1 saniye) aralığı önerilir. 500ms altı sistem yükünü artırabilir.</p>
            </div>
          </div>
        </Card>
      )}

      {activeTab === 'gamemode' && settings && (
        <Card title="Pro Game Mode Ayarları" subtitle="Oyun modu davranışı" icon={<Zap className="w-5 h-5" />}>
          <div className="space-y-6">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Bildirimler</p>
                  <p className="text-sm text-text-muted">Oturum başlangıç/bitiş ve eylem bildirimleri</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.game_mode.enable_notifications}
                    onChange={e => setSettings({...settings!, game_mode: {...settings!.game_mode, enable_notifications: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>

              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Oyun Başlangıcında Auto-Aktif</p>
                  <p className="text-sm text-text-muted">Algılanan oyun başladığında profil otomatik uygulansın</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.game_mode.auto_activate_on_game_launch}
                    onChange={e => setSettings({...settings!, game_mode: {...settings!.game_mode, auto_activate_on_game_launch: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>

              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Oyun Çıkışında Geri Yükle</p>
                  <p className="text-sm text-text-muted">Oyun kapandığında güç planı ve öncelikler eski haline dönsün</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.game_mode.restore_on_game_exit}
                    onChange={e => setSettings({...settings!, game_mode: {...settings!.game_mode, restore_on_game_exit: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>
            </div>

            <div className="p-4 bg-info/10 border border-info/20 rounded-lg">
              <p className="font-medium text-accent flex items-center gap-2">
                <Info className="w-4 h-4" />
                Pro Game Mode Hakkında
              </p>
              <ul className="text-sm text-text-muted mt-2 space-y-1 list-disc list-inside">
                <li>KEEP / ASK / CLOSE kuralları şu anda yalnızca ayar olarak saklanır.</li>
                <li>Otomatik bildirim veya uygulama kapatma işlemi yapılmaz.</li>
                <li>Hiçbir süreç sonlandırılmaz veya değiştirilmez.</li>
              </ul>
            </div>
          </div>
        </Card>
      )}

      {activeTab === 'ui' && settings && (
        <Card title="Arayüz Ayarları" subtitle="Görünüm ve tema" icon={<Palette className="w-5 h-5" />}>
          <div className="space-y-6">
            <div>
              <label className="label">Tema</label>
              <select
                value={settings.ui.theme}
                onChange={e => {
                  const theme = e.target.value;
                  setSettings(current => current ? { ...current, ui: { ...current.ui, theme } } : current);
                  window.dispatchEvent(new CustomEvent('gamepilot-theme-change', { detail: theme }));
                }}
                className="input w-48"
              >
                <option value="dark">Koyu (Varsayılan)</option>
                <option value="light">Açık</option>
                <option value="system">Sistem</option>
              </select>
              <p className="text-sm text-text-muted mt-1">Tema hemen uygulanır ve Kaydet ile tercihin saklanır.</p>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Dekoratif Küp Animasyonu</p>
                  <p className="text-sm text-text-muted">Kapalıyken küpün otomatik yüzme ve dönme animasyonları durur; sürükleme ve ok tuşları çalışmaya devam eder.</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={cubeMotionEnabled}
                    onChange={event => {
                      const enabled = event.target.checked;
                      setCubeMotionEnabled(enabled);
                      document.documentElement.dataset.cubeMotion = enabled ? 'on' : 'off';
                      try {
                        window.localStorage.setItem(CUBE_MOTION_STORAGE_KEY, enabled ? 'on' : 'off');
                      } catch {
                        // The in-memory setting still applies for this session.
                      }
                    }}
                    className="sr-only peer"
                    aria-label="Dekoratif küp animasyonunu etkinleştir"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Kompakt Mod</p>
                  <p className="text-sm text-text-muted">Daha az boşluk, daha fazla bilgi</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.ui.compact_mode}
                    onChange={e => setSettings({...settings!, ui: {...settings!.ui, compact_mode: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>

              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Sıcaklıkları Göster</p>
                  <p className="text-sm text-text-muted">CPU/GPU sıcaklık metriklerini göster</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={settings.ui.show_temperatures}
                    onChange={e => setSettings({...settings!, ui: {...settings!.ui, show_temperatures: e.target.checked}})}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-border peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent"></div>
                </label>
              </div>
            </div>

            <div>
              <label className="label">Grafik Yenileme Hızı (ms)</label>
              <div className="flex items-center gap-4">
                <input
                  type="number"
                  min="500"
                  max="10000"
                  step="100"
                  value={settings.ui.graph_refresh_rate}
                  onChange={e => setSettings({...settings!, ui: {...settings!.ui, graph_refresh_rate: parseInt(e.target.value) || 1000}})}
                  className="input w-32"
                />
                <span className="text-text-muted">Daha hızlı = daha akıcı grafik, daha fazla CPU</span>
              </div>
              <ProgressBar value={settings.ui.graph_refresh_rate} max={10000} color="accent" label="Yenileme" unit="ms" />
            </div>
          </div>
        </Card>
      )}

      {activeTab === 'advanced' && (
        <div className="space-y-6">
          <Card title="Veritabanı Yönetimi" subtitle="SQLite veritabanı işlemleri" icon={<HardDrive className="w-5 h-5" />}>
            <div className="space-y-4">
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Veritabanını Dışa Aktar</p>
                  <p className="text-sm text-text-muted">Tüm verilerin (ayarlar, geçmiş, profiller) JSON yedeği</p>
                </div>
                <button className="btn-secondary" disabled>
                  <Download className="w-4 h-4 mr-2" /> Henüz Uygulanmadı
                </button>
              </div>
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Veritabanını Temizle</p>
                  <p className="text-sm text-text-muted">Tüm geçmiş verileri sil (ayarlar ve profiller korunur)</p>
                </div>
                <button className="btn-error" disabled>
                  <Trash2 className="w-4 h-4 mr-2" /> Henüz Uygulanmadı
                </button>
              </div>
            </div>
          </Card>

          <Card title="Geliştirici" subtitle="Debug ve test araçları" icon={<Shield className="w-5 h-5" />}>
            <div className="space-y-4">
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">Mock Veri Modu</p>
                  <p className="text-sm text-text-muted">Gerçek API yerine sahte veri kullan (test için)</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input type="checkbox" className="sr-only peer" disabled />
                  <div className="w-11 h-6 bg-border/50 peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent opacity-50 cursor-not-allowed"></div>
                </label>
              </div>
              <div className="flex items-center justify-between p-4 bg-bg-secondary rounded-lg">
                <div>
                  <p className="font-medium text-text">API Logları</p>
                  <p className="text-sm text-text-muted">Tauri IPC çağrılarını konsola yazdır</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input type="checkbox" className="sr-only peer" disabled />
                  <div className="w-11 h-6 bg-border/50 peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-accent/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-accent opacity-50 cursor-not-allowed"></div>
                </label>
              </div>
            </div>
          </Card>

          <Card title="Sürüm Bilgileri" subtitle="Uygulama ve bileşen sürümleri" icon={<Info className="w-5 h-5" />}>
            <div className="grid grid-cols-2 gap-4 text-sm">
              <div className="p-3 bg-bg-secondary rounded-lg">
                <p className="text-text-muted">GamePilot</p>
                <p className="font-mono text-text">1.0.0 (Phase 1)</p>
              </div>
              <div className="p-3 bg-bg-secondary rounded-lg">
                <p className="text-text-muted">Tauri</p>
                <p className="font-mono text-text">2.0.0</p>
              </div>
              <div className="p-3 bg-bg-secondary rounded-lg">
                <p className="text-text-muted">React</p>
                <p className="font-mono text-text">18.2.0</p>
              </div>
              <div className="p-3 bg-bg-secondary rounded-lg">
                <p className="text-text-muted">Rust</p>
                <p className="font-mono text-text">2021 Edition</p>
              </div>
              <div className="p-3 bg-bg-secondary rounded-lg">
                <p className="text-text-muted">SQLite</p>
                <p className="font-mono text-text">3.x (bundled)</p>
              </div>
              <div className="p-3 bg-bg-secondary rounded-lg">
                <p className="text-text-muted">Target</p>
                <p className="font-mono text-text">Windows 10/11 x64</p>
              </div>
            </div>
          </Card>
        </div>
      )}
    </div>
  );
}