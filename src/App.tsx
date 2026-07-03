import { listen } from "@tauri-apps/api/event";
import { open as dialogOpen } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { toast, Toaster } from "sonner";

import { AppSidebar } from "@/components/app/app-sidebar";
import { PreviewPane } from "@/components/app/preview-pane";
import { useFileDropzone } from "@/hooks/use-file-dropzone";
import { useImageFiles } from "@/hooks/use-image-files";
import { type FilmModeValue, type Progress, renderSheet } from "@/lib/tauri-images";

export default function App() {
  const [mode, setMode] = useState<FilmModeValue>("35mm");
  const [memo, setMemo] = useState("");
  const [outputFileName, setOutputFileName] = useState("index_sheet");
  const [isGenerating, setIsGenerating] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);

  const {
    frames,
    isAnalyzing,
    openFilePicker,
    handlePaths,
    reanalyzeForMode,
    reorderFrames,
    clearImages,
  } = useImageFiles(mode);

  const { isDraggingOver } = useFileDropzone({ onPathsDropped: handlePaths });

  // Progress events from Rust (analyze / decode / compose / done).
  useEffect(() => {
    const unlisten = listen<Progress>("progress", (event) => {
      setProgress(event.payload.phase === "done" ? null : event.payload);
    });
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, []);

  const handleModeChange = useCallback(
    (next: FilmModeValue) => {
      setMode(next);
      void reanalyzeForMode(next);
    },
    [reanalyzeForMode],
  );

  const handleExport = useCallback(async () => {
    if (frames.length === 0) {
      toast.error("書き出す画像がありません");
      return;
    }

    const outDir = await dialogOpen({
      directory: true,
      multiple: false,
      title: "保存先フォルダを選択",
    });
    if (!outDir) return;

    setIsGenerating(true);
    try {
      await renderSheet(
        frames.map((f) => f.path),
        outDir,
        outputFileName,
        mode,
        memo,
      );
      toast.success("書き出しが完了しました");
      clearImages();
      setMemo("");
    } catch (err) {
      console.error(err);
      toast.error(`書き出しに失敗しました: ${String(err)}`);
    } finally {
      setIsGenerating(false);
      setProgress(null);
    }
  }, [frames, outputFileName, mode, memo, clearImages]);

  return (
    <div className="flex h-screen overflow-hidden bg-[#1a1a1a] text-white">
      <Toaster position="bottom-right" theme="dark" />

      <AppSidebar
        imagesCount={frames.length}
        mode={mode}
        onModeChange={handleModeChange}
        memo={memo}
        onMemoChange={setMemo}
        outputFileName={outputFileName}
        onOutputFileNameChange={setOutputFileName}
        onPickFiles={() => void openFilePicker()}
        onExport={() => void handleExport()}
        canExport={!isGenerating && !isAnalyzing && frames.length > 0}
        isGenerating={isGenerating}
        isAnalyzing={isAnalyzing}
      />

      <main className="flex flex-1 flex-col overflow-hidden">
        <PreviewPane
          frames={frames}
          mode={mode}
          memo={memo}
          isDraggingOver={isDraggingOver}
          onPickFiles={openFilePicker}
          onReorder={reorderFrames}
          progress={progress}
        />
      </main>
    </div>
  );
}
