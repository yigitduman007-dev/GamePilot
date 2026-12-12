// GamePilot Pro Game Mode Page
import { useCallback, useEffect, useState } from 'react';
import { Trash2, Edit, Shield, CheckCircle, XCircle, HelpCircle, Zap, Loader2 } from 'lucide-react';
import { Card } from '../components/ui/Card';
import { ProGameModeSwitch } from '../components/ui/ProGameModeSwitch';
import { api } from '../services/api';
import { useToast } from '../components/ui/Toast';
import type { GameModeProfile, ApplicationRule, ProtectedProcess, GameModeSession, GameModeCloseTarget, SessionAction } from '../types';
import { clsx } from 'clsx';

const RULE_TYPES = [
  { value: 'keep', label: 'KEEP', desc: 'Uygulamaya dokunma', color: 'success', icon: CheckCircle },
  { value: 'ask', label: 'ASK', desc: 'Kullanıcıya sor', color: 'warning', icon: HelpCircle },
  { value: 'close', label: 'CLOSE', desc: 'Normal kapatma isteği gönder', color: 'error', icon: XCircle },
];

const MATCH_TYPES = [
  { value: 'exact', label: 'Tam Eşleşme' },
  { value: 'contains', label: 'İçerir' },
  { value: 'regex', label: 'Regex' },
];

export function ProGameMode() {
  const { showToast } = useToast();
  const [profiles, setProfiles] = useState<GameModeProfile[]>([]);
  const [selectedProfile, setSelectedProfile] = useState<GameModeProfile | null>(null);
  const [rules, setRules] = useState<ApplicationRule[]>([]);
  const [protectedProcesses, setProtectedProcesses] = useState<ProtectedProcess[]>([]);
  const [sessions, setSessions] = useState<GameModeSession[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [activeSession, setActiveSession] = useState<GameModeSession | null>(null);
  const [closeTargets, setCloseTargets] = useState<GameModeCloseTarget[]>([]);
  const [selectedCloseTargets, setSelectedCloseTargets] = useState<Set<string>>(new Set());
  const [showClosePreview, setShowClosePreview] = useState(false);
  const [sessionActions, setSessionActions] = useState<SessionAction[]>([]);

  // Forms
  const [profileForm, setProfileForm] = useState<Partial<GameModeProfile>>({
    name: '', description: '', is_default: false, action_on_start: 'ask', action_on_end: 'restore', auto_activate: true
  });
  const [editingProfileId, setEditingProfileId] = useState<string | null>(null);

  const [ruleForm, setRuleForm] = useState<Partial<ApplicationRule>>({
    profile_id: '', process_name: '', exe_path: '', rule_type: 'close', match_type: 'exact', priority: 0
  });
  const [editingRuleId, setEditingRuleId] = useState<string | null>(null);

  const [protectedForm, setProtectedForm] = useState<Partial<ProtectedProcess>>({
    process_name: '', exe_path: '', reason: '', is_system: false
  });

  const loadProfileData = useCallback(async (profileId: string) => {
    try {
      const profileRules = await api.getGameModeRules(profileId);
      setRules(profileRules);
    } catch (error) {
      showToast({ type: 'error', title: 'Kurallar yüklenemedi', message: error instanceof Error ? error.message : 'Profil kuralları okunamadı.' });
    }
  }, [showToast]);

  const loadAll = useCallback(async () => {
    setLoading(true);
    try {
      const [profs, prot, runningSession] = await Promise.all([
        api.getGameModeProfiles(),
        api.getProtectedProcesses(),
        api.getActiveGameModeSession(),
      ]);
      setProfiles(profs);
      setProtectedProcesses(prot);
      setActiveSession(runningSession);
      if (runningSession) {
        setSessionActions(await api.getGameModeSessionActions(runningSession.id));
      }
      if (profs.length > 0 && !selectedProfile) {
        setSelectedProfile(profs[0]);
        await loadProfileData(profs[0].id);
      }
    } catch (error) {
      showToast({ type: 'error', title: 'Hata', message: error instanceof Error ? error.message : 'Veriler yüklenemedi' });
    } finally {
      setLoading(false);
    }
  }, [loadProfileData, selectedProfile, showToast]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const activeSessionId = activeSession?.id;
  useEffect(() => {
    if (!activeSessionId) return;
    const refreshActions = async () => {
      try {
        setSessionActions(await api.getGameModeSessionActions(activeSessionId));
      } catch {
        // Keep the last known action state visible; the next poll retries.
      }
    };
    void refreshActions();
    const timer = window.setInterval(refreshActions, 4000);
    return () => window.clearInterval(timer);
  }, [activeSessionId]);

  const handleProfileSelect = (profile: GameModeProfile) => {
    setSelectedProfile(profile);
    loadProfileData(profile.id);
    setEditingProfileId(null);
    setEditingRuleId(null);
  };

  // Profile CRUD
  const handleCreateProfile = async () => {
    if (!profileForm.name?.trim()) return;
    setSaving(true);
    try {
      const newProfile = await api.createGameModeProfile({ ...profileForm, id: '', created_at: 0, updated_at: 0 } as GameModeProfile);
      setProfiles(prev => [...prev, newProfile]);
      setProfileForm({ name: '', description: '', is_default: false, action_on_start: 'ask', action_on_end: 'restore', auto_activate: true });
      showToast({ type: 'success', title: 'Profil Oluşturuldu', message: newProfile.name });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Oluşturulamadı' });
    } finally { setSaving(false); }
  };

  const handleUpdateProfile = async () => {
    if (!editingProfileId) return;
    setSaving(true);
    try {
      const updated = await api.updateGameModeProfile({ ...profileForm, id: editingProfileId } as GameModeProfile);
      setProfiles(prev => prev.map(p => p.id === editingProfileId ? updated : p));
      if (selectedProfile?.id === editingProfileId) setSelectedProfile(updated);
      setEditingProfileId(null);
      showToast({ type: 'success', title: 'Güncellendi', message: updated.name });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Güncellenemedi' });
    } finally { setSaving(false); }
  };

  const handleDeleteProfile = async (id: string) => {
    if (!confirm('Bu profili silmek istediğinizden emin misiniz?')) return;
    try {
      await api.deleteGameModeProfile(id);
      const remainingProfiles = profiles.filter(profile => profile.id !== id);
      setProfiles(remainingProfiles);
      if (selectedProfile?.id === id) {
        const fallback = remainingProfiles[0] ?? null;
        setSelectedProfile(fallback);
        setRules([]);
        if (fallback) await loadProfileData(fallback.id);
      }
      showToast({ type: 'success', title: 'Silindi', message: 'Profil kaldırıldı' });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Silinemedi' });
    }
  };

  const startEditProfile = (profile: GameModeProfile) => {
    setEditingProfileId(profile.id);
    setProfileForm({ name: profile.name, description: profile.description, is_default: profile.is_default, action_on_start: profile.action_on_start, action_on_end: profile.action_on_end, auto_activate: profile.auto_activate });
  };

  // Rule CRUD
  const handleCreateRule = async () => {
    if (!ruleForm.process_name?.trim() || !selectedProfile) return;
    setSaving(true);
    try {
      const newRule = await api.createGameModeRule({ ...ruleForm, profile_id: selectedProfile.id, id: '', created_at: 0 } as ApplicationRule);
      setRules(prev => [...prev, newRule]);
      setRuleForm({ profile_id: selectedProfile.id, process_name: '', exe_path: '', rule_type: 'close', match_type: 'exact', priority: 0 });
      showToast({ type: 'success', title: 'Kural Eklendi', message: newRule.process_name });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Eklenemedi' });
    } finally { setSaving(false); }
  };

  const handleUpdateRule = async () => {
    if (!editingRuleId) return;
    setSaving(true);
    try {
      const updated = await api.updateGameModeRule({ ...ruleForm, id: editingRuleId } as ApplicationRule);
      setRules(prev => prev.map(r => r.id === editingRuleId ? updated : r));
      setEditingRuleId(null);
      showToast({ type: 'success', title: 'Güncellendi', message: updated.process_name });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Güncellenemedi' });
    } finally { setSaving(false); }
  };

  const handleDeleteRule = async (id: string) => {
    try {
      await api.deleteGameModeRule(id);
      setRules(prev => prev.filter(r => r.id !== id));
      showToast({ type: 'success', title: 'Silindi', message: 'Kural kaldırıldı' });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Silinemedi' });
    }
  };

  const startEditRule = (rule: ApplicationRule) => {
    setEditingRuleId(rule.id);
    setRuleForm({ ...rule });
  };

  // Protected Processes
  const handleAddProtected = async () => {
    if (!protectedForm.process_name?.trim()) return;
    setSaving(true);
    try {
      const added = await api.addProtectedProcess(protectedForm as ProtectedProcess);
      setProtectedProcesses(prev => [...prev, added]);
      setProtectedForm({ process_name: '', exe_path: '', reason: '', is_system: false });
      showToast({ type: 'success', title: 'Eklendi', message: added.process_name });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Eklenemedi' });
    } finally { setSaving(false); }
  };

  const handleRemoveProtected = async (id: string) => {
    try {
      await api.removeProtectedProcess(id);
      setProtectedProcesses(prev => prev.filter(p => p.id !== id));
      showToast({ type: 'success', title: 'Kaldırıldı', message: 'Koruma kaldırıldı' });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Kaldırılamadı' });
    }
  };

  // Session Control
  const targetKey = (target: GameModeCloseTarget) => `${target.pid}:${target.start_time}`;

  const beginGameMode = async (targets: GameModeCloseTarget[]) => {
    if (!selectedProfile) return;
    setSaving(true);
    try {
      const session = await api.startGameModeSession(selectedProfile.id, undefined, targets);
      setActiveSession(session);
      setSessions(prev => [session, ...prev]);
      setShowClosePreview(false);
      setCloseTargets([]);
      setSelectedCloseTargets(new Set());
      setSessionActions(await api.getGameModeSessionActions(session.id));
      showToast({
        type: 'success',
        title: 'Pro Game Mode started',
        message: 'Validated games will use High priority while this session is active.',
      });
    } catch (err) {
      showToast({ type: 'error', title: 'Could not start', message: err instanceof Error ? err.message : 'Session could not be started' });
    } finally {
      setSaving(false);
    }
  };

  const handleStartSession = async () => {
    if (!selectedProfile) return;
    setSaving(true);
    try {
      const targets = await api.previewGameModeCloseTargets(selectedProfile.id);
      if (targets.length > 0) {
        setCloseTargets(targets);
        setSelectedCloseTargets(new Set(targets.map(targetKey)));
        setShowClosePreview(true);
      } else {
        await beginGameMode([]);
      }
    } catch (err) {
      showToast({ type: 'error', title: 'Could not scan close rules', message: err instanceof Error ? err.message : 'No apps were closed' });
    } finally {
      setSaving(false);
    }
  };

  const handleConfirmStart = async (withSelectedClosures: boolean) => {
    const targets = withSelectedClosures
      ? closeTargets.filter(target => selectedCloseTargets.has(targetKey(target)))
      : [];
    await beginGameMode(targets);
  };

  const handleEndSession = async () => {
    if (!activeSession) return;
    try {
      const ended = await api.endGameModeSession(activeSession.id);
      setSessionActions(await api.getGameModeSessionActions(ended.id));
      setActiveSession(null);
      setSessions(prev => prev.map(s => s.id === ended.id ? ended : s));
      showToast({ type: 'success', title: 'Pro Game Mode stopped', message: 'GamePilot restored priorities it changed, unless another app changed them afterward.' });
    } catch (err) {
      showToast({ type: 'error', title: 'Hata', message: err instanceof Error ? err.message : 'Sonlandırılamadı' });
    }
  };

  const getRuleTypeInfo = (type: string) => RULE_TYPES.find(r => r.value === type) || RULE_TYPES[2];

  return (
    <div className="p-6 space-y-6 min-w-0">
      <ProGameModeSwitch />
      <details className="rounded-xl border border-border bg-bg-card p-4">
        <summary className="cursor-pointer font-medium text-text focus-visible:outline focus-visible:outline-2 focus-visible:outline-accent">
          Gelişmiş profiller ve uygulama güvenlik kuralları
        </summary>
        <div className="mt-5 space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold text-text flex items-center gap-2">
            <Zap className="w-6 h-6 text-warning" />
            Pro Game Mode
          </h1>
          <p className="text-text-muted">Açık onayla tanımlı uygulamalara normal kapatma isteği gönderir; çalışan oyunlara oturum boyunca High öncelik verir.</p>
        </div>
        {activeSession && (
          <div className="flex items-center gap-3 px-4 py-2 bg-warning/10 border border-warning/30 rounded-lg animate-pulse">
            <span className="text-warning font-medium">Oyun modu aktif</span>
            <button onClick={handleEndSession} className="btn-error text-sm">
              <XCircle className="w-4 h-4 mr-1" /> Durdur
            </button>
          </div>
        )}
      </div>

      {showClosePreview && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4" role="dialog" aria-modal="true" aria-labelledby="close-preview-title">
          <div className="w-full max-w-2xl rounded-xl border border-border bg-bg p-5 shadow-2xl">
            <h2 id="close-preview-title" className="text-xl font-semibold text-text">Oyun modu başlamadan uygulamaları inceleyin</h2>
            <p className="mt-2 text-sm text-text-muted">
              Seçilen uygulamalara normal Windows kapatma isteği (WM_CLOSE) gönderilir. Çalışmanızı kaydetmenizi isteyebilirler. GamePilot uygulamaları zorla sonlandırmaz.
            </p>
            <div className="mt-4 max-h-72 space-y-2 overflow-y-auto">
              {closeTargets.map(target => {
                const key = targetKey(target);
                const checked = selectedCloseTargets.has(key);
                return (
                  <label key={key} className="flex cursor-pointer items-start gap-3 rounded-lg border border-border bg-bg-secondary p-3">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => setSelectedCloseTargets(previous => {
                        const next = new Set(previous);
                        if (next.has(key)) next.delete(key); else next.add(key);
                        return next;
                      })}
                      className="mt-1 h-4 w-4 accent-accent"
                    />
                    <span className="min-w-0 flex-1">
                      <span className="block font-medium text-text">{target.process_name} · PID {target.pid}</span>
                      <span className="block break-all text-xs text-text-muted">{target.exe_path}</span>
                      <span className="block text-xs text-text-muted">{target.visible_window_count} visible window(s)</span>
                    </span>
                  </label>
                );
              })}
            </div>
            <div className="mt-5 flex flex-wrap justify-end gap-2">
              <button onClick={() => setShowClosePreview(false)} disabled={saving} className="btn-secondary">İptal</button>
              <button onClick={() => void handleConfirmStart(false)} disabled={saving} className="btn-secondary">Uygulamaları kapatmadan başlat</button>
              <button onClick={() => void handleConfirmStart(true)} disabled={saving} className="btn-warning">
                {saving ? <Loader2 className="mr-2 inline h-4 w-4 animate-spin" /> : null}
                {selectedCloseTargets.size} kapatma isteğini onayla
              </button>
            </div>
          </div>
        </div>
      )}

      {loading ? (
        <div className="flex justify-center py-12">
          <Loader2 className="w-8 h-8 text-accent animate-spin" />
        </div>
      ) : (
        <div className="grid grid-cols-1 xl:grid-cols-3 gap-6">
          {/* Profiles Panel */}
          <Card title="Pro Game Mode Profilleri" subtitle={`${profiles.length} profil`} className="xl:col-span-1 h-full flex flex-col">
            <div className="mb-4 p-3 bg-bg-secondary rounded-lg">
              <label className="label">Yeni Profil</label>
              <input
                type="text"
                placeholder="Profil adı"
                value={profileForm.name || ''}
                onChange={e => setProfileForm({...profileForm, name: e.target.value})}
                className="input mb-2"
              />
              <textarea
                placeholder="Açıklama (isteğe bağlı)"
                value={profileForm.description || ''}
                onChange={e => setProfileForm({...profileForm, description: e.target.value})}
                className="input mb-2"
                rows={2}
              />
              <div className="flex items-center gap-4 text-sm">
                <label className="flex items-center gap-1 cursor-pointer">
                  <input type="checkbox" checked={profileForm.auto_activate} onChange={e => setProfileForm({...profileForm, auto_activate: e.target.checked})} className="w-4 h-4 rounded border-border bg-bg text-accent" />
                  Oyun başlangıcında auto-aktif
                </label>
              </div>
              <div className="flex gap-2 mt-3">
                {editingProfileId ? (
                  <>
                    <button onClick={handleUpdateProfile} disabled={saving} className="btn-primary flex-1">{saving ? <Loader2 className="w-4 h-4 animate-spin" /> : 'Güncelle'}</button>
                    <button onClick={() => { setEditingProfileId(null); setProfileForm({ name: '', description: '', is_default: false, action_on_start: 'ask', action_on_end: 'restore', auto_activate: true }); }} className="btn-secondary">İptal</button>
                  </>
                ) : (
                  <button onClick={handleCreateProfile} disabled={saving || !profileForm.name} className="btn-primary flex-1">{saving ? <Loader2 className="w-4 h-4 animate-spin" /> : 'Oluştur'}</button>
                )}
              </div>
            </div>

            <div className="flex-1 overflow-y-auto space-y-2">
              {profiles.map(profile => (
                <div
                  key={profile.id}
                  className={clsx(
                    'p-3 rounded-lg border transition-all cursor-pointer',
                    selectedProfile?.id === profile.id
                      ? 'bg-accent/10 border-accent/30'
                      : 'bg-bg-secondary border-border hover:border-accent/50'
                  )}
                  onClick={() => handleProfileSelect(profile)}
                >
                  <div className="flex items-start justify-between">
                    <div className="flex-1 min-w-0">
                      <div className="flex items-center gap-2">
                        <p className="font-medium text-text truncate">{profile.name}</p>
                        {profile.is_default && <span className="badge badge-info text-xs">Varsayılan</span>}
                        {profile.auto_activate && <span className="badge badge-success text-xs">Auto</span>}
                      </div>
                      <p className="text-xs text-text-muted truncate mt-1">{profile.description || 'Açıklama yok'}</p>
                      <div className="flex items-center gap-2 mt-2 text-xs text-text-muted">
                        <span>Başlangıç: {profile.action_on_start}</span>
                        <span>Bitiş: {profile.action_on_end}</span>
                      </div>
                    </div>
                    <div className="flex items-center gap-1 ml-2">
                      <button onClick={e => { e.stopPropagation(); startEditProfile(profile); }} className="p-1 text-text-muted hover:text-accent" title="Düzenle"><Edit className="w-4 h-4" /></button>
                      <button onClick={e => { e.stopPropagation(); handleDeleteProfile(profile.id); }} className="p-1 text-text-muted hover:text-error" title="Sil"><Trash2 className="w-4 h-4" /></button>
                    </div>
                  </div>
                </div>
              ))}
              {profiles.length === 0 && (
                <div className="text-center py-8 text-text-muted">
                  <Zap className="w-10 h-10 mx-auto mb-2 text-border" />
                  <p>Henüz profil yok</p>
                  <p className="text-sm">Yukarıdan oluşturun</p>
                </div>
              )}
            </div>
          </Card>

          {/* Rules Panel */}
          <Card title={selectedProfile ? `Kurallar: ${selectedProfile.name}` : 'Profil Seçin'} subtitle={`${rules.length} kural`} className="xl:col-span-1 h-full flex flex-col">
            <div className="mb-4 p-3 bg-bg-secondary rounded-lg">
              <label className="label">Yeni Kural</label>
              <input
                type="text"
                placeholder="Süreç adı (örn: chrome.exe)"
                value={ruleForm.process_name || ''}
                onChange={e => setRuleForm({...ruleForm, process_name: e.target.value})}
                className="input mb-2"
              />
              <input
                type="text"
                placeholder="Tam yol (isteğe bağlı)"
                value={ruleForm.exe_path || ''}
                onChange={e => setRuleForm({...ruleForm, exe_path: e.target.value})}
                className="input mb-2"
              />
              <div className="grid grid-cols-2 gap-2 mb-2">
                <select value={ruleForm.rule_type || 'close'} onChange={e => setRuleForm({...ruleForm, rule_type: e.target.value})} className="input py-2">
                  {RULE_TYPES.map(r => <option key={r.value} value={r.value}>{r.label}</option>)}
                </select>
                <select value={ruleForm.match_type || 'exact'} onChange={e => setRuleForm({...ruleForm, match_type: e.target.value})} className="input py-2">
                  {MATCH_TYPES.map(m => <option key={m.value} value={m.value}>{m.label}</option>)}
                </select>
              </div>
              <div className="flex gap-2">
                {editingRuleId ? (
                  <>
                    <button onClick={handleUpdateRule} disabled={saving} className="btn-primary flex-1">{saving ? <Loader2 className="w-4 h-4 animate-spin" /> : 'Güncelle'}</button>
                    <button onClick={() => { setEditingRuleId(null); setRuleForm({ process_name: '', exe_path: '', rule_type: 'close', match_type: 'exact', priority: 0 }); }} className="btn-secondary">İptal</button>
                  </>
                ) : (
                  <button onClick={handleCreateRule} disabled={saving || !ruleForm.process_name} className="btn-primary flex-1">{saving ? <Loader2 className="w-4 h-4 animate-spin" /> : 'Ekle'}</button>
                )}
              </div>
            </div>

            <div className="flex-1 overflow-y-auto space-y-2">
              {rules.map(rule => {
                const info = getRuleTypeInfo(rule.rule_type);
                return (
                  <div key={rule.id} className="p-3 rounded-lg bg-bg-secondary border border-border">
                    <div className="flex items-start justify-between">
                      <div className="flex-1 min-w-0">
                        <div className="flex items-center gap-2 flex-wrap">
                          <span className={clsx('badge', `badge-${info.color}`)}>{info.icon && <info.icon className="w-3 h-3 mr-1" />}{info.label}</span>
                          <span className="font-mono text-sm text-text truncate max-w-[200px]">{rule.process_name}</span>
                          {rule.exe_path && <span className="text-xs text-text-muted truncate max-w-[150px]">{rule.exe_path}</span>}
                          <span className="badge badge-info text-xs">{rule.match_type}</span>
                        </div>
                      </div>
                      <div className="flex items-center gap-1 ml-2">
                        <button onClick={() => startEditRule(rule)} className="p-1 text-text-muted hover:text-accent" title="Düzenle"><Edit className="w-4 h-4" /></button>
                        <button onClick={() => handleDeleteRule(rule.id)} className="p-1 text-text-muted hover:text-error" title="Sil"><Trash2 className="w-4 h-4" /></button>
                      </div>
                    </div>
                  </div>
                );
              })}
              {rules.length === 0 && (
                <div className="text-center py-8 text-text-muted">
                  <Shield className="w-10 h-10 mx-auto mb-2 text-border" />
                  <p>Bu profil için kural yok</p>
                  <p className="text-sm">Yukarıdan ekleyin</p>
                </div>
              )}
            </div>
          </Card>

          {/* Protected Processes + Sessions */}
          <Card title="Koruma Listesi & Oturumlar" subtitle="Koruma kayıtları otomatik uygulanan kapatma kurallarını sınırlar" className="h-full flex flex-col">
            <div className="mb-4 p-3 bg-bg-secondary rounded-lg">
              <label className="label">Koruma Ekle</label>
              <input
                type="text"
                placeholder="Süreç adı (örn: explorer.exe)"
                value={protectedForm.process_name || ''}
                onChange={e => setProtectedForm({...protectedForm, process_name: e.target.value})}
                className="input mb-2"
              />
              <input
                type="text"
                placeholder="Tam yol (isteğe bağlı)"
                value={protectedForm.exe_path || ''}
                onChange={e => setProtectedForm({...protectedForm, exe_path: e.target.value})}
                className="input mb-2"
              />
              <input
                type="text"
                placeholder="Neden (isteğe bağlı)"
                value={protectedForm.reason || ''}
                onChange={e => setProtectedForm({...protectedForm, reason: e.target.value})}
                className="input mb-2"
              />
              <button onClick={handleAddProtected} disabled={saving || !protectedForm.process_name} className="btn-primary w-full">{saving ? <Loader2 className="w-4 h-4 animate-spin" /> : 'Listeye Ekle'}</button>
            </div>

            <div className="flex-1 overflow-y-auto space-y-2 mb-6">
              {protectedProcesses.map(proc => (
                <div key={proc.id} className="flex items-center justify-between p-2 rounded bg-bg-secondary border border-border">
                  <div className="flex items-center gap-2">
                    <Shield className="w-4 h-4 text-success" />
                    <div>
                      <p className="font-mono text-sm text-text">{proc.process_name}</p>
                      {proc.exe_path && <p className="text-xs text-text-muted truncate max-w-[200px]">{proc.exe_path}</p>}
                      {proc.reason && <p className="text-xs text-text-muted">{proc.reason}</p>}
                    </div>
                  </div>
                  <button onClick={() => handleRemoveProtected(proc.id)} className="p-1 text-text-muted hover:text-error"><Trash2 className="w-4 h-4" /></button>
                </div>
              ))}
              {protectedProcesses.length === 0 && (
                <div className="text-center py-6 text-text-muted">
                  <Shield className="w-8 h-8 mx-auto mb-2 text-border" />
                  <p>Korunan süreç yok</p>
                </div>
              )}
            </div>

            <div className="border-t border-border pt-4">
              <h4 className="font-medium text-text mb-3">Oturum Geçmişi</h4>
              <div className="space-y-2 max-h-40 overflow-y-auto">
                {sessions.map(session => (
                  <div key={session.id} className="p-2 rounded bg-bg-secondary border border-border text-sm">
                    <div className="flex items-center justify-between">
                      <span className="font-mono">{new Date(session.started_at * 1000).toLocaleString()}</span>
                      <span className={clsx('badge', session.ended_at ? 'badge-success' : 'badge-warning')}>
                        {session.ended_at ? 'Tamamlandı' : 'Aktif'}
                      </span>
                    </div>
                    {session.actions_taken && <p className="text-xs text-text-muted mt-1">Eylemler: {session.actions_taken}</p>}
                  </div>
                ))}
                {sessions.length === 0 && <p className="text-center text-text-muted py-4">Henüz oturum yok</p>}
              </div>

              {(activeSession || sessionActions.length > 0) && (
                <div className="mt-4 rounded-lg border border-border bg-bg-secondary p-3">
                  <div className="flex items-center justify-between gap-3">
                    <h5 className="font-medium text-text">Session actions</h5>
                    <span className="text-xs text-text-muted">{activeSession ? 'Refreshes while active' : 'Last session results'}</span>
                  </div>
                  <div className="mt-2 max-h-48 space-y-2 overflow-y-auto">
                    {sessionActions.length === 0 && <p className="text-sm text-text-muted">No matching game or close-rule actions yet.</p>}
                    {sessionActions.map((action, index) => (
                      <div key={action.id ?? `${action.action_type}-${action.target_pid}-${index}`} className="rounded border border-border p-2 text-xs">
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-medium text-text">{action.action_type.replace(/_/g, ' ')} · {action.target_process}</span>
                          <span className={clsx('badge text-xs', action.success ? 'badge-success' : action.new_state === 'pending' ? 'badge-warning' : 'badge-error')}>
                            {action.success ? 'Applied' : action.new_state === 'pending' ? 'Pending' : 'Skipped'}
                          </span>
                        </div>
                        {action.new_state && <p className="mt-1 text-text-muted">{action.new_state}</p>}
                        {action.error_message && <p className="mt-1 text-text-muted">{action.error_message}</p>}
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {selectedProfile && !activeSession && (
                <button onClick={handleStartSession} disabled={saving} className="btn-success w-full mt-4">
                  {saving ? <Loader2 className="w-4 h-4 mr-2 animate-spin" /> : <Zap className="w-4 h-4 mr-2" />}
                  Start Pro Game Mode
                </button>
              )}
            </div>
          </Card>

          {/* Rule Types Legend */}
          <Card title="Kural Türleri" subtitle="Nasıl çalışır?" className="xl:col-span-3">
            <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
              {RULE_TYPES.map(type => (
                <div key={type.value} className="p-4 rounded-lg border bg-bg-secondary">
                  <div className="flex items-center gap-3 mb-3">
                    <type.icon className={clsx('w-5 h-5', `text-${type.color}`)} />
                    <div>
                      <p className="font-semibold text-text">{type.label}</p>
                      <p className="text-sm text-text-muted">{type.desc}</p>
                    </div>
                  </div>
                  <div className="text-sm text-text-muted space-y-1">
                    {type.value === 'keep' && (
                      <>
                        <p>• Eşleşen uygulamalar kapatma hedefi olarak listelenmez</p>
                        <p>• Kullanıcı tarafından eklenen koruma kayıtları CLOSE kuralını engeller</p>
                        <p>• Windows, güvenlik araçları ve oyun başlatıcıları ayrıca korunur</p>
                      </>
                    )}
                    {type.value === 'ask' && (
                      <>
                        <p>• ASK kuralları otomatik karar vermez</p>
                        <p>• Bir kullanıcı onay akışı henüz bağlanmadı</p>
                        <p>• Bu kurallar herhangi bir uygulamayı kapatmaz</p>
                      </>
                    )}
                    {type.value === 'close' && (
                      <>
                        <p>• Yalnızca tam eşleşen CLOSE kuralları öneri listesine alınır</p>
                        <p>• Başlatmadan önce her hedef için açık onay gerekir</p>
                        <p>• Yalnızca normal WM_CLOSE isteği gönderilir; zorla sonlandırma yoktur</p>
                      </>
                    )}
                  </div>
                </div>
              ))}
            </div>
          </Card>
        </div>
      )}
        </div>
      </details>
    </div>
  );
}