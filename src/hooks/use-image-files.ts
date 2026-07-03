import { open as dialogOpen } from "@tauri-apps/plugin-dialog";
import { useCallback, useRef, useState } from "react";
import { toast } from "sonner";

import { analyzeImages, type FilmModeValue, type Frame, isAcceptedPath } from "@/lib/tauri-images";

export function useImageFiles(mode: FilmModeValue) {
  const [frames, setFrames] = useState<Frame[]>([]);
  const [isAnalyzing, setIsAnalyzing] = useState(false);
  // Latest mode, so async callbacks (drop handlers) always thumbnail correctly.
  const modeRef = useRef(mode);
  modeRef.current = mode;

  const clearImages = useCallback(() => {
    setFrames([]);
  }, []);

  const handlePaths = useCallback(async (paths: string[]) => {
    const accepted = paths.filter(isAcceptedPath);
    if (accepted.length === 0) {
      toast.error("対応フォーマット（JPEG/PNG）の画像を選択してください");
      return;
    }

    setIsAnalyzing(true);
    try {
      const {
        frames: next,
        total,
        capacity,
      } = await analyzeImages(accepted, modeRef.current, true);
      if (total > capacity) {
        toast.warning(`${capacity}枚を超える画像は無視されます（${total - capacity}枚スキップ）`);
      }
      setFrames(next);
    } catch (err) {
      console.error(err);
      toast.error(`画像の読み込みに失敗しました: ${String(err)}`);
    } finally {
      setIsAnalyzing(false);
    }
  }, []);

  // Re-thumbnail the current frames (preserving order) for a new mode.
  const reanalyzeForMode = useCallback(async (nextMode: FilmModeValue) => {
    modeRef.current = nextMode;
    setFrames((current) => {
      if (current.length === 0) return current;
      setIsAnalyzing(true);
      analyzeImages(
        current.map((f) => f.path),
        nextMode,
        false,
      )
        .then(({ frames: next }) => setFrames(next))
        .catch((err) => {
          console.error(err);
          toast.error(`プレビューの更新に失敗しました: ${String(err)}`);
        })
        .finally(() => setIsAnalyzing(false));
      return current;
    });
  }, []);

  // Move a frame from one index to another (manual drag reorder).
  const reorderFrames = useCallback((from: number, to: number) => {
    setFrames((current) => {
      if (from === to || from < 0 || to < 0 || from >= current.length || to >= current.length) {
        return current;
      }
      const next = current.slice();
      const [moved] = next.splice(from, 1);
      next.splice(to, 0, moved);
      return next;
    });
  }, []);

  const openFilePicker = useCallback(async () => {
    const selected = await dialogOpen({
      multiple: true,
      directory: false,
      title: "写真を選択",
      filters: [{ name: "画像", extensions: ["jpg", "jpeg", "png"] }],
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    await handlePaths(paths);
  }, [handlePaths]);

  return {
    frames,
    isAnalyzing,
    openFilePicker,
    handlePaths,
    reanalyzeForMode,
    reorderFrames,
    clearImages,
  };
}
