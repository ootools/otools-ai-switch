import { open, save } from "@tauri-apps/plugin-dialog";
import type { OpenDialogOptions, SaveDialogOptions, WindowTopBounds } from "../app/hostUiTypes";
export function openFileDialog(options: OpenDialogOptions): Promise<string | string[] | null> { return open(options); }
export function saveFileDialog(options: SaveDialogOptions): Promise<string | null> { return save(options); }
/** A plugin panel is not an independent desktop window. */
export async function getWindowTopBounds(): Promise<WindowTopBounds | null> { return null; }
