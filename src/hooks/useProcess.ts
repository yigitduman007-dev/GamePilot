// GamePilot Process Hooks
import { useState, useEffect, useCallback, useRef } from 'react';
import { api } from '../services/api';
import { useTelemetryInterval } from './useTelemetry';
import type { ProcessInfo, PowerPlan } from '../types';

export function useProcessList(intervalMs?: number) {
  const [data, setData] = useState<ProcessInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const requestInFlight = useRef(false);
  const telemetryInterval = useTelemetryInterval();
  const pollingInterval = intervalMs ?? telemetryInterval;

  const fetch = useCallback(async () => {
    if (requestInFlight.current) return;
    requestInFlight.current = true;
    try {
      const result = await api.getProcessList();
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      requestInFlight.current = false;
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    let timeout: ReturnType<typeof setTimeout> | undefined;
    const run = async () => {
      if (!active || document.hidden || requestInFlight.current) return;
      await fetch();
      if (active && !document.hidden) timeout = setTimeout(run, pollingInterval);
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
  }, [fetch, pollingInterval]);

  return { data, loading, error, refetch: fetch };
}

export function useProcessDetails(pid: number | null) {
  const [data, setData] = useState<ProcessInfo | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const fetch = useCallback(async () => {
    if (!pid) return;
    try {
      setLoading(true);
      const result = await api.getProcessDetails(pid);
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to fetch process details');
    } finally {
      setLoading(false);
    }
  }, [pid]);

  useEffect(() => {
    fetch();
  }, [fetch]);

  return { data, loading, error, refetch: fetch };
}

export function useSetPriority() {
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const execute = useCallback(async (process: ProcessInfo, priority: string) => {
    try {
      setLoading(true);
      setError(null);
      if (!process.exe_path) throw new Error('Process executable path is unavailable');
      const result = await api.setProcessPriority(process.pid, process.exe_path, process.start_time, priority);
      return result;
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to set priority';
      setError(msg);
      throw err;
    } finally {
      setLoading(false);
    }
  }, []);

  return { execute, loading, error };
}

export function usePowerPlans() {
  const [data, setData] = useState<PowerPlan[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const fetch = useCallback(async () => {
    try {
      const result = await api.getPowerPlans();
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to fetch power plans');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    fetch();
  }, [fetch]);

  return { data, loading, error, refetch: fetch };
}

export function useActivePowerPlan() {
  const [data, setData] = useState<PowerPlan | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const fetch = useCallback(async () => {
    try {
      const result = await api.getActivePowerPlan();
      setData(result);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to fetch active power plan');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    fetch();
  }, [fetch]);

  return { data, loading, error, refetch: fetch };
}

export function useSetPowerPlan() {
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const execute = useCallback(async (guid: string) => {
    try {
      setLoading(true);
      setError(null);
      const result = await api.setPowerPlan(guid);
      return result;
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to set power plan';
      setError(msg);
      throw err;
    } finally {
      setLoading(false);
    }
  }, []);

  return { execute, loading, error };
}