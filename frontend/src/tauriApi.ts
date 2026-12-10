declare global {
  interface Window {
    __TAURI__?: {
      core: { invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T> };
      window: {
        getCurrentWindow: () => {
          minimize: () => Promise<void>;
          hide: () => Promise<void>;
        };
      };
    };
  }
}

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!window.__TAURI__?.core?.invoke) {
    throw new Error(`Tauri IPC 未就绪 (${cmd})`);
  }
  return window.__TAURI__.core.invoke<T>(cmd, args);
}

export function getAppWindow() {
  return window.__TAURI__?.window?.getCurrentWindow?.();
}
