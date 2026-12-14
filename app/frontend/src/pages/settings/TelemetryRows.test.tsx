// 设置 › 关于 › 使用统计: read-only rows in a build that sends (the last report, the next one byte
// for byte, the install id to quote), and one line in a build without a statistics server.
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { Toaster } from "../../ui";
import { SettingsDialog } from "./SettingsDialog";
import { maskedId } from "./TelemetryRows";

async function openAbout(telemetryServer: boolean) {
  const backend = demoBackend({ telemetryServer });
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  render(
    <StoreContext value={store}>
      <SettingsDialog
        section="about"
        onSection={() => undefined}
        onClose={() => undefined}
        onOpenUpdate={() => undefined}
      />
      <Toaster closeLabel="关闭" />
    </StoreContext>,
  );
  const dialog = screen.getByRole("dialog", { name: zhCN["settings.title"] });
  const section = await within(dialog).findByRole("region", { name: zhCN["telemetry.title"] });
  return { call, section };
}

describe("设置 › 关于 › 使用统计", () => {
  it("shows the last report, the next one exactly as it goes out, and the install id, with no switch", async () => {
    const user = userEvent.setup();
    const { call, section } = await openAbout(true);
    await within(section).findByText(/stats\.example\.com/);
    expect(section).toHaveAttribute("data-setting", "about.telemetry");
    expect(within(section).getByText(zhCN["telemetry.delivered"])).toBeVisible();
    expect(within(section).queryByRole("switch"), "no switch: it cannot be turned off").toBeNull();
    for (const missing of ["重置", "删除"])
      expect(within(section).queryByRole("button", { name: new RegExp(missing) })).toBeNull();

    expect(within(section).queryByTestId("telemetry-payload")).toBeNull();
    const expand = within(section).getByRole("button", { name: zhCN["telemetry.expand"] });
    expect(expand).toHaveAttribute("aria-expanded", "false");
    await user.click(expand);
    const payload = within(section).getByTestId("telemetry-payload");
    // The request line, then the body exactly as the shell made it, byte for byte.
    const next = (await demoBackend().call("telemetry_status")).next ?? "";
    expect(payload.textContent).toBe(`POST https://stats.example.com/v1/beat\n${next}`);
    expect(JSON.parse(next)).toEqual(expect.objectContaining({ event: "beat", version: "0.0.28" }));
    expect(within(section).getByText(zhCN["telemetry.ipNote"])).toBeVisible();

    const id = "7f3c9a2e-5b1d-4c8e-9a0f-3e6b2d1c41d8";
    expect(within(section).getByText(maskedId(id))).toBeVisible();
    expect(maskedId(id)).toBe("7f3c9a2e…41d8");
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    try {
      await user.click(within(section).getByRole("button", { name: zhCN["telemetry.copyId"] }));
      // The whole id, not the masked one.
      await waitFor(() => expect(writeText).toHaveBeenCalledWith(id));
    } finally {
      Reflect.deleteProperty(navigator, "clipboard");
    }

    await user.click(within(section).getByRole("button", { name: zhCN["telemetry.privacy"] }));
    expect(call).toHaveBeenCalledWith("open_docs", { page: "privacy" });
  });

  it("says in one line that a build without a statistics server sends nothing", async () => {
    const { section } = await openAbout(false);
    expect(await within(section).findByText(zhCN["telemetry.none"])).toBeVisible();
    expect(within(section).queryByText(zhCN["telemetry.last"])).toBeNull();
    expect(within(section).queryByText(zhCN["telemetry.id"])).toBeNull();
    expect(within(section).queryByRole("button")).toBeNull();
  });
});
