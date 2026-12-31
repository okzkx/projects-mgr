import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

export type PresenceState = 'enter' | 'open' | 'exit';

/** 检测系统或浏览器是否开启了减弱动态效果偏好 */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || !window.matchMedia) return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * 零依赖双态进出场挂载 Hook：
 * - 打开时通过双帧 rAF 从 `enter` 平滑切入 `open`；
 * - 关闭时先进入 `exit` 播放退场动画，结束后再卸载 DOM；
 * - 连续快点可随时打断旧定时器反向接管；`animateOnMount = false` 可防默认展开项首帧闪空。
 */
export function usePresence(
  open: boolean,
  exitMs = 155,
  animateOnMount = true,
): { mounted: boolean; dataState: PresenceState } {
  const [mounted, setMounted] = useState(open);
  const [state, setState] = useState<PresenceState>(() => {
    if (!open) return 'exit';
    return !animateOnMount || prefersReducedMotion() ? 'open' : 'enter';
  });
  const mountedRef = useRef(open);
  const isFirstEffectRef = useRef(true);

  useEffect(() => {
    const first = isFirstEffectRef.current;
    isFirstEffectRef.current = false;
    const reduced = prefersReducedMotion();

    if (open) {
      mountedRef.current = true;
      setMounted(true);
      if (reduced || (first && !animateOnMount)) {
        setState('open');
        return;
      }
      setState('enter');
      let raf2 = 0;
      const raf1 = window.requestAnimationFrame(() => {
        raf2 = window.requestAnimationFrame(() => setState('open'));
      });
      return () => {
        window.cancelAnimationFrame(raf1);
        window.cancelAnimationFrame(raf2);
      };
    }

    if (!mountedRef.current) return;
    if (reduced) {
      mountedRef.current = false;
      setState('exit');
      setMounted(false);
      return;
    }
    setState('exit');
    const timer = window.setTimeout(() => {
      mountedRef.current = false;
      setMounted(false);
    }, exitMs);
    return () => window.clearTimeout(timer);
  }, [open, exitMs, animateOnMount]);

  return { mounted, dataState: state };
}

/** 弹层退场期间保留最后一份非空对象快照，防止关闭瞬间内容先变白板再滑出 */
export function useRetainedValue<T>(value: T | null | undefined): T | null {
  const ref = useRef<T | null>(value ?? null);
  if (value !== null && value !== undefined) {
    ref.current = value;
  }
  return value ?? ref.current;
}

/** 短暂状态标记 Hook（适用于原地绿勾确认、切主题短暂过渡类与新增项目落位高亮，支持随时重入重置） */
export function useTransientFlag(durationMs = 1350): [boolean, () => void] {
  const [active, setActive] = useState(false);
  const timerRef = useRef<number | null>(null);

  const trigger = useCallback(() => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    setActive(true);
    timerRef.current = window.setTimeout(() => {
      timerRef.current = null;
      setActive(false);
    }, durationMs);
  }, [durationMs]);

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    };
  }, []);

  return [active, trigger];
}

export interface SlidingIndicatorRect {
  left: number;
  width: number;
  visible: boolean;
  animated: boolean;
}

/**
 * 测量容器内当前激活页签的位置与宽度，用于驱动 `transform: translateX(...)` 滑移指示器；
 * 首次挂载直接就位不飞入，后续切换与窗口缩放通过 ResizeObserver 实时同步。
 */
export function useSlidingIndicator(
  containerRef: React.RefObject<HTMLElement | null>,
  activeSelector: string,
  deps: readonly unknown[],
): SlidingIndicatorRect {
  const [rect, setRect] = useState<SlidingIndicatorRect>({
    left: 0,
    width: 0,
    visible: false,
    animated: false,
  });
  const hasMeasuredRef = useRef(false);

  const measure = useCallback(() => {
    const container = containerRef.current;
    if (!container) return;
    const activeEl = container.querySelector<HTMLElement>(activeSelector);
    if (!activeEl) {
      setRect((prev) => (prev.visible ? { ...prev, visible: false } : prev));
      return;
    }
    const nextLeft = activeEl.offsetLeft;
    const nextWidth = activeEl.offsetWidth;
    const shouldAnimate = hasMeasuredRef.current && !prefersReducedMotion();
    hasMeasuredRef.current = true;
    setRect((prev) => {
      if (
        prev.visible &&
        prev.left === nextLeft &&
        prev.width === nextWidth &&
        prev.animated === shouldAnimate
      ) {
        return prev;
      }
      return {
        left: nextLeft,
        width: nextWidth,
        visible: nextWidth > 0,
        animated: shouldAnimate,
      };
    });
  }, [activeSelector, containerRef]);

  useLayoutEffect(() => {
    measure();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [measure, ...deps]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => measure());
    ro.observe(container);
    return () => ro.disconnect();
  }, [containerRef, measure]);

  return rect;
}
