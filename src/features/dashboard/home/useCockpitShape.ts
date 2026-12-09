import { useLayoutEffect, useState, type RefObject } from "react";

export type CockpitShape = "rail" | "strip" | "compact";

export const RAIL_MIN_PX = 1000;

export const cockpitShape = (width: number | null, tuned: boolean): CockpitShape =>
  !tuned ? "compact" : width !== null && width >= RAIL_MIN_PX ? "rail" : "strip";

export function useCockpitShape(ref: RefObject<HTMLElement | null>, tuned: boolean): CockpitShape {
  const [width, setWidth] = useState<number | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setWidth(el.offsetWidth);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [ref]);
  return cockpitShape(width, tuned);
}
