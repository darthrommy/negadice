# negadice — アーキテクチャと検証

写真を並べたインデックスシート（コンタクトシート）JPEG を生成する Tauri アプリ。
フィルムフォーマット別のグリッドで、1シート＝1ロールを想定。

## 処理の置き場所（重要）

CPU を使う処理はすべて **Rust 側 (`src-tauri/src/`)** に集約している。フロント（React/TS）は「パスを集める・プレビューを出す・並べ替える・コマンドを叩く」だけの薄い層。

Rust はモジュール分割してある：

- `geometry.rs` — シート寸法（3000×2100固定）と `FilmMode`（ハーフ/35mm/645/66/67）のグリッド・セル配置。
- `text.rs` — 埋め込みフォント **UDEV Gothic 35JPDOC**（OFL、`assets/fonts/`）で数字ラベルとメモを ab_glyph 描画。
- `naming.rs` — 拡張子判定・ファイル名サニタイズ・出力パス生成・自然順ソート。
- `render.rs` — cover-fit・番号ラベル・メモヘッダー・合成・JPEG エンコード・サムネ生成。
- `commands.rs` — Tauri コマンド2本（下記）と progress イベント。rayon で並列化。
- `lib.rs` — モジュール宣言と `run()` のみ。

コマンド：

- `analyze_images(paths, mode, sort)` — 受理・（初回は自然順）ソート・容量で切り詰め・サムネ生成。`sort=false` は入力順維持（並べ替え後やモード切替時の再サムネ）。`{ frames, total, capacity }`。
- `render_sheet(paths, outDir, fileName, mode, memo)` — デコード・合成・エンコード・保存。`<outDir>/<fileName>.jpg` を返す。
- `preview_sheet(paths, mode, memo)` — `render_sheet` と同一パイプラインで合成し、保存せず縮小 JPEG の data URL を返す（画面上の最終出力プレビュー用）。デコード処理は `render_sheet` と共有（`decode_all`）。

各コマンドは処理中に `progress` イベント（`{ phase, done, total }`）を発火する。

方針メモ：

- 入力はブラウザ File API ではなく**ファイルパス**（`plugin-dialog` の `open` と `dragDropEnabled: true` の webview drag-drop）。Rust がディスクから直接読むので JPEG バイトが IPC を渡らない。
- **EXIF は使わない**。並びはファイル名の自然順＋ユーザーの手動並べ替え。回転はピクセル比からセルの向きに自動で合わせる（スキャナ出力＝横向き前提。ハーフのみ縦セル）。
- レイアウト定数は Rust (`geometry.rs`) が正。フロントの `src/lib/tauri-images.ts`（列数・セル比・容量・シート寸法）と**一致させること**。

## 検証（Claude 自身が回す用）

変更したら以下で確認する。GUI もブラウザも要らない、ヘッドレスで完結する。

```bash
# Rust 処理系のユニット/ゴールデンテスト。各モジュールに #[cfg(test)] で同居。
# レイアウトがシートに収まるか、cover-fit の向き、合成結果のピクセル、
# メモの日本語グリフ描画（埋め込み CJK フォント経路の検証）、JPEG ラウンドトリップ等。
cd src-tauri && cargo test

# フロントの型チェック / lint / ビルド
npx tsc --noEmit
pnpm lint
npx vite build
```

合成やレイアウトを変えたら `render.rs` / `geometry.rs` のテストを必ず更新・追加する。新しい純粋関数はそのモジュールの `#[cfg(test)]` に検証を足すこと。
