import { useCallback, useEffect, useState } from 'react';
import { ArrowDown, ArrowUp, Check, ClipboardCheck, ExternalLink, Plus, Trash2 } from 'lucide-react';
import { Link } from 'react-router-dom';
import { Card } from '../components/ui/Card';
import { useToast } from '../components/ui/Toast';
import { api } from '../services/api';
import type { ChecklistItem } from '../types';

export function Preparation() {
  const { showToast } = useToast();
  const [items, setItems] = useState<ChecklistItem[]>([]);
  const [newLabel, setNewLabel] = useState('');
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);

  const loadItems = useCallback(async () => {
    try {
      setItems(await api.getChecklistItems());
    } catch (error) {
      showToast({ type: 'error', title: 'Kontrol listesi yüklenemedi', message: error instanceof Error ? error.message : 'Kayıtlı maddeler okunamadı.' });
    } finally {
      setLoading(false);
    }
  }, [showToast]);

  useEffect(() => { void loadItems(); }, [loadItems]);

  const addItem = async () => {
    const label = newLabel.trim();
    if (!label) return;
    setSaving(true);
    try {
      const item = await api.saveChecklistItem({ label, position: items.length });
      setItems(current => [...current, item]);
      setNewLabel('');
    } catch (error) {
      showToast({ type: 'error', title: 'Madde eklenemedi', message: error instanceof Error ? error.message : 'Kontrol maddesi kaydedilemedi.' });
    } finally { setSaving(false); }
  };

  const toggleItem = async (item: ChecklistItem) => {
    const checked = !item.is_checked;
    setItems(current => current.map(row => row.id === item.id ? { ...row, is_checked: checked } : row));
    try {
      await api.setChecklistItemChecked(item.id, checked);
    } catch (error) {
      setItems(current => current.map(row => row.id === item.id ? { ...row, is_checked: item.is_checked } : row));
      showToast({ type: 'error', title: 'Durum kaydedilemedi', message: error instanceof Error ? error.message : 'Değişiklik saklanamadı.' });
    }
  };

  const editItem = async (item: ChecklistItem) => {
    const label = window.prompt('Kontrol maddesini düzenle', item.label);
    if (label === null || !label.trim() || label.trim() === item.label) return;
    try {
      const updated = await api.saveChecklistItem({ id: item.id, label: label.trim(), position: item.position });
      setItems(current => current.map(row => row.id === item.id ? updated : row));
    } catch (error) {
      showToast({ type: 'error', title: 'Madde düzenlenemedi', message: error instanceof Error ? error.message : 'Değişiklik kaydedilemedi.' });
    }
  };

  const deleteItem = async (item: ChecklistItem) => {
    if (!window.confirm(`“${item.label}” kontrol listenden silinsin mi?`)) return;
    try {
      await api.deleteChecklistItem(item.id);
      const next = items.filter(row => row.id !== item.id).map((row, position) => ({ ...row, position }));
      await api.reorderChecklistItems(next.map(row => row.id));
      setItems(next);
    } catch (error) {
      showToast({ type: 'error', title: 'Madde kaldırılamadı', message: error instanceof Error ? error.message : 'Kontrol maddesi silinemedi.' });
    }
  };

  const moveItem = async (index: number, direction: -1 | 1) => {
    const target = index + direction;
    if (target < 0 || target >= items.length) return;
    const next = [...items];
    [next[index], next[target]] = [next[target], next[index]];
    const positioned = next.map((item, position) => ({ ...item, position }));
    setItems(positioned);
    try {
      await api.reorderChecklistItems(positioned.map(item => item.id));
    } catch (error) {
      await loadItems();
      showToast({ type: 'error', title: 'Sıralama kaydedilemedi', message: error instanceof Error ? error.message : 'Liste sırası değiştirilemedi.' });
    }
  };

  const openTaskManager = async () => {
    try {
      await api.openTaskManager();
    } catch (error) {
      showToast({ type: 'error', title: 'Görev Yöneticisi açılamadı', message: error instanceof Error ? error.message : 'Windows aracına erişilemedi.' });
    }
  };

  const openWindowsUpdate = async () => {
    try {
      await api.openWindowsUpdate();
    } catch (error) {
      showToast({ type: 'error', title: 'Windows Update açılamadı', message: error instanceof Error ? error.message : 'Windows ayarları açılamadı.' });
    }
  };

  return (
    <div className="min-w-0 space-y-6 p-6">
      <header>
        <h1 className="text-2xl font-bold text-text">Oyun hazırlığı</h1>
        <p className="text-text-muted">İsteğe bağlı kontrol listesi ve Windows araçları.</p>
      </header>

      <div className="grid grid-cols-1 gap-6 xl:grid-cols-2">
        <Card title="Kişisel kontrol listem" subtitle="Maddeler bu bilgisayarda saklanır; tamamlamak oyunu başlatmayı engellemez." icon={<ClipboardCheck className="h-5 w-5" />}>
          <form className="flex gap-2" onSubmit={event => { event.preventDefault(); void addItem(); }}>
            <input className="input min-w-0 flex-1" maxLength={120} value={newLabel} onChange={event => setNewLabel(event.target.value)} placeholder="Örn. Kulaklığı bağla" aria-label="Yeni kontrol maddesi" />
            <button className="btn-primary shrink-0" type="submit" disabled={saving || !newLabel.trim()}><Plus className="mr-1 h-4 w-4" /> Ekle</button>
          </form>
          {loading ? <p className="py-6 text-center text-sm text-text-muted">Liste yükleniyor…</p> : items.length === 0 ? (
            <p className="py-6 text-center text-sm text-text-muted">Henüz madde yok. Kendi oyun öncesi adımlarını ekleyebilirsin.</p>
          ) : (
            <ul className="mt-4 space-y-2">
              {items.map((item, index) => (
                <li key={item.id} className="flex items-center gap-2 rounded-lg border border-border bg-bg-secondary p-3">
                  <button type="button" onClick={() => void toggleItem(item)} className={`flex h-6 w-6 shrink-0 items-center justify-center rounded border ${item.is_checked ? 'border-success bg-success text-black' : 'border-border'}`} aria-label={item.is_checked ? 'Tamamlandı olarak işaretle' : 'Tamamlandı işaretini kaldır'}>
                    {item.is_checked && <Check className="h-4 w-4" />}
                  </button>
                  <button type="button" onClick={() => void editItem(item)} className={`min-w-0 flex-1 text-left text-sm ${item.is_checked ? 'text-text-muted line-through' : 'text-text'}`}>{item.label}</button>
                  <button type="button" onClick={() => void moveItem(index, -1)} disabled={index === 0} className="btn-secondary p-1.5" aria-label="Yukarı taşı"><ArrowUp className="h-4 w-4" /></button>
                  <button type="button" onClick={() => void moveItem(index, 1)} disabled={index === items.length - 1} className="btn-secondary p-1.5" aria-label="Aşağı taşı"><ArrowDown className="h-4 w-4" /></button>
                  <button type="button" onClick={() => void deleteItem(item)} className="btn-secondary p-1.5 text-error" aria-label="Maddeyi sil"><Trash2 className="h-4 w-4" /></button>
                </li>
              ))}
            </ul>
          )}
        </Card>

        <Card title="Windows araçları ve destek" subtitle="Tanılama ve yardım; bu araçlar ayarları kendiliğinden değiştirmez.">
          <div className="flex flex-wrap gap-2">
            <button type="button" onClick={() => void openTaskManager()} className="btn-secondary">Görev Yöneticisi</button>
            <button type="button" onClick={() => void openWindowsUpdate()} className="btn-secondary">Windows Update</button>
            <Link to="/hardware" className="btn-secondary inline-flex items-center">Donanım ve sensörler <ExternalLink className="ml-2 h-3.5 w-3.5" /></Link>
            <Link to="/library" className="btn-secondary inline-flex items-center">Oyun kütüphanesi <ExternalLink className="ml-2 h-3.5 w-3.5" /></Link>
          </div>
          <div className="mt-5 space-y-4 border-t border-border pt-4 text-sm">
            <section>
              <h2 className="font-medium text-text">CPU sıcaklığı görünmüyor</h2>
              <p className="mt-1 text-text-muted">Donanım sayfasındaki sensör durumunu ve kaynağı kontrol et. Bazı anakartlar veya sürücüler sıcaklık sensörünü sunmayabilir; GamePilot değeri tahmin etmez.</p>
            </section>
            <section>
              <h2 className="font-medium text-text">GPU ölçümü yok</h2>
              <p className="mt-1 text-text-muted">GPU kullanım sayacı Windows tarafından sağlanır. Sürücü güncelse ve değer hâlâ yoksa, donanım sayfasındaki durumu kontrol et. GPU sıcaklığı ve bellek kullanımı bu sürümde toplanmıyor.</p>
            </section>
            <section>
              <h2 className="font-medium text-text">Oyun güncellemesi veya sürücü</h2>
              <p className="mt-1 text-text-muted">Oyun güncellemelerini kendi oyun başlatıcından kontrol et. Windows Update’i açabilir veya ekran kartı üreticisinin resmi uygulamasını kullanabilirsin; GamePilot sürücü yüklemez.</p>
            </section>
          </div>
        </Card>
      </div>
    </div>
  );
}
