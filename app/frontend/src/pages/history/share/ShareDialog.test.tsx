// The share dialog's buttons: what each hands over, and when. The card is drawn by a stand-in, as
// jsdom has no Canvas (render.test.ts reads the layout); the clipboard is one that waits for the
// image it is given, as a browser's does.
import type { MatchSummary, SkinChoice } from "@winer/shared";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Backend, ChatApp, ChatFocus, CommandName } from "../../../lib/backend";
import { demoBackend } from "../../../lib/demo";
import type { MessageKey } from "../../../lib/i18n";
import { zhCN } from "../../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../../lib/store";
import { toast } from "../../../ui";
import { ME, picks, sampleDetail, summaryOf } from "./fixtures";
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
}

/** Opens 分享这一局 on the sample game (or `kind`), the splashes answered by `skins`. */
async function openShare(
  skins: Promise<SkinChoice[]>,
  { kind = "match", picked = [], apps = ["wechat", "qq"], focus }: Opening = {},
) {
  const backend = demoBackend();
  const call = backend.call.bind(backend) as (
    command: CommandName,
    ...args: unknown[]
  ) => Promise<unknown>;
  const store = new AppStore({
    ...backend,
    call: ((command: CommandName, ...args: unknown[]) => {
      if (command === "get_skins") return skins;
      if (command === "get_match_detail") return Promise.resolve(sampleDetail());
      if (command === "get_chat_apps") return Promise.resolve(apps);
      if (command === "focus_chat_app") {
        const { app } = args[0] as { app: ChatApp };
        asked.push(`focus:${app}`);
        return focus ? focus(app) : Promise.resolve("focused");
      }
      return call(command, ...args);
    }) as Backend["call"],
  });
  await store.start();
  await waitFor(() => expect(store.catalog.get()).not.toBeNull());
  render(
    <StoreContext value={store}>
      <ShareDialog
        kind={kind}
        onKind={() => undefined}
        onClose={() => undefined}
        puuid={ME}
        isMe
        game={summaryOf(sampleDetail())}
        games={[]}
        scope=""
        champion={null}
        picked={picked}
        awardsKnown
      />
    </StoreContext>,
  );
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
