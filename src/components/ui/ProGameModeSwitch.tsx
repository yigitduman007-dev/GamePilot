import { useEffect, useState } from 'react';
import { Loader2, Zap } from 'lucide-react';
import { Card } from './Card';
import { useToast } from './Toast';
import { api } from '../../services/api';
import type { GameModeCloseTarget, GameModeSession, SessionAction } from '../../types';

function targetKey(target: GameModeCloseTarget): string {
  return `${target.pid}:${target.start_time}:${target.exe_path.toLowerCase()}`;
}

export function ProGameModeSwitch() {
  const { showToast } = useToast();
  const [session, setSession] = useState<GameModeSession | null>(null);
  const [actions, setActions] = useState<SessionAction[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [previewTargets, setPreviewTargets] = useState<GameModeCloseTarget[] | null>(null);
  const [startupRegistered, setStartupRegistered] = useState<boolean | null>(null);
  const [activationAnimationId, setActivationAnimationId] = useState<string | null>(null);

  useEffect(() => {
    if (!activationAnimationId) return;
    const timeout = window.setTimeout(() => setActivationAnimationId(null), 650);
    return () => window.clearTimeout(timeout);
  }, [activationAnimationId]);

  useEffect(() => {
    let cancelled = false;
    const load = async () => {
      try {
        const active = await api.getActiveGameModeSession();
        if (cancelled) return;
        setSession(active);
        if (active) {
          const [activeActions, startupStatus] = await Promise.all([
            api.getGameModeSessionActions(active.id).catch(() => []),
            api.getProGameModeStartupStatus().catch(() => null),
          ]);
          if (cancelled) return;
          setActions(activeActions);
          setStartupRegistered(startupStatus);
        } else {
          setStartupRegistered(false);
        }
      } catch (error) {
        if (!cancelled) {
          showToast({
            type: 'error',
            title: 'Pro Oyun Modu durumu okunamadı',
            message: error instanceof Error ? error.message : 'Mod durumu kullanılamıyor.'
          });
        }
      } finally {
        if (!cancelled) setLoading(false);
      }
    };
    void load();
    return () => { cancelled = true; };
  }, [showToast]);

  useEffect(() => {
    if (!session) return;
    let requestInFlight = false;
    const refreshActions = async () => {
      if (document.visibilityState !== 'visible' || requestInFlight) return;
      requestInFlight = true;
      try {
        setActions(await api.getGameModeSessionActions(session.id));
      } catch {
        // Keep the last confirmed summary if the refresh is temporarily unavailable.
      } finally {
        requestInFlight = false;
      }
    };
    const onVisibilityChange = () => {
      if (document.visibilityState === 'visible') void refreshActions();
    };
    const interval = window.setInterval(() => void refreshActions(), 5000);
    document.addEventListener('visibilitychange', onVisibilityChange);
    return () => {
      window.clearInterval(interval);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, [session]);

  const startMode = async (closeTargets: GameModeCloseTarget[]) => {
    setSaving(true);
    try {
      const started = await api.setProGameModeEnabled(true, closeTargets);
      if (!started) throw new Error('The backend did not create an active session.');
      setSession(started);
      setActivationAnimationId(started.id);
      try {
        setActions(await api.getGameModeSessionActions(started.id));
      } catch {
        setActions([]);
      }
      setPreviewTargets(null);

      let resumesAtSignIn = false;
      try {
        resumesAtSignIn = await api.getProGameModeStartupStatus();
      } catch {
        // The current session stays usable even if startup status cannot be read.
      }
      setStartupRegistered(resumesAtSignIn);
      showToast({
        type: resumesAtSignIn ? 'success' : 'warning',
        title: resumesAtSignIn ? 'Pro Oyun Modu açık' : 'Pro Oyun Modu bu oturum için açık',
        message: resumesAtSignIn
          ? 'Kullanılabilir performans planı uygulandı; desteklenen oyunlara Yüksek öncelik verilecek.'
          : 'Mod şu anda açık ancak Windows yeniden başladığında otomatik sürdürülmeyebilir.',
      });
    } catch (error) {
      showToast({
        type: 'error',
        title: 'Pro Oyun Modu açılamadı',
        message: error instanceof Error ? error.message : 'Mod başlatılamadı.'
      });
    } finally {
      setSaving(false);
    }
  };

  const handleToggle = async () => {
    if (saving || loading) return;
    if (session) {
      setSaving(true);
      try {
        await api.setProGameModeEnabled(false);
        setSession(null);
        setActions([]);
        setStartupRegistered(false);
        setActivationAnimationId(null);
        showToast({
          type: 'success',
          title: 'Pro Oyun Modu kapalı',
          message: 'GamePilot, dışarıdan değiştirilmemiş ayarları geri yükledi.'
        });
      } catch (error) {
        showToast({
          type: 'error',
          title: 'Pro Oyun Modu kapatılamadı',
          message: error instanceof Error ? error.message : 'Geri yükleme başarısız oldu; yeniden deneyebilmen için mod açık kaldı.'
        });
      } finally {
        setSaving(false);
      }
      return;
    }

    setSaving(true);
    try {
      const targets = await api.previewProGameModeCloseTargets();
      setSaving(false);
      if (targets.length > 0) {
        setPreviewTargets(targets);
      } else {
        await startMode([]);
      }
    } catch (error) {
      setSaving(false);
      showToast({
        type: 'warning',
        title: 'Uygulama taraması yapılamadı',
        message: 'Pro Oyun Modu yine de açılabilir; hiçbir uygulama kapatılmayacak.'
      });
      await startMode([]);
    }
  };

  const powerPlanAction = actions
    .filter(action => action.action_type === 'set_power_plan')
    .slice(-1)[0];
  const priorityActions = actions.filter(action => action.action_type === 'set_priority');
  const appliedPriorityCount = priorityActions.filter(action => action.success && action.new_state === 'high').length;
  const failedPriorityCount = priorityActions.filter(action => !action.success && action.new_state === 'failed').length;
  const closeActions = actions.filter(action => action.action_type === 'wm_close');
  const closeRequestCount = closeActions.filter(action => action.success && action.new_state?.startsWith('wm_close_requested:')).length;
  const skippedCloseCount = closeActions.length - closeRequestCount;

  const powerPlanMessage = !powerPlanAction
    ? 'Güç planı durumu kontrol ediliyor.'
    : powerPlanAction.success
      ? powerPlanAction.new_state === 'already_active'
        ? 'Tanınan en yüksek performans planı zaten etkindi.'
        : 'Performans planı uygulandı; modu kapatırken geri alınır. Planı sen değiştirirsen tercihin korunur.'
      : `Plan değiştirilmedi: ${powerPlanAction.error_message ?? 'uygun bir plan kullanılamıyor.'}`;
  const priorityMessage = appliedPriorityCount > 0
    ? `Bu oturumda ${appliedPriorityCount} desteklenen oyuna Yüksek öncelik verildi.`
    : failedPriorityCount > 0
      ? `${failedPriorityCount} algılanan oyunun önceliği yükseltilemedi.`
      : 'Desteklenen oyun bekleniyor; diğer işlemlere dokunulmaz.';
  const closeMessage = closeActions.length === 0
    ? 'Uygulama kapatma isteği gönderilmedi.'
    : `${closeRequestCount} kapatma isteği gönderildi${skippedCloseCount ? `; ${skippedCloseCount} hedef atlandı` : ''}.`;
  const startupMessage = startupRegistered === null
    ? 'Windows açılışında sürdürme durumu denetlenemedi.'
    : startupRegistered
      ? 'Windows’ta oturum açınca sürdürülecek.'
      : 'Şu anda açık; yeniden başlatma sonrası otomatik sürdürme kullanılamıyor.';

  return (
    <>
      <Card title="Pro Oyun Modu" subtitle="Geri alınabilir performans değişiklikleri için tek anahtar">
        <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
          <div className="min-w-0">
            <p className="font-medium text-text">{session ? 'Açık · arka planda çalışıyor' : 'Kapalı'}</p>
            <p className="mt-1 max-w-2xl text-sm text-text-muted">
              {session
                ? 'Desteklenen oyunlara Yüksek öncelik verilir. Pencereyi kapatınca mod sistem tepsisinde çalışmayı sürdürür.'
                : 'Kurulu en yüksek performans planını kullanır ve desteklenen oyunlara Yüksek öncelik verir.'}
            </p>
            {session && (
              <div
                key={session.id}
                aria-live="polite"
                className={`mt-4 rounded-lg border border-border bg-bg-secondary/50 p-3 ${activationAnimationId === session.id ? 'pro-mode-activation-summary' : ''}`}
              >
                <p className="text-sm font-semibold text-text">Neler değişti?</p>
                <div className="mt-2 grid gap-2 text-xs text-text-muted sm:grid-cols-2">
                  <p><span className="font-medium text-text">Güç planı:</span> {powerPlanMessage}</p>
                  <p><span className="font-medium text-text">Oyun önceliği:</span> {priorityMessage}</p>
                  <p><span className="font-medium text-text">Uygulama kapatma:</span> {closeMessage}</p>
                  <p><span className="font-medium text-text">Windows açılışı:</span> {startupMessage}</p>
                </div>
              </div>
            )}
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={Boolean(session)}
            aria-label={`Pro Game Mode ${session ? 'AÇIK' : 'KAPALI'}`}
            disabled={saving || loading}
            onClick={() => void handleToggle()}
            className={`relative inline-flex h-8 w-[4.5rem] shrink-0 items-center rounded-full transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:cursor-wait disabled:opacity-60 ${session ? 'bg-success' : 'bg-border'}`}
          >
            <span className={`absolute text-[10px] font-bold text-white ${session ? 'left-2' : 'right-2'}`}>
              {session ? 'AÇIK' : 'KAPALI'}
            </span>
            <span className={`relative z-10 inline-flex h-6 w-6 items-center justify-center rounded-full bg-white shadow transition-transform ${session ? 'translate-x-9' : 'translate-x-1'}`}>
              {saving || loading ? <Loader2 className="h-3.5 w-3.5 animate-spin text-accent" /> : <Zap className="h-3.5 w-3.5 text-accent" />}
            </span>
          </button>
        </div>
      </Card>

      {previewTargets && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4" role="dialog" aria-modal="true" aria-labelledby="pro-mode-close-title">
          <div className="w-full max-w-xl rounded-xl border border-border bg-bg p-5 shadow-2xl">
            <h2 id="pro-mode-close-title" className="text-lg font-semibold text-text">Tanımlı arka plan uygulamaları kapatılsın mı?</h2>
            <p className="mt-2 text-sm text-text-muted">
              Bu uygulamalara normal Windows kapatma isteği gönderilir; çalışmanızı kaydetmenizi isteyebilirler. Bilinmeyen, Windows, güvenlik, sürücü ve oyun başlatıcı süreçleri kapatılmaz.
            </p>
            <ul className="mt-4 max-h-48 space-y-2 overflow-y-auto text-sm text-text">
              {previewTargets.map(target => (
                <li key={targetKey(target)} className="rounded-lg bg-bg-secondary p-3">
                  <span className="block font-medium">{target.process_name}</span>
                  <span className="block truncate text-xs text-text-muted" title={target.exe_path}>{target.exe_path}</span>
                </li>
              ))}
            </ul>
            <div className="mt-5 flex flex-wrap justify-end gap-2">
              <button type="button" onClick={() => setPreviewTargets(null)} disabled={saving} className="btn-secondary">Cancel</button>
              <button type="button" onClick={() => void startMode([])} disabled={saving} className="btn-secondary">Uygulamaları kapatmadan başlat</button>
              <button type="button" onClick={() => void startMode(previewTargets)} disabled={saving} className="btn-warning">
                {saving && <Loader2 className="mr-2 inline h-4 w-4 animate-spin" />}
                Başlat ve listelenen uygulamaları kapat
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
