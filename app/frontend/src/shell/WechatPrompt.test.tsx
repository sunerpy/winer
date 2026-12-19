// The WeChat card and 设置 › 关于's QR code: what each says (nothing in winer waits on following, and
// nothing is offered for it), the card's answers, its first focus on 以后再说, and the QR code drawn
// from the image bundled with the window, with no request to the network.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import wechatQr from "../assets/wechat-qr.png";
import { demoBackend } from "../lib/demo";
import { translate } from "../lib/i18n";
import { en } from "../lib/i18n/en";
import { type MessageKey, zhCN } from "../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../lib/store";
import { Toaster, clearToasts } from "../ui";
import { QR_SIZE, WECHAT_NAME, WechatCard, WechatQrDialog } from "./WechatPrompt";

afterEach(() => act(() => clearToasts()));

async function mount(onboarding = { wechat: true }) {
  const backend = demoBackend({ onboarding });
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  // What the store reads as it starts is done; from here on every call is the layer's own.
  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)));
  call.mockClear();
  const onClose = vi.fn();
  const show = (layer: ReactNode) =>
    render(
      <StoreContext value={store}>
        {layer}
        <Toaster closeLabel="关闭" />
      </StoreContext>,
    );
  return { call, store, onClose, show, user: userEvent.setup() };
}

/** Every line the card and the row say, in both languages. */
const COPY = (Object.keys(zhCN) as MessageKey[]).filter(
  (key) => key.startsWith("wechat.") || key.startsWith("settings.wechat"),
);

describe("the WeChat copy", () => {
  it("says, on the card and the row, that following changes nothing in winer", () => {
    expect(zhCN["wechat.free"]).toBe("关注与否不影响 winer 的任何功能。");
    expect(zhCN["settings.wechatHint"]).toContain("关注与否不影响 winer 的任何功能");
    expect(zhCN["settings.wechatHintNamed"]).toContain("关注与否不影响 winer 的任何功能");
    expect(en["wechat.free"]).toMatch(/changes nothing in winer/);
    expect(en["settings.wechatHint"]).toMatch(/changes nothing in winer/);
  });

  it("offers nothing for following and locks nothing behind it, in either language", () => {
    // WeChat's 运营规范 3.3.2: no reward, nothing unlocked, no 「关注后才能」, no 「抢先」.
    const zhGated = /领|奖|福利|解锁|激活|才能|才可|方可|后可|获取|获得|抢先|先发|专属|独家/;
    const enGated =
      /unlock|reward|activat|bonus|gift|exclusive|first to|early access|in return|only/i;
    expect(COPY.length).toBeGreaterThanOrEqual(10);
    for (const key of COPY) {
      expect(zhCN[key], key).not.toMatch(zhGated);
      expect(en[key], key).not.toMatch(enGated);
    }
  });

  it("words 已关注 in English as the state it states", () => {
    expect(zhCN["wechat.followed"]).toBe("已关注");
    expect(en["wechat.followed"]).toBe("Already following");
  });

  it("names the account README.md names, with a copy that needs no name beside it", () => {
    expect(WECHAT_NAME).toBe("FirLab");
    for (const key of [
      "wechat.body",
      "wechat.scan",
      "wechat.qrAlt",
      "settings.wechatHint",
    ] as const) {
      expect(zhCN[key], key).not.toContain("{name}");
      expect(en[key], key).not.toContain("{name}");
    }
  });

  it("suggests scanning the code to follow, on the card and the row, and leaves it a suggestion", () => {
    for (const key of [
      "wechat.body",
      "wechat.bodyNamed",
      "settings.wechatHint",
      "settings.wechatHintNamed",
    ] as const) {
      expect(zhCN[key], key).toContain("建议用微信扫码关注");
      expect(en[key], key).toMatch(/we suggest scanning the code/);
    }
    // The row's line keeps that nothing depends on it, in English as in Chinese.
    expect(en["settings.wechatHint"]).toMatch(/every feature works either way/);
    expect(en["settings.wechatHintNamed"]).toMatch(/every feature works either way/);
    // A suggestion, never a demand.
    for (const key of COPY) {
      expect(zhCN[key], key).not.toMatch(/必须|务必|请先|需要关注|一定要/);
      expect(en[key], key).not.toMatch(/\bmust\b|required|need to follow|have to/i);
    }
  });
});

describe("the WeChat card", () => {
  it("shows the QR code and its lines, its first focus on 以后再说 so Enter records nothing", async () => {
    const { call, onClose, show, user } = await mount();
    show(<WechatCard onClose={onClose} />);
    const card = screen.getByRole("dialog", { name: zhCN["wechat.title"] });
    expect(
      within(card).getByText(translate("zh-CN", "wechat.bodyNamed", { name: "FirLab" })),
    ).toBeVisible();
    expect(
      within(card).getByText(translate("zh-CN", "wechat.scanNamed", { name: "FirLab" })),
    ).toBeVisible();
    expect(card).toHaveTextContent(
      "版本更新、使用教程和交流群消息，也会发在 winer 的公众号「FirLab」，建议用微信扫码关注。",
    );
    expect(within(card).getByText(zhCN["wechat.free"])).toBeVisible();
    const later = within(card).getByRole("button", { name: zhCN["wechat.later"] });
    await waitFor(() => expect(later).toHaveFocus());
    await user.keyboard("{Enter}");
    expect(onClose).toHaveBeenCalledTimes(1);
    // ✕, Esc and the scrim are 以后再说 too.
    fireEvent.keyDown(card, { key: "Escape" });
    fireEvent.click(screen.getByTestId("dialog-scrim"));
    await user.click(within(card).getByRole("button", { name: zhCN["common.close"] }));
    expect(onClose).toHaveBeenCalledTimes(4);
    expect(call).not.toHaveBeenCalledWith("wechat_followed");
    // Only the two answers: no 不再提示 (each version may ask once, until 已关注).
    expect(within(card).queryByRole("button", { name: "不再提示" })).toBeNull();
  });

  it("records 已关注 and says where the QR code stays", async () => {
    const { call, store, onClose, show, user } = await mount();
    await store.loadOnboarding([]);
    expect(store.onboarding.get()?.wechat).toBe(true);
    show(<WechatCard onClose={onClose} />);
    await user.click(screen.getByRole("button", { name: zhCN["wechat.followed"] }));
    expect(onClose).toHaveBeenCalled();
    expect(call).toHaveBeenCalledWith("wechat_followed");
    expect(await screen.findByText(zhCN["wechat.followedSaid"])).toBeVisible();
    await waitFor(() => expect(store.onboarding.get()?.wechat).toBe(false));
  });

  it("adds the account's name where it fits once there is one", async () => {
    const { onClose, show } = await mount();
    show(<WechatCard onClose={onClose} name="示例" />);
    const card = screen.getByRole("dialog", { name: zhCN["wechat.title"] });
    expect(card).toHaveTextContent("也会发在 winer 的公众号「示例」");
    expect(card).toHaveTextContent("也可以在微信里搜索「示例」关注");
    expect(within(card).getByRole("img", { name: "winer 公众号「示例」的二维码" })).toBeVisible();
  });
});

describe("the QR code", () => {
  it("is the image bundled with the window, drawn sharp on white, with no request made", async () => {
    const fetch = vi.spyOn(globalThis, "fetch");
    const open = vi.spyOn(XMLHttpRequest.prototype, "open");
    const { call, onClose, show } = await mount();
    show(
      <>
        <WechatCard onClose={onClose} />
        <WechatQrDialog onClose={onClose} />
      </>,
    );
    const images = screen.getAllByRole("img", {
      name: translate("zh-CN", "wechat.qrAltNamed", { name: "FirLab" }),
    });
    expect(images).toHaveLength(2);
    for (const image of images) {
      const src = image.getAttribute("src") ?? "";
      // The asset the bundler resolved, never an address on the network.
      expect(src).toBe(wechatQr);
      expect(src).not.toMatch(/^(https?:)?\/\//);
      expect(src).toMatch(/wechat-qr/);
      expect(image).toHaveAttribute("width", String(QR_SIZE));
      expect(image.style.imageRendering).toBe("pixelated");
      expect(image.parentElement).toHaveClass("bg-white");
    }
    // 258 px at 6 px a module, drawn at 3 px a module.
    expect(QR_SIZE * 2).toBe(258);
    expect(fetch).not.toHaveBeenCalled();
    expect(open).not.toHaveBeenCalled();
    expect(call, "the window asks the shell for nothing to show it").not.toHaveBeenCalled();
  });

  it("is the same in 设置 › 关于's dialog, which has nothing to answer", async () => {
    const { call, onClose, show, user } = await mount();
    show(<WechatQrDialog onClose={onClose} />);
    const dialog = screen.getByRole("dialog", { name: zhCN["wechat.title"] });
    expect(within(dialog).getByText(zhCN["wechat.free"])).toBeVisible();
    expect(within(dialog).queryByRole("button", { name: zhCN["wechat.followed"] })).toBeNull();
    expect(within(dialog).queryByRole("button", { name: zhCN["wechat.later"] })).toBeNull();
    await user.click(within(dialog).getByRole("button", { name: zhCN["common.close"] }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(call).not.toHaveBeenCalled();
  });
});
