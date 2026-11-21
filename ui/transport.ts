import { invoke } from "@tauri-apps/api/core";

/** The UI's view of the engine transport. Audio itself never passes through here. */
export interface Transport {
  /** Toggle playback; resolves to whether the engine is now playing. */
  toggle(): Promise<boolean>;
}

/** The real transport: asks the Rust engine over Tauri IPC. */
export const tauriTransport: Transport = {
  toggle: () => invoke<boolean>("toggle_playback"),
};
