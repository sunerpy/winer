import { averageLine, duration, riotId, type FriendView } from "@winer/shared";
import {
  ArrowRight,
  Bot,
  ChevronRight,
  ExternalLink,
  Eye,
  Gamepad2,
  Globe,
  Keyboard,
  type LucideIcon,
  Plug,
  Puzzle,
  Search,
  ShieldAlert,
  Swords,
  TriangleAlert,
  UserRound,
  X,
} from "lucide-react";
import { useMemo, useRef } from "react";

import { FormLabel } from "../game/FormRules";
import { GroupBadge, groupStripe } from "../game/groups";
import { MatchRow, MatchRowSkeleton } from "../game/MatchRow";
import { ChampionIcon, ProfileIcon } from "../game/icons";
import { FormLine, KdaValue, RankBadge, ResultStrip, StreakBadge, WinRate } from "../game/stats";
import {
  FEATURE_GROUPS,
  type Feature,
  type FeatureGroup,
  inEffectRows,
  needingAttention,
  useActiveFeatures,
} from "../lib/activeFeatures";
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
import { type JumpTarget, useShell } from "../shell/navigation";
import { type NoticeFix, fixLabel, targetPath } from "../shell/noticeSource";
import { isFailure, linkTitle, noticeLinks, noticeText } from "../shell/notices";
import {
  Button,
  Card,
  EmptyState,
  ErrorNote,
  IconButton,
  Kbd,
  Lamp,
  Panel,
  Skeleton,
  Toggle,
  toast,
} from "../ui";
import { AbilityCard } from "./ability/AbilityCard";
import { ConnectionBanner, PageBody, useRelaunch } from "./common";
import { Keycaps } from "./settings/HotkeyRow";
import { historyFailure } from "./history/failure";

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
    <Panel eyebrow={t("overview.me")} className="col-span-12 @[900px]:col-span-5">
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

function FormCard() {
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
  // What the numbers count, for the rule beside them.
  const standing = useAsync(
    () => store.backend.call("get_player_standing", { puuid: puuid ?? "" }),
    [puuid],
    Boolean(puuid) && summary.data !== undefined,
  );

  return (
    <Panel
      eyebrow={t("overview.form")}
      title={
        form && form.games > 0 ? (
          <FormLabel form={form} scope={standing.data?.scope ?? null} />
        ) : undefined
      }
      right={form && <StreakBadge streak={form.streak} />}
      className="col-span-12 @[900px]:col-span-7"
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
                    <WinRate wins={champion.wins} games={champion.games} className="text-[11px]" />
                  </span>
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}
    </Panel>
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

/** 能力评价: the signed-in player's newest games of one mode against winer's own sample, a row of
 *  its own under the two cards about them. Another account starts it over. */
function AbilityPanel() {
  const puuid = useLive((snapshot) => snapshot.me?.puuid);
  return (
    <AbilityCard
      key={puuid ?? ""}
      puuid={puuid}
      isMe
      className="col-span-12"
      spot="overview.ability"
    />
  );
}

const GROUP_ICON: Record<FeatureGroup, LucideIcon> = {
  match: Swords,
  game: Gamepad2,
  client: UserRound,
  hotkeys: Keyboard,
  network: Globe,
};

const LAMP_TONE = { ok: "ok", warn: "warn", idle: "idle", off: "off" } as const;

/** A feature's lamp: off once switched off here, warn while blocked, a ring while it waits for
 *  the client, else ok. */
function lampOf(feature: Feature): keyof typeof LAMP_TONE {
  if (!feature.on) return "off";
  if (feature.block) return "warn";
  if (feature.waiting) return "idle";
  return "ok";
}

/** A link to where something is set: its path in `fg-subtle`, the accent on hover. */
function PathLink({ target, label }: { target: JumpTarget; label?: string }) {
  const t = useT();
  const { reveal } = useShell();
  const path = label ?? targetPath(target, t, false);
  return (
    <button
      type="button"
      onClick={() => reveal(target)}
      title={t("source.go", { path })}
      className="inline-flex min-w-0 shrink-0 items-center gap-0.5 text-[11.5px] whitespace-nowrap text-fg-subtle transition-colors duration-150 hover:text-accent-text"
    >
      <span className="truncate">{path}</span>
      <ChevronRight size={12} strokeWidth={2} aria-hidden className="shrink-0" />
    </button>
  );
}

/** What fixes a blocked feature: a link to the row, or the restart itself. */
function FixLink({ fix }: { fix: NoticeFix }) {
  const t = useT();
  const { reveal } = useShell();
  const relaunch = useRelaunch();
  if (fix.kind === "relaunch")
    return (
      <button
        type="button"
        onClick={relaunch}
        className="inline-flex shrink-0 items-center gap-1 text-[11.5px] font-medium whitespace-nowrap text-accent-text hover:brightness-110"
      >
        <ShieldAlert size={12} strokeWidth={2} aria-hidden />
        {t("connection.relaunch")}
      </button>
    );
  const label = fixLabel(fix, t);
  return (
    <button
      type="button"
      onClick={() => reveal(fix.target)}
      title={t("source.go", { path: targetPath(fix.target, t) })}
      className="inline-flex min-w-0 shrink-0 items-center gap-0.5 text-[11.5px] font-medium whitespace-nowrap text-accent-text hover:brightness-110"
    >
      <span className="truncate">{label}</span>
      <ChevronRight size={12} strokeWidth={2} aria-hidden className="shrink-0" />
    </button>
  );
}

function FeatureRow({
  feature,
  onSwitch,
}: {
  feature: Feature;
  /** The row was switched from here, on or off. */
  onSwitch: (key: string, on: boolean) => void;
}) {
  const t = useT();
  const store = useStore();
  const catalog = useCatalog();
  const language = useLanguage();
  const lamp = lampOf(feature);
  const last = feature.last;
  const toggle = feature.toggle;
  return (
    <li
      data-feature={feature.key}
      className="flex min-h-[42px] items-start gap-2.5 border-b border-border pt-1 pb-[5px]"
    >
      <Lamp
        tone={LAMP_TONE[lamp]}
        size={6}
        label={t(`active.state.${lamp}`)}
        className="mt-[7px]"
      />
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-baseline gap-2">
          <span className="text-[13px] whitespace-nowrap text-fg">{feature.label}</span>
          {feature.combo && (
            <span className="shrink-0">
              <Keycaps combo={feature.combo} />
            </span>
          )}
          {feature.meta && (
            <span className="truncate text-[11px] text-fg-subtle">{feature.meta}</span>
          )}
        </div>
        <div className="mt-px flex min-w-0 items-center justify-between gap-3">
          {feature.on && feature.block ? (
            <>
              <span className="inline-flex min-w-0 items-center gap-1 text-[11.5px] text-warning">
                <TriangleAlert size={12} strokeWidth={2} aria-hidden className="shrink-0" />
                <span className="truncate">
                  {t(feature.block.reason.key, feature.block.reason.params)}
                </span>
              </span>
              <FixLink fix={feature.block.fix} />
            </>
          ) : (
            <>
              <PathLink target={feature.id} />
              <span className="min-w-0 truncate text-[11.5px] text-fg-muted">
                {!feature.on ? (
                  t("active.offHere")
                ) : last ? (
                  <>
                    <span className="mono mr-1.5 text-[11px] text-fg-subtle">
                      {new Date(last.at).toLocaleTimeString(language, { hour12: false })}
                    </span>
                    <span className={isFailure(last.kind) ? "text-danger" : undefined}>
                      {noticeText(last.kind, t, catalog)}
                    </span>
                  </>
                ) : feature.status ? (
                  feature.status
                ) : feature.waiting ? (
                  t("active.waiting")
                ) : (
                  t("active.none")
                )}
              </span>
            </>
          )}
        </div>
      </div>
      {toggle && (
        <span className="self-center">
          <Toggle
            checked={feature.on}
            label={feature.label}
            onChange={(on) => {
              onSwitch(feature.key, on);
              void store
                .updateSettings((settings) => toggle(settings, on))
                .catch((error: unknown) => toast(errorMessage(error), "danger"));
            }}
          />
        </span>
      )}
    </li>
  );
}

/** A shortcut or a network feature: one chip, linked to its row. */
function FeatureChip({ feature }: { feature: Feature }) {
  const t = useT();
  const { reveal } = useShell();
  const lamp = lampOf(feature);
  const reason = feature.block ? t(feature.block.reason.key, feature.block.reason.params) : null;
  return (
    <button
      type="button"
      data-feature={feature.key}
      onClick={() =>
        reveal(feature.block?.fix.kind === "setting" ? feature.block.fix.target : feature.id)
      }
      title={reason ?? t("source.go", { path: targetPath(feature.id, t) })}
      className="inline-flex h-[26px] max-w-full items-center gap-1.5 rounded-6 bg-inset px-2 text-[12px] whitespace-nowrap text-fg transition-colors duration-150 hairline hover:border-border-strong"
    >
      {feature.group === "hotkeys" && (
        <Lamp
          tone={feature.block ? "warn" : feature.active ? "ok" : "idle"}
          size={6}
          label={t(`active.state.${feature.block ? "warn" : lamp === "off" ? "off" : "ok"}`)}
        />
      )}
      <span className="truncate">{feature.label}</span>
      {feature.combo && <Keycaps combo={feature.combo} />}
      {feature.host && <span className="text-[11px] text-fg-subtle">{feature.host}</span>}
      {reason && <span className="sr-only">{reason}</span>}
    </button>
  );
}

/** The groups drawn as rows; the others are chips. */
const ROW_GROUPS: readonly FeatureGroup[] = ["match", "game", "client"];

/** 正在生效: what winer does on its own right now, grouped, each with where it is set and this
 *  run's last result; a blocked one in the warning tone with what fixes it. A row switched off
 *  here stays until the overview is left, to switch it back; one that goes off any other way
 *  goes. Shortcuts and network features are chips. Switched-off features are found with Ctrl K,
 *  and with no row, 去配置 leads to the Automation page. */
function ActiveCard() {
  const t = useT();
  const { openSearch, navigate } = useShell();
  const features = useActiveFeatures();
  // The rows switched off from this card: only those stay while off.
  const switchedOff = useRef(new Set<string>());
  const onSwitch = (key: string, on: boolean) => {
    if (on) switchedOff.current.delete(key);
    else switchedOff.current.add(key);
  };
  const shown = features.filter((feature) => feature.on || switchedOff.current.has(feature.key));
  const active = inEffectRows(features).length;
  const attention = needingAttention(features).length;
  const groups = FEATURE_GROUPS.map((group) => ({
    group,
    features: shown.filter((feature) => feature.group === group),
  })).filter((entry) => entry.features.length > 0);
  const noRows = !groups.some((entry) => ROW_GROUPS.includes(entry.group));
  return (
    <Panel
      eyebrow={t("active.title")}
      data-spot="overview.active"
      title={
        active > 0 || attention > 0 ? (
          <>
            {active > 0 && t("active.count", { n: active })}
            {attention > 0 && (
              <span className="text-warning">
                {active > 0 && t("active.listSep")}
                {t("active.attention", { n: attention })}
              </span>
            )}
          </>
        ) : undefined
      }
      right={
        <Button variant="link" size="sm" icon={Search} onClick={openSearch}>
          {t("active.searchAll")}
          <span className="ml-1 inline-flex items-center gap-1" aria-hidden>
            <Kbd>Ctrl</Kbd>
            <Kbd>K</Kbd>
          </span>
        </Button>
      }
      className="col-span-12 @[900px]:col-span-7"
    >
      {noRows && (
        <EmptyState
          compact
          title={t(groups.length === 0 ? "active.empty" : "active.noRows")}
          actions={
            <Button variant="link" size="sm" onClick={() => navigate({ page: "automation" })}>
              {t("overview.configure")}
            </Button>
          }
        />
      )}
      {groups.length > 0 && (
        <div className="flex flex-col">
          {groups.map(({ group, features: list }) => {
            const Icon = GROUP_ICON[group];
            const head = (
              <h3 className="flex items-center gap-1.5 text-[11px] font-normal text-fg-subtle">
                <Icon size={12} strokeWidth={2} aria-hidden />
                {t(`active.group.${group}`)}
              </h3>
            );
            if (group === "hotkeys" || group === "network")
              return (
                <section
                  key={group}
                  aria-label={t(`active.group.${group}`)}
                  className="mt-2.5 first:mt-0"
                >
                  <div className="flex items-center gap-1.5">
                    {head}
                    {group === "hotkeys" && (
                      <span className="ml-auto text-[11px] text-fg-subtle">
                        {t("active.hotkeysNote")}
                      </span>
                    )}
                  </div>
                  <div className="flex flex-wrap gap-1.5 border-b border-border pt-1.5 pb-2">
                    {list.map((feature) => (
                      <FeatureChip key={feature.key} feature={feature} />
                    ))}
                  </div>
                </section>
              );
            return (
              <section
                key={group}
                aria-label={t(`active.group.${group}`)}
                className="mt-2.5 first:mt-0"
              >
                {head}
                <ul className="flex flex-col">
                  {list.map((feature) => (
                    <FeatureRow key={feature.key} feature={feature} onSwitch={onSwitch} />
                  ))}
                </ul>
              </section>
            );
          })}
        </div>
      )}
      <p className="mt-2.5 flex flex-wrap items-center gap-1.5 text-[11.5px] text-fg-subtle">
        {t("active.footLead")}
        <span className="inline-flex items-center gap-1" aria-hidden>
          <Kbd>Ctrl</Kbd>
          <Kbd>K</Kbd>
        </span>
        {t("active.footTail")}
      </p>
    </Panel>
  );
}

/** 动态: what winer did this run, each line with where it was set, or for a failure a setting
 *  fixes, the way to that setting (or the restart itself). */
function ActivityCard() {
  const t = useT();
  const catalog = useCatalog();
  const language = useLanguage();
  const notices = useNotices();
  const settings = useSettings();
  const { reveal } = useShell();
  const relaunch = useRelaunch();
  return (
    <Panel
      eyebrow={t("overview.activity")}
      right={<span className="text-[11px] text-fg-subtle">{t("overview.activityScope")}</span>}
      className="col-span-12 @[900px]:col-span-5"
      bodyClassName="max-h-[440px] overflow-y-auto"
    >
      {notices.length === 0 ? (
        <EmptyState compact title={t("overview.activityEmpty")} />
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

function FriendsCard() {
  const t = useT();
  const friends = useLive((snapshot) => snapshot.friends);
  const shown = useMemo(() => friends?.friends.filter(playing) ?? [], [friends]);
  const now = useNow(1000, shown.length > 0);
  return (
    <Panel
      eyebrow={t("social.friends")}
      title={shown.length > 0 ? t("social.friendsPlaying", { n: shown.length }) : undefined}
      className="col-span-12"
    >
      {friends === null ? (
        <div aria-busy className="grid grid-cols-2 gap-1.5">
          <span className="sr-only">{t("social.friendsLoading")}</span>
          {[0, 1].map((key) => (
            <Skeleton key={key} className="h-12 w-full" />
          ))}
        </div>
      ) : shown.length === 0 ? (
        <EmptyState compact title={t("social.friendsEmpty")} />
      ) : (
        <div className="@container">
          <ul className="grid grid-cols-1 gap-1.5 @[640px]:grid-cols-2 @[960px]:grid-cols-3">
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

function RecentMatches() {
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
  const games = (page.data?.games ?? [])
    .filter((game) => !(hideCustom && game.kind === "custom"))
    .slice(0, 5);
  const now = Date.now();
  return (
    <Panel
      eyebrow={t("overview.recentMatches")}
      right={
        <Button variant="link" size="sm" onClick={() => navigate({ page: "history" })}>
          {t("overview.allMatches")}
          <ArrowRight size={13} strokeWidth={2} aria-hidden />
        </Button>
      }
      className="col-span-12"
    >
      {games.length > 0 ? (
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
            page.data && page.data.games.length > 0 ? t("history.emptyHidden") : t("history.empty")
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
  return (
    <PageBody className="flex flex-col gap-3">
      {/* The title and status bars already say "connected"; the banner speaks only when there is
          something to do: find the client, or jump into the game in progress. */}
      {(!connected || live) && (
        <ConnectionBanner
          actions={
            live ? (
              <Button
                variant="accent"
                size="sm"
                icon={Swords}
                onClick={() => navigate({ page: "live" })}
              >
                {t("overview.open")}
              </Button>
            ) : undefined
          }
        />
      )}
      <WelcomeCard />
      {connected ? (
        <div className="grid grid-cols-12 gap-3">
          <MeCard />
          <FormCard />
          <ActiveCard />
          <ActivityCard />
          <AbilityPanel />
          <FriendsCard />
          <RecentMatches />
        </div>
      ) : (
        <div className="grid grid-cols-12 gap-3">
          <ActiveCard />
          <ActivityCard />
          <Card className="col-span-12">
            <EmptyState compact title={t("connection.searchingHint")} />
          </Card>
        </div>
      )}
    </PageBody>
  );
}
