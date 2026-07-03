import { Download, Film, Upload } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { FILM_MODES, type FilmModeValue, filmModeInfo } from "@/lib/tauri-images";

interface AppSidebarProps {
  imagesCount: number;
  mode: FilmModeValue;
  onModeChange: (value: FilmModeValue) => void;
  memo: string;
  onMemoChange: (value: string) => void;
  outputFileName: string;
  onOutputFileNameChange: (value: string) => void;
  onPickFiles: () => void;
  onExport: () => void;
  canExport: boolean;
  isGenerating: boolean;
  isAnalyzing: boolean;
}

export function AppSidebar({
  imagesCount,
  mode,
  onModeChange,
  memo,
  onMemoChange,
  outputFileName,
  onOutputFileNameChange,
  onPickFiles,
  onExport,
  canExport,
  isGenerating,
  isAnalyzing,
}: AppSidebarProps) {
  const capacity = filmModeInfo(mode).capacity;

  return (
    <aside className="flex h-full w-70 min-w-70 flex-col border-r border-[#333] bg-[#232323]">
      <div className="flex items-center gap-2.5 px-5 py-5">
        <Film className="h-5 w-5 text-white opacity-80" />
        <span className="text-[15px] font-semibold tracking-tight">negadice</span>
      </div>

      <Separator className="bg-[#333]" />

      <div className="flex flex-1 flex-col gap-5 overflow-y-auto px-5 py-5">
        <div className="flex flex-col gap-3">
          <span className="text-[11px] tracking-widest text-[#888] uppercase">ソースファイル</span>
          <Button
            variant="outline"
            className="w-full gap-2 border-[#444] bg-[#2a2a2a] text-white hover:bg-[#333] hover:text-white"
            onClick={onPickFiles}
            disabled={isAnalyzing}
          >
            <Upload className="h-4 w-4" />
            {isAnalyzing ? "読み込み中..." : "写真を選択"}
          </Button>
          {imagesCount > 0 && (
            <span className="text-[12px] text-[#888]">
              {imagesCount} / {capacity} frames
            </span>
          )}
        </div>

        <Separator className="bg-[#333]" />

        <div className="flex flex-col gap-4">
          <span className="text-[11px] tracking-widest text-[#888] uppercase">シート設定</span>

          <div className="flex flex-col gap-1.5">
            <span className="text-[12px] text-[#aaa]">フィルム</span>
            <Select value={mode} onValueChange={(v) => onModeChange(v as FilmModeValue)}>
              <SelectTrigger className="border-[#444] bg-[#2a2a2a] text-white">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {FILM_MODES.map((m) => (
                  <SelectItem key={m.value} value={m.value}>
                    {m.label}（最大{m.capacity}枚）
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>

          <div className="flex flex-col gap-1.5">
            <label htmlFor="sheet-memo" className="text-[12px] text-[#aaa]">
              メモ（シート上部に印字）
            </label>
            <textarea
              id="sheet-memo"
              value={memo}
              onChange={(event) => onMemoChange(event.target.value)}
              placeholder="ロール名・日付・現像所など"
              rows={2}
              className="resize-none rounded-md border border-[#444] bg-[#2a2a2a] px-2.5 py-1.5 text-[12px] text-white outline-none placeholder:text-[#666] focus:border-[#777]"
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <label htmlFor="output-file-name" className="text-[12px] text-[#aaa]">
              ファイル名
            </label>
            <input
              id="output-file-name"
              value={outputFileName}
              onChange={(event) => onOutputFileNameChange(event.target.value)}
              placeholder="index_sheet"
              className="h-8 rounded-md border border-[#444] bg-[#2a2a2a] px-2.5 text-[12px] text-white outline-none placeholder:text-[#666] focus:border-[#777]"
            />
            <span className="text-[11px] text-[#666]">拡張子 .jpg は自動で追加されます</span>
          </div>
        </div>
      </div>

      <div className="border-t border-[#333] px-5 py-5">
        <Button
          className="w-full gap-2 bg-white font-medium text-black hover:bg-gray-100"
          onClick={onExport}
          disabled={!canExport}
        >
          <Download className="h-4 w-4" />
          {isGenerating ? "生成中..." : "書き出す"}
        </Button>
      </div>
    </aside>
  );
}
