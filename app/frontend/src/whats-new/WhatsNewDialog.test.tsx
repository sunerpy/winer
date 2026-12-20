// 新功能介绍's dialog on its own: paging by button, rail and arrow key, the rail's ticks, the last
// page's 完成, every way out, and 去看看.
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../lib/demo";
import { zhCN } from "../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../lib/store";
import { releaseOf, type ReleaseNotes } from "./releases";
import { WhatsNewDialog, type WhatsNewDialogProps } from "./WhatsNewDialog";

// This fixture exercises the original seven-page tour, including its specific destinations.
const RELEASE = releaseOf("0.0.29") as ReleaseNotes;
const TOTAL = RELEASE.highlights.length + 1;

async function open(props: Partial<WhatsNewDialogProps> = {}) {
  const store = new AppStore(demoBackend());
  await store.start();
  const onLeave = vi.fn();
  const onGo = vi.fn();
  const onReleases = vi.fn();
  render(
    <StoreContext value={store}>
      <WhatsNewDialog
        releases={[RELEASE]}
        title={`winer ${RELEASE.version} 新功能`}
        earlier={false}
        current={RELEASE.version}
        start={0}
        againHint
        onLeave={onLeave}
        onGo={onGo}
        onReleases={onReleases}
        {...props}
      />
    </StoreContext>,
  );
  const dialog = screen.getByRole("dialog", { name: `winer ${RELEASE.version} 新功能` });
  return { dialog, onLeave, onGo, onReleases, user: userEvent.setup() };
}

const rail = (dialog: HTMLElement) =>
  within(within(dialog).getByRole("navigation", { name: zhCN["whatsNew.list"] })).getAllByRole(
    "button",
  );

describe("新功能介绍", () => {
  it("opens on the first highlight, its focus on 下一个, every page in the rail", async () => {
    const { dialog } = await open();
    expect(within(dialog).getByText(`1 / ${TOTAL}`)).toBeVisible();
    expect(within(dialog).getByRole("button", { name: zhCN["whatsNew.next"] })).toHaveFocus();
    expect(within(dialog).getByRole("button", { name: zhCN["whatsNew.previous"] })).toBeDisabled();
    expect(rail(dialog)).toHaveLength(TOTAL);
    expect(rail(dialog)[0]).toHaveAttribute("aria-current", "step");
    expect(within(dialog).getByText(zhCN["whatsNew.thisUpdate"])).toBeVisible();
    expect(
      within(dialog).getByRole("heading", { name: zhCN["wn.0029.pills.title"] }),
    ).toBeVisible();
    expect(within(dialog).getByRole("img", { name: zhCN["wn.0029.pills.title"] })).toBeVisible();
    expect(within(dialog).getByText(zhCN["whatsNew.again"])).toBeVisible();
  });

  it("pages with its buttons, the rail and the arrow keys, ticking the pages left", async () => {
    const { dialog, user } = await open();
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.next"] }));
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.next"] }));
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(within(dialog).getByText(`4 / ${TOTAL}`)).toBeVisible();
    expect(
      within(dialog).getByRole("heading", { name: zhCN["wn.0029.sideBySide.title"] }),
    ).toBeVisible();
    const [first, second, third, fourth] = rail(dialog);
    for (const item of [first, second, third])
      expect(
        within(item as HTMLElement).getByRole("img", { name: zhCN["whatsNew.seen"] }),
      ).toBeTruthy();
    expect(
      within(fourth as HTMLElement).queryByRole("img", { name: zhCN["whatsNew.seen"] }),
    ).toBeNull();
    fireEvent.keyDown(window, { key: "ArrowLeft" });
    expect(within(dialog).getByText(`3 / ${TOTAL}`)).toBeVisible();
    await user.click(rail(dialog).at(-1) as HTMLElement);
    expect(within(dialog).getByText(`${TOTAL} / ${TOTAL}`)).toBeVisible();
  });

  it("ticks an experimental page left in place of its 实验 badge, for the rail's room", async () => {
    // No highlight of this version is experimental: one stands in for a version with one.
    const at = 2;
    const release: ReleaseNotes = {
      ...RELEASE,
      highlights: RELEASE.highlights.map((highlight, index) =>
        index === at ? { ...highlight, experimental: true } : highlight,
      ),
    };
    const { dialog, user } = await open({ releases: [release], start: at });
    const entry = () => rail(dialog)[at] as HTMLElement;
    expect(within(entry()).getByText(zhCN["whatsNew.experimental"])).toBeVisible();
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.next"] }));
    expect(within(entry()).getByRole("img", { name: zhCN["whatsNew.seen"] })).toBeTruthy();
    expect(within(entry()).queryByText(zhCN["whatsNew.experimental"])).toBeNull();
  });

  it("ends on the other improvements, whose 下一个 is 完成", async () => {
    const { dialog, onLeave, onGo, user } = await open({ start: TOTAL - 1 });
    expect(within(dialog).getByText(zhCN["wn.0029.champSelect.title"])).toBeVisible();
    expect(within(dialog).queryByRole("button", { name: zhCN["whatsNew.next"] })).toBeNull();
    const gos = within(dialog).getAllByRole("button", { name: zhCN["whatsNew.go"] });
    expect(gos).toHaveLength(RELEASE.improvements.filter((item) => item.target).length);
    await user.click(gos[0] as HTMLElement);
    expect(onGo).toHaveBeenCalledWith(RELEASE.improvements[0]?.target, TOTAL - 1, TOTAL);
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.done"] }));
    expect(onLeave).toHaveBeenLastCalledWith(TOTAL - 1, TOTAL, "done");
  });

  it("closes by ✕, Esc and the scrim on the page it was on", async () => {
    const { dialog, onLeave, user } = await open({ start: 2 });
    await user.click(within(dialog).getByRole("button", { name: zhCN["common.close"] }));
    expect(onLeave).toHaveBeenLastCalledWith(2, TOTAL, "close");
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(onLeave).toHaveBeenCalledTimes(2);
    fireEvent.click(screen.getByTestId("dialog-scrim"));
    expect(onLeave).toHaveBeenCalledTimes(3);
  });

  it("goes to a highlight's place, and opens the full release notes", async () => {
    const { dialog, onGo, onReleases, user } = await open({ start: 1 });
    expect(
      within(dialog).getByText(
        [zhCN["nav.live"], zhCN["details.title"], zhCN["details.hotkey"]].join(" › "),
      ),
    ).toBeVisible();
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.go"] }));
    expect(onGo).toHaveBeenCalledWith(RELEASE.highlights[1]?.target, 1, TOTAL);
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.releases"] }));
    expect(onReleases).toHaveBeenCalled();
  });

  it("groups skipped versions newest first, and points older ones to the release page", async () => {
    const older: ReleaseNotes = {
      ...RELEASE,
      version: "0.0.27",
      date: "11-30",
      improvements: [],
      highlights: RELEASE.highlights.slice(0, 2),
    };
    const { dialog } = await open({
      releases: [RELEASE, older],
      title: `winer ${RELEASE.version} 新功能`,
      earlier: true,
      start: TOTAL,
    });
    expect(rail(dialog)).toHaveLength(TOTAL + 2);
    expect(within(dialog).getByText("11-30")).toBeVisible();
    expect(within(dialog).getByText(zhCN["whatsNew.earlier"])).toBeVisible();
    // An older version's page carries its version instead of 新功能.
    expect(within(dialog).getByText("0.0.27", { selector: "[data-tone]" })).toBeVisible();
  });
});
