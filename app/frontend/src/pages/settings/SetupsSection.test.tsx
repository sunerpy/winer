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

  it("keeps the focus on the one delete button as it asks once more, then on a setup that stays", async () => {
    const user = userEvent.setup();
    const { call, dialog, list } = await openSetups();
    const spellsOf = (label: string) =>
      within(row(list, label)).getByRole("button", { name: zhCN["setups.spells"] });
    /** Deletes the setup `label` names from the keyboard. */
    const remove = async (label: string) => {
      const trash = within(row(list, label)).getByRole("button", { name: zhCN["setups.delete"] });
      trash.focus();
      await user.keyboard("{Enter}");
      const confirm = within(row(list, label)).getByRole("button", {
        name: zhCN["setups.confirmDelete"],
      });
      expect(confirm, "the same button, asking once more").toBe(trash);
      expect(confirm).toHaveFocus();
      await user.keyboard("{Enter}");
      await waitFor(() => expect(screen.queryByRole("listitem", { name: label })).toBeNull());
    };
    await remove("金克丝 · 排位 · 下路");
    expect(call).toHaveBeenCalledWith("delete_loadout_preset", {
      key: { championId: 222, mode: "ranked", lane: "bottom" },
    });
    expect(spellsOf("蕾欧娜 · 极地大乱斗"), "the next one's, which deletes nothing").toHaveFocus();
    // The last one gone: the one before it.
    await remove("蕾欧娜 · 极地大乱斗");
    expect(spellsOf("阿狸 · 海克斯大乱斗")).toHaveFocus();
    // None left: the section's own tab, where Tab and Esc still reach the dialog.
    await remove("阿狸 · 海克斯大乱斗");
    expect(within(dialog).getByRole("tab", { name: zhCN["settings.setups"] })).toHaveFocus();
  });

  it("asks once more and deletes nothing while Enter is held on the delete button", async () => {
    const user = userEvent.setup();
    const { call, list } = await openSetups();
    const jinx = row(list, "金克丝 · 排位 · 下路");
    within(jinx).getByRole("button", { name: zhCN["setups.delete"] }).focus();
    // Held down, the key repeats: only its first press counts.
    await user.keyboard("{Enter>5}");
    await user.keyboard("{/Enter}");
    expect(within(jinx).getByRole("button", { name: zhCN["setups.confirmDelete"] })).toHaveFocus();
    expect(call).not.toHaveBeenCalledWith("delete_loadout_preset", expect.anything());
    expect(within(list).getAllByRole("listitem")).toHaveLength(3);
  });

  it("gives the focus back to 保存 when new spells are refused", async () => {
    const user = userEvent.setup();
    const { call, list } = await openSetups();
    const leona = () => row(list, "蕾欧娜 · 极地大乱斗");
    await user.click(within(leona()).getByRole("button", { name: zhCN["setups.spells"] }));
    const picker = within(leona()).getByRole("group", { name: zhCN["setups.spellsPick"] });
    await user.click(within(picker).getByRole("button", { name: "引燃" }));
    await user.click(within(picker).getByRole("button", { name: "标记" }));
    let refuse: (error: unknown) => void = () => undefined;
    call.mockImplementationOnce(
      (() =>
        new Promise((_, reject) => {
          refuse = reject;
        })) as never,
    );
    const save = within(leona()).getByRole("button", { name: zhCN["common.save"] });
    await user.click(save);
    expect(call).toHaveBeenCalledWith("set_loadout_preset_spells", expect.anything());
    expect(save, "off while the request is out").toBeDisabled();
    // WebView2 takes the focus off a button as it turns disabled; jsdom leaves it there, and a
    // disabled button cannot be blurred. The focus goes to the page's body the way jsdom lets go
    // of it: the element holding it leaves the page.
    const elsewhere = document.body.appendChild(document.createElement("button"));
    elsewhere.focus();
    elsewhere.remove();
    expect(document.body).toHaveFocus();
    refuse({ code: "invalid", message: "not two spells of aram games" });
    await waitFor(() => expect(save).toHaveFocus());
    expect(
      within(leona()).getByRole("group", { name: zhCN["setups.spellsPick"] }),
      "the editor stays open to try again",
    ).toBeVisible();
  });

  it("keeps every delete button off while another request is under way", async () => {
    const user = userEvent.setup();
    const { call, list } = await openSetups();
    const leona = row(list, "蕾欧娜 · 极地大乱斗");
    await user.click(within(leona).getByRole("button", { name: zhCN["setups.delete"] }));
    // Jinx's copy goes out and does not come back while Leona's delete asks once more.
    call.mockImplementationOnce((() => new Promise(() => undefined)) as never);
    const jinx = row(list, "金克丝 · 排位 · 下路");
    await user.click(within(jinx).getByRole("button", { name: zhCN["setups.copy"] }));
    await user.click(within(jinx).getByRole("button", { name: zhCN["setups.copyDo"] }));
    expect(
      within(leona).getByRole("button", { name: zhCN["setups.confirmDelete"] }),
    ).toBeDisabled();
  });

  it("gives the focus back to the button that opened an editor once it closes", async () => {
    const user = userEvent.setup();
    const { list } = await openSetups();
    const leona = () => row(list, "蕾欧娜 · 极地大乱斗");
    const spells = within(leona()).getByRole("button", { name: zhCN["setups.spells"] });
    await user.click(spells);
    await user.click(within(leona()).getByRole("button", { name: zhCN["common.cancel"] }));
    expect(spells, "closed with 取消").toHaveFocus();
    await user.click(spells);
    const picker = within(leona()).getByRole("group", { name: zhCN["setups.spellsPick"] });
    await user.click(within(picker).getByRole("button", { name: "引燃" }));
    await user.click(within(picker).getByRole("button", { name: "标记" }));
    await user.click(within(leona()).getByRole("button", { name: zhCN["common.save"] }));
    await waitFor(() =>
      expect(within(leona()).queryByRole("group", { name: zhCN["setups.spellsPick"] })).toBeNull(),
    );
    expect(spells, "closed by the save").toHaveFocus();

    const jinx = () => row(list, "金克丝 · 排位 · 下路");
    const copy = within(jinx()).getByRole("button", { name: zhCN["setups.copy"] });
    await user.click(copy);
    await user.click(within(jinx()).getByRole("button", { name: zhCN["setups.copyDo"] }));
    expect(
      await within(list).findByRole("listitem", { name: "金克丝 · 匹配 · 下路" }),
    ).toBeVisible();
    expect(copy, "closed by the copy").toHaveFocus();
  });

  it("copies no items to the other modes, where no item set is written", async () => {
    const user = userEvent.setup();
    const { call, list } = await openSetups();
    const jinx = () => row(list, "金克丝 · 排位 · 下路");
    await user.click(within(jinx()).getByRole("button", { name: zhCN["setups.copy"] }));
    const note = "其他模式不写入装备方案，不复制出装。";
    expect(within(jinx()).queryByText(note), "normal games take them").toBeNull();
    const modes = within(jinx()).getByRole("radiogroup", { name: zhCN["setups.copyMode"] });
    await user.click(within(modes).getByRole("radio", { name: zhCN["mode.other"] }));
    expect(within(jinx()).getByText(note)).toBeVisible();
    await user.click(within(jinx()).getByRole("button", { name: zhCN["setups.copyDo"] }));
    expect(call).toHaveBeenCalledWith("copy_loadout_preset", {
      from: { championId: 222, mode: "ranked", lane: "bottom" },
      to: { championId: 222, mode: "other", lane: null },
    });
    const copied = await within(list).findByRole("listitem", { name: "金克丝 · 其他模式" });
    expect(within(copied).getByText(zhCN["setups.noItems"])).toBeVisible();
    expect(icons(copied, "spells")).toEqual(["闪现", "治疗术"]);
  });
});
