import { useEffect } from "react";
import { useStore } from "./store";

export function useInstallPolling(enabled: boolean) {
  const refresh = useStore((state) => state.refresh);
  useEffect(() => {
    if (!enabled) return;
    // The first status comes from boot. Keep reading Steam as long as this screen is waiting.
    const timer = window.setInterval(() => void refresh(true), 1_500);
    return () => window.clearInterval(timer);
  }, [enabled, refresh]);
}
