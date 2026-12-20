// The Quick chat page (快捷喊话, the Comebacks page up to 0.0.24): the user's quick messages, each
// sent whole by a shortcut of its own (快捷消息); the post-game sentences, typed all at once into the
// game's chat for everyone by one shortcut (赛后喊话); the user's random lines, which the page's two
// shortcuts send one at a time at random; typing them into the game; the experimental custom
// spacing (自定义发送间隔); and the library a user may download (在线语录), opted into twice: a
// confirmation before the download and a switch after it. Champ select's quick phrases have their
// own tab (Phrases.tsx).
import type { ComebackLibrary, ComebackSettings, LibraryLevel } from "@winer/shared";
import {
  Download,
  Flag,
  MessageSquareQuote,
  MessagesSquare,
  PencilLine,
  Plus,
  Trash2,
  TriangleAlert,
} from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { errorMessage } from "../lib/backend";
import {
  LINE_LENGTH,
  LINE_LIMIT,
  POST_GAME_LIMIT,
  QUICK_LIMIT,
  SPACING_MAX_MS,
  SPACING_MIN_MS,
  intervalMs,
  secondsText,
  spacingOf,
} from "../lib/comeback";
import { useT } from "../lib/i18n";
import { useSettings, useStore } from "../lib/store";
import { useAsync } from "../lib/useAsync";
import {
  Badge,
  Button,
  CommitInput,
  Dialog,
  EmptyState,
  ErrorNote,
  IconButton,
  Input,
  Panel,
  Row,
  Segmented,
  Skeleton,
  Toggle,
  toast,
} from "../ui";
import type { ComebackTab } from "../shell/navigation";
import { GameRightsNote, LeadLine, MoreHint, PageBody } from "./common";
import { AttentionLine, RelatedLine } from "./related";
import { LibraryEditor } from "./LibraryEditor";
import { PhrasesTab } from "./Phrases";
import { Count, TextList } from "./TextList";
import {
  ComebackHotkeyRow,
  PostGameHotkeyRow,
  QuickMessageHotkeyRow,
  stopRecording,
} from "./settings/HotkeyRow";

const LEVELS: readonly LibraryLevel[] = ["mild", "strong", "both"];

/** Saves a change to the page's settings, made on the newest ones. */
function useSave() {
  const store = useStore();
  return (change: (rule: ComebackSettings) => ComebackSettings) =>
    void store
      .updateSettings((settings) => ({ ...settings, comeback: change(settings.comeback) }))
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
}

/** Where a quick message goes in the game: the team's chat or everyone's. */
type Target = "team" | "all";
const TARGETS: readonly Target[] = ["team", "all"];

/** 快捷消息: the user's own messages, each with its target and its own shortcut; winer ships none. A
 *  message is edited in place (saved when the field is left) or removed with its shortcut; the core
 *  drops one left blank, shortcut and all. */
function QuickMessagesPanel() {
  const t = useT();
  const save = useSave();
  const rule = useSettings().comeback;
  const messages = rule.messages;
  const [draft, setDraft] = useState("");
  const full = messages.length >= QUICK_LIMIT;
  const change = (index: number, patch: Partial<ComebackSettings["messages"][number]>) =>
    save((rule) => ({
      ...rule,
      messages: rule.messages.map((message, at) =>
        at === index ? { ...message, ...patch } : message,
      ),
    }));
  const add = () => {
    const text = draft.trim();
    if (!text || full) return;
    save((rule) => ({ ...rule, messages: [...rule.messages, { text, hotkey: null, all: false }] }));
    setDraft("");
  };
  return (
    <Panel
      eyebrow={t("comeback.quick")}
      className="col-span-12"
      data-setting="comeback.messages"
      right={<Count n={messages.length} max={QUICK_LIMIT} />}
    >
      <p className="pb-2 text-[12px] leading-4 text-fg-muted">{t("comeback.quickHint")}</p>
      {messages.length > 0 ? (
        <ol aria-label={t("comeback.quick")} className="flex flex-col">
          {messages.map((message, index) => (
            <li key={index} className="border-b border-border py-1.5">
              <div className="flex items-center gap-2">
                <span
                  aria-hidden
                  className="mono w-6 shrink-0 text-right text-[11px] text-fg-subtle"
                >
                  {index + 1}
                </span>
                <CommitInput
                  aria-label={t("comeback.quickText", { n: index + 1 })}
                  value={message.text}
                  maxLength={LINE_LENGTH}
                  onCommit={(text) => change(index, { text })}
                  className="min-w-0 flex-1"
                />
                <span
                  data-setting="comeback.messages.target"
                  className="inline-flex shrink-0 rounded-6"
                >
                  <Segmented<Target>
                    size="sm"
                    label={t("comeback.quickTarget", { n: index + 1 })}
                    value={message.all ? "all" : "team"}
                    options={TARGETS.map((target) => ({
                      value: target,
                      label: t(`comeback.target.${target}`),
                    }))}
                    onChange={(target) => change(index, { all: target === "all" })}
                  />
                </span>
                <IconButton
                  icon={Trash2}
                  tone="danger"
                  label={t("comeback.quickRemove", { n: index + 1 })}
                  onClick={() => {
                    // The rows below move up: a recorder listening in one would take the next
                    // combination for the message that moves into its place.
                    stopRecording();
                    save((rule) => ({
                      ...rule,
                      messages: rule.messages.filter((_, at) => at !== index),
                    }));
                  }}
                />
              </div>
              <div className="pl-8">
                <QuickMessageHotkeyRow index={index} />
              </div>
            </li>
          ))}
        </ol>
      ) : (
        <EmptyState compact icon={MessagesSquare} title={t("comeback.quickEmpty")}>
          {t("comeback.quickEmptyHint")}
        </EmptyState>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          add();
        }}
        className="mt-3 flex items-center gap-2"
      >
        <Input
          aria-label={t("comeback.quickNew")}
          value={draft}
          maxLength={LINE_LENGTH}
          placeholder={t("comeback.quickNewPlaceholder")}
          disabled={full}
          onChange={(event) => setDraft(event.target.value)}
          className="min-w-0 flex-1"
        />
        <Button type="submit" icon={Plus} disabled={full || draft.trim() === ""}>
          {t("list.add")}
        </Button>
      </form>
      {full && (
        <p className="pt-1.5 text-[11.5px] text-fg-subtle">
          {t("comeback.quickFull", { n: QUICK_LIMIT })}
        </p>
      )}
      <p className="pt-2 text-[11.5px] leading-4 text-fg-subtle">
        {t(rule.spacing.on ? "comeback.spacingCustom" : "comeback.spacing", {
          s: secondsText(spacingOf(rule)),
        })}
      </p>
    </Panel>
  );
}

/** 赛后喊话: the user's sentences, which one press of the shortcut types in order into the game's
 *  chat for everyone while the game runs, each its own message; winer ships none. The typing is
 *  游戏内发送's 在游戏里输入, linked below the hint with its value. */
function PostGamePanel() {
  const t = useT();
  const save = useSave();
  const rule = useSettings().comeback.postGame;
  const lines = rule.lines;
  return (
    <Panel
      eyebrow={t("postGame.title")}
      className="col-span-12"
      data-spot="comeback.postGame"
      data-setting="comeback.postGame.lines"
      right={<Count n={lines.length} max={POST_GAME_LIMIT} />}
    >
      <LeadLine text={t("postGame.hint")} label={t("postGame.title")} more={t("postGame.more")} />
      <RelatedLine lead="related.postGameInGame" target="comeback.inGame" className="mt-1 pb-2" />
      <TextList
        items={lines}
        limit={POST_GAME_LIMIT}
        listLabel={t("postGame.title")}
        label={(n) => t("postGame.line", { n })}
        removeLabel={(n) => t("postGame.remove", { n })}
        newLabel={t("postGame.new")}
        placeholder={t("postGame.newPlaceholder")}
        empty={
          <EmptyState compact icon={Flag} title={t("postGame.empty")}>
            {t("postGame.emptyHint")}
          </EmptyState>
        }
        onChange={(change) =>
          save((rule) => ({
            ...rule,
            postGame: { ...rule.postGame, lines: change(rule.postGame.lines) },
          }))
        }
      />
      <PostGameHotkeyRow />
      <Row
        setting="comeback.postGame.interval"
        label={t("postGame.interval")}
        help={t("postGame.intervalHint")}
      >
        <IntervalField
          ms={rule.intervalMs}
          label={t("postGame.interval")}
          onCommit={(intervalMs) =>
            save((rule) => ({ ...rule, postGame: { ...rule.postGame, intervalMs } }))
          }
        />
      </Row>
    </Panel>
  );
}

/** 随机语句 (反击语句 up to 0.0.24): the user's own lines, which the two shortcuts below send at
 *  random; winer ships none. */
function LinesPanel() {
  const t = useT();
  const save = useSave();
  const lines = useSettings().comeback.lines;
  return (
    <Panel
      eyebrow={t("comeback.lines")}
      className="col-span-12"
      data-setting="comeback.lines"
      right={<Count n={lines.length} max={LINE_LIMIT} />}
    >
      <p className="pb-2 text-[12px] leading-4 text-fg-muted">{t("comeback.linesHint")}</p>
      <TextList
        items={lines}
        limit={LINE_LIMIT}
        listLabel={t("comeback.lines")}
        label={(n) => t("comeback.line", { n })}
        removeLabel={(n) => t("comeback.removeLine", { n })}
        newLabel={t("comeback.newLine")}
        placeholder={t("comeback.newLinePlaceholder")}
        empty={
          <EmptyState compact icon={MessageSquareQuote} title={t("comeback.linesEmpty")}>
            {t("comeback.linesEmptyHint")}
          </EmptyState>
        }
        onChange={(change) => save((rule) => ({ ...rule, lines: change(rule.lines) }))}
      />
    </Panel>
  );
}

/** 随机语句的快捷键: the team's shortcut and the all chat's, each with what the system made of it;
 *  and, while one of them is set, a warning that there is nothing for them to send (as
 *  `active.block.noLines` judges it, read from the settings: a shortcut the system refused says
 *  so on its row, and there is still nothing to send). */
function ShortcutsPanel() {
  const t = useT();
  const { hotkey, allHotkey, lines, library } = useSettings().comeback;
  const nothing = (hotkey !== null || allHotkey !== null) && lines.length === 0 && !library.enabled;
  return (
    <Panel eyebrow={t("comeback.shortcuts")} className="col-span-12">
      {nothing && (
        // The feature's own setup is unfinished: said quietly, as `AttentionLine` says it.
        <p className="pb-2 text-[12px] leading-4 text-fg-subtle" data-quiet>
          {t("comeback.noLinesYet")}
        </p>
      )}
      <ComebackHotkeyRow all={false} />
      <ComebackHotkeyRow all />
    </Panel>
  );
}

/** 游戏内发送: typing into the game, off until switched on, said to be third-party input; what it
 *  keeps from working while off (赛后喊话's shortcut, typed in the game alone); and the rights a
 *  game started from WeGame needs. */
function GamePanel() {
  const t = useT();
  const save = useSave();
  const inGame = useSettings().comeback.inGame;
  return (
    <Panel eyebrow={t("comeback.gameSection")} className="col-span-12">
      <Row
        spot="comeback.inGame"
        setting="comeback.inGame"
        label={t("comeback.inGame")}
        more={<MoreHint label={t("comeback.inGame")} text={t("comeback.inGameMore")} />}
        help={
          <>
            {t("comeback.inGameHint")}
            <span className="mt-1 flex items-start gap-1.5 text-warning">
              <TriangleAlert size={13} strokeWidth={2} aria-hidden className="mt-0.5 shrink-0" />
              {t("comeback.inGameRisk")}
            </span>
            <RelatedLine
              lead="related.calloutInGame"
              target="automation.callout.inGame"
              className="mt-1"
            />
            <AttentionLine id="comeback.inGame" />
          </>
        }
      >
        <Toggle
          checked={inGame}
          onChange={(next) => save((rule) => ({ ...rule, inGame: next }))}
          label={t("comeback.inGame")}
        />
      </Row>
      <GameRightsNote on={inGame} />
    </Panel>
  );
}

/** The interval in seconds: saved when the field is left or Enter is pressed, to a tenth and within
 *  0.1 to 3 seconds (`intervalMs`); anything that is no number puts the saved one back. */
function IntervalField({
  ms,
  label,
  onCommit,
}: {
  ms: number;
  label: string;
  onCommit: (ms: number) => void;
}) {
  const t = useT();
  const [draft, setDraft] = useState(secondsText(ms));
  const editing = useRef(false);
  // A saved value comes back as the core keeps it: shown unless the user is typing.
  useEffect(() => {
    if (!editing.current) setDraft(secondsText(ms));
  }, [ms]);
  const commit = () => {
    editing.current = false;
    const next = intervalMs(draft);
    setDraft(secondsText(next ?? ms));
    if (next !== null && next !== ms) onCommit(next);
  };
  return (
    <span className="inline-flex items-center gap-1.5">
      <Input
        type="number"
        inputMode="decimal"
        min={SPACING_MIN_MS / 1000}
        max={SPACING_MAX_MS / 1000}
        step={0.1}
        aria-label={label}
        value={draft}
        onFocus={() => {
          editing.current = true;
        }}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
        }}
        className="w-20"
      />
      <span className="text-[12.5px] text-fg-muted">{t("comeback.customSpacingSeconds")}</span>
    </span>
  );
}

/** 自定义发送间隔, experimental and off by default: the user's own spacing between two lines, 0.1 to
 *  3 seconds instead of three. What it does (one press still sends one line, and a press within the
 *  interval sends nothing), the 0.6 seconds a game keeps anyway, and what it risks; the switch, and
 *  the interval while it is on. */
function SpacingPanel() {
  const t = useT();
  const save = useSave();
  const spacing = useSettings().comeback.spacing;
  const title = useId();
  const change = (patch: Partial<ComebackSettings["spacing"]>) =>
    save((rule) => ({ ...rule, spacing: { ...rule.spacing, ...patch } }));
  return (
    <Panel
      role="region"
      aria-labelledby={title}
      eyebrow={<span id={title}>{t("comeback.customSpacing")}</span>}
      right={<Badge tone="warning">{t("loadout.experimental")}</Badge>}
      className="col-span-12"
    >
      <div className="flex max-w-[760px] flex-col gap-1.5 pb-2 text-[12px] leading-5 text-fg-muted">
        <p>{t("comeback.customSpacingAbout")}</p>
        <p>{t("comeback.customSpacingGame")}</p>
        <p className="flex items-start gap-1.5 text-warning">
          <TriangleAlert size={13} strokeWidth={2} aria-hidden className="mt-1 shrink-0" />
          {t("comeback.customSpacingRisk")}
        </p>
      </div>
      <Row
        setting="comeback.spacing"
        label={t("comeback.customSpacingOn")}
        help={t("comeback.customSpacingOnHint")}
      >
        <Toggle
          checked={spacing.on}
          onChange={(on) => change({ on })}
          label={t("comeback.customSpacingOn")}
        />
      </Row>
      {spacing.on && (
        <Row
          setting="comeback.spacing.interval"
          label={t("comeback.customSpacingInterval")}
          help={t("comeback.customSpacingIntervalHint")}
        >
          <IntervalField
            ms={spacing.intervalMs}
            label={t("comeback.customSpacingInterval")}
            onCommit={(intervalMs) => change({ intervalMs })}
          />
        </Row>
      )}
    </Panel>
  );
}

/** 在线语录: what the library is and what sending it risks; a download only after the confirmation
 *  says so again; then its counts, its editor, its removal (confirmed first once the user has
 *  edited it), and the switch that puts it to use, which every download and removal turns off (the
 *  core saves it, and the settings follow). */
function LibraryPanel() {
  const t = useT();
  const store = useStore();
  const save = useSave();
  const settings = useSettings();
  const rule = settings.comeback.library;
  const query = useAsync(() => store.backend.call("comeback_library"), []);
  /** What a download or a removal answered, newer than the status read on opening the page. */
  const [answer, setAnswer] = useState<ComebackLibrary | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [editing, setEditing] = useState(false);
  const [confirmingRemoval, setConfirmingRemoval] = useState(false);
  const [busy, setBusy] = useState<"download" | "remove" | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const status = answer ?? query.data;
  const downloaded = status?.downloaded === true;
  const day = new Intl.DateTimeFormat(settings.general.language, { dateStyle: "medium" });

  const download = async () => {
    setConfirming(false);
    setBusy("download");
    setFailure(null);
    try {
      setAnswer(await store.backend.call("download_comeback_library"));
      toast(t("comeback.libraryDownloaded"), "ok");
    } catch (error) {
      // Every mirror failed, or the bytes were not the pinned file's: nothing changed.
      setFailure(errorMessage(error));
    } finally {
      setBusy(null);
    }
  };
  const remove = async () => {
    setConfirmingRemoval(false);
    setBusy("remove");
    setFailure(null);
    try {
      setAnswer(await store.backend.call("remove_comeback_library"));
      toast(t("comeback.libraryRemoved"), "ok");
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setBusy(null);
    }
  };
  const risk = (
    <p className="flex items-start gap-1.5 text-warning">
      <TriangleAlert size={13} strokeWidth={2} aria-hidden className="mt-1 shrink-0" />
      {t("comeback.libraryRisk")}
    </p>
  );

  return (
    <Panel eyebrow={t("comeback.library")} className="col-span-12">
      <div className="flex max-w-[760px] flex-col gap-1.5 pb-2 text-[12px] leading-5 text-fg-muted">
        <p>{t("comeback.libraryAbout")}</p>
        {risk}
      </div>
      {status === undefined && query.error !== undefined ? (
        <ErrorNote
          title={t("comeback.libraryLoadFailed")}
          detail={errorMessage(query.error)}
          retryLabel={t("common.retry")}
          onRetry={query.reload}
        />
      ) : (
        <Row
          setting="action.libraryDownload"
          label={t("comeback.libraryState")}
          help={
            status === undefined ? (
              <Skeleton className="mt-1 h-3.5 w-48" />
            ) : downloaded ? (
              <>
                {t("comeback.libraryCounts", {
                  mild: status.mild,
                  strong: status.strong,
                  date: status.fetchedAt === null ? "—" : day.format(status.fetchedAt),
                })}
                {status.edited && <> · {t("comeback.libraryEdited")}</>}
              </>
            ) : (
              t("comeback.libraryNone")
            )
          }
        >
          {downloaded ? (
            <div className="flex items-center gap-1.5">
              <Button
                size="sm"
                icon={PencilLine}
                disabled={busy !== null}
                onClick={() => setEditing(true)}
              >
                {t("comeback.libraryEdit")}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                icon={Trash2}
                loading={busy === "remove"}
                disabled={busy !== null}
                onClick={() => (status.edited ? setConfirmingRemoval(true) : void remove())}
              >
                {t("comeback.libraryRemove")}
              </Button>
            </div>
          ) : (
            <Button
              size="sm"
              icon={Download}
              loading={busy === "download"}
              disabled={status === undefined || busy !== null}
              onClick={() => setConfirming(true)}
            >
              {t("comeback.libraryDownload")}
            </Button>
          )}
        </Row>
      )}
      {failure !== null && (
        <p role="alert" className="py-2 text-[12px] leading-4 break-words text-danger">
          {t("comeback.libraryFailed", { message: failure })}
        </p>
      )}
      <Row
        setting="comeback.library.use"
        label={t("comeback.libraryUse")}
        help={t(downloaded ? "comeback.libraryUseHint" : "comeback.libraryUseNeedsDownload")}
      >
        <Toggle
          checked={downloaded && rule.enabled}
          disabled={!downloaded}
          onChange={(enabled) =>
            save((value) => ({ ...value, library: { ...value.library, enabled } }))
          }
          label={t("comeback.libraryUse")}
        />
      </Row>
      {downloaded && (
        <Row setting="comeback.library.level" label={t("comeback.libraryLevel")}>
          <Segmented<LibraryLevel>
            size="sm"
            label={t("comeback.libraryLevel")}
            value={rule.level}
            options={LEVELS.map((level) => ({ value: level, label: t(`comeback.level.${level}`) }))}
            onChange={(level) =>
              save((value) => ({ ...value, library: { ...value.library, level } }))
            }
          />
        </Row>
      )}
      <LibraryEditor open={editing} onClose={() => setEditing(false)} onSaved={setAnswer} />
      <Dialog
        open={confirmingRemoval}
        onClose={() => setConfirmingRemoval(false)}
        title={t("comeback.libraryRemoveTitle")}
        closeLabel={t("common.close")}
        footer={
          <>
            <Button variant="ghost" data-autofocus onClick={() => setConfirmingRemoval(false)}>
              {t("common.cancel")}
            </Button>
            <Button variant="danger" icon={Trash2} onClick={() => void remove()}>
              {t("comeback.libraryRemove")}
            </Button>
          </>
        }
      >
        <p className="px-5 py-4 text-[12.5px] leading-5 text-fg-muted">
          {t("comeback.libraryRemoveEdited")}
        </p>
      </Dialog>
      <Dialog
        open={confirming}
        onClose={() => setConfirming(false)}
        title={t("comeback.libraryConfirmTitle")}
        closeLabel={t("common.close")}
        footer={
          <>
            <Button variant="ghost" data-autofocus onClick={() => setConfirming(false)}>
              {t("common.cancel")}
            </Button>
            <Button variant="primary" icon={Download} onClick={() => void download()}>
              {t("comeback.libraryConfirm")}
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-3 px-5 py-4 text-[12.5px] leading-5 text-fg-muted">
          <p>{t("comeback.libraryAbout")}</p>
          {risk}
          <p>{t("comeback.libraryOptIn")}</p>
        </div>
      </Dialog>
    </Panel>
  );
}

const TABS: readonly ComebackTab[] = ["quick", "phrases"];

/** 快捷喊话: the user's own quick messages and lines, and on its second tab champ select's phrases
 *  (`tab`, from a link there; each jump to a setting, counted by `jump`, opens its tab again). */
export function ComebackPage({ tab, jump }: { tab?: ComebackTab; jump?: number }) {
  const t = useT();
  const [shown, setShown] = useState<ComebackTab>(tab ?? "quick");
  useEffect(() => {
    if (tab) setShown(tab);
  }, [tab, jump]);
  return (
    <PageBody className="grid grid-cols-12 gap-3">
      <div className="col-span-12">
        <Segmented<ComebackTab>
          label={t("comeback.tabs")}
          value={shown}
          options={TABS.map((value) => ({
            value,
            label: t(value === "quick" ? "comeback.title" : "phrase.title"),
          }))}
          onChange={setShown}
        />
      </div>
      {shown === "quick" ? (
        <>
          <QuickMessagesPanel />
          <PostGamePanel />
          <LinesPanel />
          <ShortcutsPanel />
          <GamePanel />
          <SpacingPanel />
          <LibraryPanel />
        </>
      ) : (
        <PhrasesTab />
      )}
    </PageBody>
  );
}
