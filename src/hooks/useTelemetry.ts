// GamePilot Telemetry Hooks
import { createContext, createElement, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { api } from '../services/api';
import type { SystemInfo, CpuUsage, RamUsage, GpuUsage, SystemSnapshot } from '../types';

const DEFAULT_TELEMETRY_INTERVAL_MS = 1000;
const TelemetryIntervalContext = createContext(DEFAULT_TELEMETRY_INTERVAL_MS);

export function TelemetrySettingsProvider({ children }: { children: ReactNode }) {
  const [intervalMs, setIntervalMs] = useState(DEFAULT_TELEMETRY_INTERVAL_MS);

  useEffect(() => {
    let active = true;
    const applyInterval = (value: number) => {
      if (Number.isFinite(value) && value > 0) setIntervalMs(Math.max(1000, value));
    };
    const onSettingsSaved = (event: Event) => {
      const interval = (event as CustomEvent<number>).detail;
      applyInterval(interval);
    };
    window.addEventListener('gamepilot-telemetry-interval-change', onSettingsSaved);
    api.getSettings()
      .then(settings => {
        if (active) applyInterval(settings.telemetry.interval_ms);
      })
      .catch(() => {});
    return () => {
      active = false;
      window.removeEventListener('gamepilot-telemetry-interval-change', onSettingsSaved);
    };
  }, []);

  return createElement(TelemetryIntervalContext.Provider, { value: intervalMs }, children);
}

export function useTelemetryInterval() {
  return useContext(TelemetryIntervalContext);
}

function useVisiblePolling(callback: () => Promise<void>, intervalMs?: number) {
  useEffect(() => {
    let active = true;
    let inFlight = false;
    let timeout: ReturnType<typeof setTimeout> | undefined;

    const run = async () => {
      if (!active || document.hidden || inFlight) return;
      inFlight = true;
      try {
        await callback();
      } finally {
        inFlight = false;
        if (active && intervalMs !== undefined && !document.hidden) {
          timeout = setTimeout(run, intervalMs);
        }
      }
    };

    const onVisibilityChange = () => {
      if (document.hidden) {
        if (timeout !== undefined) clearTimeout(timeout);
      } else {
        if (timeout !== undefined) clearTimeout(timeout);
        void run();
      }
    };

    document.addEventListener('visibilitychange', onVisibilityChange);
    if (!document.hidden) void run();
    return () => {
      active = false;
      if (timeout !== undefined) clearTimeout(timeout);
      document.removeEventListener('visibilitychange', onVisibilityChange);
    };
  }, [callback, intervalMs]);
}

export function useSystemInfo() {
  const [data, setData] = useState<SystemInfo | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const inFlight = useRef(false);

  const fetch = useCallback(async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    try {
      setLoading(true);
      const result = await api.getSystemInfo();
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to fetch system info');
    } finally {
      inFlight.current = false;
      setLoading(false);
    }
  }, []);

  useVisiblePolling(fetch);

  return { data, loading, error, refetch: fetch };
}

export function useCpuUsage(intervalMs?: number) {
  const [data, setData] = useState<CpuUsage | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const inFlight = useRef(false);
  const configuredInterval = useTelemetryInterval();

  const fetch = useCallback(async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    try {
      const result = await api.getCpuUsage();
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to fetch CPU usage');
    } finally {
      inFlight.current = false;
      setLoading(false);
    }
  }, []);

  useVisiblePolling(fetch, intervalMs ?? configuredInterval);

  return { data, loading, error, refetch: fetch };
}

export function useRamUsage(intervalMs?: number) {
  const [data, setData] = useState<RamUsage | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const inFlight = useRef(false);
  const configuredInterval = useTelemetryInterval();

  const fetch = useCallback(async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    try {
      const result = await api.getRamUsage();
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to fetch RAM usage');
    } finally {
      inFlight.current = false;
      setLoading(false);
    }
  }, []);

  useVisiblePolling(fetch, intervalMs ?? configuredInterval);

  return { data, loading, error, refetch: fetch };
}

export function useGpuUsage(intervalMs?: number) {
  const [data, setData] = useState<GpuUsage | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const inFlight = useRef(false);
  const configuredInterval = useTelemetryInterval();

  const fetch = useCallback(async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    try {
      const result = await api.getGpuUsage();
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to fetch GPU usage');
    } finally {
      inFlight.current = false;
      setLoading(false);
    }
  }, []);

  useVisiblePolling(fetch, intervalMs ?? configuredInterval);

  return { data, loading, error, refetch: fetch };
}

export function useSystemSnapshot(intervalMs: number = 15000) {
  const [data, setData] = useState<SystemSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const inFlight = useRef(false);

  const fetch = useCallback(async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    try {
      const result = await api.getSystemSnapshot();
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to fetch system snapshot');
    } finally {
      inFlight.current = false;
      setLoading(false);
    }
  }, []);

  useVisiblePolling(fetch, intervalMs);

  return { data, loading, error, refetch: fetch };
}

// Re-export useProcessList from useProcess for convenience
export { useProcessList, useProcessDetails, useSetPriority, usePowerPlans, useActivePowerPlan, useSetPowerPlan } from './useProcess';