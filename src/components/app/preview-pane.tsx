import { Image as ImageIcon, LayoutGrid, Upload } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { usePointerReorder } from "@/hooks/use-pointer-reorder";
import {
  type FilmModeValue,
  filmModeInfo,
  type Frame,
  previewSheet,
  type Progress,
  SHEET_HEIGHT,
  SHEET_WIDTH,
} from "@/lib/tauri-images";

interface PreviewPaneProps {
  frames: Frame[];
  mode: FilmModeValue;
  memo: string;
  isDraggingOver: boolean;
  onPickFiles: () => void;
  onReorder: (from: number, to: number) => void;
  progress: Progress | null;
}

const PHASE_LABEL: Record<Progress["phase"], string> = {
  analyze: "読み込み中",
  decode: "書き出し中",
  compose: "合成中",
  done: "完了",
};

// Debounce before (re)rendering the full sheet so typing in the memo field
// while on the preview tab doesn't kick off a render on every keystroke.
const PREVIEW_DEBOUNCE_MS = 350;

function ProgressBar({ progress }: { progress: Progress }) {
  const pct = progress.total > 0 ? Math.round((progress.done / progress.total) * 100) : 0;
  const indeterminate = progress.phase === "compose";
  return (
    <div className="flex items-center gap-3 border-b border-[#333] px-6 py-2">
      <span className="text-[11px] tracking-wider whitespace-nowrap text-[#888]">
        {PHASE_LABEL[progress.phase]}
        {!indeterminate && ` ${progress.done}/${progress.total}`}
      </span>
      <div className="h-1 flex-1 overflow-hidden rounded-full bg-[#333]">
        <div
          className="h-full rounded-full bg-white/70 transition-all"
          style={{ width: indeterminate ? "100%" : `${pct}%` }}
        />
      </div>
    </div>
  );
}

function ReorderGrid({
  frames,
  info,
  isDraggingOver,
  onReorder,
}: {
  frames: Frame[];
  info: ReturnType<typeof filmModeInfo>;
  isDraggingOver: boolean;
  onReorder: (from: number, to: number) => void;
}) {
  const { dragIndex, overIndex, onPointerDown } = usePointerReorder({ onReorder });
  return (
    <div
      className={`grid w-full gap-1 ${isDraggingOver ? "opacity-50" : ""}`}
      style={{ gridTemplateColumns: `repeat(${info.cols}, minmax(0, 1fr))` }}
    >
      {frames.map((frame, index) => (
        <div
          key={frame.path}
          data-reorder-index={index}
          onPointerDown={onPointerDown(index)}
          className={`relative cursor-grab touch-none overflow-hidden rounded-sm bg-[#333] transition-opacity select-none active:cursor-grabbing ${
            dragIndex === index
              ? "opacity-40"
              : dragIndex !== null && overIndex === index
                ? "ring-2 ring-white/60"
                : ""
          }`}
          style={{ aspectRatio: info.cellAspect }}
        >
          {frame.thumb ? (
            <img
              src={frame.thumb}
              alt={frame.fileName}
              draggable={false}
              className="h-full w-full object-cover"
            />
          ) : (
            <div className="h-full w-full bg-[#cccccc]" />
          )}
          <div className="absolute right-0.5 bottom-0.5 rounded-[1px] bg-white/90 px-1 text-[9px] leading-4 font-bold text-black">
            {String(index + 1).padStart(2, "0")}
          </div>
        </div>
      ))}
    </div>
  );
}

function SheetPreview({
  frames,
  mode,
  memo,
  active,
}: {
  frames: Frame[];
  mode: FilmModeValue;
  memo: string;
  active: boolean;
}) {
  const paths = useMemo(() => frames.map((f) => f.path), [frames]);
  const key = `${paths.join("|")}::${mode}::${memo}`;
  const [preview, setPreview] = useState<{ url: string; key: string } | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!active || paths.length === 0 || loading || preview?.key === key) return;
    const timer = setTimeout(() => {
      setLoading(true);
      setError(null);
      previewSheet(paths, mode, memo)
        .then((url) => setPreview({ url, key }))
        .catch((err) => setError(String(err)))
        .finally(() => setLoading(false));
    }, PREVIEW_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [active, key, paths, mode, memo, preview, loading]);

  return (
    <div className="flex h-full flex-col items-center justify-center gap-3">
      {error ? (
        <p className="text-sm text-red-400">プレビューの生成に失敗しました: {error}</p>
      ) : preview ? (
        <img
          src={preview.url}
          alt="最終出力プレビュー"
          className={`max-h-full max-w-full rounded-sm object-contain shadow-lg transition-opacity ${
            loading ? "opacity-40" : ""
          }`}
        />
      ) : loading ? (
        <p className="text-sm text-[#888]">プレビューを生成中...</p>
      ) : (
        <p className="text-sm text-[#666]">プレビューを準備中...</p>
      )}
    </div>
  );
}

export function PreviewPane({
  frames,
  mode,
  memo,
  isDraggingOver,
  onPickFiles,
  onReorder,
  progress,
}: PreviewPaneProps) {
  const info = filmModeInfo(mode);
  const [tab, setTab] = useState("grid");

  return (
    <>
      <div className="flex items-center justify-between border-b border-[#333] px-6 py-3">
        <span className="text-[11px] tracking-wider text-[#666] uppercase">
          PREVIEW - {info.label}
        </span>
        <span className="text-[11px] tracking-wider text-[#666]">
          JPEG - {SHEET_WIDTH}x{SHEET_HEIGHT}
        </span>
      </div>

      {progress && <ProgressBar progress={progress} />}

      {frames.length === 0 ? (
        <div className="flex-1 overflow-auto p-6">
          <div
            className={`flex h-full cursor-pointer flex-col items-center justify-center rounded-lg border-2 border-dashed transition-colors ${isDraggingOver ? "border-white/40 bg-white/5" : "border-[#444]"}`}
            onClick={onPickFiles}
          >
            <Upload className="mb-3 h-10 w-10 text-[#555]" />
            <p className="text-sm text-[#555]">写真をドラッグ&ドロップ、またはクリックして選択</p>
            <p className="mt-1 text-xs text-[#444]">
              JPEG / PNG - 最大{info.capacity}枚 · ドラッグで並べ替え
            </p>
          </div>
        </div>
      ) : (
        <Tabs value={tab} onValueChange={setTab} className="min-h-0 flex-1 gap-0 overflow-hidden">
          <div className="border-b border-[#333] px-6 py-2">
            <TabsList>
              <TabsTrigger value="grid">
                <LayoutGrid />
                並べ替え
              </TabsTrigger>
              <TabsTrigger value="preview">
                <ImageIcon />
                プレビュー
              </TabsTrigger>
            </TabsList>
          </div>

          <TabsContent value="grid" className="min-h-0 overflow-auto p-6">
            <ReorderGrid
              frames={frames}
              info={info}
              isDraggingOver={isDraggingOver}
              onReorder={onReorder}
            />
          </TabsContent>

          <TabsContent value="preview" className="min-h-0 overflow-auto bg-[#151515] p-6">
            <SheetPreview frames={frames} mode={mode} memo={memo} active={tab === "preview"} />
          </TabsContent>
        </Tabs>
      )}
    </>
  );
}
