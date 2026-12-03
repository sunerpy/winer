// 设置 › 我的方案: every setup of the user's own, one by one, on the demo's few saved setups.
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { Toaster } from "../../ui";
import { SettingsDialog } from "./SettingsDialog";

async function openSetups({ saveAhri = false } = {}) {
  const backend = demoBackend({ setups: true });
  // The demo's champ select holds Ahri in a ranked game: her setup there can be taken from it.
  if (saveAhri)
    await backend.call("loadout_action", {
      target: { gameId: 1, championId: 103, revision: 1 },
      action: { kind: "saveMine" },
    });
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  render(
    <StoreContext value={store}>
      <SettingsDialog
        section="setups"
        onSection={() => undefined}
        onClose={() => undefined}
        onOpenUpdate={() => undefined}
      />
      <Toaster closeLabel={zhCN["common.close"]} />
    </StoreContext>,
  );
  const dialog = screen.getByRole("dialog", { name: zhCN["settings.title"] });
  const list = await within(dialog).findByRole("list", { name: zhCN["setups.list"] });
  return { call, dialog, list };
}

/** The row of the setup a champion, mode and lane name. */
function row(list: HTMLElement, label: string): HTMLElement {
  return within(list).getByRole("listitem", { name: label });
}

/** The names of the icons in a row's runes, spells or items. */
function icons(item: HTMLElement, part: "runes" | "spells" | "items"): string[] {
  const group = within(item).getByRole("group", { name: zhCN[`loadout.what.${part}`] });
  return within(group)
    .queryAllByRole("img")
    .map((icon) => icon.getAttribute("aria-label") ?? "");
}

describe("settings › 我的方案", () => {
  it("lists every setup by champion, mode and lane, with its runes, spells, items and age", async () => {
    const { dialog, list } = await openSetups();
    expect(within(dialog).getByRole("tab", { name: zhCN["settings.setups"] })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(
      within(list)
        .getAllByRole("listitem")
        .map((item) => item.getAttribute("aria-label")),
      "by champion, then mode and lane",
    ).toEqual(["阿狸 · 海克斯大乱斗", "金克丝 · 排位 · 下路", "蕾欧娜 · 极地大乱斗"]);

    const jinx = row(list, "金克丝 · 排位 · 下路");
    expect(icons(jinx, "runes")).toEqual(["#8008", "精密", "主宰"]);
    expect(icons(jinx, "spells")).toEqual(["闪现", "治疗术"]);
    expect(icons(jinx, "items")).toEqual(["收集者", "无尽之刃", "疾射火炮", "狂战士胫甲"]);
    expect(within(jinx).getByText(/保存于 1 天前/)).toBeInTheDocument();

    const ahri = row(list, "阿狸 · 海克斯大乱斗");
    expect(within(ahri).getByText(zhCN["setups.noRunes"]), "no rune page there").toBeVisible();
    expect(icons(ahri, "spells")).toEqual(["闪现", "幽灵疾步"]);
    expect(within(ahri).getByText(/保存于 3 小时前/)).toBeInTheDocument();
    expect(
      within(row(list, "蕾欧娜 · 极地大乱斗")).getByText(zhCN["setups.noItems"]),
    ).toBeVisible();
    // Outside the champion's champ select there is nothing to take from the client.
    expect(within(list).queryByRole("button", { name: zhCN["setups.update"] })).toBeNull();
  });

  it("deletes a setup after asking once more", async () => {
    const user = userEvent.setup();
    const { call, list } = await openSetups();
    const leona = row(list, "蕾欧娜 · 极地大乱斗");
    await user.click(within(leona).getByRole("button", { name: zhCN["setups.delete"] }));
    expect(call).not.toHaveBeenCalledWith("delete_loadout_preset", expect.anything());
    await user.click(within(leona).getByRole("button", { name: zhCN["setups.confirmDelete"] }));
    expect(call).toHaveBeenCalledWith("delete_loadout_preset", {
      key: { championId: 89, mode: "aram", lane: null },
    });
    await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(2));
    expect(await screen.findByText(zhCN["setups.deleted"])).toBeInTheDocument();
  });

  it("gives a setup two other spells of those its mode offers", async () => {
    const user = userEvent.setup();
    const { call, list } = await openSetups();
    const leona = row(list, "蕾欧娜 · 极地大乱斗");
    await user.click(within(leona).getByRole("button", { name: zhCN["setups.spells"] }));
    const picker = within(leona).getByRole("group", { name: zhCN["setups.spellsPick"] });
    const spell = (name: string) => within(picker).getByRole("button", { name });
    expect(
      within(picker)
        .getAllByRole("button")
        .map((button) => button.getAttribute("aria-label")),
      "ARAM's spells, Mark among them",
    ).toEqual(["闪现", "幽灵疾步", "治疗术", "引燃", "屏障", "标记"]);
    expect(spell("闪现")).toHaveAttribute("aria-pressed", "true");
    expect(spell("引燃")).toHaveAttribute("aria-pressed", "true");
    expect(spell("标记"), "two are chosen already").toBeDisabled();
    await user.click(spell("引燃"));
    await user.click(spell("标记"));
    await user.click(within(leona).getByRole("button", { name: zhCN["common.save"] }));
    expect(call).toHaveBeenCalledWith("set_loadout_preset_spells", {
      key: { championId: 89, mode: "aram", lane: null },
      spells: [4, 32],
    });
    await waitFor(() =>
      expect(icons(row(list, "蕾欧娜 · 极地大乱斗"), "spells")).toEqual(["闪现", "标记"]),
    );
    expect(within(list).queryByRole("group", { name: zhCN["setups.spellsPick"] })).toBeNull();
  });

  it("copies a setup to another mode and lane, saying what it replaces or leaves behind", async () => {
    const user = userEvent.setup();
    const { call, list } = await openSetups();
    const jinx = () => row(list, "金克丝 · 排位 · 下路");
    await user.click(within(jinx()).getByRole("button", { name: zhCN["setups.copy"] }));
    const modes = within(jinx()).getByRole("radiogroup", { name: zhCN["setups.copyMode"] });
    const lanes = within(jinx()).getByRole("radiogroup", { name: zhCN["setups.copyLane"] });
    expect(within(modes).getByRole("radio", { name: "匹配" })).toHaveAttribute(
      "aria-checked",
      "true",
    );
    expect(within(lanes).getByRole("radio", { name: "下路" })).toHaveAttribute(
      "aria-checked",
      "true",
    );
    await user.click(within(modes).getByRole("radio", { name: "海克斯大乱斗" }));
    expect(within(jinx()).getByText(zhCN["setups.copyNoRunes"])).toBeVisible();
    expect(
      within(jinx()).queryByRole("radiogroup", { name: zhCN["setups.copyLane"] }),
      "no lanes there",
    ).toBeNull();
    await user.click(within(modes).getByRole("radio", { name: "匹配" }));
    await user.click(within(jinx()).getByRole("button", { name: zhCN["setups.copyDo"] }));
    expect(call).toHaveBeenCalledWith("copy_loadout_preset", {
      from: { championId: 222, mode: "ranked", lane: "bottom" },
      to: { championId: 222, mode: "normal", lane: "bottom" },
    });
    expect(
      await within(list).findByRole("listitem", { name: "金克丝 · 匹配 · 下路" }),
    ).toBeVisible();
    expect(await screen.findByText("已复制到金克丝 · 匹配 · 下路")).toBeInTheDocument();

    // Once more to the same place: it says the setup there goes.
    await user.click(within(jinx()).getByRole("button", { name: zhCN["setups.copy"] }));
    expect(within(jinx()).getByText(zhCN["setups.copyReplace"])).toBeVisible();
  });

  it("takes the client's runes, spells and items into the setup of the champion in hand", async () => {
    const user = userEvent.setup();
    const { call, list } = await openSetups({ saveAhri: true });
    const update = within(list).getAllByRole("button", { name: zhCN["setups.update"] });
    expect(update, "only Ahri's ranked setup, the champ select's").toHaveLength(1);
    expect(
      within(row(list, "阿狸 · 排位 · 不分路")).getByRole("button", {
        name: zhCN["setups.update"],
      }),
    ).toBe(update[0]);
    await user.click(update[0] as HTMLElement);
    expect(call).toHaveBeenCalledWith("update_loadout_preset", {
      key: { championId: 103, mode: "ranked", lane: null },
    });
    expect(await screen.findByText(zhCN["setups.updated"])).toBeInTheDocument();
  });

  it("says what to do while nothing is saved", async () => {
    const backend = demoBackend();
    const store = new AppStore(backend);
    await store.start();
    render(
      <StoreContext value={store}>
        <SettingsDialog
          section="setups"
          onSection={() => undefined}
          onClose={() => undefined}
          onOpenUpdate={() => undefined}
        />
      </StoreContext>,
    );
    expect(await screen.findByText(zhCN["setups.empty"])).toBeInTheDocument();
    expect(screen.getByText(zhCN["setups.emptyHint"])).toBeInTheDocument();
  });
});
