import { useCallback, useEffect, useState } from 'react';
import { Check, FolderOpen, Gamepad2, HardDrive, Heart, Pencil, Play, Plus, RefreshCw, Search, Trash2 } from 'lucide-react';
import { open } from '@tauri-apps/plugin-dialog';
import { Card } from '../components/ui/Card';
import { useToast } from '../components/ui/Toast';
import { api } from '../services/api';
import type { Game, GameDiscoveryCandidate, GameDiskSpace } from '../types';
import { formatBytes } from '../lib/utils';

type Draft = { id?: string; name: string; executablePath: string; overrideExecutable: boolean; restoreLauncher: boolean; hasLauncherIdentity: boolean; launcher: string; launchArgsText: string; workingDirectory: string; isFavorite: boolean; tagsText: string; notes: string };

const emptyDraft = (): Draft => ({ name: '', executablePath: '', overrideExecutable: true, restoreLauncher: false, hasLauncherIdentity: false, launcher: '', launchArgsText: '', workingDirectory: '', isFavorite: false, tagsText: '', notes: '' });

function diskSpaceMessage(value?: GameDiskSpace | string) {
  if (!value) return null;
  if (value === 'checking') return 'Sürücü alanı kontrol ediliyor…';
  if (typeof value === 'string') return `Sürücü alanı okunamadı: ${value}`;
  return `${value.volume} · Kurulum yaklaşık ${formatBytes(value.install_size_bytes)} · Sürücüde ${formatBytes(value.available_bytes)} boş / ${formatBytes(value.total_bytes)} toplam`;
}

export function GameLibrary() {
  const { showToast } = useToast();
  const [games, setGames] = useState<Game[]>([]);
  const [loading, setLoading] = useState(true);
  const [working, setWorking] = useState(false);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [diskSpace, setDiskSpace] = useState<Record<string, GameDiskSpace | string>>({});
  const [discovering, setDiscovering] = useState(false);
  const [discoveryOpen, setDiscoveryOpen] = useState(false);
  const [candidates, setCandidates] = useState<GameDiscoveryCandidate[]>([]);
  const [selectedCandidates, setSelectedCandidates] = useState<string[]>([]);
  const [query, setQuery] = useState('');
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [sortBy, setSortBy] = useState<'name' | 'recent'>('name');

  const loadGames = useCallback(async () => {
    setLoading(true);
    try {
      setGames(await api.listLibraryGames());
    } catch (error) {
      showToast({ type: 'error', title: 'Oyun kütüphanesi yüklenemedi', message: error instanceof Error ? error.message : 'Kayıtlı oyunlar okunamadı.' });
    } finally {
      setLoading(false);
    }
  }, [showToast]);

  useEffect(() => { void loadGames(); }, [loadGames]);

  const chooseExecutable = async () => {
    try {
      const selected = await open({ multiple: false, filters: [{ name: 'Windows uygulaması', extensions: ['exe'] }] });
      if (typeof selected !== 'string') return;
      const fileName = selected.split(/[\\/]/).pop() ?? '';
      setDraft(current => current ? {
        ...current,
        executablePath: selected,
        overrideExecutable: true,
        restoreLauncher: false,
        name: current.name || fileName.replace(/\.exe$/i, ''),
      } : current);
    } catch (error) {
      showToast({ type: 'error', title: 'Dosya seçici açılamadı', message: error instanceof Error ? error.message : 'EXE dosyası seçilemedi.' });
    }
  };

  const handleSave = async () => {
    if (!draft) return;
    setWorking(true);
    try {
      await api.saveLibraryGame({
        id: draft.id,
        name: draft.name,
        executablePath: draft.overrideExecutable ? draft.executablePath : undefined,
        overrideExecutable: draft.overrideExecutable,
        restoreLauncher: draft.restoreLauncher,
        launcher: draft.launcher.trim() || undefined,
        launchArgs: draft.launchArgsText.split('\n').map(value => value.trim()).filter(Boolean),
        workingDirectory: draft.workingDirectory.trim() || undefined,
        isFavorite: draft.isFavorite,
        tags: draft.tagsText.split(',').map(value => value.trim()).filter(Boolean),
        notes: draft.notes.trim() || undefined,
      });
      setDraft(null);
      await loadGames();
      showToast({ type: 'success', title: 'Oyun kaydedildi', message: 'Oyun kütüphaneye eklendi.' });
    } catch (error) {
      showToast({ type: 'error', title: 'Oyun kaydedilemedi', message: error instanceof Error ? error.message : 'Oyun bilgileri kaydedilemedi.' });
    } finally {
      setWorking(false);
    }
  };

  const handleScan = async () => {
    setWorking(true);
    try {
      const result = await api.scanGames();
      await loadGames();
      showToast({ type: 'success', title: 'Tarama tamamlandı', message: `${result.games.length} oyun bulundu.` });
    } catch (error) {
      showToast({ type: 'error', title: 'Oyun taraması başarısız', message: error instanceof Error ? error.message : 'Bilinen oyun konumları taranamadı.' });
    } finally {
      setWorking(false);
    }
  };

  const handleDiscover = async () => {
    setDiscoveryOpen(true);
    setDiscovering(true);
    setSelectedCandidates([]);
    try {
      setCandidates(await api.discoverLibraryGames());
    } catch (error) {
      setCandidates([]);
      showToast({ type: 'error', title: 'Oyunlar bulunamadı', message: error instanceof Error ? error.message : 'Steam ve Epic oyun kayıtları okunamadı.' });
    } finally {
      setDiscovering(false);
    }
  };

  const isCandidateAdded = (candidate: GameDiscoveryCandidate) => games.some(
    game => game.id === candidate.id || (game.launcher === candidate.launcher && game.launcher_game_id === candidate.launcher_game_id),
  );

  const handleImportCandidates = async () => {
    if (selectedCandidates.length === 0) return;
    setWorking(true);
    try {
      const imported = await api.importLibraryGames(selectedCandidates);
      await loadGames();
      setDiscoveryOpen(false);
      showToast({ type: 'success', title: 'Oyunlar kütüphaneye eklendi', message: `${imported.length} oyun eklendi veya zaten kayıtlıydı.` });
    } catch (error) {
      showToast({ type: 'error', title: 'Oyunlar eklenemedi', message: error instanceof Error ? error.message : 'Seçilen oyunlar yeniden doğrulanamadı.' });
    } finally {
      setWorking(false);
    }
  };

  const toggleCandidate = (id: string) => {
    setSelectedCandidates(current => current.includes(id) ? current.filter(candidateId => candidateId !== id) : [...current, id]);
  };

  const handleLaunch = async (game: Game) => {
    setWorking(true);
    try {
      const display = await api.getDisplayConfirmationInfo().catch(() => null);
      const displayText = display
        ? `${display.width} × ${display.height} @ ${display.refresh_rate_hz} Hz\nHDR: ${display.hdr_enabled === null ? 'bilgi alınamadı' : display.hdr_enabled ? 'açık' : 'kapalı'}`
        : 'Ekran bilgisi alınamadı';
      const message = `${displayText}\n\nBu bilgiler yalnızca gösterilir; ekran ayarları değiştirilmez.\n\n${game.name} oyununu başlat?`;
      if (!window.confirm(message)) return;
      await api.launchLibraryGame(game.id);
      showToast({ type: 'success', title: 'Oyun başlatıldı', message: game.name });
    } catch (error) {
      showToast({ type: 'error', title: 'Oyun başlatılamadı', message: error instanceof Error ? error.message : 'Kayıtlı EXE dosyası açılamadı.' });
    } finally {
      setWorking(false);
    }
  };

  const handleDelete = async (game: Game) => {
    if (!window.confirm(`“${game.name}” kütüphaneden kaldırılsın mı? İlişkili oyun profilleri de silinir.`)) return;
    setWorking(true);
    try {
      await api.deleteLibraryGame(game.id);
      setGames(current => current.filter(item => item.id !== game.id));
      setDiskSpace(current => { const next = { ...current }; delete next[game.id]; return next; });
      showToast({ type: 'success', title: 'Oyun kaldırıldı', message: game.name });
    } catch (error) {
      showToast({ type: 'error', title: 'Oyun kaldırılamadı', message: error instanceof Error ? error.message : 'Kayıt silinemedi.' });
    } finally {
      setWorking(false);
    }
  };

  const openInstallFolder = async (game: Game) => {
    try { await api.openLibraryGameFolder(game.id); }
    catch (error) { showToast({ type: 'error', title: 'Klasör açılamadı', message: error instanceof Error ? error.message : 'Kurulum klasörü bulunamadı.' }); }
  };

  const toggleFavorite = async (game: Game) => {
    try {
      const updated = await api.saveLibraryGame({
        id: game.id, name: game.name, executablePath: game.executable_path, overrideExecutable: false, restoreLauncher: false, launcher: game.launcher,
        launchArgs: game.launch_args, workingDirectory: game.working_directory, isFavorite: !game.is_favorite,
        tags: game.tags, notes: game.notes,
      });
      setGames(current => current.map(item => item.id === game.id ? updated : item));
    } catch (error) {
      showToast({ type: 'error', title: 'Favori değiştirilemedi', message: error instanceof Error ? error.message : 'Değişiklik kaydedilemedi.' });
    }
  };

  const filteredGames = games
    .filter(game => !favoritesOnly || game.is_favorite)
    .filter(game => !query.trim() || [game.name, game.launcher, ...game.tags].some(value => value?.toLocaleLowerCase('tr').includes(query.toLocaleLowerCase('tr'))))
    .sort((a, b) => sortBy === 'name' ? a.name.localeCompare(b.name, 'tr') : b.created_at - a.created_at);
  const duplicateIds = new Set(games.filter((game, index) => games.some((other, otherIndex) => otherIndex !== index && ((game.executable_path && other.executable_path?.toLocaleLowerCase() === game.executable_path.toLocaleLowerCase()) || game.name.trim().toLocaleLowerCase() === other.name.trim().toLocaleLowerCase()))).map(game => game.id));

  const handleDiskCheck = async (game: Game) => {
    setDiskSpace(current => ({ ...current, [game.id]: 'checking' }));
    try {
      const result = await api.getLibraryGameDiskSpace(game.id);
      setDiskSpace(current => ({ ...current, [game.id]: result }));
    } catch (error) {
      setDiskSpace(current => ({ ...current, [game.id]: error instanceof Error ? error.message : 'Sürücü alanı okunamadı.' }));
    }
  };

  return (
    <div className="min-w-0 space-y-6 p-6">
      <header className="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
        <div>
          <h1 className="text-2xl font-bold text-text">Oyun kütüphanesi</h1>
          <p className="text-text-muted">Oyunlarını ekle ve istediğinde buradan başlat.</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button type="button" onClick={() => void handleDiscover()} className="btn-primary" disabled={working || discovering}>
            <Search className="mr-2 h-4 w-4" /> Yüklü oyunları bul
          </button>
          <button type="button" onClick={() => setDraft(emptyDraft())} className="btn-secondary" disabled={working || discovering}>
            <Plus className="mr-2 h-4 w-4" /> EXE ile ekle
          </button>
          <button type="button" onClick={() => void handleScan()} className="btn-secondary" disabled={working || discovering}>
            <RefreshCw className={`mr-2 h-4 w-4 ${working ? 'animate-spin' : ''}`} /> Bilinen oyunları tara
          </button>
        </div>
      </header>

      <Card title="Kayıtlı oyunlar" subtitle="Kütüphaneyi açmak dosya veya süreç taraması başlatmaz.">
        {loading ? (
          <p className="py-8 text-center text-sm text-text-muted">Kütüphane yükleniyor…</p>
        ) : games.length === 0 ? (
          <div className="py-8 text-center text-text-muted">
            <Gamepad2 className="mx-auto mb-3 h-10 w-10 text-border" />
            <p>Henüz oyun eklenmedi.</p>
            <p className="mt-1 text-sm">Yüklü oyunları bul veya bir EXE dosyası seç.</p>
          </div>
        ) : (
          <div className="space-y-3">
            <div className="flex flex-col gap-2 sm:flex-row">
              <input className="input min-w-0 flex-1" value={query} onChange={event => setQuery(event.target.value)} placeholder="Oyun, başlatıcı veya etikete göre ara" aria-label="Kütüphanede ara" />
              <button type="button" className={favoritesOnly ? 'btn-primary' : 'btn-secondary'} onClick={() => setFavoritesOnly(value => !value)}><Heart className="mr-2 h-4 w-4" />Favoriler</button>
              <select className="input sm:w-44" value={sortBy} onChange={event => setSortBy(event.target.value as 'name' | 'recent')} aria-label="Sıralama">
                <option value="name">Ada göre sırala</option><option value="recent">Son eklenene göre</option>
              </select>
            </div>
            {filteredGames.length === 0 ? <p className="py-6 text-center text-sm text-text-muted">Filtrelerle eşleşen oyun yok.</p> : filteredGames.map(game => (
              <article key={game.id} className="flex flex-col gap-3 rounded-lg border border-border bg-bg-secondary p-4 lg:flex-row lg:items-center lg:justify-between">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="font-semibold text-text">{game.name}</h2>
                    {game.launcher && <span className="badge badge-info text-xs">{game.launcher}</span>}
                    {duplicateIds.has(game.id) && <span className="badge badge-warning text-xs" title="Aynı ad veya EXE yoluna sahip başka kayıt var">Olası mükerrer</span>}
                    {game.tags.map(tag => <span key={tag} className="badge badge-info text-xs">{tag}</span>)}
                    {game.detection_method === 'manual' && <span className="badge badge-success text-xs">Elle eklendi</span>}
                    {game.launch_target_kind === 'manual_exe' && <span className="badge badge-info text-xs">EXE seçimi gerekli</span>}
                  </div>
                  <p className="mt-1 truncate font-mono text-xs text-text-muted" title={game.executable_path || game.install_path || undefined}>{game.executable_path || game.install_path || 'Kurulum yolu kullanılamıyor'}</p>
                  {game.notes && <p className="mt-2 line-clamp-2 whitespace-pre-wrap text-sm text-text-muted">{game.notes}</p>}
                  {diskSpace[game.id] && <p className="mt-2 text-xs text-text-muted" role="status">{diskSpaceMessage(diskSpace[game.id])}</p>}
                </div>
                <div className="flex flex-wrap gap-2">
                  <button type="button" onClick={() => void toggleFavorite(game)} disabled={working} className="btn-secondary text-sm" aria-label={game.is_favorite ? 'Favorilerden çıkar' : 'Favorilere ekle'} title={game.is_favorite ? 'Favorilerden çıkar' : 'Favorilere ekle'}><Heart className={`h-4 w-4 ${game.is_favorite ? 'fill-current text-error' : ''}`} /></button>
                  <button type="button" onClick={() => void handleLaunch(game)} disabled={working || (game.launch_target_kind !== 'steam_appid' && !game.executable_path?.trim())} className="btn-success text-sm">
                    <Play className="mr-1 h-4 w-4" /> Başlat
                  </button>
                  <button type="button" onClick={() => void handleDiskCheck(game)} disabled={diskSpace[game.id] === 'checking'} className="btn-secondary text-sm">
                    <HardDrive className="mr-1 h-4 w-4" /> Boyut ve boş alan
                  </button>
                  <button type="button" onClick={() => void openInstallFolder(game)} disabled={!game.install_path && !game.executable_path} className="btn-secondary text-sm">
                    <FolderOpen className="mr-1 h-4 w-4" /> Klasörü aç
                  </button>
                  <button type="button" onClick={() => setDraft({ id: game.id, name: game.name, executablePath: game.executable_path ?? '', overrideExecutable: Boolean(game.executable_path) && (game.detection_method === 'manual' || game.launch_target_kind === 'manual_exe'), restoreLauncher: false, hasLauncherIdentity: Boolean(game.launcher_game_id), launcher: game.launcher ?? '', launchArgsText: game.launch_args.join('\n'), workingDirectory: game.working_directory ?? '', isFavorite: game.is_favorite, tagsText: game.tags.join(', '), notes: game.notes ?? '' })} className="btn-secondary text-sm" aria-label={`${game.name} oyununu düzenle`}>
                    <Pencil className="mr-1 h-4 w-4" /> Düzenle
                  </button>
                  <button type="button" onClick={() => void handleDelete(game)} disabled={working} className="btn-secondary text-sm text-error" aria-label={`${game.name} oyununu kaldır`}>
                    <Trash2 className="mr-1 h-4 w-4" /> Kaldır
                  </button>
                </div>
              </article>
            ))}
          </div>
        )}
      </Card>

      {draft && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4" role="dialog" aria-modal="true" aria-labelledby="game-draft-title">
          <div className="w-full max-w-xl rounded-xl border border-border bg-bg p-5 shadow-2xl">
            <h2 id="game-draft-title" className="text-lg font-semibold text-text">{draft.id ? 'Oyunu düzenle' : 'Kütüphaneye oyun ekle'}</h2>
            <label className="label mt-4 block" htmlFor="game-name">Oyun adı</label>
            <input id="game-name" className="input" maxLength={100} value={draft.name} onChange={event => setDraft({ ...draft, name: event.target.value })} />
            <label className="mt-3 flex items-center gap-2 text-sm text-text"><input type="checkbox" checked={draft.overrideExecutable} onChange={event => setDraft({ ...draft, overrideExecutable: event.target.checked, restoreLauncher: !event.target.checked && draft.overrideExecutable && draft.hasLauncherIdentity })} />Özel EXE ile başlat (Steam/Epic başlatmasını değiştirebilir)</label>
            <label className="label mt-3 block" htmlFor="game-path">Özel EXE dosyası</label>
            <div className="flex gap-2">
              <input id="game-path" className="input min-w-0 flex-1 font-mono text-sm" disabled={!draft.overrideExecutable} value={draft.executablePath} onChange={event => setDraft({ ...draft, executablePath: event.target.value })} placeholder="Oyun .exe dosyasını seç" />
              <button type="button" onClick={() => void chooseExecutable()} disabled={!draft.overrideExecutable} className="btn-secondary shrink-0" aria-label="EXE dosyası seç"><FolderOpen className="h-4 w-4" /></button>
            </div>
            <label className="label mt-3 block" htmlFor="game-launcher">Başlatıcı (isteğe bağlı)</label>
            <input id="game-launcher" className="input" maxLength={80} value={draft.launcher} onChange={event => setDraft({ ...draft, launcher: event.target.value })} placeholder="Örn. Steam" />
            <label className="label mt-3 block" htmlFor="game-args">Başlatma argümanları (her satıra bir argüman)</label>
            <textarea id="game-args" className="input min-h-20" value={draft.launchArgsText} onChange={event => setDraft({ ...draft, launchArgsText: event.target.value })} placeholder={'-windowed\n-novid'} />
            <label className="label mt-3 block" htmlFor="game-working-dir">Çalışma klasörü (isteğe bağlı)</label>
            <input id="game-working-dir" className="input font-mono text-sm" value={draft.workingDirectory} onChange={event => setDraft({ ...draft, workingDirectory: event.target.value })} placeholder="Boşsa EXE klasörü kullanılır" />
            <label className="label mt-3 block" htmlFor="game-tags">Etiketler (virgülle ayır)</label>
            <input id="game-tags" className="input" value={draft.tagsText} onChange={event => setDraft({ ...draft, tagsText: event.target.value })} placeholder="RPG, Tek oyunculu" />
            <label className="label mt-3 block" htmlFor="game-notes">Notlar</label>
            <textarea id="game-notes" className="input min-h-20" maxLength={4000} value={draft.notes} onChange={event => setDraft({ ...draft, notes: event.target.value })} />
            <label className="mt-3 flex items-center gap-2 text-sm text-text"><input type="checkbox" checked={draft.isFavorite} onChange={event => setDraft({ ...draft, isFavorite: event.target.checked })} />Favorilere ekle</label>
            <p className="mt-3 text-xs text-text-muted">Başlatma işlemi yalnızca seçilen EXE dosyasını açar; Pro Oyun Modu’nu değiştirmez.</p>
            <div className="mt-5 flex justify-end gap-2">
              <button type="button" onClick={() => setDraft(null)} className="btn-secondary" disabled={working}>Vazgeç</button>
              <button type="button" onClick={() => void handleSave()} className="btn-primary" disabled={working || !draft.name.trim() || (draft.overrideExecutable && !draft.executablePath.trim()) || (!draft.id && !draft.overrideExecutable)}>{working ? 'Kaydediliyor…' : 'Kaydet'}</button>
            </div>
          </div>
        </div>
      )}

      {discoveryOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4" role="dialog" aria-modal="true" aria-labelledby="discovery-title">
          <div className="w-full max-w-2xl rounded-xl border border-border bg-bg p-5 shadow-2xl">
            <h2 id="discovery-title" className="text-lg font-semibold text-text">Steam ve Epic oyunları</h2>
            <p className="mt-1 text-sm text-text-muted">Yalnızca başlatıcı kayıtları okunur. Seçtiklerin onaylamadan kütüphaneye eklenmez.</p>
            {discovering ? (
              <p className="py-8 text-center text-sm text-text-muted" role="status">Oyun kayıtları okunuyor…</p>
            ) : candidates.length === 0 ? (
              <div className="py-8 text-center text-sm text-text-muted">
                <Gamepad2 className="mx-auto mb-3 h-9 w-9 text-border" />
                <p>Steam veya Epic’te kurulu oyun bulunamadı.</p>
                <p className="mt-1">Oyun eklemek için EXE dosyasını elle seçebilirsin.</p>
              </div>
            ) : (
              <div className="mt-4 max-h-[55vh] space-y-2 overflow-y-auto pr-1">
                {candidates.map(candidate => {
                  const added = isCandidateAdded(candidate);
                  const selected = selectedCandidates.includes(candidate.id);
                  return (
                    <label key={candidate.id} className={`flex cursor-pointer gap-3 rounded-lg border border-border bg-bg-secondary p-3 ${added ? 'opacity-60' : 'hover:border-accent'}`}>
                      <input
                        type="checkbox"
                        className="mt-1 h-4 w-4 accent-accent"
                        checked={added || selected}
                        disabled={added}
                        onChange={() => toggleCandidate(candidate.id)}
                        aria-label={`${candidate.name} oyununu seç`}
                      />
                      <span className="min-w-0 flex-1">
                        <span className="flex flex-wrap items-center gap-2 font-medium text-text">
                          {candidate.name}
                          <span className="badge badge-info text-xs">{candidate.launcher}</span>
                          {added && <span className="badge badge-success text-xs">Zaten eklendi</span>}
                        </span>
                        <span className="mt-1 block truncate font-mono text-xs text-text-muted" title={candidate.install_path}>{candidate.install_path}</span>
                        <span className="mt-1 block text-xs text-text-muted">
                          {candidate.launch_target_kind === 'steam_appid' ? 'Steam üzerinden başlatılabilir' : candidate.launch_target_kind === 'exe' ? 'Doğrulanmış EXE ile başlatılabilir' : 'Kütüphaneye eklenir; başlatmak için EXE seçmen gerekir'}
                        </span>
                      </span>
                      {added && <Check className="mt-1 h-4 w-4 shrink-0 text-success" aria-hidden="true" />}
                    </label>
                  );
                })}
              </div>
            )}
            <div className="mt-5 flex justify-end gap-2">
              <button type="button" onClick={() => setDiscoveryOpen(false)} className="btn-secondary" disabled={working}>Kapat</button>
              <button type="button" onClick={() => void handleImportCandidates()} className="btn-primary" disabled={working || discovering || selectedCandidates.length === 0}>
                {working ? 'Ekleniyor…' : `Seçilenleri ekle${selectedCandidates.length ? ` (${selectedCandidates.length})` : ''}`}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
