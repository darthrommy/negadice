import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useState } from "react";

interface UseFileDropzoneOptions {
  onPathsDropped: (paths: string[]) => void | Promise<void>;
}

// With `dragDropEnabled: true` the OS drag-and-drop is captured by Tauri and
// surfaced (with real filesystem paths) through the webview drag-drop event,
// so we no longer rely on the browser's HTML5 DnD / File objects.
export function useFileDropzone({ onPathsDropped }: UseFileDropzoneOptions) {
  const [isDraggingOver, setIsDraggingOver] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          setIsDraggingOver(true);
        } else if (event.payload.type === "leave") {
          setIsDraggingOver(false);
        } else if (event.payload.type === "drop") {
          setIsDraggingOver(false);
          if (event.payload.paths.length > 0) {
            void onPathsDropped(event.payload.paths);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      });

    return () => {
      unlisten?.();
    };
  }, [onPathsDropped]);

  return { isDraggingOver };
}
