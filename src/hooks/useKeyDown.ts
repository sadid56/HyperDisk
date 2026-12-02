import { useEffect, useRef } from "react";

/**
 * Registers a window keydown listener while `enabled` is true, always invoking
 * the latest `handler` without re-subscribing on every render.
 */
export function useKeyDown(
  handler: (event: KeyboardEvent) => void,
  enabled: boolean = true,
) {
  const handlerRef = useRef(handler);
  handlerRef.current = handler;

  useEffect(() => {
    if (!enabled) return;
    const listener = (event: KeyboardEvent) => handlerRef.current(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, [enabled]);
}
