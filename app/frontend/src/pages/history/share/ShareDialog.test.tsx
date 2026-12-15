// The share dialog's buttons: what each hands over, and when. The card is drawn by a stand-in, as
// jsdom has no Canvas (render.test.ts reads the layout); the clipboard is one that waits for the
// image it is given, as a browser's does.
import type { MatchDetail, MatchSummary, Settings, ShareDefaults, SkinChoice } from "@winer/shared";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Backend, ChatApp, ChatFocus, CommandName } from "../../../lib/backend";
import { demoBackend } from "../../../lib/demo";
import type { MessageKey } from "../../../lib/i18n";
import { zhCN } from "../../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../../lib/store";
import { shares } from "../../../shell/prompts";
import { toast } from "../../../ui";
import { ME, MY_NAME, picks, sampleDetail, summaryOf } from "./fixtures";
import { type Rendered, renderCard } from "./render";
import { ShareDialog, type ShareKind } from "./ShareDialog";

vi.mock("../../../ui", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../ui")>()),
  toast: vi.fn(),
}));
vi.mock("./render", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./render")>()),
  renderCard: vi.fn(),
}));
vi.mock("./canvas", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./canvas")>()),
  // jsdom has no Path2D for the probe's glyphs; the stand-in renderer reads no kit.
  readKit: () => ({
    color: () => "black",
    shadow: { color: "black", y: 0, blur: 0 },
    glyphs: new Map(),
    logo: [],
  }),
}));

function deferred<T>() {
  let resolve: (value: T) => void = () => undefined;
  let reject: (error: unknown) => void = () => undefined;
  const promise = new Promise<T>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}

const DRAWN: Rendered = {
  blob: new Blob(["png"], { type: "image/png" }),
  missing: 0,
  splashMissing: false,
};

/** A ClipboardItem as the dialog makes one: each type's image still on its way. */
class Item {
  constructor(readonly items: Record<string, Promise<Blob>>) {}
}

/** What the dialog asked for, in order: the clipboard's writes and the chat apps brought forward. */
const asked: string[] = [];

const clipboard = {
  /** Done once every image is in, as a browser's: refused when one never comes. */
  write: vi.fn(async (items: Item[]) => {
    asked.push("clipboard");
    await Promise.all(items.flatMap((item) => Object.values(item.items)));
  }),
  writeText: vi.fn(async (_text: string) => undefined),
};

beforeEach(() => {
  asked.length = 0;
  vi.mocked(toast).mockReset();
  vi.mocked(renderCard).mockReset();
  clipboard.write.mockClear();
  clipboard.writeText.mockClear();
  vi.stubGlobal("ClipboardItem", Item);
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: clipboard });
});

afterEach(() => {
  vi.unstubAllGlobals();
  Reflect.deleteProperty(navigator, "clipboard");
});

interface Opening {
  kind?: ShareKind;
  picked?: MatchSummary[];
  /** What get_chat_apps answers: both apps unless said. */
  apps?: ChatApp[];
  /** What focus_chat_app answers for an app. */
  focus?: (app: ChatApp) => Promise<ChatFocus>;
  /** 战绩 › 更多 › 分享图, over the demo's defaults. */
  share?: Partial<ShareDefaults>;
  /** The user's own history: yes unless said. */
  isMe?: boolean;
  /** The game's scoreboard: the sample game unless said. */
  detail?: MatchDetail;
}

/** Opens 分享这一局 on the sample game (or `kind`), the splashes answered by `skins`; `reopen`
 *  closes the dialog and opens it again, as the page does for the next share. */
async function openShare(
  skins: Promise<SkinChoice[]>,
  {
    kind = "match",
    picked = [],
    apps = ["wechat", "qq"],
    focus,
    share = {},
    isMe = true,
    detail = sampleDetail(),
  }: Opening = {},
) {
  const backend = demoBackend();
  const call = backend.call.bind(backend) as (
    command: CommandName,
    ...args: unknown[]
  ) => Promise<unknown>;
  const asking = vi.fn((command: CommandName, ...args: unknown[]): Promise<unknown> => {
    if (command === "get_settings")
      return call(command, ...args).then((value) => {
        const settings = value as Settings;
        return {
          ...settings,
          history: { ...settings.history, share: { ...settings.history.share, ...share } },
        };
      });
    if (command === "get_skins") return skins;
    if (command === "get_match_detail") return Promise.resolve(detail);
    if (command === "get_chat_apps") return Promise.resolve(apps);
    if (command === "focus_chat_app") {
      const { app } = args[0] as { app: ChatApp };
      asked.push(`focus:${app}`);
      return focus ? focus(app) : Promise.resolve("focused");
    }
    return call(command, ...args);
  });
  const store = new AppStore({ ...backend, call: asking as Backend["call"] });
  await store.start();
  await waitFor(() => expect(store.catalog.get()).not.toBeNull());
  const dialog = (open: ShareKind | null) => (
    <StoreContext value={store}>
      <ShareDialog
        kind={open}
        onClose={() => undefined}
        puuid={ME}
        isMe={isMe}
        game={summaryOf(detail)}
        games={[]}
        scope=""
        champion={null}
        picked={picked}
        awardsKnown
      />
    </StoreContext>
  );
  const { rerender } = render(dialog(kind));
  return {
    asking,
    reopen: () => {
      rerender(dialog(null));
      rerender(dialog(kind));
    },
  };
}

const button = (label: MessageKey) => screen.getByRole("button", { name: zhCN[label] });

/** Until the image buttons can be pressed and the drawing they hand over has started. */
async function drawable() {
  await waitFor(() => expect(button("share.copyImage")).not.toHaveAttribute("aria-disabled"));
  await waitFor(() => expect(renderCard).toHaveBeenCalled());
}

describe("the share dialog's buttons", () => {
  it("hand over no image before the splashes are read, while the text goes at once", async () => {
    const skins = deferred<SkinChoice[]>();
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(skins.promise);
    await waitFor(() => expect(button("share.copyText")).not.toHaveAttribute("aria-disabled"));
    expect(button("share.copyImage")).toHaveAttribute("aria-disabled", "true");
    expect(button("share.saveImage")).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(button("share.copyImage"));
    fireEvent.click(button("share.saveImage"));
    fireEvent.click(button("share.copyText"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.textCopied"], "ok"));
    expect(clipboard.writeText).toHaveBeenCalledWith(expect.stringMatching(/^【胜利】单双排 · /u));
    expect(clipboard.write).not.toHaveBeenCalled();
    expect(renderCard).not.toHaveBeenCalled();

    // The splashes are in, so the drawing starts and both image buttons hand it over.
    await act(async () => skins.resolve([]));
    await drawable();
    expect(button("share.saveImage")).not.toHaveAttribute("aria-disabled");
    fireEvent.click(button("share.copyImage"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.imageCopied"], "ok"));
    expect(clipboard.write).toHaveBeenCalledTimes(1);
    fireEvent.click(button("share.saveImage"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(expect.stringMatching(/\.png/u), "ok"));
  });

  it("say the image was not made when its drawing fails, not that the clipboard refused it", async () => {
    const drawing = deferred<Rendered>();
    vi.mocked(renderCard).mockReturnValue(drawing.promise);
    await openShare(Promise.resolve([]));
    await drawable();
    // Clicked while the card is being drawn: the clipboard waits for the drawing, which fails.
    fireEvent.click(button("share.copyImage"));
    expect(clipboard.write).toHaveBeenCalledTimes(1);
    await act(async () => drawing.reject(new Error("the card could not be encoded")));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.failed"], "danger"));
    expect(toast).not.toHaveBeenCalledWith(zhCN["share.imageRefused"], "danger");
    // The well says so and offers to draw again; the image waits for that, the text does not.
    expect(await screen.findByText(zhCN["share.failed"])).toBeInTheDocument();
    expect(button("share.copyImage")).toHaveAttribute("aria-disabled", "true");
    expect(button("share.saveImage")).toHaveAttribute("aria-disabled", "true");
    expect(button("share.copyText")).not.toHaveAttribute("aria-disabled");
  });

  it("blame the clipboard when it refuses an image that was drawn", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    clipboard.write.mockRejectedValueOnce(new DOMException("denied", "NotAllowedError"));
    await openShare(Promise.resolve([]));
    await drawable();
    fireEvent.click(button("share.copyImage"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.imageRefused"], "danger"));
  });
});

describe("the share dialog and the Star invitation", () => {
  it("count an image copied, saved or sent to a chat app, never the text or a refusal", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]));
    await drawable();
    const before = shares.get();
    fireEvent.click(button("share.copyText"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.textCopied"], "ok"));
    expect(shares.get(), "the text alone").toBe(before);
    fireEvent.click(button("share.copyImage"));
    await waitFor(() => expect(shares.get()).toBe(before + 1));
    fireEvent.click(button("share.saveImage"));
    await waitFor(() => expect(shares.get()).toBe(before + 2));
    await waitFor(() => expect(button("share.copyToWechat")).not.toHaveAttribute("aria-disabled"));
    fireEvent.click(button("share.copyToWechat"));
    await waitFor(() => expect(shares.get()).toBe(before + 3));
    clipboard.write.mockRejectedValueOnce(new DOMException("denied", "NotAllowedError"));
    fireEvent.click(button("share.copyImage"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.imageRefused"], "danger"));
    expect(shares.get(), "a refused image").toBe(before + 3);
  });
});

describe("the share dialog's chat buttons", () => {
  it("copy the image as 复制图片 does, then bring the chat app forward", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]));
    await drawable();
    await waitFor(() => expect(button("share.copyToWechat")).not.toHaveAttribute("aria-disabled"));
    fireEvent.click(button("share.copyToWechat"));
    // The image goes to the clipboard inside the click.
    expect(clipboard.write).toHaveBeenCalledTimes(1);
    expect(clipboard.write.mock.calls[0]?.[0][0]?.items["image/png"]).toBeInstanceOf(Promise);
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.pasteInChat"], "ok"));
    expect(asked).toEqual(["clipboard", "focus:wechat"]);
    fireEvent.click(button("share.copyToQq"));
    await waitFor(() =>
      expect(asked).toEqual(["clipboard", "focus:wechat", "clipboard", "focus:qq"]),
    );
  });

  it("say where to open an app that shows no window", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]), {
      focus: async (app) => (app === "qq" ? "noWindow" : "notRunning"),
    });
    await drawable();
    fireEvent.click(button("share.copyToQq"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.openQq"], "info"));
    fireEvent.click(button("share.copyToWechat"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.openWechat"], "info"));
    expect(toast).not.toHaveBeenCalledWith(zhCN["share.pasteInChat"], "ok");
  });

  it("bring nothing forward when the clipboard refuses the image", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    clipboard.write.mockImplementationOnce(async () => {
      asked.push("clipboard");
      throw new DOMException("denied", "NotAllowedError");
    });
    await openShare(Promise.resolve([]));
    await drawable();
    fireEvent.click(button("share.copyToWechat"));
    await waitFor(() => expect(toast).toHaveBeenCalledWith(zhCN["share.imageRefused"], "danger"));
    expect(asked).toEqual(["clipboard"]);
  });

  it("follow the image buttons: nothing is handed over before the drawing starts", async () => {
    const skins = deferred<SkinChoice[]>();
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(skins.promise);
    await screen.findByRole("button", { name: zhCN["share.copyToWechat"] });
    expect(button("share.copyToWechat")).toHaveAttribute("aria-disabled", "true");
    expect(button("share.copyToQq")).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(button("share.copyToWechat"));
    expect(asked).toEqual([]);
    await act(async () => skins.resolve([]));
    await drawable();
    expect(button("share.copyToWechat")).not.toHaveAttribute("aria-disabled");
  });

  it("offer only the chat apps that run, and none when none does", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]), { apps: ["qq"] });
    await drawable();
    expect(await screen.findByRole("button", { name: zhCN["share.copyToQq"] })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: zhCN["share.copyToWechat"] })).toBeNull();
  });

  it("show no chat button while no chat app runs", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]), { apps: [] });
    await drawable();
    expect(screen.queryByRole("button", { name: zhCN["share.copyToWechat"] })).toBeNull();
    expect(screen.queryByRole("button", { name: zhCN["share.copyToQq"] })).toBeNull();
  });
});

describe("the share dialog's picked games", () => {
  it("draw them as a list or as their summary, without other players' names", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]), { kind: "picked", picked: picks() });
    expect(screen.getByRole("dialog", { name: zhCN["share.pickedTitle"] })).toBeInTheDocument();
    const list = screen.getByRole("radio", { name: zhCN["share.card.list"] });
    expect(list).toHaveAttribute("aria-checked", "true");
    await waitFor(() =>
      expect(screen.getByText(/^【精选战绩】3 场 · 2 胜 1 负/u)).toBeInTheDocument(),
    );
    await waitFor(() =>
      expect(vi.mocked(renderCard).mock.lastCall?.[0]).toMatchObject({ kind: "picked" }),
    );
    expect(screen.queryByRole("switch", { name: zhCN["share.showOthers"] })).toBeNull();

    fireEvent.click(screen.getByRole("radio", { name: zhCN["share.card.summary"] }));
    await waitFor(() => expect(screen.getByText(/^【winer 战绩】已选 3 场/u)).toBeInTheDocument());
    await waitFor(() =>
      expect(vi.mocked(renderCard).mock.lastCall?.[0]).toMatchObject({
        kind: "record",
        scope: "已选 3 场",
      }),
    );
  });
});

describe("the share dialog's defaults", () => {
  const toggle = (label: MessageKey) => screen.getByRole("switch", { name: zhCN[label] });
  const card = (label: MessageKey) => screen.getByRole("radio", { name: zhCN[label] });
  const drawnCard = () => vi.mocked(renderCard).mock.lastCall?.[0];

  it("open one's own game with my name, no other names and the personal card", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]));
    await drawable();
    expect(toggle("share.showMine")).toHaveAttribute("aria-checked", "true");
    expect(toggle("share.showOthers")).toHaveAttribute("aria-checked", "false");
    expect(card("share.card.personal")).toHaveAttribute("aria-checked", "true");
    expect(drawnCard()).toMatchObject({ kind: "match", name: MY_NAME });
  });

  it("start from 分享图 as it is set: the full-game card, other names on, mine off", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]), {
      share: { ownName: false, otherNames: true, card: "full" },
    });
    await drawable();
    expect(card("share.card.full")).toHaveAttribute("aria-checked", "true");
    expect(toggle("share.showMine")).toHaveAttribute("aria-checked", "false");
    expect(toggle("share.showOthers")).toHaveAttribute("aria-checked", "true");
    const board = drawnCard();
    expect(board).toMatchObject({ kind: "board", name: null, player: { name: null } });
    expect(board?.kind === "board" && board.sides[1].rows.map((row) => row.name)).toEqual([
      "对面上单",
      "对面打野",
      "对面中单",
      "对面射手",
      "对面辅助",
    ]);
  });

  it("start someone else's history from 其他玩家名字, whatever 我的名字 says", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]), { isMe: false });
    await drawable();
    expect(toggle("share.showMine")).toHaveAttribute("aria-checked", "false");
    expect(drawnCard()).toMatchObject({ kind: "match", name: null });
  });

  it("name the player whose history it is where other players' names start on", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]), {
      isMe: false,
      share: { ownName: false, otherNames: true },
    });
    await drawable();
    expect(toggle("share.showMine")).toHaveAttribute("aria-checked", "true");
    expect(drawnCard()).toMatchObject({ kind: "match", name: MY_NAME });
  });

  it("open Arena on the personal card while the default is the full-game one", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    await openShare(Promise.resolve([]), {
      share: { card: "full" },
      detail: { ...sampleDetail(), queueId: 1700, gameMode: "CHERRY" },
    });
    await drawable();
    expect(card("share.card.personal")).toHaveAttribute("aria-checked", "true");
    expect(card("share.card.full")).toBeDisabled();
    expect(drawnCard()).toMatchObject({ kind: "match" });
  });

  it("keep a switch to that share: nothing is saved, and the next share starts over", async () => {
    vi.mocked(renderCard).mockResolvedValue(DRAWN);
    const { asking, reopen } = await openShare(Promise.resolve([]));
    await drawable();
    fireEvent.click(card("share.card.full"));
    fireEvent.click(toggle("share.showOthers"));
    fireEvent.click(toggle("share.showMine"));
    await waitFor(() => expect(drawnCard()).toMatchObject({ kind: "board", name: null }));
    expect(asking).not.toHaveBeenCalledWith("set_settings", expect.anything());

    reopen();
    expect(card("share.card.personal")).toHaveAttribute("aria-checked", "true");
    expect(toggle("share.showMine")).toHaveAttribute("aria-checked", "true");
    expect(toggle("share.showOthers")).toHaveAttribute("aria-checked", "false");
    await waitFor(() => expect(drawnCard()).toMatchObject({ kind: "match", name: MY_NAME }));
  });
});
