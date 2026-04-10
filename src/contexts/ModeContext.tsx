import { createContext, useContext, useEffect, useState, ReactNode } from "react";

// ModeContext — global toggle between Simple and Advanced modes.
//
// Simple mode hides technical clutter (PIDs, registry paths, raw IPs,
// host permission patterns, hex device IDs, full install paths) and
// swaps jargon for plain English. The app still works the same; it
// just stops showing details that scare novice users.
//
// Advanced mode is the existing behavior — everything visible, nothing
// hidden, for users who actually want the full picture.
//
// The preference is stored in localStorage so it persists across
// sessions. Default is "simple" so a brand-new user gets the
// friendly experience out of the box.

export type Mode = "simple" | "advanced";

interface ModeContextValue {
  mode: Mode;
  setMode: (mode: Mode) => void;
  isSimple: boolean;
  isAdvanced: boolean;
}

const ModeContext = createContext<ModeContextValue>({
  mode: "simple",
  setMode: () => {},
  isSimple: true,
  isAdvanced: false,
});

const STORAGE_KEY = "osok-sentinel:mode";

export function ModeProvider({ children }: { children: ReactNode }) {
  const [mode, setModeState] = useState<Mode>(() => {
    try {
      const stored = localStorage.getItem(STORAGE_KEY);
      if (stored === "simple" || stored === "advanced") {
        return stored;
      }
    } catch {
      // localStorage not available (rare in Tauri webview, but guard anyway)
    }
    return "simple";
  });

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, mode);
    } catch {
      // ignore
    }
  }, [mode]);

  const setMode = (next: Mode) => setModeState(next);

  return (
    <ModeContext.Provider
      value={{
        mode,
        setMode,
        isSimple: mode === "simple",
        isAdvanced: mode === "advanced",
      }}
    >
      {children}
    </ModeContext.Provider>
  );
}

export function useMode(): ModeContextValue {
  return useContext(ModeContext);
}
