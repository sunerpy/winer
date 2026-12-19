// The one seam between the window and the core: every command, typed end to end, and the event
// channels. The Tauri implementation is the product; `demo.ts` is the browser preview.
import { invoke } from "@tauri-apps/api/core";
import { type UnlistenFn, listen } from "@tauri-apps/api/event";
import type {
  AbilityMode,
  AbilityView,
  AppInfo,
  Audience,
  AugmentDetail,
  BackupChannel,
  BackupInfo,
  Build,
  CalloutRule,
  ChallengeProfile,
  ClaimReport,
  CleanupReport,
  ComebackLibrary,
  ComebackLibraryLines,
  ComebackLibrarySaved,
  Crest,
  CrestChange,
  DiagnosticsReport,
  ExportFormat,
  NoteEntry,
  NoteExport,
  NoteImport,
  NotesStatus,
  NoteTag,
  OnboardingView,
  Event,
  GameData,
  General,
  GrantChoice,
  HistoryStoreReport,
  HistoryTrim,
  HotkeyStatus,
  IconChange,
  IpcError,
  LoadoutAction,
  LoadoutDone,
  LoadoutSummary,
  LoadoutTarget,
  ManifestEntry,
  MatchDetail,
  MatchPage,
  Mode,
  OfflineHistory,
  PageOutcome,
  PlayerProfile,
  PlayerStanding,
  PlayerSummary,
  PlayerNote,
  PluginStatus,
  Position,
  PostGameView,
  Presence,
  PresetKey,
  RewardsView,
  RiotId,
  Role,
  RunePage,
  SavedSetup,
  Settings,
  SetupUpdate,
  SkinChoice,
  Snapshot,
  StarMoment,
  StorageReport,
  StoredPlayer,
  TelemetryStatus,
  UpdateStatus,
} from "@winer/shared";

type Command<Args, Result> = { args: Args; result: Result };

/** A desktop chat app a share card can be pasted into. */
export type ChatApp = "wechat" | "qq";
/** What bringing a chat app forward came to: its window is in front, it runs without a window
 *  to show (only in the tray), or it does not run. */
export type ChatFocus = "focused" | "noWindow" | "notRunning";

export interface Commands {
  get_snapshot: Command<undefined, Snapshot>;
  get_settings: Command<undefined, Settings>;
  set_settings: Command<{ settings: Settings }, Settings>;
  get_game_data: Command<undefined, GameData | null>;
  /** With no client, what the history cache keeps is the history. */
  get_match_history: Command<
    { puuid: string; begin: number; count: number; platformId?: string },
    MatchPage
  >;
  /** The newest page of a player the history cache keeps, from it alone and at once (`checkedAt`
   *  null where it does not keep them): the History page's first sight, read again after. */
  get_stored_history: Command<{ puuid: string; platformId?: string }, MatchPage>;
  get_match_detail: Command<{ gameId: number; platformId?: string }, MatchDetail>;
  get_augment_details: Command<undefined, AugmentDetail[]>;
  find_player: Command<{ riotId: string; platformId?: string }, PlayerProfile>;
  /** The other regions holding a full Riot ID's account, for a player found on this one. */
  get_player_regions: Command<{ riotId: string }, string[]>;
  get_player_summary: Command<{ puuid: string; platformId?: string }, PlayerSummary>;
  get_presence: Command<undefined, Presence>;
  /** Answers the presence afterwards: with the mobile message on, the message follows the state. */
  set_availability: Command<{ availability: string }, Presence>;
  /** Puts up or takes down the mobile state's message as the switch now says. */
  apply_mobile_message: Command<undefined, Presence>;
  set_status_message: Command<{ message: string }, null>;
  restart_client_ui: Command<undefined, null>;
  send_callout: Command<{ audience: Audience | null }, number>;
  preview_callout: Command<{ rule: CalloutRule; general: General }, string[]>;
  bench_swap: Command<{ championId: number }, null>;
  reroll: Command<undefined, null>;
  get_plugin_status: Command<undefined, PluginStatus>;
  enable_plugin: Command<undefined, PluginStatus>;
  disable_plugin: Command<undefined, PluginStatus>;
  get_app_info: Command<undefined, AppInfo>;
  relaunch_elevated: Command<undefined, null>;
  reveal_logs: Command<undefined, null>;
  /** The self-check: reads only, each check giving up after a few seconds. */
  run_diagnostics: Command<undefined, DiagnosticsReport>;
  // Storage: what winer keeps, and the cleanup.
  get_storage: Command<undefined, StorageReport>;
  /** Removes old logs, spent update installers and the caches in memory now, and the WebView's
   *  caches at the next start. */
  clear_caches: Command<undefined, CleanupReport>;
  // The history cache (战绩缓存).
  /** Within the cap the settings hold now (a lower one just chosen); answers what went. */
  trim_history_store: Command<undefined, HistoryTrim>;
  /** 清除战绩缓存: everything it holds, one's own games too; answers its figures after. */
  clear_history_store: Command<undefined, HistoryStoreReport>;
  /** With no client: the account last connected and the players kept most recently shown;
   *  `null` while a client is connected or nothing is kept. */
  get_offline_history: Command<undefined, OfflineHistory | null>;
  /** With no client: the player kept under a Riot ID, as last read. */
  find_stored_player: Command<{ riotId: string }, StoredPlayer>;
  get_autostart: Command<undefined, boolean>;
  set_autostart: Command<{ enabled: boolean }, boolean>;
  get_update_status: Command<undefined, UpdateStatus>;
  check_update: Command<undefined, UpdateStatus>;
  install_update: Command<undefined, null>;
  open_releases: Command<undefined, null>;
  /** Opens winer's QQ group (交流群); the shell holds the address, the window never passes one. */
  open_community: Command<undefined, null>;
  open_docs: Command<{ page: "home" | "rating" | "quickStart" | "privacy" }, null>;
  // The new-features introduction, the 开始使用 card, the Star invitation and the WeChat card
  // (crates/core/src/onboarding.rs); nothing of it goes on the network.
  /** The record for the running version, the window bundling `manifests`. */
  get_onboarding: Command<{ manifests: ManifestEntry[] }, OnboardingView>;
  /** The automatic introduction of the running version opened: it is seen. */
  mark_whats_new_seen: Command<undefined, null>;
  dismiss_welcome: Command<undefined, null>;
  /** A Star prompt is about to show: whether the caps allow it, recorded as shown when they do. */
  record_star_prompt: Command<{ moment: StarMoment }, boolean>;
  /** Opens winer's repository in the browser (the shell holds the address) and, opened, counts the
   *  Star as clicked: no prompt comes again. */
  open_repo: Command<undefined, null>;
  /** The WeChat card is about to show: whether its caps allow it for the running version, recorded
   *  as shown when they do. 设置 › 关于's QR code never calls it. */
  record_wechat_prompt: Command<undefined, boolean>;
  /** 已关注, as the user says it (winer cannot check): the WeChat card never comes again. */
  wechat_followed: Command<undefined, null>;
  // 使用统计 (app/src-tauri/src/telemetry.rs): on by default with no switch; the window tells once
  // and shows what is sent, read-only.
  /** The one-time notice showed: it is seen, however it was closed. */
  mark_telemetry_notice_seen: Command<undefined, null>;
  /** Where the reports go, the install id, the last one sent and the next one byte for byte; all
   *  `null` in a build without a statistics server, which sends nothing. */
  telemetry_status: Command<undefined, TelemetryStatus>;
  // The profile tools on the Tools page.
  get_skins: Command<undefined, SkinChoice[]>;
  get_profile_background: Command<undefined, number | null>;
  /** Answers the background the client reports afterwards: the old one where it refused. */
  set_profile_background: Command<{ skinId: number }, number | null>;
  get_challenge_profile: Command<undefined, ChallengeProfile>;
  /** `bannerId` is empty for the default banner; `null` leaves the banner as it is. */
  set_challenge_profile: Command<
    { challengeIds: number[]; titleId: number | null; bannerId: string | null },
    ChallengeProfile
  >;
  /** Answers the icon before and the one the client shows afterwards. */
  use_default_icon: Command<undefined, IconChange>;
  set_icon: Command<{ icon: number }, IconChange>;
  /** Answers the border before and the one the client reads back afterwards. */
  use_plain_crest: Command<undefined, CrestChange>;
  set_crest: Command<{ crest: Crest }, CrestChange>;
  // Rewards the client holds for the player.
  get_pending_rewards: Command<undefined, RewardsView>;
  /** Every grant with nothing to choose, and each grant in `choices` as picked; refused (busy)
   *  from the queue to the end of a game. */
  claim_rewards: Command<{ choices: GrantChoice[] }, ClaimReport>;
  get_game_settings_backups: Command<undefined, BackupInfo[]>;
  create_game_settings_backup: Command<undefined, BackupInfo>;
  restore_game_settings_backup: Command<{ id: number; channels: BackupChannel[] }, null>;
  delete_game_settings_backup: Command<{ id: number }, null>;
  import_game_settings_backup: Command<{ text: string }, BackupInfo>;
  reveal_game_settings_backup: Command<{ id: number }, null>;
  // Social.
  get_hotkey_status: Command<undefined, HotkeyStatus>;
  suspend_hotkey: Command<{ suspended: boolean }, HotkeyStatus>;
  // Runes, spells, builds and item sets.
  get_build: Command<{ championId: number; mode: Mode; lane: Position | null }, Build>;
  apply_runes: Command<{ championId: number; page: RunePage }, PageOutcome>;
  apply_spells: Command<{ spells: [number, number] }, null>;
  write_item_set: Command<{ championId: number; mode: Mode; lane: Position | null }, null>;
  clear_item_sets: Command<undefined, number>;
  get_loadout_summary: Command<undefined, LoadoutSummary>;
  clear_loadouts: Command<undefined, LoadoutSummary>;
  clear_loadout_presets: Command<undefined, LoadoutSummary>;
  loadout_action: Command<{ target: LoadoutTarget; action: LoadoutAction }, LoadoutDone>;
  // 我的方案 (自动化 › 符文与召唤师技能 › 管理): the user's setups one by one; each change answers with the whole list.
  list_loadout_presets: Command<undefined, SavedSetup[]>;
  delete_loadout_preset: Command<{ key: PresetKey }, SavedSetup[]>;
  copy_loadout_preset: Command<{ from: PresetKey; to: PresetKey }, SavedSetup[]>;
  set_loadout_preset_spells: Command<{ key: PresetKey; spells: [number, number] }, SavedSetup[]>;
  /** The client's current runes, spells and items into the setup, in champ select with its
   *  champion in hand: the list, with what went in. */
  update_loadout_preset: Command<{ key: PresetKey }, SetupUpdate>;
  // The callout typed into the game's chat.
  /** What the callout's shortcut would type in the game, with the user's own form. */
  preview_game_callout: Command<{ rule: CalloutRule; general: General }, string[]>;
  // History.
  /** What a player's form counts, and the tier, title and quip it earns on its own. */
  get_player_standing: Command<{ puuid: string; platformId?: string }, PlayerStanding>;
  /** The ability card (能力评价): the player's newest games of `mode` (the tab of their newest game
   *  where it is null), as `role` played them (the role played most there where it is null), in the region the
   *  history is shown from. Read from the shard's server, a queue at a time. */
  get_ability: Command<
    { puuid: string; mode: AbilityMode | null; role: Role | null; platformId?: string },
    AbilityView
  >;
  // The user's notes on other players.
  get_player_note: Command<{ puuid: string }, PlayerNote | null>;
  /** Neither a tag nor text removes the note, and answers null. */
  set_player_note: Command<
    { puuid: string; tag: NoteTag | null; text: string; name: RiotId | null },
    PlayerNote | null
  >;
  list_player_notes: Command<undefined, NoteEntry[]>;
  delete_player_note: Command<{ puuid: string }, boolean>;
  /** The notes kept, the limits, and whether the file was moved aside or unreadable at start. */
  get_player_notes_status: Command<undefined, NotesStatus>;
  /** Removes every note; answers how many there were. */
  clear_player_notes: Command<undefined, number>;
  /** Every note as JSON into Downloads under `stem` (a new name when taken), shown in Explorer. */
  export_player_notes: Command<{ stem: string }, NoteExport>;
  /** A picked file's text, an export or a `notes.json`: merged in, each player's newer note
   *  winning, none removed. */
  import_player_notes: Command<{ text: string }, NoteImport>;
  /** Into Downloads under a new name when the one asked for is taken; answers the file's name. */
  save_export: Command<{ stem: string; format: ExportFormat; contents: string }, string>;
  /** Asks again for a player whose record failed to load; nothing for one that loaded. */
  retry_player: Command<{ puuid: string }, null>;
  /** 刷新战绩: the player's newest page of games and record are no longer kept as fresh, in the
   *  region the history is shown from, so the next reads ask the server. */
  refresh_player: Command<{ puuid: string; platformId?: string }, null>;
  /** The chat apps running now that a share card can be pasted into (Windows only). */
  get_chat_apps: Command<undefined, ChatApp[]>;
  /** Brings a running chat app's window to the front; never starts a program. */
  focus_chat_app: Command<{ app: ChatApp }, ChatFocus>;
  // 赛后战报 (the post-game report, app/src-tauri/src/postgame.rs): its own window's page, and its
  // ways into the main window.
  /** The report of the game just ended; `null` before one is read, and from the next match found,
   *  champ select or game on. */
  get_post_game: Command<undefined, PostGameView | null>;
  /** The page drew game `gameId`'s report, `height` CSS pixels tall: the window goes to its place
   *  and shows, without taking the keyboard. Nothing for another game than the window's. */
  post_game_drawn: Command<{ gameId: number; height: number }, null>;
  /** Its timer, ✕, Esc or a share: the window goes. */
  close_post_game: Command<{ gameId: number }, null>;
  /** 更多: the main window comes up and opens game `gameId`'s share dialog (`onOpenShare`); the
   *  report goes. */
  open_post_game_share: Command<{ gameId: number }, null>;
  /** The report sent its card out: the main window counts it for the Star invitation
   *  (`onShared`). */
  note_shared: Command<undefined, null>;
  // The experimental WeGame source (对局 › WeGame 生涯数据).
  /** Brings up WeGame's own page in winer's login window; it hides once the login is confirmed. */
  wegame_login: Command<undefined, null>;
  /** Stops the source's requests and deletes the window's login data. Answers whether it is gone:
   *  still in use, it goes at winer's next start, and is never used again. */
  wegame_logout: Command<undefined, boolean>;
  // The Comebacks page (反击).
  /** Posts quick phrase `index` (the user's, or the language's default) to champ select's chat for
   *  the teammate in `cellId` of champ select `gameId`; answers the message sent. Refused outside
   *  champ select, for another champ select, the user's own cell or one not of the user's team. */
  send_phrase: Command<{ index: number; gameId: number; cellId: number }, string>;
  /** The downloaded library (在线语录): whether there is one, its counts and when; no client needed. */
  comeback_library: Command<undefined, ComebackLibrary>;
  /** Downloads the pinned library, only after the page's confirmation; the core saves its switch
   *  off and broadcasts the settings. Answers the new status, or why not. */
  download_comeback_library: Command<undefined, ComebackLibrary>;
  /** Removes the library, its switch saved off first. */
  remove_comeback_library: Command<undefined, ComebackLibrary>;
  /** The downloaded library's lines by set; refused while none is downloaded. */
  comeback_library_lines: Command<undefined, ComebackLibraryLines>;
  /** Saves both sets as edited; the core cleans them (folded spaces, cut to 200 characters,
   *  blanks and repeats dropped) and answers its status and the lines as kept. */
  edit_comeback_library: Command<{ lines: ComebackLibraryLines }, ComebackLibrarySaved>;
}

export type CommandName = keyof Commands;
export type ArgsOf<K extends CommandName> = Commands[K]["args"] extends undefined
  ? []
  : [Commands[K]["args"]];

export interface Backend {
  call<K extends CommandName>(command: K, ...args: ArgsOf<K>): Promise<Commands[K]["result"]>;
  /** Every core event. Returns the unsubscribe. */
  onEvent(handler: (event: Event) => void): () => void;
  /** The window missed events and must read the snapshot again. */
  onResync(handler: () => void): () => void;
  onUpdate(handler: (status: UpdateStatus) => void): () => void;
  /** The global shortcut, as the shell holds it after each change. */
  onHotkey(handler: (status: HotkeyStatus) => void): () => void;
  /** The plugin's state once the shell has set it up for a client that connected. */
  onPlugin(handler: (status: PluginStatus) => void): () => void;
  /** The main window's: the post-game report sent a card out (`note_shared`). */
  onShared(handler: () => void): () => void;
  /** The main window's: the post-game report's 更多 asks for game `gameId`'s share dialog. */
  onOpenShare(handler: (request: { gameId: number }) => void): () => void;
}

/** `UnlistenFn` is typed `() => void` but implemented async; a failure can arrive either way, and
 *  an exception escaping a React cleanup would unmount the whole tree. */
function unlistenQuietly(unlisten: UnlistenFn): void {
  try {
    void Promise.resolve(unlisten()).catch(() => undefined);
  } catch {
    // Contained on purpose: the listener dies with the webview anyway.
  }
}

function subscribe<T>(name: string, handler: (payload: T) => void): () => void {
  let disposed = false;
  let unlisten: UnlistenFn | undefined;
  listen<T>(name, (event) => handler(event.payload))
    .then((fn) => {
      if (disposed) unlistenQuietly(fn);
      else unlisten = fn;
    })
    .catch(() => undefined);
  return () => {
    disposed = true;
    if (unlisten) unlistenQuietly(unlisten);
  };
}

export const tauriBackend: Backend = {
  call: (command, ...args) => invoke(command, args[0]),
  onEvent: (handler) => subscribe<Event>("winer://event", handler),
  onResync: (handler) => subscribe<null>("winer://resync", () => handler()),
  onUpdate: (handler) => subscribe<UpdateStatus>("winer://update", handler),
  onHotkey: (handler) => subscribe<HotkeyStatus>("winer://hotkey", handler),
  onPlugin: (handler) => subscribe<PluginStatus>("winer://plugin", handler),
  onShared: (handler) => subscribe<null>("winer://shared", () => handler()),
  onOpenShare: (handler) => subscribe<{ gameId: number }>("winer://open-share", handler),
};

function isIpcError(error: unknown): error is IpcError {
  return typeof error === "object" && error !== null && "code" in error && "message" in error;
}

/** The message to show for a failed call, whatever shape the failure took. */
export function errorMessage(error: unknown): string {
  if (isIpcError(error)) return error.message;
  if (error instanceof Error) return error.message;
  return String(error);
}

export function errorCode(error: unknown): IpcError["code"] | null {
  return isIpcError(error) ? error.code : null;
}
