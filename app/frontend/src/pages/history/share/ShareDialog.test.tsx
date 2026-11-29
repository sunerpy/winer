// The share dialog's buttons: what each hands over, and when. The card is drawn by a stand-in, as
// jsdom has no Canvas (render.test.ts reads the layout); the clipboard is one that waits for the
// image it is given, as a browser's does.
import type { SkinChoice } from "@winer/shared";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Backend, CommandName } from "../../../lib/backend";
import { demoBackend } from "../../../lib/demo";
import type { MessageKey } from "../../../lib/i18n";
import { zhCN } from "../../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../../lib/store";
import { toast } from "../../../ui";
import { ME, sampleDetail, summaryOf } from "./fixtures";
import { type Rendered, renderCard } from "./render";
import { ShareDialog } from "./ShareDialog";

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

const clipboard = {
  /** Done once every image is in, as a browser's: refused when one never comes. */
  write: vi.fn(async (items: Item[]) => {
    await Promise.all(items.flatMap((item) => Object.values(item.items)));
  }),
  writeText: vi.fn(async (_text: string) => undefined),
};

beforeEach(() => {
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

/** Opens 分享这一局 on the sample game, the splashes answered by `skins`. */
async function openShare(skins: Promise<SkinChoice[]>) {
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
      return call(command, ...args);
    }) as Backend["call"],
  });
  await store.start();
  await waitFor(() => expect(store.catalog.get()).not.toBeNull());
  render(
    <StoreContext value={store}>
      <ShareDialog
        kind="match"
        onKind={() => undefined}
        onClose={() => undefined}
        puuid={ME}
        isMe
        game={summaryOf(sampleDetail())}
        games={[]}
        scope=""
        champion={null}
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
