import { type PointerEvent as ReactPointerEvent, useCallback, useRef, useState } from "react";

interface UsePointerReorderOptions {
  onReorder: (from: number, to: number) => void;
}

// A press must move this many pixels before it counts as a drag (vs. a click).
const DRAG_THRESHOLD = 4;

/**
 * Pointer-based grid reordering.
 *
 * We intentionally avoid HTML5 drag-and-drop: with `dragDropEnabled: true`
 * (needed so external file drops surface real filesystem paths) Tauri's native
 * drag handler swallows the webview's HTML5 DnD events, so `draggable` cells
 * never fire dragstart/dragover/drop. Pointer events live on a separate layer
 * and are unaffected, and an internal pointer drag never starts an OS drag
 * session, so it won't be mistaken for a file drop.
 *
 * Each reorderable cell needs `data-reorder-index={index}` and
 * `onPointerDown={onPointerDown(index)}`; hit-testing uses that attribute.
 */
export function usePointerReorder({ onReorder }: UsePointerReorderOptions) {
  const [dragIndex, setDragIndex] = useState<number | null>(null);
  const [overIndex, setOverIndex] = useState<number | null>(null);
  const stateRef = useRef<{
    from: number;
    startX: number;
    startY: number;
    active: boolean;
    over: number | null;
  } | null>(null);

  const onPointerDown = useCallback(
    (index: number) => (event: ReactPointerEvent) => {
      if (event.button !== 0) return;
      stateRef.current = {
        from: index,
        startX: event.clientX,
        startY: event.clientY,
        active: false,
        over: index,
      };

      const move = (ev: PointerEvent) => {
        const state = stateRef.current;
        if (!state) return;
        if (!state.active) {
          if (Math.hypot(ev.clientX - state.startX, ev.clientY - state.startY) < DRAG_THRESHOLD) {
            return;
          }
          state.active = true;
          setDragIndex(state.from);
        }
        const cell = document
          .elementFromPoint(ev.clientX, ev.clientY)
          ?.closest<HTMLElement>("[data-reorder-index]");
        const to = cell ? Number(cell.dataset.reorderIndex) : state.over;
        state.over = to;
        setOverIndex(to);
      };

      const up = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
        const state = stateRef.current;
        stateRef.current = null;
        setDragIndex(null);
        setOverIndex(null);
        if (state?.active && state.over !== null && state.over !== state.from) {
          onReorder(state.from, state.over);
        }
      };

      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
    },
    [onReorder],
  );

  return { dragIndex, overIndex, onPointerDown };
}
