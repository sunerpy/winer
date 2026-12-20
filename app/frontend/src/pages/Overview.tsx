import { averageLine, duration, riotId, type FriendView } from "@winer/shared";
import {
  Activity,
  ArrowRight,
  Bot,
  ChevronRight,
  ExternalLink,
  Eye,
  Plug,
  Puzzle,
  ShieldAlert,
  Swords,
  TriangleAlert,
  Users,
  X,
} from "lucide-react";
import { useMemo, useState } from "react";

import { FormLabel } from "../game/FormRules";
import { GroupBadge, groupStripe } from "../game/groups";
import { MatchRow, MatchRowSkeleton } from "../game/MatchRow";
import { ChampionIcon, ProfileIcon } from "../game/icons";
import { FormLine, KdaValue, RankBadge, ResultStrip, StreakBadge, WinRate } from "../game/stats";
import { needingAttention, useActiveFeatures, working } from "../lib/activeFeatures";
import { isShowcaseTheme } from "../lib/appearance";
import { errorMessage } from "../lib/backend";
import { cx } from "../lib/cx";
import { useCached } from "../lib/historyCache";
import { useLanguage, useT } from "../lib/i18n";
import {
  useCatalog,
  useLive,
  useNotices,
  useOnboarding,
  useSettings,
  useStore,
} from "../lib/store";
import { useAsync } from "../lib/useAsync";
import { useNow } from "../lib/useNow";
import { useShell } from "../shell/navigation";
import { isFailure, linkTitle, noticeLinks, noticeText } from "../shell/notices";
import {
  Button,
  Card,
  EmptyState,
  ErrorNote,
  IconButton,
  Lamp,
  Panel,
  Segmented,
  Skeleton,
  toast,
} from "../ui";
import { FormReadout, MainChampions, PlayerCard, RecentGame } from "./OverviewCards";
import { AbilityCard } from "./ability/AbilityCard";
import { ConnectionBanner, PageBody, useRelaunch } from "./common";
import { historyFailure } from "./history/failure";
import { modeTest, modeWord } from "./history/filters";
import "./overview.css";

function MeCard() {
  const t = useT();
  const me = useLive((snapshot) => snapshot.me);
  if (!me) {
    return (
      <Panel eyebrow={t("overview.me")} className="col-span-12 @[900px]:col-span-5">
        <div className="flex items-center gap-4">
          <Skeleton className="size-14 rounded-full!" />
          <div className="flex flex-col gap-2">
            <Skeleton className="h-4 w-36" />
            <Skeleton className="h-3 w-20" />
          </div>
        </div>
      </Panel>
    );
  }
  return (
    <Panel
      eyebrow={t("overview.me")}
      className="overview-classic-me col-span-12 @[900px]:col-span-5"
    >
      <div className="flex items-center gap-4">
        <ProfileIcon id={me.iconId} size={56} />
        <div className="min-w-0">
          <p className="truncate text-[17px] font-semibold text-fg">{riotId(me.name)}</p>
          <p className="mono text-[12px] text-fg-subtle">
            {t("common.level", { level: me.level })}
          </p>
        </div>
      </div>
      <dl className="mt-4 grid grid-cols-2 gap-3">
        {(
          [
            ["common.solo", me.ranked.solo],
            ["common.flex", me.ranked.flex],
          ] as const
        ).map(([label, rank]) => (
          <div key={label} className="rounded-6 bg-inset px-3 py-2.5 hairline">
            <dt className="text-[11px] text-fg-subtle">{t(label)}</dt>
            <dd className="mt-1 flex flex-col gap-1">
              <RankBadge rank={rank} />
              {rank && (
                <span
                  className="text-[11.5px] text-fg-muted"
                  title={t("history.rankedRecord", { queue: t(label) })}
                >
                  <span className="mono">
                    {rank.wins}
                    {t("common.win")} {rank.losses}
                    {t("common.loss")}
                  </span>{" "}
                  · <WinRate wins={rank.wins} games={rank.wins + rank.losses} />
                </span>
              )}
            </dd>
          </div>
        ))}
      </dl>
    </Panel>
  );
}

function FormCard({ showcase = false }: { showcase?: boolean }) {
  const t = useT();
  const store = useStore();
  const puuid = useLive((snapshot) => snapshot.me?.puuid);
  // History: the History page's header keeps the same summary.
  const summary = useCached(
    puuid ? store.history.summary(puuid, puuid) : undefined,
    () => store.backend.call("get_player_summary", { puuid: puuid ?? "" }),
    (value) => store.history.putSummary(puuid ?? "", value),
    { refresh: true, deps: [puuid], enabled: Boolean(puuid) },
  );
  const form = summary.data?.recent;
  // The card and its rule use the same rating settings as the history strip.
  const settings = useSettings();
  const { tiers, customTiers } = settings.automation.callout;
  const { language, titles } = settings.general;
  const standing = useAsync(
    async () => {
      await store.settingsSettled;
      return store.backend.call("get_player_standing", { puuid: puuid ?? "" });
    },
    [puuid, tiers, customTiers.join("\n"), language, titles, summary.data],
    Boolean(puuid) && summary.data !== undefined,
  );

  return (
    <>
      {showcase && <PlayerCard standing={standing.data} />}
      <Panel
        role={showcase ? "region" : undefined}
        aria-label={showcase ? t("overview.form") : undefined}
        eyebrow={t("overview.form")}
        title={
          form && form.games > 0 ? (
            <FormLabel form={form} scope={standing.data?.scope ?? null} />
          ) : undefined
        }
        right={form && <StreakBadge streak={form.streak} />}
        className={showcase ? "overview-form" : "col-span-12 @[900px]:col-span-7"}
      >
        {!form ? (
          summary.loading || !puuid ? (
            <div className="flex flex-col gap-3">
              <Skeleton className="h-8 w-40" />
              <Skeleton className="h-4 w-64" />
              <Skeleton className="h-8 w-full" />
            </div>
          ) : summary.error ? (
            <ErrorNote
              {...historyFailure(summary.error, t)}
              retryLabel={t("common.retry")}
              onRetry={summary.reload}
            />
          ) : (
            <EmptyState compact title={t("overview.formEmpty")} />
          )
        ) : form.games === 0 ? (
          <EmptyState compact title={t("overview.formEmpty")} />
        ) : showcase ? (
          <FormReadout form={form} standing={standing.data} />
        ) : (
          <div className="flex flex-col gap-4">
            <div className="flex flex-wrap items-end gap-x-8 gap-y-3">
              <div>
                <p className="text-[11px] text-fg-subtle">{t("common.winRate")}</p>
                <WinRate wins={form.wins} games={form.games} className="text-[28px] leading-8" />
              </div>
              <div>
                <p className="text-[11px] text-fg-subtle">KDA</p>
                <p className="flex items-baseline gap-2">
                  <KdaValue
                    kills={form.kills}
                    deaths={form.deaths}
                    assists={form.assists}
                    className="text-[20px] leading-8"
                  />
                  <span className="mono text-[12px] text-fg-muted">{averageLine(form)}</span>
                </p>
              </div>
              <div className="ml-auto">
                <FormLine form={form} />
              </div>
            </div>
            <ResultStrip matches={form.matches} limit={50} dense className="[&>span]:h-5" />
            <div>
              <p className="mb-2 text-[11px] text-fg-subtle">{t("overview.mostPlayed")}</p>
              <ul className="flex flex-wrap gap-3">
                {form.champions.map((champion) => (
                  <li
                    key={champion.championId}
                    className="flex items-center gap-2 rounded-6 bg-inset py-1 pr-3 pl-1 hairline"
                  >
                    <ChampionIcon id={champion.championId} size={28} />
                    <span className="flex flex-col leading-4">
                      <span className="mono text-[12px] text-fg">
                        {t("common.games", { n: champion.games })}
                      </span>
                      <WinRate
                        wins={champion.wins}
                        games={champion.games}
                        className="text-[11px]"
                      />
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        )}
      </Panel>
      {showcase && <MainChampions form={form} loading={summary.loading || !puuid} />}
    </>
  );
}

/** 开始使用: a new install's three steps, at the top until its first game or its ✕ (the core keeps
 *  both, `crates/core/src/onboarding.rs`). An update never shows it. */
function WelcomeCard() {
  const t = useT();
  const store = useStore();
  const { navigate } = useShell();
  const welcome = useOnboarding()?.welcome ?? false;
  const connection = useLive((snapshot) => snapshot.connection.status);
  if (!welcome) return null;
  const dismiss = () => {
    store.onboarding.update((view) => view && { ...view, welcome: false });
    void store.backend.call("dismiss_welcome").catch(() => undefined);
  };
  const status =
    connection === "connected" ? (
      <>
        <Lamp tone="ok" size={6} />
        <span className="text-fg-muted">{t("connection.connected")}</span>
      </>
    ) : connection === "accessDenied" ? (
      <>
        <Lamp tone="warn" size={6} />
        <span className="text-fg-muted">{t("connection.accessDenied")}</span>
      </>
    ) : (
      <>
        <Lamp tone="idle" size={6} pulse={connection === "connecting"} />
        <span className="text-fg-muted">
          {connection === "connecting" ? t("connection.connecting") : t("welcome.searching")}
        </span>
      </>
    );
  const steps = [
    { icon: Plug, title: t("welcome.step1"), hint: t("welcome.step1Hint"), act: status },
    {
      icon: Bot,
      title: t("welcome.step2"),
      hint: t("welcome.step2Hint"),
      act: (
        <Button size="sm" onClick={() => navigate({ page: "automation" })}>
          {t("welcome.step2Go")}
          <ArrowRight size={13} strokeWidth={2} aria-hidden />
        </Button>
      ),
    },
    {
      icon: Puzzle,
      title: t("welcome.step3"),
      hint: t("welcome.step3Hint"),
      act: (
        <Button size="sm" onClick={() => navigate({ page: "plugin" })}>
          {t("welcome.step3Go")}
          <ArrowRight size={13} strokeWidth={2} aria-hidden />
        </Button>
      ),
    },
  ];
  return (
    <Panel
      eyebrow={t("welcome.eyebrow")}
      title={t("welcome.title")}
      right={
        <>
          <Button
            size="sm"
            variant="ghost"
            icon={ExternalLink}
            onClick={() =>
              void store.backend
                .call("open_docs", { page: "quickStart" })
                .catch((error: unknown) => toast(errorMessage(error), "danger"))
            }
          >
            {t("welcome.guide")}
          </Button>
          <IconButton icon={X} label={t("welcome.hide")} onClick={dismiss} />
        </>
      }
    >
      <ol className="grid grid-cols-1 gap-3 @[720px]:grid-cols-3">
        {steps.map(({ icon: Icon, title, hint, act }, index) => (
          <li key={title} className="flex flex-col gap-1.5 rounded-10 bg-inset p-3.5 hairline">
            <p className="mono flex items-center gap-2 text-[11px] text-accent-text">
              {String(index + 1).padStart(2, "0")}
              <Icon size={14} strokeWidth={2} aria-hidden className="text-fg-subtle" />
            </p>
            <h3 className="text-[14px] font-medium text-fg">{title}</h3>
            <p className="flex-1 text-[12.5px] leading-[19px] text-fg-muted">{hint}</p>
            <div className="mt-1.5 flex items-center gap-2 text-[12px]">{act}</div>
          </li>
        ))}
      </ol>
      <p className="mt-2.5 text-[12px] text-fg-subtle">{t("welcome.foot")}</p>
    </Panel>
  );
}

/** A compact radar beside the illustrated dashboard, or the full comparison after
 *  recent games in the classic overview. Signing into another account starts it over. */
function AbilityPanel({ showcase = false }: { showcase?: boolean }) {
  const puuid = useLive((snapshot) => snapshot.me?.puuid);
  return (
    <AbilityCard
      key={puuid ?? ""}
      puuid={puuid}
      isMe
      className={showcase ? "overview-ability" : "col-span-12"}
      compact={showcase}
      spot="overview.ability"
    />
  );
}

/** The overview's one line about what winer does on its own: how many features are in effect and
 *  how many need attention (`working`, `needingAttention`), the window's only count of them. The
 *  whole line is one button, with no switch in it: it opens the search on
 *  the first of what needs attention, else of what is in effect; with nothing on, it goes to 自动化. */
function SummaryRow() {
  const t = useT();
  const { openSearch, navigate } = useShell();
  const features = useActiveFeatures();
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  const active = working(features).length;
  const attention = needingAttention(features).length;
  const none = active === 0 && attention === 0;
  // A ring while what is on waits for the client; warn while something needs attention.
  const tone = none ? "off" : !connected && active > 0 ? "idle" : attention > 0 ? "warn" : "ok";
  const warning = attention > 0 && (
    <span className="inline-flex items-center gap-1 text-warning">
      <TriangleAlert size={13} strokeWidth={2} aria-hidden />
      {t("status.attention", { n: attention })}
    </span>
  );
  return (
    <button
      type="button"
      data-spot="overview.summary"
      onClick={() =>
        none ? navigate({ page: "automation" }) : openSearch(attention > 0 ? "attention" : "active")
      }
      className="group col-span-12 flex h-10 w-full min-w-0 items-center gap-2 rounded-10 bg-surface px-3.5 text-left text-[13px] text-fg transition-shadow duration-150 hairline hover:shadow-[0_0_0_1px_var(--border-strong)]"
    >
      <Lamp tone={tone} size={6} />
      {none ? (
        <span className="truncate text-fg-muted">{t("summary.none")}</span>
      ) : (
        <span className="flex min-w-0 items-center gap-2 truncate">
          {active > 0 && (
            <span>
              {connected ? t("status.active", { n: active }) : t("summary.waiting", { n: active })}
            </span>
          )}
          {active > 0 && warning && (
            <span aria-hidden className="text-fg-subtle">
              ·
            </span>
          )}
          {warning}
        </span>
      )}
      <span className="ml-auto inline-flex shrink-0 items-center gap-0.5 text-[12px] text-fg-subtle transition-colors duration-150 group-hover:text-accent-text">
        {t(none ? "summary.goAutomation" : "summary.view")}
        <ChevronRight size={12} strokeWidth={2} aria-hidden />
      </span>
    </button>
  );
}

/** 动态: what winer did this run, each line with where it was set, or for a failure a setting
 *  fixes, the way to that setting (or the restart itself). Under 召唤师, on its 5 of 12 columns
 *  from 900px, beside 好友动态; the whole width without a client. */
function ActivityCard({ wide = false }: { wide?: boolean }) {
  const t = useT();
  const catalog = useCatalog();
  const language = useLanguage();
  const notices = useNotices();
  const settings = useSettings();
  const { reveal } = useShell();
  const relaunch = useRelaunch();
  return (
    <Panel
      eyebrow={
        <>
          <Activity className="overview-feed-icon" aria-hidden size={16} />
          {t("overview.activity")}
        </>
      }
      right={<span className="text-[11px] text-fg-subtle">{t("overview.activityScope")}</span>}
      className={wide ? "col-span-12" : "col-span-12 @[900px]:col-span-5"}
      bodyClassName="max-h-[232px] overflow-y-auto"
    >
      {notices.length === 0 ? (
        <EmptyState className="overview-empty" compact title={t("overview.activityEmpty")} />
      ) : (
        <ol className="flex flex-col">
          {notices.map((notice) => {
            const failure = isFailure(notice.kind);
            const links = noticeLinks(notice.kind, settings, t);
            const link = links.link;
            return (
              <li
                key={notice.id}
                className="flex gap-2.5 border-b border-border pt-1.5 pb-[7px] last:border-b-0"
              >
                <span className="mono w-14 shrink-0 pt-px text-[11px] text-fg-subtle">
                  {new Date(notice.at).toLocaleTimeString(language, { hour12: false })}
                </span>
                <div className="min-w-0 flex-1">
                  <p
                    className={cx(
                      "text-[12.5px] leading-[18px] break-words",
                      failure ? "text-danger" : "text-fg",
                    )}
                  >
                    {noticeText(notice.kind, t, catalog)}
                  </p>
                  {(link || links.relaunch) && (
                    <span className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-0.5">
                      {link && (
                        <button
                          type="button"
                          onClick={() => reveal(link.target)}
                          title={linkTitle(link.target, "overview", t)}
                          className={cx(
                            "inline-flex max-w-full items-center gap-0.5 text-left text-[11.5px] transition-colors duration-150",
                            link.tone === "fix"
                              ? "font-medium text-accent-text hover:brightness-110"
                              : "text-fg-subtle hover:text-accent-text",
                          )}
                        >
                          <span className="min-w-0 truncate">{link.label}</span>
                          <ChevronRight
                            size={12}
                            strokeWidth={2}
                            aria-hidden
                            className="shrink-0"
                          />
                        </button>
                      )}
                      {links.relaunch && (
                        <button
                          type="button"
                          onClick={relaunch}
                          className="inline-flex items-center gap-1 text-[11.5px] font-medium text-accent-text hover:brightness-110"
                        >
                          <ShieldAlert size={12} strokeWidth={2} aria-hidden />
                          {t("connection.relaunch")}
                        </button>
                      )}
                    </span>
                  )}
                </div>
              </li>
            );
          })}
        </ol>
      )}
    </Panel>
  );
}

/** In champ select or in a game: what the friends panel lists. */
function playing(friend: FriendView): boolean {
  return friend.status.state === "inGame" || friend.status.state === "champSelect";
}

/** One friend at play: the mode, how long it has been going (ticking here, from the start the
 *  presence gives), and the colour and number shared with the friends in the same game. */
function FriendRow({ friend, now }: { friend: FriendView; now: number }) {
  const t = useT();
  const { navigate } = useShell();
  const status = friend.status;
  const name = riotId(friend.name) || t("common.hidden");
  const [state, mode, since] =
    status.state === "inGame"
      ? [t("social.inGame"), status.mode, status.startedAt]
      : status.state === "champSelect"
        ? [t("social.champSelect"), status.mode, status.since]
        : ["", "", 0];
  const elapsed = since > 0 ? duration((now - since) / 1000) : null;
  return (
    <li
      data-group={friend.group ?? undefined}
      className={cx(
        "min-w-0 rounded-6 bg-inset hairline",
        friend.group !== null && groupStripe(friend.group),
      )}
    >
      <button
        type="button"
        aria-label={t("live.openHistory", { name })}
        onClick={() => navigate({ page: "history", puuid: friend.puuid })}
        className="flex w-full min-w-0 items-center gap-2.5 rounded-6 py-2 pr-2.5 pl-3 text-left hover-wash"
      >
        <ProfileIcon id={friend.iconId} size={28} />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-[13px] font-medium text-fg">{name}</span>
          <span className="truncate text-[11.5px] text-fg-subtle">
            {mode ? `${mode} · ${state}` : state}
          </span>
        </span>
        {friend.group !== null && (
          <GroupBadge
            group={friend.group}
            label={String(friend.group)}
            title={t("social.together", { n: friend.group })}
          />
        )}
        {status.state === "inGame" && status.observable && (
          <span title={t("social.observable")} className="shrink-0 text-fg-subtle">
            <Eye size={13} strokeWidth={2} aria-hidden />
            <span className="sr-only">{t("social.observable")}</span>
          </span>
        )}
        {elapsed && (
          <span
            title={t("social.elapsed", { time: elapsed })}
            className="mono w-12 shrink-0 text-right text-[12px] text-fg-muted"
          >
            {elapsed}
          </span>
        )}
      </button>
    </li>
  );
}

/** 好友动态: under 近期状态, on its 7 of 12 columns from 900px, beside 动态; its body as tall as 动态's
 *  at most, scrolling past it, so the row stays short however many friends play. */
function FriendsCard() {
  const t = useT();
  const friends = useLive((snapshot) => snapshot.friends);
  const shown = useMemo(() => friends?.friends.filter(playing) ?? [], [friends]);
  const now = useNow(1000, shown.length > 0);
  return (
    <Panel
      eyebrow={
        <>
          <Users className="overview-feed-icon" aria-hidden size={16} />
          {t("social.friends")}
        </>
      }
      title={shown.length > 0 ? t("social.friendsPlaying", { n: shown.length }) : undefined}
      className="col-span-12 @[900px]:col-span-7"
      bodyClassName="max-h-[232px] overflow-y-auto"
    >
      {friends === null ? (
        <div aria-busy className="grid grid-cols-2 gap-1.5">
          <span className="sr-only">{t("social.friendsLoading")}</span>
          {[0, 1].map((key) => (
            <Skeleton key={key} className="h-12 w-full" />
          ))}
        </div>
      ) : shown.length === 0 ? (
        <EmptyState className="overview-empty" compact title={t("social.friendsEmpty")} />
      ) : (
        <div className="@container">
          {/* Two a line from 520px, so beside 动态 (about 545px at the default width) four
              friends take two lines and the row stays as short as 0.0.27's. */}
          <ul className="grid grid-cols-1 gap-1.5 @[520px]:grid-cols-2 @[960px]:grid-cols-3">
            {shown.map((friend) => (
              <FriendRow key={friend.puuid} friend={friend} now={now} />
            ))}
          </ul>
          {shown.some((friend) => friend.group !== null) && (
            <p className="mt-2 text-[11.5px] text-fg-subtle">{t("social.togetherHint")}</p>
          )}
        </div>
      )}
    </Panel>
  );
}

const RECENT_MODES = ["all", "ranked", "aram"] as const;
function RecentMatches({ showcase = false }: { showcase?: boolean }) {
  const [mode, setMode] = useState<(typeof RECENT_MODES)[number]>("all");
  const t = useT();
  const store = useStore();
  const { navigate } = useShell();
  const puuid = useLive((snapshot) => snapshot.me?.puuid);
  const hideCustom = useSettings().history.hideCustomGames;
  // History: ten asked for, so five remain where custom games are hidden.
  const page = useAsync(
    () => store.backend.call("get_match_history", { puuid: puuid ?? "", begin: 0, count: 10 }),
    [puuid],
    Boolean(puuid),
  );
  const listed = (page.data?.games ?? []).filter((game) => !(hideCustom && game.kind === "custom"));
  const games = listed.filter(modeTest(mode)).slice(0, 5);
  const now = Date.now();
  return (
    <Panel
      role={showcase ? "region" : undefined}
      aria-label={showcase ? t("overview.recentMatches") : undefined}
      eyebrow={t("overview.recentMatches")}
      title={
        showcase && listed.length ? (
          <span title={t("overview.modeScope", { n: listed.length })}>
            <Segmented
              size="sm"
              label={t("overview.modeScope", { n: listed.length })}
              options={RECENT_MODES.map((value) => ({ value, label: modeWord(value, t) }))}
              value={mode}
              onChange={setMode}
            />
          </span>
        ) : undefined
      }
      right={
        <Button variant="link" size="sm" onClick={() => navigate({ page: "history" })}>
          {t("overview.allMatches")}
          <ArrowRight size={13} strokeWidth={2} aria-hidden />
        </Button>
      }
      className={showcase ? "overview-recent" : "col-span-12"}
    >
      {games.length > 0 && showcase ? (
        <div className="overview-games">
          {games.map((game) => (
            <RecentGame key={game.gameId} game={game} now={now} />
          ))}
        </div>
      ) : games.length > 0 ? (
        // The history's rows, edge to edge in the panel with a hairline between them.
        <div className="-mx-(--card-pad) flex flex-col divide-y divide-border border-t border-border">
          {games.map((game) => (
            <MatchRow
              key={game.gameId}
              game={game}
              dense
              now={now}
              // The history opens on the game clicked, its page turned to.
              onSelect={() => navigate({ page: "history", gameId: game.gameId })}
            />
          ))}
        </div>
      ) : page.loading ? (
        <div className="-mx-(--card-pad) flex flex-col divide-y divide-border border-t border-border">
          {[0, 1, 2].map((key) => (
            <MatchRowSkeleton key={key} />
          ))}
        </div>
      ) : page.error ? (
        <ErrorNote
          {...historyFailure(page.error, t)}
          retryLabel={t("common.retry")}
          onRetry={page.reload}
        />
      ) : (
        <EmptyState
          compact
          title={
            listed.length
              ? t("history.emptyFilter")
              : page.data && page.data.games.length > 0
                ? t("history.emptyHidden")
                : t("history.empty")
          }
        />
      )}
    </Panel>
  );
}

export function OverviewPage() {
  const t = useT();
  const { navigate } = useShell();
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  const live = useLive((snapshot) => snapshot.champSelect !== null || snapshot.game !== null);
  const showcase = isShowcaseTheme(useSettings().appearance.theme);
  const puuid = useLive((snapshot) => snapshot.me?.puuid);
  const phase = useLive((snapshot) => snapshot.phase);
  const open = live ? (
    <Button variant="accent" size="sm" icon={Swords} onClick={() => navigate({ page: "live" })}>
      {t("overview.open")}
    </Button>
  ) : undefined;
  if (showcase && connected) {
    return (
      <PageBody className="overview-showcase flex flex-col gap-3">
        <WelcomeCard />
        <div className="overview-toolbar">
          <SummaryRow />
          {open && (
            <>
              <span className="text-[12px] text-fg-muted">{t(`phase.${phase}`)}</span>
              {open}
            </>
          )}
        </div>
        <div key={puuid ?? ""} className="overview-dashboard">
          <FormCard showcase />
          <RecentMatches showcase />
          <AbilityPanel showcase />
        </div>
        <div className="overview-feed grid grid-cols-12 gap-3">
          <ActivityCard />
          <FriendsCard />
        </div>
      </PageBody>
    );
  }
  return (
    <PageBody className="flex flex-col gap-3">
      {/* The title and status bars already say "connected"; the banner speaks only when there is
          something to do: find the client, or jump into the game in progress. */}
      {(!connected || live) && <ConnectionBanner actions={open} />}
      <WelcomeCard />
      {connected ? (
        // 0.0.27's two columns: 召唤师 | 近期状态, then 动态 | 好友动态 on the same 5 | 7 lines, then
        // the recent games on the first screen; the ability card, the tallest, after them.
        <div className="grid grid-cols-12 gap-3">
          <SummaryRow />
          <MeCard />
          <FormCard />
          <ActivityCard />
          <FriendsCard />
          <RecentMatches />
          <AbilityPanel />
        </div>
      ) : (
        <div className="grid grid-cols-12 gap-3">
          <SummaryRow />
          <ActivityCard wide />
          <Card className="col-span-12">
            <EmptyState compact title={t("connection.searchingHint")} />
          </Card>
        </div>
      )}
    </PageBody>
  );
}
