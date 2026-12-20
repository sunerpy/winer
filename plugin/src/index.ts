// The Pengu Loader entry. Pengu v1.1 imports this module in the client page and calls `init`, then
// `load`; a page reload creates two contexts, one of which may never get `load`. Every context
// connects to the desktop app, but only one at a time draws, chosen by a heartbeat on <html>.
import type {
  Appearance,
  ChampSelectView,
  Language,
  LobbyView,
  Settings,
  Snapshot,
  Theme,
} from "@winer/shared";

import appearance from "./appearance.css?inline";
import { BENCH_STYLE, hijackBenchItems, interceptBenchClicks, liftBenchCooldown } from "./bench";
import { Bridge, type HistoryResult } from "./bridge";
import { HoverCard } from "./card";
import { h } from "./dom";
import { decorateFriends } from "./friends";
import {
  HISTORY_PANEL,
  HistoryPanel,
  type Subject,
  type Surface,
  anchorOf,
  interceptPlayerClicks,
} from "./history";
import { type HomeState, PROMOTIONS, decorateHome, forgetHub } from "./home";
import { text } from "./i18n";
import { LOADOUT_PANEL, LoadoutPanel } from "./loadout";
import { champSelectShown, lobbyShown, markedKey, markedRows } from "./marks";
import {
  type FloatingPanel,
  clearLobby,
  decorateLobby,
  removePanels,
  floatingPanel,
  interceptAvatarClicks,
  lobbyRows,
} from "./lobby";
import { quietPengu } from "./pengu";
import { PluginState } from "./state";
import style from "./style.css?inline";
import { ROW_SELECTOR, clearRows, decorateRows, onRowControl, panelRows } from "./team";

declare const WINER_PLUGIN_VERSION: string;

const STYLE_ID = "winer-style";
const TWEAKS_ID = "winer-tweaks";
const BENCH_ID = "winer-bench";
/** What the desktop log says of the home page while the option is on, each change once. */
const HOME_REPORTS: Record<Exclude<HomeState, "off">, string> = {
  noted: "home: the hub is hidden, winer's note in its place",
  missing: "home: no hub found in the activity centre",
  shown: "home: the hub is shown again for this session",
};
/** A context whose heartbeat is older than this has died; another one takes over. */
const OWNER_TIMEOUT_MS = 5000;

// The original desktop choices have always used Hextech inside the client. A newer or older
// desktop can speak to this bundle, so only opt in to themes the stylesheet actually implements.
const CLIENT_THEMES: ReadonlySet<Theme> = new Set([
  "moon",
  "gold",
  "neon",
  "sakura",
  "ink",
  "aurora",
  "mist",
  "ember",
  "arcade",
]);

/** Only the drawing context writes these attributes. Changing them restyles even a pinned card
 *  without replacing its content, a focused button or a pending request. */
function applyClientAppearance(root: HTMLElement, appearance: Appearance | undefined): boolean {
  const choice = appearance?.clientTheme ?? appearance?.theme;
  const theme = choice && CLIENT_THEMES.has(choice) ? choice : undefined;
  const accent = theme ? appearance?.accent : undefined;
  const changed = root.dataset.winerTheme !== theme;
  if (changed) {
    if (theme) root.dataset.winerTheme = theme;
    else delete root.dataset.winerTheme;
  }
  if (root.dataset.winerAccent !== accent) {
    if (accent) root.dataset.winerAccent = accent;
    else delete root.dataset.winerAccent;
  }
  return changed;
}

export class Controller {
  readonly context = crypto.randomUUID();
  readonly state = new PluginState();
  readonly bridge: Bridge;
  #frame = 0;
  #panel: { host: HTMLElement; body: HTMLElement; collapsed: boolean } | null = null;
  #panelKey = "";
  /** 玩家标记: the panel of the marked teammates, beside the party rows; and the champ select whose
   *  panel the user closed. */
  #marks: { host: HTMLElement; body: HTMLElement } | null = null;
  #marksKey = "";
  #marksClosed: number | null = null;
  /** The last report of each part of the page, so each change is logged once. */
  #reports = new Map<string, string>();
  #lifted = 0;
  // Social.
  /** A friend's game time is on screen: it is redrawn every second. */
  #ticking = false;
  #lobbyPanel: FloatingPanel | null = null;
  #lobbyKey = "";
  // The history panel.
  readonly history: HistoryPanel;
  // The runes panel in champ select.
  readonly loadout: LoadoutPanel;
  /** A player's card beside their row in champ select, while the pointer is on it. */
  readonly card: HoverCard;

  constructor(private readonly doc: Document = document) {
    this.bridge = new Bridge(
      {
        onHello: (snapshot, settings) => this.state.hello(snapshot, settings),
        onEvent: (event) => this.state.event(event),
        onConnection: (connected) => this.state.connection(connected),
        onHistory: (result) => this.#answered(result),
        onLoadout: (result) => {
          if (this.loadout.answer(result) && this.state.connected)
            this.bridge.log(
              "info",
              `runes panel: ${result.error ? `not done (${result.error.code})` : "done"}`,
            );
        },
      },
      { version: WINER_PLUGIN_VERSION, context: this.context },
    );
    this.history = new HistoryPanel(this.doc, this.context, {
      request: (puuid) => this.bridge.history(puuid),
      openInWiner: (puuid) => void this.openHistory(puuid),
    });
    this.loadout = new LoadoutPanel(
      this.doc,
      this.context,
      // Only the drawing context asks, so one click is one request.
      (target, action) =>
        this.doc.documentElement.dataset.winerOwner === this.context
          ? this.bridge.loadout(target, action)
          : null,
      () => this.schedule(),
    );
    this.card = new HoverCard(
      this.doc,
      () => this.doc.documentElement.dataset.winerOwner === this.context,
      {
        language: () => this.state.settings?.general.language ?? "zh-CN",
        onControl: onRowControl,
      },
    );
  }

  start(): void {
    if (!this.doc.getElementById(STYLE_ID)) {
      this.doc.head.append(h("style", { id: STYLE_ID }, style, appearance));
    }
    this.state.subscribe(() => this.schedule());
    interceptBenchClicks(this.doc, (championId) => this.swap(championId));
    interceptAvatarClicks(this.doc, (puuid, card) => this.pick(puuid, card));
    interceptPlayerClicks(this.doc, (puuid, element) => this.pick(puuid, element));
    this.card.start();
    new MutationObserver(() => this.schedule()).observe(this.doc.documentElement, {
      childList: true,
      subtree: true,
    });
    setInterval(() => this.schedule(), 2000);
    // A game's time in the friends list ticks by the second; nothing else needs that pace.
    setInterval(() => {
      if (this.#ticking) this.schedule();
    }, 1000);
    this.bridge.start();
  }

  schedule(): void {
    if (this.#frame) return;
    this.#frame = requestAnimationFrame(() => {
      this.#frame = 0;
      this.render();
    });
  }

  /** Takes or keeps the drawing role; a live owner elsewhere keeps it, unless winer is connected to
   *  this context and not to the owner. A context that never reached the bridge still beats, but
   *  draws nothing: kept by it, the role left the page without winer's drawing for minutes after
   *  the client's interface restarted (measured on a fresh install, 2026-10-06). */
  owns(now = Date.now()): boolean {
    const root = this.doc.documentElement;
    const owner = root.dataset.winerOwner;
    const beat = Number(root.dataset.winerBeat ?? 0);
    const connected = this.state.connected;
    const ownerConnected = root.dataset.winerConnected === "true";
    const live = owner && owner !== this.context && now - beat < OWNER_TIMEOUT_MS;
    if (live && (ownerConnected || !connected)) return false;
    root.dataset.winerOwner = this.context;
    root.dataset.winerBeat = String(now);
    root.dataset.winerConnected = String(connected);
    return true;
  }

  render(): void {
    if (!this.owns()) {
      this.card.close();
      return;
    }
    // A dropped connection forgets the snapshot, but keeps the settings for the home page.
    const changed = applyClientAppearance(
      this.doc.documentElement,
      this.state.snapshot ? this.state.settings?.appearance : undefined,
    );
    this.#render();
    // A card whose row went, or now shows something else, follows it.
    this.card.sync();
    // The figures can stay the same while the new theme changes the size of their frame.
    if (changed) {
      this.card.reposition();
      this.history.reposition();
      const team = this.#panel?.host ?? this.#marks?.host;
      if (team) this.#markTeamPanel(team);
    }
  }

  #render(): void {
    const { snapshot, settings } = this.state;
    this.#home(settings);
    this.#bench(Boolean(settings?.plugin.benchNoCooldown) && snapshot?.phase === "ChampSelect");
    this.#social(snapshot, settings);
    this.#historyPanel();
    this.#loadoutPanel(snapshot, settings);

    const raw =
      settings?.plugin.teamPanel && snapshot?.phase === "ChampSelect" ? snapshot.champSelect : null;
    if (!raw || !settings) {
      clearRows(this.doc);
      this.#hidePanel();
      this.#hideMarks();
      return;
    }
    // 玩家标记: the user's team alone, and with the marks switched off no mark nor note at all.
    const view = champSelectShown(raw, settings);
    const language = settings.general.language;
    const rows =
      this.doc.querySelectorAll(ROW_SELECTOR).length > 0
        ? decorateRows(this.doc, view, language)
        : 0;
    if (rows > 0) {
      this.#hidePanel();
      this.#showMarks(view, language);
    } else {
      // The team panel takes the marked teammates in: one panel at the top right, not two.
      this.#hideMarks();
      this.#showPanel(view, language);
    }
    this.#log(
      rows > 0
        ? `champ select: ${rows} party rows decorated`
        : "champ select: party rows not found, showing the panel",
    );
  }

  /** Each change of drawing mode once per part of the page, so the desktop log tells how the
   *  client page looked. */
  #log(report: string, part = "champSelect"): void {
    if (report === this.#reports.get(part) || !this.state.connected) return;
    this.#reports.set(part, report);
    this.bridge.log("info", report);
  }

  // ---- Social: friends' games in the friends list, the party in the lobby ----

  /** Asks winer to show `puuid`'s history in its window: for a click on a player while the history
   *  panel is off, or the panel's own link. Only the drawing context acts, so one click is one
   *  request. */
  openHistory(puuid: string): boolean {
    if (this.doc.documentElement.dataset.winerOwner !== this.context) return false;
    const sent = this.bridge.openHistory(puuid);
    if (this.state.connected)
      this.bridge.log("info", `player click: ${sent ? "history asked for in winer" : "not sent"}`);
    return sent;
  }

  #social(snapshot: Snapshot | null, settings: Settings | null): void {
    const language = settings?.general.language ?? "zh-CN";
    const friends = settings?.plugin.friendStatus ? (snapshot?.friends ?? null) : null;
    const drawn = decorateFriends(this.doc, friends, Date.now(), language);
    this.#ticking = drawn.lines > 0;
    if (friends?.friends.some((friend) => friend.status.state === "inGame"))
      this.#log(
        drawn.entries > 0
          ? "friends list: entries found"
          : "friends list: no entries found for the friends in game",
        "friends",
      );

    // The core sends the lobby while the client is in one (in it, searching, the match-found
    // dialog), whichever of its screens is up. 玩家标记: no note with the marks switched off.
    const lobby =
      settings?.plugin.lobbyPanel && snapshot?.lobby ? lobbyShown(snapshot.lobby, settings) : null;
    if (!lobby) {
      clearLobby(this.doc);
      this.#hideLobbyPanel();
      return;
    }
    const open = (puuid: string, anchor: Element) => void this.pick(puuid, anchor);
    const cards = decorateLobby(this.doc, lobby, language, open);
    // The panel lists the party on every screen, the lobby's own too, beside the lines on the
    // member cards. The match-found dialog has the screen to itself: the panel would only sit in
    // its way.
    if (snapshot?.phase === "ReadyCheck") this.#hideLobbyPanel();
    else this.#showLobbyPanel(lobby, language, open);
    this.#log(
      cards > 0 ? `lobby: ${cards} member cards decorated` : "lobby: member cards not found",
      "lobby",
    );
  }

  #showLobbyPanel(
    view: LobbyView,
    language: Language,
    open: (puuid: string, anchor: Element) => void,
  ): void {
    removePanels(this.doc, "lobby", this.context);
    if (!this.#lobbyPanel?.host.isConnected) {
      this.#lobbyPanel = floatingPanel(this.doc, text(language, "lobby"), this.context);
      this.#lobbyKey = "";
    }
    // Rebuilt only when what it shows changed, as champ select's panel is.
    const key = JSON.stringify([language, view.members]);
    if (key !== this.#lobbyKey) {
      this.#lobbyKey = key;
      this.#lobbyPanel.body.replaceChildren(lobbyRows(view, language, open));
    }
  }

  #hideLobbyPanel(): void {
    removePanels(this.doc, "lobby");
    this.#lobbyPanel = null;
  }

  /** 隐藏首页推广: the pop-ups' and the hub's rules, and winer's note in the hub's place. */
  #home(settings: Settings | null): void {
    const hide = settings?.plugin.hidePromotions;
    this.#style(TWEAKS_ID, PROMOTIONS, hide === true);
    // Only a known "off" forgets a hub asked back: settings are unknown until the bridge's hello,
    // and the page's session outlives that wait.
    if (hide === false) forgetHub(this.doc);
    const language = settings?.general.language ?? "zh-CN";
    const home = decorateHome(this.doc, hide === true, language, this.context);
    if (home === "off") this.#reports.delete("home");
    else this.#log(HOME_REPORTS[home], "home");
  }

  #style(id: string, css: string, on: boolean): void {
    const existing = this.doc.getElementById(id);
    if (on && !existing) this.doc.head.append(h("style", { id }, css));
    if (!on) existing?.remove();
  }

  /** A click on a bench champion in the client: winer takes it at once, when the switch is on,
   *  the champion really is on the bench and the app is there to do it. Otherwise the client's
   *  own handler gets the click as usual. */
  swap(championId: number): boolean {
    const { snapshot, settings } = this.state;
    const bench = snapshot?.phase === "ChampSelect" ? snapshot.champSelect?.bench : undefined;
    const refusal = !settings?.plugin.benchNoCooldown
      ? "the switch is off"
      : !bench?.includes(championId)
        ? `not on the bench winer knows (${bench?.join(",") ?? "no champ select"})`
        : null;
    const taken = refusal === null && this.bridge.benchSwap(championId);
    // Rare and user-driven, so every click is worth a line in the desktop log.
    if (this.state.connected)
      this.bridge.log(
        "info",
        `bench click on ${championId}: ${taken ? "swapping" : (refusal ?? "winer is not connected")}`,
      );
    return taken;
  }

  /** Keeps the bench free of cooldowns while champ select lasts; logs the first lift of each. */
  #bench(on: boolean): void {
    this.#style(BENCH_ID, BENCH_STYLE, on);
    if (!on) {
      this.#lifted = 0;
      return;
    }
    const lifted = liftBenchCooldown(this.doc);
    const hijacked = hijackBenchItems(this.doc, (championId) => this.swap(championId));
    if ((lifted > 0 || hijacked > 0) && this.#lifted === 0 && this.state.connected)
      this.bridge.log(
        "info",
        `bench: prepared ${Math.max(lifted, hijacked)} champions (${hijacked} click handlers)`,
      );
    this.#lifted += lifted + hijacked;
  }

  #showPanel(view: ChampSelectView, language: Language): void {
    removePanels(this.doc, "team", this.context);
    if (!this.#panel?.host.isConnected) {
      const head = h(
        "button",
        { type: "button", class: "winer-head" },
        h("span", {}, `winer · ${text(language, "title")}`),
        h("span", { class: "winer-chevron" }, "▾"),
      );
      const body = h("div");
      const host = h(
        "section",
        {
          class: "winer-panel",
          "data-winer-context": this.context,
          "data-winer-panel": "team",
          "data-collapsed": "false",
        },
        head,
        body,
      );
      const panel = { host, body, collapsed: false };
      head.addEventListener("click", () => {
        panel.collapsed = !panel.collapsed;
        host.dataset.collapsed = String(panel.collapsed);
        this.#markTeamPanel(host);
      });
      this.doc.body.append(host);
      this.#panel = panel;
      this.#panelKey = "";
    }
    // Rebuilt only when what it shows changed: rebuilding is a DOM mutation, which wakes the
    // observer, which would otherwise rebuild again every frame.
    const key = JSON.stringify([language, view.side, view.myTeam, view.marked]);
    if (key !== this.#panelKey) {
      this.#panelKey = key;
      const open = (puuid: string, anchor: Element) => void this.pick(puuid, anchor);
      // 玩家标记: the marked teammates first, under a line of their own.
      const marked =
        view.marked.length > 0
          ? [
              h("div", { class: "winer-subhead" }, text(language, "marksTitle")),
              markedRows(view.marked, language),
            ]
          : [];
      this.#panel.body.replaceChildren(...marked, panelRows(view, language, open));
      this.#markTeamPanel(this.#panel.host);
    }
  }

  /** 玩家标记: the teammates the user marked whom the alert names, at the top right where the team
   *  panel would be, folded or closed for this champ select by its head; gone with champ select.
   *  Never an enemy (`champSelectShown`). */
  #showMarks(view: ChampSelectView, language: Language): void {
    if (view.marked.length === 0 || this.#marksClosed === view.gameId) {
      this.#hideMarks();
      return;
    }
    removePanels(this.doc, "marks", this.context);
    if (!this.#marks?.host.isConnected) {
      const fold = h(
        "button",
        { type: "button", class: "winer-head", title: text(language, "marksFold") },
        h("span", {}, `winer · ${text(language, "marksTitle")}`),
        h("span", { class: "winer-chevron" }, "▾"),
      );
      const close = h(
        "button",
        {
          type: "button",
          class: "winer-head-close",
          title: text(language, "marksClose"),
          "aria-label": text(language, "marksClose"),
        },
        "✕",
      );
      const body = h("div");
      const host = h(
        "section",
        {
          class: "winer-panel",
          "data-winer-context": this.context,
          "data-winer-panel": "marks",
          "data-collapsed": "false",
        },
        h("div", { class: "winer-head-bar" }, fold, close),
        body,
      );
      fold.addEventListener("click", () => {
        host.dataset.collapsed = String(host.dataset.collapsed !== "true");
        this.#markTeamPanel(host);
      });
      const gameId = view.gameId;
      close.addEventListener("click", () => {
        this.#marksClosed = gameId;
        this.#hideMarks();
      });
      this.doc.body.append(host);
      this.#marks = { host, body };
      this.#marksKey = "";
    }
    const key = markedKey(view.marked, language);
    if (key !== this.#marksKey) {
      this.#marksKey = key;
      this.#marks.body.replaceChildren(markedRows(view.marked, language));
      this.#markTeamPanel(this.#marks.host);
    }
    // Counts alone: the desktop log never names a player.
    this.#log(`champ select: ${view.marked.length} marked teammates listed`, "marks");
  }

  #hideMarks(): void {
    removePanels(this.doc, "marks");
    const shown = this.#marks !== null;
    this.#marks = null;
    this.#reports.delete("marks");
    // The runes panel below makes room for the team panel instead, when that one shows.
    if (shown && !this.#panel) {
      const root = this.doc.documentElement;
      delete root.dataset.winerTeamPanel;
      root.style.removeProperty("--winer-team-bottom");
    }
  }

  /** Where the team panel (or the marked teammates' panel in its place) ends, so the runes panel
   *  below it on the same edge stays clear of it (style.css). Read only when the panel changed. */
  #markTeamPanel(host: HTMLElement): void {
    const root = this.doc.documentElement;
    root.dataset.winerTeamPanel = "true";
    root.style.setProperty(
      "--winer-team-bottom",
      `${Math.ceil(host.getBoundingClientRect().bottom)}px`,
    );
  }

  #hidePanel(): void {
    removePanels(this.doc, "team");
    const shown = this.#panel !== null;
    this.#panel = null;
    // The runes panel below makes room for the marked teammates' panel instead, when that one
    // shows.
    if (shown && !this.#marks) {
      const root = this.doc.documentElement;
      delete root.dataset.winerTeamPanel;
      root.style.removeProperty("--winer-team-bottom");
    }
  }

  // ---- The history panel: a player's latest games over the client page ----

  /** A click on a player in the lobby or in champ select. With 在客户端里查看战绩 on, their latest
   *  games in the panel beside `element` (a second click on them closes it); off, their history in
   *  winer's window. Only the drawing context acts, so one click is one request. Says whether it
   *  took the click. */
  pick(puuid: string, element?: Element | null): boolean {
    if (this.doc.documentElement.dataset.winerOwner !== this.context) return false;
    const settings = this.state.settings;
    if (!settings?.plugin.historyInClient) return this.openHistory(puuid);
    const surface = this.#surface();
    const subject = surface ? this.#subject(puuid) : null;
    const done =
      surface && subject
        ? this.history.toggle(subject, surface, anchorOf(element), settings.general.language)
        : null;
    if (this.state.connected)
      this.bridge.log(
        "info",
        `player click: ${done ? `history panel ${done} (${surface})` : "no history panel"}`,
      );
    return done !== null;
  }

  /** winer's answer for the panel; what it held goes to the desktop log, once per answer drawn. */
  #answered(result: HistoryResult): void {
    if (this.history.answer(result) && this.state.connected)
      this.bridge.log(
        "info",
        result.page
          ? `history panel: ${result.page.games.length} games`
          : `history panel: no games (${result.error?.code ?? "?"})`,
      );
  }

  /** The screen a click on a player comes from now: champ select or the lobby, where winer draws
   *  its lines; none while the match-found dialog has the screen. */
  #surface(): Surface | null {
    const { snapshot, settings } = this.state;
    if (!snapshot || !settings) return null;
    if (snapshot.phase === "ChampSelect")
      return settings.plugin.teamPanel && snapshot.champSelect ? "champSelect" : null;
    if (snapshot.phase === "ReadyCheck") return null;
    return settings.plugin.lobbyPanel && snapshot.lobby ? "lobby" : null;
  }

  /** The player as the view shows them, for the panel's summary. */
  #subject(puuid: string): Subject | null {
    const snapshot = this.state.snapshot;
    const member = snapshot?.lobby?.members.find((candidate) => candidate.puuid === puuid);
    if (member)
      return {
        puuid,
        name: member.name,
        iconId: member.iconId,
        stats: member.stats,
        rating: null,
        score: member.score,
      };
    const select = snapshot?.champSelect;
    const seat = select
      ? [...select.myTeam, ...select.theirTeam].find((candidate) => candidate.puuid === puuid)
      : undefined;
    if (!seat) return null;
    const summary = seat.stats.state === "ready" ? seat.stats : null;
    return {
      puuid,
      name: seat.name ?? summary?.name ?? null,
      iconId: summary?.iconId ?? 0,
      stats: seat.stats,
      rating: seat.rating,
      score: seat.rating?.score ?? null,
    };
  }

  /** 选人时显示符文面板: champ select's runes and spells at the bottom right while the option is on
   *  and the view has them; the page's other context's panel goes. */
  #loadoutPanel(snapshot: Snapshot | null, settings: Settings | null): void {
    const view =
      settings?.plugin.loadoutPanel && snapshot?.phase === "ChampSelect"
        ? (snapshot.champSelect?.loadout ?? null)
        : null;
    if (!view || !settings) {
      // The page's other context may have drawn the last one: it goes whichever drew it.
      if (this.loadout.isShown) this.loadout.hide();
      else removePanels(this.doc, LOADOUT_PANEL);
      this.#reports.delete("loadout");
      // A fold lasts one champ select: the next one starts as 每次选人自动展开 says.
      if (snapshot && snapshot.phase !== "ChampSelect") this.loadout.endFold();
      return;
    }
    // On where the settings came from before the switch.
    this.loadout.show(view, settings.general.language, settings.plugin.loadoutPanelOpen !== false);
    this.#log(`runes panel: shown (${view.mode}, ${view.recommendation.state})`, "loadout");
  }

  /** Keeps the panel to the screen it was opened on: it closes when the client leaves that screen,
   *  when the match-found dialog comes up and when the option goes off; meanwhile its summary
   *  follows the view. Clears a panel the page's other context left. */
  #historyPanel(): void {
    removePanels(this.doc, HISTORY_PANEL, this.context);
    if (!this.history.isOpen) return;
    const settings = this.state.settings;
    const puuid = this.history.puuid;
    if (!settings?.plugin.historyInClient || !puuid || this.#surface() !== this.history.surface) {
      this.history.close();
      return;
    }
    this.history.refresh(this.#subject(puuid), settings.general.language);
  }
}

let controller: Controller | null = null;

function start(): void {
  if (controller || typeof document === "undefined") return;
  // At import, before window load, which is when Pengu draws its own notices.
  quietPengu();
  controller = new Controller();
  if (document.readyState === "loading")
    document.addEventListener("DOMContentLoaded", () => controller?.start(), { once: true });
  else controller.start();
}

export function init(): void {
  start();
}

export function load(): void {
  start();
}
