// The History page's 64px player strip (DESIGN.md › Player header): the way back to the game a
// teammate was opened from, the profile, both ranks, recent form and 近期战力 with the rules behind
// them; at the right end the note and 我的战绩 on someone else's history, and the search, a field
// from 1200px of content width, a 查询 button with a popover below that. With what the history
// cache keeps shown (no client, or the server's newest games not read), 截至 says as of when; with
// no client the search lists the players the cache kept (本机保存的玩家).
import { type PlayerNote, type StoredPlayer, riotId } from "@winer/shared";
import { ArrowLeft, Clock, NotebookPen, RefreshCw, Search, UserRound } from "lucide-react";
import { type ReactNode, useRef, useState } from "react";

import { FormLabel, StandingRule } from "../../game/FormRules";
import { ProfileIcon } from "../../game/icons";
import { NoteChip, NoteEditor } from "../../game/notes";
import { FormLine, RankBadge, StreakBadge, TierBadge, TitleChip } from "../../game/stats";
import { errorCode, errorMessage } from "../../lib/backend";
import { cx } from "../../lib/cx";
import { useCached } from "../../lib/historyCache";
import { useT } from "../../lib/i18n";
import { useSettings, useStore } from "../../lib/store";
import { useAsync } from "../../lib/useAsync";
import {
  Badge,
  Button,
  Card,
  ErrorNote,
  IconButton,
  Input,
  Popover,
  Skeleton,
  toast,
} from "../../ui";
import { clock } from "./clock";
import { historyFailure } from "./failure";
import { HISTORY_REGIONS, regionArgs, regionName } from "./regions";

/** `name#tag` with both halves, trimmed; `null` for anything less. */
function fullRiotId(input: string): string | null {
  const at = input.lastIndexOf("#");
  if (at < 0) return null;
  const [name, tag] = [input.slice(0, at).trim(), input.slice(at + 1).trim()];
  return name && tag ? `${name}#${tag}` : null;
}

/** Where a search lands: the player, the region it was found on (none for this one), the regions
 *  holding the account, and the Riot ID searched for. */
export interface Found {
  puuid: string;
  platformId?: string;
  regions?: string[];
  riotId?: string;
}

/** The other regions holding the account shown, one press each to see it there. */
function AlsoIn({
  regions,
  showing,
  onRegion,
}: {
  regions?: string[];
  /** The region shown now, which is not one to go to. */
  showing: string;
  onRegion: (region: string) => void;
}) {
  const t = useT();
  const others = (regions ?? []).filter(
    (region) => region.toUpperCase() !== showing.trim().toUpperCase(),
  );
  if (others.length === 0) return null;
  return (
    <span
      role="group"
      aria-label={t("history.alsoIn")}
      className="flex shrink-0 items-center gap-1.5 text-[12px] text-fg-subtle"
    >
      <span aria-hidden>{t("history.alsoIn")}</span>
      {others.map((region) => (
        <Button key={region} size="sm" variant="outline" onClick={() => onRegion(region)}>
          {regionName(t, region)}
        </Button>
      ))}
    </span>
  );
}

/** The players the history cache kept, most recently shown first: a press opens one. */
function StoredList({
  players,
  onPick,
}: {
  players: StoredPlayer[];
  onPick: (player: StoredPlayer) => void;
}) {
  const t = useT();
  const now = Date.now();
  return (
    <div className="flex flex-col">
      <p className="mx-1 mt-2 mb-0.5 text-[11px] font-medium tracking-wide text-fg-subtle">
        {t("history.storedPlayers")}
      </p>
      <ul className="flex flex-col">
        {players.map((player) => {
          const name = player.name?.gameName ?? t("common.hidden");
          return (
            <li key={`${player.platformId ?? ""}:${player.puuid}`}>
              <button
                type="button"
                onClick={() => onPick(player)}
                className="flex h-11 w-full items-center gap-2.5 rounded-6 px-2 text-left hover-wash"
              >
                <span
                  aria-hidden
                  className="flex size-7 shrink-0 items-center justify-center rounded-full bg-inset2 text-[11px] text-fg-muted"
                >
                  {Array.from(name)[0]}
                </span>
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="truncate text-[13px] text-fg">
                    {name}
                    {player.name && (
                      <span className="mono text-[11px] text-fg-subtle">
                        #{player.name.tagLine}
                      </span>
                    )}
                  </span>
                  <span className="truncate text-[11px] text-fg-subtle">
                    {player.kind === "me"
                      ? t("history.stored.me")
                      : t(player.kind === "met" ? "history.stored.met" : "history.stored.viewed", {
                          time: clock(player.usedAt, now),
                        })}
                    {player.platformId && ` · ${regionName(t, player.platformId)}`}
                  </span>
                </span>
                <span className="mono shrink-0 text-right text-[11px] leading-4 text-fg-muted">
                  {t("history.stored.games", { n: player.games })}
                  <span className="block text-fg-subtle">
                    {t(player.complete ? "history.stored.all" : "history.stored.recent")}
                  </span>
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** The search, as a field or behind a 查询 button. A player found or cached is `onFound`'s; one
 *  not found says why in a toast. With no client it finds the players the history cache kept, and
 *  its popover lists the most recently shown of them. */
function SearchBox({
  viewer,
  connected,
  stored,
  inline,
  onFound,
}: {
  viewer: string;
  connected: boolean;
  /** With no client: the players the history cache kept, when it keeps any. */
  stored?: StoredPlayer[];
  inline: boolean;
  onFound: (found: Found) => void;
}) {
  const t = useT();
  const store = useStore();
  const anchor = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [invalid, setInvalid] = useState(false);

  /** A player looked up before, on this region or another. */
  const cached = (): Found | undefined => {
    for (const platformId of [undefined, ...HISTORY_REGIONS.map(([id]) => id)]) {
      const puuid = store.history.find(viewer, query, platformId);
      if (puuid) return { puuid, platformId };
    }
    return undefined;
  };

  const found = (where: Found) => {
    setOpen(false);
    onFound(where);
  };

  const submit = async () => {
    if (!query.trim()) return;
    setBusy(true);
    setInvalid(false);
    const asked = fullRiotId(query) ?? undefined;
    try {
      if (!connected) {
        const kept = cached();
        if (kept) {
          found(kept);
          return;
        }
        // The history cache: the Riot ID as it was last read.
        const player = stored
          ? await store.backend.call("find_stored_player", { riotId: query }).catch(() => null)
          : null;
        if (!player)
          throw new Error(t(stored ? "history.offlineMissingStored" : "history.offlineMissing"));
        found({ puuid: player.puuid, platformId: player.platformId ?? undefined });
        return;
      }
      // No region asked for: the connected one first, then wherever the account plays.
      const player = await store.backend.call("find_player", { riotId: query });
      const platformId = player.region ?? undefined;
      store.history.remember(viewer, player, platformId);
      found({
        puuid: player.puuid,
        platformId,
        regions: platformId ? [platformId, ...player.otherRegions] : undefined,
        riotId: asked,
      });
    } catch (error) {
      const kept = cached();
      if (kept) {
        found(kept);
        return;
      }
      setInvalid(true);
      toast(
        !connected
          ? t(stored ? "history.offlineMissingStored" : "history.offlineMissing")
          : errorCode(error) === "notFound"
            ? t(asked ? "history.notFoundAnywhere" : "history.notFound")
            : errorMessage(error),
        "danger",
      );
    } finally {
      setBusy(false);
    }
  };

  const form = (
    <form
      role="search"
      className="flex items-center gap-1.5"
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <Input
        icon={Search}
        // Opened for this field alone, the popover gives it the focus.
        // eslint-disable-next-line jsx-a11y/no-autofocus
        autoFocus={!inline}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setInvalid(false);
        }}
        placeholder={t("history.searchShort")}
        aria-label={t("history.search")}
        title={inline && !connected ? t("history.offline") : undefined}
        invalid={invalid}
        className={inline ? "w-[200px]" : "w-[220px]"}
      />
      <Button type="submit" size="sm" variant="primary" loading={busy}>
        {t("history.find")}
      </Button>
    </form>
  );
  if (inline) return form;
  return (
    <div ref={anchor}>
      <Button
        size="sm"
        variant="outline"
        icon={Search}
        aria-label={t("history.searchOpen")}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
      >
        {t("history.find")}
      </Button>
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        placement="bottom-end"
        className="w-[320px]"
        label={t("history.searchOpen")}
      >
        <div className="flex flex-col gap-2 p-1">
          {form}
          {!connected && (
            <p className="text-[11px] leading-4 text-fg-subtle">
              {t(stored ? "history.offlineStore" : "history.offline")}
            </p>
          )}
          {!connected && stored && stored.length > 0 && (
            <StoredList
              players={stored}
              onPick={(player) =>
                found({ puuid: player.puuid, platformId: player.platformId ?? undefined })
              }
            />
          )}
        </div>
      </Popover>
    </div>
  );
}

/** The note on someone else, behind its chip (or a pen while there is none), edited in a popover. */
function NoteButton({
  puuid,
  name,
}: {
  puuid: string;
  name: Parameters<typeof NoteEditor>[0]["name"];
}) {
  const t = useT();
  const store = useStore();
  const anchor = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  // Asked again each time the editor closes: a save there changes the chip.
  const saved = useAsync<PlayerNote | null>(
    () => store.backend.call("get_player_note", { puuid }),
    [puuid, open],
  );
  const note = saved.data ?? null;
  const toggle = () => setOpen((value) => !value);
  return (
    <div ref={anchor} className="flex">
      {note ? (
        <button
          type="button"
          aria-label={t("note.title")}
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={toggle}
          className="flex h-7 items-center rounded-6 px-0.5 hover-wash"
        >
          <NoteChip note={note} />
        </button>
      ) : (
        <IconButton
          icon={NotebookPen}
          label={t("note.title")}
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={toggle}
        />
      )}
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        placement="bottom-end"
        className="w-[360px]"
        label={t("note.title")}
      >
        <NoteEditor puuid={puuid} name={name} />
      </Popover>
    </div>
  );
}

function Cell({ children, className }: { children: ReactNode; className?: string }) {
  return <span className={cx("flex flex-col gap-1", className)}>{children}</span>;
}

export function PlayerStrip({
  puuid,
  viewer,
  connected,
  stored,
  asOf = null,
  platformId,
  current,
  regions,
  isMe,
  inlineSearch,
  flow,
  back,
  onMine,
  onRegion,
  onFound,
  refresh,
}: {
  /** The player shown; none while there is nothing to show but the search. */
  puuid?: string;
  /** The signed-in account, whose cache this is. */
  viewer: string;
  connected: boolean;
  /** With no client: the players the history cache kept, when it keeps the account's history. */
  stored?: StoredPlayer[];
  /** The list shows the history cache's copy, its newest games unconfirmed: when they last were. */
  asOf?: number | null;
  platformId?: string;
  /** The connected client's own region, empty when it is not known. */
  current: string;
  /** The regions holding this account, from the search that found it. */
  regions?: string[];
  isMe: boolean;
  /** The search as a field rather than behind a button. */
  inlineSearch: boolean;
  /** One column: the strip may take two lines. */
  flow: boolean;
  /** The game a teammate was opened from, whose history the arrow goes back to. */
  back?: { name: string; onBack: () => void };
  /** 刷新战绩: the page reads the newest games; the strip reads the record again on each press
   *  (`refreshes` counts them). */
  refresh?: { refreshes: number; busy: boolean; onRefresh: () => void };
  onMine: () => void;
  /** Shows the account from `region`: the connected one's own path where it is that one. */
  onRegion: (region: string) => void;
  onFound: (found: Found) => void;
}) {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const shown = puuid ?? "";
  // With no client the history cache answers for the players it keeps.
  const reachable = connected || stored !== undefined;
  // Drawn at once on a revisit, then read again: a game may have ended since.
  const summary = useCached(
    puuid ? store.history.summary(viewer, puuid, platformId) : undefined,
    () => store.backend.call("get_player_summary", { puuid: shown, ...regionArgs(platformId) }),
    (value) => store.history.putSummary(viewer, value, platformId),
    {
      refresh: reachable,
      deps: [puuid, platformId, refresh?.refreshes ?? 0, connected],
      enabled: reachable && Boolean(puuid),
    },
  );
  // The tier and its words follow the rating settings; asked again once each new answer for the
  // record is in (a 刷新战绩's too), so the core reads the player once.
  const { tiers, customTiers } = settings.automation.callout;
  const { language, titles } = settings.general;
  const standing = useAsync(
    () => store.backend.call("get_player_standing", { puuid: shown, ...regionArgs(platformId) }),
    [puuid, platformId, tiers, customTiers.join("\n"), language, titles, summary.data],
    reachable && Boolean(puuid) && summary.data !== undefined,
  );
  const player = summary.data;
  const rating = standing.data?.rating ?? null;
  const name = player?.name ?? null;
  const failed = Boolean(puuid) && !player && !summary.loading && summary.error !== undefined;
  // 截至: the list's copy not confirmed now, else the summary's.
  const kept = asOf ?? player?.asOf ?? null;
  return (
    <Card
      padding="sm"
      className={cx(
        "flex shrink-0 items-center gap-x-4",
        flow || failed ? "min-h-16 flex-wrap gap-y-2" : "h-16",
      )}
    >
      {back && (
        <IconButton
          icon={ArrowLeft}
          label={t("history.backToGame", { name: back.name })}
          onClick={back.onBack}
        />
      )}
      {!puuid ? null : player ? (
        <>
          <span className="flex min-w-0 shrink items-center gap-2.5">
            <ProfileIcon id={player.iconId} size={40} />
            <span className="flex min-w-0 flex-col">
              <span
                title={riotId(name)}
                className="relative max-w-[180px] truncate text-[14px] leading-5 font-semibold text-fg"
              >
                {/* The tag in a quieter tone; read out whole, once. */}
                <span aria-hidden>
                  {name?.gameName ?? t("common.hidden")}
                  {name && <span className="font-normal text-fg-muted">#{name.tagLine}</span>}
                </span>
                <span className="sr-only">{riotId(name) || t("common.hidden")}</span>
              </span>
              <span className="mono truncate text-[11px] text-fg-subtle">
                {t("common.level", { level: player.level })}
                {platformId && ` · ${regionName(t, platformId)}`}
                {player.private && ` · ${t("common.private")}`}
              </span>
            </span>
          </span>
          <AlsoIn regions={regions} showing={platformId ?? current} onRegion={onRegion} />
          {platformId ? (
            <span className="shrink-0 text-[12px] text-fg-subtle">
              {t("history.crossRegionRanks")}
            </span>
          ) : (
            <span className="grid shrink-0 grid-cols-[48px_auto] items-center gap-x-1 gap-y-1">
              <span className="text-[11px] text-fg-subtle">{t("common.solo")}</span>
              <RankBadge rank={player.ranked.solo} />
              <span className="text-[11px] text-fg-subtle">{t("common.flex")}</span>
              <RankBadge rank={player.ranked.flex} />
            </span>
          )}
          {player.recent.games > 0 && (
            <Cell className="shrink-0">
              <span className="text-[11px] text-fg-subtle">
                <FormLabel form={player.recent} scope={standing.data?.scope ?? null} />
              </span>
              <span className="flex items-center gap-2">
                <FormLine form={player.recent} />
                <StreakBadge streak={player.recent.streak} />
              </span>
            </Cell>
          )}
          {standing.data && rating && (
            <Cell className="min-w-0 shrink">
              <span className="inline-flex items-center gap-1 text-[11px] text-fg-subtle">
                {t("history.standing")}
                <StandingRule standing={standing.data} form={player.recent} />
              </span>
              <span className="flex min-w-0 items-center gap-1.5">
                <TierBadge rating={rating} />
                {rating.title && <TitleChip name={rating.title} />}
                {rating.quip && (
                  <span title={rating.quip} className="min-w-0 truncate text-[11px] text-fg-subtle">
                    {t("live.quip", { quip: rating.quip })}
                  </span>
                )}
              </span>
            </Cell>
          )}
        </>
      ) : failed ? (
        <span className="min-w-0 flex-1">
          <ErrorNote
            {...historyFailure(summary.error, t)}
            retryLabel={t("common.retry")}
            onRetry={summary.reload}
          />
        </span>
      ) : (
        <span className="flex items-center gap-3">
          <Skeleton className="size-10 rounded-full!" />
          <span className="flex flex-col gap-2">
            <Skeleton className="h-3.5 w-36" />
            <Skeleton className="h-3 w-16" />
          </span>
        </span>
      )}
      <span className="ml-auto flex shrink-0 items-center gap-2">
        {puuid && player && kept !== null && (
          <Badge
            title={t("history.asOfTitle", { time: clock(kept, Date.now()) })}
            className="font-medium"
          >
            <Clock size={12} strokeWidth={2} aria-hidden />
            {connected ? t("history.asOf") : t("history.asOfOffline")}{" "}
            <span className="mono text-[11px]">{clock(kept, Date.now())}</span>
          </Badge>
        )}
        {puuid && refresh && (
          <IconButton
            icon={RefreshCw}
            label={
              !connected
                ? t("history.refreshOffline")
                : refresh.busy
                  ? t("history.refreshing")
                  : t("history.refresh")
            }
            disabled={!connected || refresh.busy}
            aria-busy={refresh.busy || undefined}
            className={refresh.busy ? "[&_svg]:animate-spin" : undefined}
            onClick={refresh.onRefresh}
          />
        )}
        {puuid && !isMe && connected && player && <NoteButton puuid={puuid} name={player.name} />}
        {puuid && !isMe && (
          <Button size="sm" variant="outline" icon={UserRound} onClick={onMine}>
            {t("history.mine")}
          </Button>
        )}
        <SearchBox
          viewer={viewer}
          connected={connected}
          stored={stored}
          // With no client the popover lists the players kept: the search sits behind 查询.
          inline={inlineSearch && (connected || !stored || stored.length === 0)}
          onFound={onFound}
        />
      </span>
    </Card>
  );
}
