// The demo client's storage (`demo.ts`, Settings › About): what a Windows install held after two
// days of use, as measured on one (`docs/platform-notes.md`), with an update installer left behind,
// a cleanup that removes what the shell's would, and the history cache (战绩缓存) a month of use
// leaves, brought within a lower cap or cleared as the core does (`history_store.rs`).
import type {
  CleanupReport,
  DiskUse,
  HistoryStoreReport,
  HistoryTrim,
  Settings,
  StorageReport,
} from "@winer/shared";

import type { Commands } from "./backend";

type StorageCommand = "get_storage" | "clear_caches" | "trim_history_store" | "clear_history_store";

const MB = 1024 * 1024;
const NONE: DiskUse = { files: 0, bytes: 0 };

/** The cache as a month of use leaves it: one's own 1,284 games, 41 players looked at, 160 met. */
const KEPT: Omit<HistoryStoreReport, "enabled" | "capBytes"> = {
  bytes: 181_927_730,
  me: { bytes: 7_444_889, players: 1, games: 1284, complete: true },
  viewed: { bytes: 99_929_702, players: 41, games: 18_605, complete: false },
  met: { bytes: 74_553_139, players: 160, games: 10_540, complete: false },
  problem: null,
};

const EMPTY: Omit<HistoryStoreReport, "enabled" | "capBytes"> = {
  bytes: 0,
  me: { bytes: 0, players: 0, games: 0, complete: false },
  viewed: { bytes: 0, players: 0, games: 0, complete: false },
  met: { bytes: 0, players: 0, games: 0, complete: false },
  problem: null,
};

/** The demo's answers to Settings › About's storage block; `settings` reads the switch and cap. */
export function demoStorageHandlers(settings: () => Settings): {
  [K in StorageCommand]: (args: Commands[K]["args"]) => Commands[K]["result"];
} {
  let history = KEPT;
  const historyReport = (): HistoryStoreReport => {
    const store = settings().history.store;
    return {
      ...(store.enabled ? history : EMPTY),
      enabled: store.enabled,
      capBytes: store.capMb * MB,
    };
  };
  let report: Omit<StorageReport, "history"> = {
    logs: { files: 2, bytes: 15_204 },
    webview: { files: 361, bytes: 78_975_184 },
    webviewCache: { files: 63, bytes: 9_927_920 },
    webviewClearPending: false,
    backups: { files: 2, bytes: 14_279 },
    pengu: { files: 4, bytes: 508_204 },
    settings: { files: 2, bytes: 3_120 },
    updates: { files: 1, bytes: 6_291_456 },
    wegame: NONE,
    memory: { entries: 523, imageBytes: 12_582_912 },
    limits: {
      logDays: 7,
      logBytes: 50 * MB,
      logFileBytes: 10 * MB,
      webviewCacheBytes: 32 * MB,
      backups: 10,
      imageBytes: 32 * MB,
    },
  };
  return {
    get_storage: () => ({ ...report, history: historyReport() }),
    clear_caches: () => {
      // As the shell does: every log file but today's, the spent installers and the memory now;
      // the WebView's caches at the next start. The history cache stays.
      const today = { files: 1, bytes: 14_341 };
      const cleaned: CleanupReport = {
        logs: {
          files: report.logs.files - today.files,
          bytes: report.logs.bytes - today.bytes,
        },
        updates: report.updates,
        webviewCache: report.webviewCache,
        memory: report.memory,
      };
      report = {
        ...report,
        logs: today,
        updates: NONE,
        webviewClearPending: report.webviewCache.files > 0,
        memory: { entries: 0, imageBytes: 0 },
      };
      return cleaned;
    },
    // As the core does past the cap: those met go first, then those looked at, down to nine
    // tenths of it; one's own stay while anyone else is left.
    trim_history_store: () => {
      const cap = settings().history.store.capMb * MB;
      if (history.bytes <= cap) return { players: 0, games: 0, bytes: 0, own: false };
      const target = (cap / 10) * 9;
      let over = history.bytes - target;
      const trim: HistoryTrim = { players: 0, games: 0, bytes: 0, own: false };
      const shares = { met: { ...history.met }, viewed: { ...history.viewed } };
      for (const kind of ["met", "viewed"] as const) {
        const share = shares[kind];
        if (over <= 0 || share.players === 0) continue;
        const perPlayer = share.bytes / share.players;
        const going = Math.min(share.players, Math.ceil(over / perPlayer));
        const games = Math.round((share.games / share.players) * going);
        const bytes = Math.round(perPlayer * going);
        trim.players += going;
        trim.games += games;
        trim.bytes += bytes;
        over -= bytes;
        share.players -= going;
        share.games -= games;
        share.bytes -= bytes;
      }
      history = {
        ...history,
        bytes: history.bytes - trim.bytes,
        met: shares.met,
        viewed: shares.viewed,
      };
      return trim;
    },
    clear_history_store: () => {
      history = EMPTY;
      return historyReport();
    },
  };
}
