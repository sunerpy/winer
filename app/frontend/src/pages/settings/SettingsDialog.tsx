import type {
  Accent,
  Appearance,
  Language,
  Settings,
  ShareDefaults,
  ShareGameCard,
  Theme,
  TierSet,
} from "@winer/shared";
import {
  ArrowUpRight,
  BookOpen,
  Bookmark,
  Check,
  Copy,
  ExternalLink,
  FlaskConical,
  FolderOpen,
  LogIn,
  LogOut,
  Info,
  Medal,
  Palette,
  RefreshCw,
  Search,
  ShieldAlert,
  SlidersHorizontal,
  Sparkles,
  TriangleAlert,
  Users,
} from "lucide-react";
import type { WegameStatus } from "@winer/shared";
import { type KeyboardEvent, type ReactNode, useId, useRef, useState } from "react";

import { modeOf, resolveTheme, systemPrefersDark } from "../../lib/appearance";
import { errorMessage } from "../../lib/backend";
import { cx } from "../../lib/cx";
import { type MessageKey, type Translate, useLanguage, useT } from "../../lib/i18n";
import { useLive, useOnboarding, useSettings, useStore, useUpdateStatus } from "../../lib/store";
import { countsByPage } from "../../lib/settingsIndex";
import { SCHEMES, TIER_NAMES } from "../../lib/tiers";
import { useAsync } from "../../lib/useAsync";
import { NAV_GROUPS, type Page, type SettingsSection } from "../../shell/navigation";
import { openRepo } from "../../shell/StarPrompt";
import {
  Badge,
  Button,
  CommitInput,
  Dialog,
  GitHubMark,
  Kbd,
  Lamp,
  type LampTone,
  Row,
  Segmented,
  Toggle,
  onRadioKeys,
  toast,
} from "../../ui";
import { DetailsHotkeyRows, HotkeyRow } from "./HotkeyRow";
import { BuildSettingsRows } from "./BuildSettings";
import { DiagnosticsRow } from "./DiagnosticsRow";
import { SetupsSection } from "./SetupsSection";
import { StorageRows } from "./StorageRows";
import { TelemetryRows } from "./TelemetryRows";
import { updateLine } from "./UpdateDialog";
import { useRelaunch } from "../common";

const SECTIONS: { id: SettingsSection; label: MessageKey; icon: typeof Palette }[] = [
  { id: "appearance", label: "settings.appearance", icon: Palette },
  { id: "general", label: "settings.general", icon: SlidersHorizontal },
  { id: "setups", label: "settings.setups", icon: Bookmark },
  { id: "rating", label: "settings.rating", icon: Medal },
  { id: "experimental", label: "settings.experimental", icon: FlaskConical },
  { id: "about", label: "settings.about", icon: Info },
];

const THEMES: Theme[] = ["system", "light", "dark", "graphite", "hextech"];
const ACCENTS: Accent[] = ["default", "gold", "blue", "teal", "green", "orange", "pink", "purple"];
const FONT_SIZES = ["12", "13", "14", "15", "16"] as const;

function useSave() {
  const store = useStore();
  return (change: (settings: Settings) => Settings) =>
    void store
      .updateSettings(change)
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
}

/** A miniature of the window in one theme: rail, title bar and a card. */
function ThemeTile({
  theme,
  selected,
  onSelect,
  label,
}: {
  theme: Theme;
  selected: boolean;
  onSelect: () => void;
  label: string;
}) {
  const resolved = resolveTheme(theme, systemPrefersDark());
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      data-value={theme}
      tabIndex={selected ? 0 : -1}
      onClick={onSelect}
      className="group flex flex-col items-center gap-1.5"
    >
      <span
        data-theme={resolved}
        data-mode={modeOf(resolved)}
        data-accent="default"
        className={cx(
          "relative block h-[68px] w-[104px] overflow-hidden rounded-10 bg-canvas transition-shadow duration-150",
          selected
            ? "shadow-[0_0_0_2px_var(--accent-text)]"
            : "hairline group-hover:border-border-strong",
        )}
      >
        <span className="absolute inset-y-0 left-0 w-6 border-r border-border bg-nav" />
        <span className="absolute top-0 right-0 left-6 h-3 border-b border-border bg-surface" />
        <span className="absolute top-5 right-2 left-8 h-5 rounded-4 bg-surface hairline" />
        <span className="absolute top-[30px] left-10 h-1.5 w-8 rounded-pill bg-accent" />
        <span className="absolute right-2 bottom-2 left-8 h-3 rounded-4 bg-inset" />
        {theme === "system" && (
          <span className="absolute inset-y-0 right-0 w-1/2 bg-[linear-gradient(90deg,transparent,rgb(0_0_0/0.35))]" />
        )}
      </span>
      <span className={cx("text-[12px]", selected ? "font-medium text-fg" : "text-fg-muted")}>
        {label}
      </span>
    </button>
  );
}

function AppearanceSection() {
  const t = useT();
  const save = useSave();
  const appearance = useSettings().appearance;
  const set = (change: Partial<Appearance>) =>
    save((settings) => ({ ...settings, appearance: { ...settings.appearance, ...change } }));
  const resolved = resolveTheme(appearance.theme, systemPrefersDark());
  const themeLabel = useId();
  return (
    <div>
      <div data-setting="appearance.theme" className="border-b border-border pt-3 pb-4">
        <p id={themeLabel} className="mb-3 text-[14px] font-medium text-fg">
          {t("settings.theme")}
        </p>
        <div
          role="radiogroup"
          aria-labelledby={themeLabel}
          onKeyDown={(event) =>
            onRadioKeys(event, THEMES, appearance.theme, (theme) => set({ theme }))
          }
          className="flex flex-wrap gap-3"
        >
          {THEMES.map((theme) => (
            <ThemeTile
              key={theme}
              theme={theme}
              label={t(`settings.theme.${theme}`)}
              selected={appearance.theme === theme}
              onSelect={() => set({ theme })}
            />
          ))}
        </div>
      </div>
      <Row setting="appearance.accent" label={t("settings.accent")}>
        <div
          role="radiogroup"
          aria-label={t("settings.accent")}
          onKeyDown={(event) =>
            onRadioKeys(event, ACCENTS, appearance.accent, (accent) => set({ accent }))
          }
          className="flex items-center gap-1.5"
        >
          {ACCENTS.map((accent) => {
            const selected = appearance.accent === accent;
            return (
              <button
                key={accent}
                type="button"
                role="radio"
                aria-checked={selected}
                aria-label={t(`settings.accent.${accent}`)}
                title={t(`settings.accent.${accent}`)}
                data-value={accent}
                tabIndex={selected ? 0 : -1}
                data-accent={accent}
                data-theme={resolved}
                onClick={() => set({ accent })}
                className={cx(
                  "grid size-6 place-items-center rounded-full transition-transform duration-150 hover:scale-110",
                  // "Follow the theme" is always some theme's colour; a ring keeps it from reading as
                  // a second gold or blue.
                  accent === "default" ? "border-2 border-accent" : "bg-accent",
                  selected && "shadow-[0_0_0_2px_var(--raised),0_0_0_4px_var(--accent)]",
                )}
              >
                {selected ? (
                  <Check
                    size={12}
                    strokeWidth={3}
                    className={accent === "default" ? "text-accent-text" : "text-accent-fg"}
                  />
                ) : (
                  accent === "default" && (
                    <span aria-hidden className="size-2 rounded-full bg-accent" />
                  )
                )}
              </button>
            );
          })}
        </div>
      </Row>
      <Row setting="appearance.density" label={t("settings.density")}>
        <Segmented
          size="sm"
          label={t("settings.density")}
          value={appearance.density}
          onChange={(density) => set({ density })}
          options={[
            { value: "comfortable", label: t("settings.density.comfortable") },
            { value: "compact", label: t("settings.density.compact") },
          ]}
        />
      </Row>
      <Row setting="appearance.fontSize" label={t("settings.fontSize")}>
        <Segmented
          size="sm"
          label={t("settings.fontSize")}
          value={String(appearance.fontSize) as (typeof FONT_SIZES)[number]}
          onChange={(size) => set({ fontSize: Number(size) })}
          options={FONT_SIZES.map((size) => ({ value: size, label: size }))}
        />
      </Row>
      <Row
        setting="appearance.reduceMotion"
        label={t("settings.reduceMotion")}
        help={t("settings.reduceMotionHint")}
      >
        <Toggle
          checked={appearance.reduceMotion}
          onChange={(reduceMotion) => set({ reduceMotion })}
          label={t("settings.reduceMotion")}
        />
      </Row>
    </div>
  );
}

/** Each language named in itself, so it can be found from a language one cannot read. */
const LANGUAGES: { value: Language; label: string }[] = [
  { value: "zh-CN", label: "简体中文" },
  { value: "en", label: "English" },
];

function GeneralSection() {
  const t = useT();
  const save = useSave();
  const store = useStore();
  const general = useSettings().general;
  const autostart = useAsync(() => store.backend.call("get_autostart"), []);

  const setAutostart = async (enabled: boolean) => {
    try {
      await store.backend.call("set_autostart", { enabled });
      autostart.reload();
    } catch (error) {
      toast(errorMessage(error), "danger");
    }
  };

  return (
    <div>
      <Row setting="general.language" label={t("settings.language")}>
        <div
          role="group"
          aria-label="Language / 语言"
          className="inline-flex rounded-6 bg-inset p-0.5 hairline"
        >
          {LANGUAGES.map((language) => (
            <button
              key={language.value}
              type="button"
              lang={language.value}
              aria-pressed={general.language === language.value}
              onClick={() =>
                save((settings) => ({
                  ...settings,
                  general: { ...settings.general, language: language.value },
                }))
              }
              className={cx(
                "h-7 rounded-[5px] px-3 text-[12.5px] transition-colors duration-150",
                general.language === language.value
                  ? "bg-surface font-medium text-fg shadow-[0_0_0_1px_var(--border)]"
                  : "text-fg-muted hover:text-fg",
              )}
            >
              {language.label}
            </button>
          ))}
        </div>
      </Row>
      <Row
        setting="general.closeToTray"
        label={t("settings.closeToTray")}
        help={t("settings.closeToTrayHint")}
      >
        <Toggle
          checked={general.closeToTray}
          onChange={(closeToTray) =>
            save((settings) => ({ ...settings, general: { ...settings.general, closeToTray } }))
          }
          label={t("settings.closeToTray")}
        />
      </Row>
      <HotkeyRow />
      <DetailsHotkeyRows />
      <BuildSettingsRows />
      <Row
        setting="general.autostart"
        label={t("settings.autostart")}
        help={t("settings.autostartHint")}
      >
        <Toggle
          checked={autostart.data ?? false}
          disabled={autostart.data === undefined}
          onChange={(enabled) => void setAutostart(enabled)}
          label={t("settings.autostart")}
        />
      </Row>
      <ShareDefaultsRows />
    </div>
  );
}

/** 通用 › 分享图: where the share dialog starts each time it opens; a switch there changes that
 *  share only. */
function ShareDefaultsRows() {
  const t = useT();
  const save = useSave();
  const share = useSettings().history.share;
  const set = (change: Partial<ShareDefaults>) =>
    save((settings) => ({
      ...settings,
      history: { ...settings.history, share: { ...settings.history.share, ...change } },
    }));
  return (
    <>
      <h3 className="eyebrow pt-5 pb-1">{t("settings.share")}</h3>
      <Row
        setting="general.share.ownName"
        label={t("settings.share.ownName")}
        help={t("settings.share.ownNameHint")}
      >
        <Toggle
          checked={share.ownName}
          onChange={(ownName) => set({ ownName })}
          label={t("settings.share.ownName")}
        />
      </Row>
      <Row
        setting="general.share.otherNames"
        label={t("settings.share.otherNames")}
        help={t("settings.share.otherNamesHint")}
      >
        <Toggle
          checked={share.otherNames}
          onChange={(otherNames) => set({ otherNames })}
          label={t("settings.share.otherNames")}
        />
      </Row>
      <Row
        setting="general.share.card"
        label={t("settings.share.card")}
        help={t("settings.share.cardHint")}
      >
        <Segmented<ShareGameCard>
          size="sm"
          label={t("settings.share.card")}
          value={share.card}
          onChange={(card) => set({ card })}
          options={[
            { value: "personal", label: t("share.card.personal") },
            { value: "full", label: t("share.card.full") },
          ]}
        />
      </Row>
    </>
  );
}

/** The user's own tier names, up to the core's `CalloutRule::MAX_TIERS`. */
const MAX_TIERS = 5;

function RatingSection() {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const save = useSave();
  const language = settings.general.language;
  const rule = settings.automation.callout;
  const label = useId();
  const setRule = (
    change: (rule: Settings["automation"]["callout"]) => Settings["automation"]["callout"],
  ) =>
    save((value) => ({
      ...value,
      automation: { ...value.automation, callout: change(value.automation.callout) },
    }));
  const choose = (tiers: TierSet) => setRule((value) => ({ ...value, tiers }));

  return (
    <>
      <div data-setting="rating.scheme" className="rounded-10">
        <p id={label} className="mb-3 text-[14px] font-medium text-fg">
          {t("rating.scheme")}
        </p>
        <div className="@container">
          <div
            role="radiogroup"
            aria-labelledby={label}
            onKeyDown={(event) => onRadioKeys(event, SCHEMES, rule.tiers, choose)}
            className="grid grid-cols-1 gap-2 @[520px]:grid-cols-2"
          >
            {SCHEMES.map((scheme) => {
              const selected = rule.tiers === scheme;
              return (
                <button
                  key={scheme}
                  type="button"
                  role="radio"
                  data-value={scheme}
                  aria-checked={selected}
                  tabIndex={selected ? 0 : -1}
                  onClick={() => choose(scheme)}
                  className={cx(
                    "flex min-w-0 flex-col gap-1 rounded-8 px-3 py-2.5 text-left transition-colors duration-150 hairline",
                    selected ? "bg-accent-soft shadow-[0_0_0_1.5px_var(--accent)]" : "hover-wash",
                  )}
                >
                  <span className="flex items-center gap-2 text-[13px] font-medium text-fg">
                    {t(`rating.scheme.${scheme}`)}
                    {selected && (
                      <Check size={13} strokeWidth={2.4} className="text-accent-text" aria-hidden />
                    )}
                  </span>
                  <span className="text-[11.5px] leading-5 text-fg-subtle">
                    {t(`rating.scheme.${scheme}Hint`)}
                  </span>
                  {scheme !== "custom" && (
                    <span className="text-[11px] leading-4 text-fg-muted">
                      {TIER_NAMES[scheme][language].join(" → ")}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </div>
      </div>

      {rule.tiers === "custom" && (
        <div
          data-setting="rating.customTiers"
          className="flex flex-col gap-2 border-b border-border py-3"
        >
          <span className="text-[14px] font-medium text-fg">{t("rating.customTiers")}</span>
          <span className="grid grid-cols-5 gap-1.5">
            {Array.from({ length: MAX_TIERS }, (_, index) => (
              <CommitInput
                key={index}
                aria-label={t("rating.tierSlot", { n: index + 1 })}
                value={rule.customTiers[index] ?? ""}
                maxLength={16}
                placeholder={TIER_NAMES.riftFive[language][index]}
                onCommit={(name) =>
                  setRule((value) => {
                    const names = Array.from(
                      { length: MAX_TIERS },
                      (_, at) => value.customTiers[at] ?? "",
                    );
                    names[index] = name;
                    // Trailing blanks are dropped, inner ones kept so every box stays where it was.
                    while (names.length > 0 && !names.at(-1)?.trim()) names.pop();
                    return { ...value, customTiers: names };
                  })
                }
                className="min-w-0"
              />
            ))}
          </span>
          <span className="text-[12px] leading-4 text-fg-muted">{t("rating.customTiersHint")}</span>
        </div>
      )}

      <Row setting="rating.titles" label={t("rating.titles")} help={t("rating.titlesHint")}>
        <Toggle
          checked={settings.general.titles}
          onChange={(titles) =>
            save((value) => ({ ...value, general: { ...value.general, titles } }))
          }
          label={t("rating.titles")}
        />
      </Row>

      <section
        aria-labelledby={`${label}-basis`}
        className="mt-4 rounded-8 bg-inset px-3.5 py-3 hairline"
      >
        <div className="mb-2 flex items-center justify-between gap-3">
          <h3 id={`${label}-basis`} className="text-[13px] font-medium text-fg">
            {t("rating.basis")}
          </h3>
          <Button
            size="sm"
            variant="ghost"
            icon={BookOpen}
            onClick={() =>
              void store.backend
                .call("open_docs", { page: "rating" })
                .catch((error: unknown) => toast(errorMessage(error), "danger"))
            }
          >
            {t("rating.docs")}
          </Button>
        </div>
        <ul className="flex flex-col gap-1.5 text-[12px] leading-5 text-fg-muted">
          <li>{t("rating.basis.form")}</li>
          <li>{t("rating.basis.tiers")}</li>
          <li>{t("rating.basis.game")}</li>
          <li>{t("rating.basis.titles")}</li>
        </ul>
      </section>
    </>
  );
}

/** The WeGame login as the core says it is: its words, its lamp, and what can be done from it.
 *  `null` with the feature on is the moment before the core has looked. */
function wegameStatus(
  status: WegameStatus | null,
  t: Translate,
  language: string,
): { label: string; hint: string; tone: LampTone; logIn: boolean; logOut: boolean } {
  if (!status)
    return {
      label: t("wegame.status.starting"),
      hint: t("wegame.statusHint.starting"),
      tone: "idle",
      logIn: false,
      logOut: false,
    };
  switch (status.state) {
    case "loggedOut":
      return {
        label: t("wegame.status.loggedOut"),
        hint: t("wegame.statusHint.loggedOut"),
        tone: "off",
        logIn: true,
        logOut: false,
      };
    case "loggedIn":
      return {
        label: t("wegame.status.loggedIn"),
        hint: t("wegame.statusHint.loggedIn"),
        tone: "ok",
        logIn: false,
        logOut: true,
      };
    case "expired":
      return {
        label: t("wegame.status.expired"),
        hint: t("wegame.statusHint.expired"),
        tone: "warn",
        logIn: true,
        logOut: true,
      };
    case "paused": {
      const time = new Date(status.until).toLocaleTimeString(language, {
        hour: "2-digit",
        minute: "2-digit",
      });
      return {
        label: t("wegame.status.paused", { time }),
        hint: t("wegame.statusHint.paused"),
        tone: "warn",
        logIn: false,
        logOut: true,
      };
    }
    case "incompatible":
      return {
        label: t("wegame.status.incompatible"),
        hint: t("wegame.statusHint.incompatible"),
        tone: "danger",
        logIn: false,
        logOut: true,
      };
  }
}

/** 实验功能 › WeGame 生涯数据: what it shows and what it risks (the plan's words, which the owner may
 *  change); the switch, on only once the risk is confirmed; then the login's status, 登录 WeGame (or
 *  重新登录) and 退出登录. Turning it off logs out first and says whether the login's data is gone. */
function ExperimentalSection() {
  const t = useT();
  const language = useLanguage();
  const store = useStore();
  const save = useSave();
  const on = useSettings().experimental.wegame;
  const status = useLive((snapshot) => snapshot.wegame);
  const [confirming, setConfirming] = useState(false);
  const [loggingIn, setLoggingIn] = useState(false);
  const [loggingOut, setLoggingOut] = useState(false);
  const title = useId();
  const setOn = (wegame: boolean) =>
    save((settings) => ({ ...settings, experimental: { ...settings.experimental, wegame } }));
  const run = async (busy: (on: boolean) => void, work: () => Promise<void>) => {
    busy(true);
    try {
      await work();
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      busy(false);
    }
  };
  const logOut = async () => {
    const removed = await store.backend.call("wegame_logout");
    toast(t(removed ? "wegame.loggedOutRemoved" : "wegame.loggedOutHeld"), removed ? "ok" : "info");
  };
  const turn = (next: boolean) => {
    if (next) setConfirming(true);
    else if (confirming) setConfirming(false);
    else
      void run(setLoggingOut, async () => {
        try {
          await logOut();
        } finally {
          setOn(false);
        }
      });
  };
  const shown = wegameStatus(status, t, language);
  return (
    <div>
      <section aria-labelledby={title} className="border-b border-border pt-3 pb-4">
        <h3 id={title} className="flex items-center gap-2 text-[14px] font-medium text-fg">
          {t("wegame.title")}
          <Badge tone="warning">{t("loadout.experimental")}</Badge>
        </h3>
        <div className="mt-2 flex flex-col gap-1.5 text-[12px] leading-5 text-fg-muted">
          <p>{t("wegame.about")}</p>
          <p className="flex items-start gap-1.5 text-warning">
            <TriangleAlert size={13} strokeWidth={2} aria-hidden className="mt-1 shrink-0" />
            <span>{t("wegame.risk")}</span>
          </p>
        </div>
      </section>
      <Row
        label={t("wegame.title")}
        help={t("wegame.switchHint")}
        spot="experimental.wegame"
        setting="experimental.wegame"
      >
        <Toggle
          checked={on || confirming}
          disabled={loggingOut}
          onChange={turn}
          label={t("wegame.title")}
        />
      </Row>
      {confirming && !on && (
        <div className="flex flex-col gap-2.5 border-b border-border py-3">
          <p className="text-[12.5px] leading-5 text-fg">{t("wegame.confirmText")}</p>
          <span className="flex gap-2">
            <Button
              size="sm"
              variant="primary"
              onClick={() => {
                setConfirming(false);
                setOn(true);
              }}
            >
              {t("wegame.confirm")}
            </Button>
            <Button size="sm" variant="ghost" onClick={() => setConfirming(false)}>
              {t("common.cancel")}
            </Button>
          </span>
        </div>
      )}
      {on && (
        <Row label={t("wegame.status")} help={shown.hint} group>
          <span className="flex items-center gap-2 text-[12.5px] text-fg">
            <Lamp tone={shown.tone} size={6} />
            {shown.label}
          </span>
          {shown.logIn && (
            <Button
              size="sm"
              icon={LogIn}
              loading={loggingIn}
              onClick={() =>
                void run(setLoggingIn, async () => {
                  await store.backend.call("wegame_login");
                })
              }
            >
              {status?.state === "expired" ? t("wegame.relogin") : t("wegame.login")}
            </Button>
          )}
          {shown.logOut && (
            <Button
              size="sm"
              variant="ghost"
              icon={LogOut}
              loading={loggingOut}
              onClick={() => void run(setLoggingOut, logOut)}
            >
              {t("wegame.logout")}
            </Button>
          )}
        </Row>
      )}
    </div>
  );
}

/** winer's QQ group (winer交流群); `open_community` opens its invitation, whose address the shell
 *  keeps (`COMMUNITY_URL`). */
const COMMUNITY_GROUP = "1109319256";

/** 关于 › 交流群: join the QQ group, or copy its number to search for it in QQ. */
function CommunityRow() {
  const t = useT();
  const store = useStore();
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(COMMUNITY_GROUP);
      toast(t("settings.communityCopied", { number: COMMUNITY_GROUP }), "ok");
    } catch {
      // The number stays in the row's help, to copy by hand.
      toast(t("settings.communityCopyFailed", { number: COMMUNITY_GROUP }), "danger");
    }
  };
  return (
    <Row
      setting="action.community"
      label={t("settings.community")}
      help={t("settings.communityHint", { number: COMMUNITY_GROUP })}
    >
      <Button
        size="sm"
        icon={Users}
        onClick={() =>
          void store.backend
            .call("open_community")
            .catch((error: unknown) => toast(errorMessage(error), "danger"))
        }
      >
        {t("settings.communityJoin")}
      </Button>
      <Button size="sm" variant="ghost" icon={Copy} onClick={() => void copy()}>
        {t("settings.communityCopy")}
      </Button>
    </Row>
  );
}

/** 关于 › 支持 winer: the Star's lasting place, as plain as 发布页. Pressed and opened, it thanks
 *  the user from then on and no prompt asks again. */
function SupportRow() {
  const t = useT();
  const store = useStore();
  const opened = useOnboarding()?.starOpened ?? false;
  return (
    <Row
      label={t("settings.support")}
      help={opened ? t("settings.supportThanks") : t("settings.supportHint")}
    >
      <Button size="sm" variant="ghost" onClick={() => void openRepo(store, t)}>
        <GitHubMark size={13} />
        {t("settings.supportStar")}
        <ArrowUpRight size={13} strokeWidth={2} aria-hidden />
      </Button>
    </Row>
  );
}

function AboutSection({
  onOpenUpdate,
  onOpenWhatsNew,
}: {
  onOpenUpdate: () => void;
  onOpenWhatsNew: () => void;
}) {
  const t = useT();
  const store = useStore();
  const save = useSave();
  const general = useSettings().general;
  const info = useAsync(() => store.backend.call("get_app_info"), []);
  const relaunch = useRelaunch();
  const update = useUpdateStatus();
  const busy = update.state === "checking" || update.state === "installing";
  const hasUpdate =
    update.state === "available" || update.state === "downloading" || update.state === "ready";
  const call = (command: "reveal_logs" | "open_releases") =>
    void store.backend
      .call(command)
      .catch((error: unknown) => toast(errorMessage(error), "danger"));

  return (
    <div>
      <Row setting="action.whatsNew" label={t("settings.version")}>
        <span className="mono text-[13px] text-fg">{info.data?.version ?? "—"}</span>
        <Button size="sm" variant="ghost" icon={Sparkles} onClick={onOpenWhatsNew}>
          {t("settings.whatsNew")}
        </Button>
      </Row>
      <Row setting="action.relaunch" label={t("settings.elevated")}>
        <span className="flex items-center gap-2 text-[12.5px] text-fg">
          <Lamp tone={info.data?.elevated ? "ok" : "idle"} size={6} />
          {info.data
            ? info.data.elevated
              ? t("settings.elevatedYes")
              : t("settings.elevatedNo")
            : "—"}
        </span>
        {/* Asked for here too, so the search has one place for it; the system asks first. */}
        {info.data?.elevated === false && (
          <Button size="sm" variant="ghost" icon={ShieldAlert} onClick={relaunch}>
            {t("connection.relaunch")}
          </Button>
        )}
      </Row>
      <Row
        setting="action.openLogs"
        label={t("settings.logs")}
        help={<span className="mono break-all">{info.data?.logDir}</span>}
      >
        <Button size="sm" icon={FolderOpen} onClick={() => call("reveal_logs")}>
          {t("settings.openLogs")}
        </Button>
      </Row>
      <StorageRows />
      <TelemetryRows />
      <Row setting="action.checkUpdate" label={t("settings.update")} help={updateLine(update, t)}>
        {hasUpdate ? (
          <Button size="sm" variant="accent" onClick={onOpenUpdate}>
            {update.state === "ready" ? t("update.restart") : t("update.view")}
          </Button>
        ) : (
          <Button
            size="sm"
            icon={RefreshCw}
            loading={busy}
            onClick={() =>
              void store.backend
                .call("check_update")
                .catch((error: unknown) => toast(errorMessage(error), "danger"))
            }
          >
            {t("settings.checkUpdate")}
          </Button>
        )}
        <Button size="sm" variant="ghost" icon={ExternalLink} onClick={() => call("open_releases")}>
          {t("settings.releases")}
        </Button>
      </Row>
      <Row
        setting="about.autoUpdate"
        label={t("settings.autoUpdate")}
        help={t("settings.autoUpdateHint")}
      >
        <Toggle
          checked={general.autoUpdate}
          onChange={(autoUpdate) =>
            save((settings) => ({ ...settings, general: { ...settings.general, autoUpdate } }))
          }
          label={t("settings.autoUpdate")}
        />
      </Row>
      <CommunityRow />
      <SupportRow />
      <DiagnosticsRow version={info.data?.version ?? ""} />
      <Row label={t("settings.notices")} help={t("settings.noticesHint")}>
        <details className="w-full">
          <summary className="cursor-pointer text-[12.5px] text-fg-muted hover:text-fg">
            {t("settings.noticesShow")}
          </summary>
          <pre className="mono mt-2 max-h-56 overflow-auto rounded-6 bg-inset p-3 text-[11px] hairline leading-4 whitespace-pre-wrap text-fg-muted">
            {info.data?.notices}
          </pre>
        </details>
      </Row>
      <p className="pt-4 text-[11.5px] leading-5 text-fg-subtle">{t("settings.license")}</p>
    </div>
  );
}

/** 其他页面的设置: most settings live on the pages; each with its count, a click going there. */
function ElsewhereList({ onPage }: { onPage: (page: Page) => void }) {
  const t = useT();
  const counts = countsByPage();
  const pages = NAV_GROUPS.flatMap((group) => group.items).filter(
    (item) => (counts.get(item.page) ?? 0) > 0,
  );
  return (
    <nav
      aria-label={t("search.elsewhere")}
      className="mt-auto shrink-0 border-t border-border pt-2.5"
    >
      <p className="mb-1 px-0.5 text-[11px] text-fg-subtle">{t("search.elsewhere")}</p>
      {pages.map(({ page, label, icon: Icon }) => (
        <button
          key={page}
          type="button"
          onClick={() => onPage(page)}
          className="flex h-[26px] w-full items-center gap-2 rounded-6 px-1.5 text-[12px] text-fg-muted transition-colors duration-150 hover:text-fg hover-wash"
        >
          <Icon size={13} strokeWidth={2} aria-hidden className="text-fg-subtle" />
          {t(label)}
          <span className="mono ml-auto text-[11px] text-fg-subtle">{counts.get(page)}</span>
        </button>
      ))}
    </nav>
  );
}

export function SettingsDialog({
  section,
  onSection,
  onClose,
  onOpenUpdate,
  onOpenWhatsNew = () => undefined,
  onSearch,
  onPage,
}: {
  section: SettingsSection | null;
  onSection: (section: SettingsSection) => void;
  onClose: () => void;
  onOpenUpdate: () => void;
  /** 关于 › 版本 › 新功能介绍: the shell closes the settings and opens the introduction. */
  onOpenWhatsNew?: () => void;
  /** The rail's search: the shell's Ctrl K, over this dialog. */
  onSearch?: () => void;
  /** The rail's 其他页面的设置: the shell closes the settings and opens the page. */
  onPage?: (page: Page) => void;
}) {
  const t = useT();
  const tabs = useRef<HTMLDivElement>(null);
  const current = section ?? "appearance";

  const onKeyDown = (event: KeyboardEvent) => {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const index = SECTIONS.findIndex((entry) => entry.id === current);
    const next = SECTIONS[(index + step + SECTIONS.length) % SECTIONS.length];
    if (!next) return;
    onSection(next.id);
    tabs.current?.querySelector<HTMLButtonElement>(`#settings-tab-${next.id}`)?.focus();
  };

  const panels: Record<SettingsSection, ReactNode> = {
    appearance: <AppearanceSection />,
    general: <GeneralSection />,
    setups: <SetupsSection />,
    rating: <RatingSection />,
    experimental: <ExperimentalSection />,
    about: <AboutSection onOpenUpdate={onOpenUpdate} onOpenWhatsNew={onOpenWhatsNew} />,
  };

  return (
    <Dialog
      open={section !== null}
      onClose={onClose}
      title={t("settings.title")}
      closeLabel={t("common.close")}
      size="lg"
      dismissOnScrim
    >
      <div className="grid min-h-0 flex-1 grid-cols-[180px_minmax(0,1fr)]">
        <div className="flex min-h-0 flex-col overflow-y-auto border-r border-border p-3">
          {onSearch && (
            <button
              type="button"
              onClick={onSearch}
              aria-keyshortcuts="Control+K"
              className="mb-2 flex h-8 shrink-0 items-center gap-1.5 rounded-6 bg-inset pr-1.5 pl-2.5 text-[12px] text-fg-subtle transition-colors duration-150 hairline hover:border-border-strong hover:text-fg"
            >
              <Search size={13} strokeWidth={2} aria-hidden />
              {t("search.open")}
              <span className="ml-auto inline-flex items-center gap-1" aria-hidden>
                <Kbd>Ctrl</Kbd>
                <Kbd>K</Kbd>
              </span>
            </button>
          )}
          <div
            ref={tabs}
            role="tablist"
            aria-orientation="vertical"
            aria-label={t("settings.title")}
            onKeyDown={onKeyDown}
            className="flex flex-col gap-0.5"
          >
            {SECTIONS.map(({ id, label, icon: Icon }) => (
              <button
                key={id}
                id={`settings-tab-${id}`}
                type="button"
                role="tab"
                aria-selected={id === current}
                aria-controls={`settings-panel-${id}`}
                tabIndex={id === current ? 0 : -1}
                data-autofocus={id === current || undefined}
                onClick={() => onSection(id)}
                className={cx(
                  "flex h-9 items-center gap-2.5 rounded-6 px-2.5 text-[13px] transition-colors duration-150",
                  id === current
                    ? "bg-nav-active font-medium text-fg"
                    : "text-fg-muted hover:text-fg hover-wash",
                )}
              >
                <Icon
                  size={15}
                  strokeWidth={2}
                  aria-hidden
                  className={id === current ? "text-accent-text" : "text-fg-subtle"}
                />
                {t(label)}
              </button>
            ))}
          </div>
          {onPage && <ElsewhereList onPage={onPage} />}
        </div>
        {SECTIONS.map(({ id }) => (
          <section
            key={id}
            id={`settings-panel-${id}`}
            role="tabpanel"
            aria-labelledby={`settings-tab-${id}`}
            hidden={id !== current}
            className="min-h-0 overflow-y-auto px-6 py-3"
          >
            {id === current && panels[id]}
          </section>
        ))}
      </div>
    </Dialog>
  );
}
