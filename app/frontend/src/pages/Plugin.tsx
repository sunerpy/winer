import type { PluginSettings, PluginStatus } from "@winer/shared";
import { Power, PowerOff, RefreshCw, RotateCcw, ShieldAlert, TriangleAlert } from "lucide-react";
import { useState } from "react";

import { pluginFeaturesOn, useActiveFeatures } from "../lib/activeFeatures";
import { errorMessage } from "../lib/backend";
import { useT } from "../lib/i18n";
import { useLive, useSettings, useStore } from "../lib/store";
import { useAsync } from "../lib/useAsync";
import { Badge, Button, Card, Input, Lamp, Panel, Row, Skeleton, Toggle, toast } from "../ui";
import { MoreHint, PageBody, useRelaunch } from "./common";
import { RelatedLine } from "./related";

/** Only an administrator can link the loader into the client: why, and the restart that does it. */
function ElevationNote() {
  const t = useT();
  const relaunch = useRelaunch();
  return (
    <div
      role="status"
      className="mb-2 flex flex-wrap items-center gap-x-4 gap-y-2 rounded-6 bg-warning-soft px-3 py-2.5 hairline"
    >
      <p className="min-w-0 flex-1 basis-[320px] text-[12.5px] leading-5 text-fg">
        {t("plugin.needsAdmin")}
      </p>
      <Button variant="primary" size="sm" icon={ShieldAlert} onClick={relaunch}>
        {t("connection.relaunch")}
      </Button>
    </div>
  );
}

type PluginAction = "enable" | "disable" | "reload";

/** The loader's three buttons, shared by the status panel and the features panel's 启用客户端增强:
 *  one at a time, each saying how it went. */
function usePluginActions(onChange: (status: PluginStatus) => void) {
  const t = useT();
  const store = useStore();
  const [busy, setBusy] = useState<PluginAction | null>(null);
  const run = async (action: PluginAction) => {
    setBusy(action);
    try {
      if (action === "reload") {
        await store.backend.call("restart_client_ui");
        toast(t("tools.restarted"), "ok");
      } else {
        const next = await store.backend.call(
          action === "enable" ? "enable_plugin" : "disable_plugin",
        );
        onChange(next);
        // Turned on, but the loader waits for administrator rights: the page says why.
        if (action === "enable" && next.needsElevation) toast(t("plugin.loaderNeedsAdmin"), "info");
        else toast(t(action === "enable" ? "plugin.enabled" : "plugin.disabled"), "ok");
      }
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setBusy(null);
    }
  };
  return { busy, run };
}

function StatusPanel({
  status,
  loading,
  busy,
  run,
  onRefresh,
}: {
  status: PluginStatus | undefined;
  loading: boolean;
  busy: PluginAction | null;
  run: (action: PluginAction) => Promise<void>;
  onRefresh: () => void;
}) {
  const t = useT();
  const { auto, penguIfeo } = useSettings().plugin;
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");

  if (!status) {
    return (
      <Card className="col-span-12 flex flex-col gap-3">
        {loading ? (
          <Skeleton className="h-5 w-64" />
        ) : (
          <p className="text-[13px] text-fg-muted">{t("common.noData")}</p>
        )}
      </Card>
    );
  }

  // What the loader row says, worst first: another program launching the client, a stated
  // problem, then off, then not there yet. A refusal for want of administrator rights is explained
  // in a note above the rows rather than in the system's words, which call winer "the client"; any
  // other failure keeps them, with context.
  const foreign = status.foreignActivation;
  const needsAdmin =
    !foreign && auto && !status.active && !status.occupied && status.needsElevation;
  const [tone, state, note] = foreign
    ? ([
        "warn",
        t("plugin.loaderForeign", { program: foreign }),
        !penguIfeo
          ? t("plugin.loaderForeignOff")
          : status.active && status.managed
            ? t("plugin.loaderForeignBoth")
            : t("plugin.loaderForeignHint"),
      ] as const)
    : status.active
      ? ([
          "ok",
          status.managed
            ? t("plugin.loaderManaged", { version: status.bundledLoader })
            : t("plugin.loaderOwn"),
          null,
        ] as const)
      : !auto
        ? (["off", t("plugin.loaderOff"), null] as const)
        : status.occupied
          ? (["warn", t("plugin.loaderOccupied"), null] as const)
          : status.needsElevation
            ? (["warn", t("plugin.loaderNeedsAdmin"), null] as const)
            : status.setupError
              ? ([
                  "danger",
                  t("plugin.loaderFailed", { error: status.setupError }),
                  t("plugin.loaderFailedHint"),
                ] as const)
              : (["idle", t("plugin.loaderWaiting"), null] as const);
  return (
    <Panel
      eyebrow={t("plugin.setup")}
      className="col-span-12"
      right={
        <Button size="sm" variant="ghost" icon={RefreshCw} onClick={onRefresh}>
          {t("plugin.refresh")}
        </Button>
      }
    >
      <p className="mb-2 max-w-[720px] text-[12.5px] leading-5 text-fg-muted">
        {t("plugin.about")}
      </p>
      {needsAdmin && <ElevationNote />}
      <Row label={t("plugin.loader")} help={status.loaderDir ?? t("plugin.loaderWhere")}>
        <span className="flex flex-col items-end gap-0.5 text-right">
          <span className="flex items-center gap-2 text-[12.5px]">
            <Lamp tone={tone} />
            {state}
          </span>
          {note && <span className="text-[11.5px] leading-4 text-fg-subtle">{note}</span>}
        </span>
      </Row>
      <Row
        label={t("plugin.installed")}
        help={t("plugin.bundled", { version: status.bundledVersion })}
      >
        {status.installedVersion ? (
          <Badge tone={status.current ? "ok" : "warning"}>{status.installedVersion}</Badge>
        ) : (
          <Badge>{t("plugin.notInstalled")}</Badge>
        )}
        <span className="flex items-center gap-1.5 text-[12px] text-fg-muted">
          <Lamp tone={status.connected > 0 ? "ok" : "off"} size={6} />
          {status.connected > 0
            ? t("plugin.connected", { n: status.connected })
            : t("plugin.disconnected")}
        </span>
      </Row>
      <div data-setting="plugin.auto" className="flex flex-wrap items-center gap-2 pt-3">
        {auto ? (
          <>
            <Button
              icon={RotateCcw}
              disabled={!connected}
              loading={busy === "reload"}
              onClick={() => void run("reload")}
            >
              {t("plugin.reload")}
            </Button>
            <Button
              variant="ghost"
              icon={PowerOff}
              loading={busy === "disable"}
              onClick={() => void run("disable")}
            >
              {t("plugin.disable")}
            </Button>
          </>
        ) : (
          <Button
            variant="accent"
            icon={Power}
            loading={busy === "enable"}
            onClick={() => void run("enable")}
          >
            {t("plugin.enable")}
          </Button>
        )}
        <span className="text-[11.5px] text-fg-subtle">{t("plugin.reloadHint")}</span>
      </div>
    </Panel>
  );
}

/** 客户端内功能: what winer draws in the client. While 客户端增强 is off, the panel says how many of
 *  its rows switched on do nothing (from the one judgement; the bench's click, set on 自动化 ›
 *  备选席, says so there), with the button that turns it on. */
function FeaturesPanel({
  busy,
  run,
}: {
  busy: PluginAction | null;
  run: (action: PluginAction) => Promise<void>;
}) {
  const t = useT();
  const store = useStore();
  const plugin = useSettings().plugin;
  const features = useActiveFeatures();
  const [dir, setDir] = useState(plugin.loaderDir ?? "");
  const save = (change: (plugin: PluginSettings) => PluginSettings) =>
    void store
      .updateSettings((settings) => ({ ...settings, plugin: change(settings.plugin) }))
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
  const off = features.find((feature) => feature.key === "plugin.features");
  const here = pluginFeaturesOn(plugin, { except: ["benchNoCooldown"] }).length;

  return (
    <Panel eyebrow={t("plugin.features")} className="col-span-12">
      {off?.on && off.block && here > 0 && (
        <p
          data-attention="plugin.features"
          className="mb-2 flex flex-wrap items-center gap-x-1.5 gap-y-1 text-[12px] leading-4 text-warning"
        >
          <TriangleAlert size={12} strokeWidth={2} aria-hidden className="shrink-0" />
          <span>{t("attention.pluginOffPanel", { n: here })}</span>
          <Button
            size="sm"
            variant="outline"
            icon={Power}
            loading={busy === "enable"}
            onClick={() => void run("enable")}
            className="ml-1"
          >
            {t("plugin.enable")}
          </Button>
        </p>
      )}
      <Row
        label={t("plugin.teamPanel")}
        help={
          <>
            {t("plugin.teamPanelHint")}
            {/* 玩家标记 draws its marks in the same rows, switched on its own page. */}
            <RelatedLine lead="marks.related" target="marks.highlight" className="mt-1" />
          </>
        }
        spot="plugin.teamPanel"
        setting="plugin.teamPanel"
      >
        <Toggle
          checked={plugin.teamPanel}
          onChange={(teamPanel) => save((value) => ({ ...value, teamPanel }))}
          label={t("plugin.teamPanel")}
        />
      </Row>
      <Row
        setting="plugin.friendStatus"
        label={t("social.pluginFriends")}
        help={t("social.pluginFriendsHint")}
      >
        <Toggle
          checked={plugin.friendStatus}
          onChange={(friendStatus) => save((value) => ({ ...value, friendStatus }))}
          label={t("social.pluginFriends")}
        />
      </Row>
      <Row
        setting="plugin.lobbyPanel"
        label={t("social.pluginLobby")}
        help={t("social.pluginLobbyHint")}
      >
        <Toggle
          checked={plugin.lobbyPanel}
          onChange={(lobbyPanel) => save((value) => ({ ...value, lobbyPanel }))}
          label={t("social.pluginLobby")}
        />
      </Row>
      {/* The history panel in the client. */}
      <Row
        setting="plugin.historyInClient"
        label={t("overlay.historyInClient")}
        help={t("overlay.historyInClientHint")}
      >
        <Toggle
          checked={plugin.historyInClient}
          onChange={(historyInClient) => save((value) => ({ ...value, historyInClient }))}
          label={t("overlay.historyInClient")}
        />
      </Row>
      <Row
        setting="plugin.loadoutPanel"
        label={t("overlay.loadoutPanel")}
        help={t("overlay.loadoutPanelHint")}
      >
        <Toggle
          checked={plugin.loadoutPanel}
          onChange={(loadoutPanel) => save((value) => ({ ...value, loadoutPanel }))}
          label={t("overlay.loadoutPanel")}
        />
      </Row>
      {/* The panel's own: off with it. */}
      <Row
        setting="plugin.loadoutPanelOpen"
        label={t("overlay.loadoutPanelOpen")}
        help={t("overlay.loadoutPanelOpenHint")}
        className="pl-6"
      >
        <Toggle
          checked={plugin.loadoutPanelOpen}
          disabled={!plugin.loadoutPanel}
          onChange={(loadoutPanelOpen) => save((value) => ({ ...value, loadoutPanelOpen }))}
          label={t("overlay.loadoutPanelOpen")}
        />
      </Row>
      <Row
        setting="plugin.hidePromotions"
        label={t("plugin.hidePromotions")}
        help={t("plugin.hidePromotionsHint")}
      >
        <Toggle
          checked={plugin.hidePromotions}
          onChange={(hidePromotions) => save((value) => ({ ...value, hidePromotions }))}
          label={t("plugin.hidePromotions")}
        />
      </Row>
      <Row
        setting="plugin.penguIfeo"
        label={
          <span className="inline-flex items-center gap-2">
            {t("plugin.penguIfeo")}
            <Badge tone="warning">{t("loadout.experimental")}</Badge>
          </span>
        }
        help={t("plugin.penguIfeoHint")}
        more={<MoreHint label={t("plugin.penguIfeo")} text={t("plugin.penguIfeoMore")} />}
      >
        <Toggle
          checked={plugin.penguIfeo}
          onChange={(penguIfeo) => save((value) => ({ ...value, penguIfeo }))}
          label={t("plugin.penguIfeo")}
        />
      </Row>
      <Row
        setting="plugin.loaderDir"
        label={t("plugin.dir")}
        help={t("plugin.dirHint")}
        htmlFor="loader-dir"
      >
        <Input
          id="loader-dir"
          value={dir}
          onChange={(event) => setDir(event.target.value)}
          placeholder={"C:\\Pengu Loader"}
          className="w-[280px]"
        />
        <Button
          size="sm"
          disabled={dir === (plugin.loaderDir ?? "")}
          onClick={() => save((value) => ({ ...value, loaderDir: dir.trim() || null }))}
        >
          {t("common.save")}
        </Button>
      </Row>
    </Panel>
  );
}

export function PluginPage() {
  const store = useStore();
  const settings = useSettings();
  const query = useAsync(
    () => store.backend.call("get_plugin_status"),
    [settings.plugin.loaderDir, settings.plugin.penguIfeo],
  );
  const [override, setOverride] = useState<PluginStatus | undefined>();
  const status = override ?? query.data;
  const { busy, run } = usePluginActions(setOverride);
  return (
    <PageBody className="grid grid-cols-12 gap-3">
      <StatusPanel
        status={status}
        loading={query.loading}
        busy={busy}
        run={run}
        onRefresh={() => {
          setOverride(undefined);
          query.reload();
        }}
      />
      <FeaturesPanel busy={busy} run={run} />
    </PageBody>
  );
}
