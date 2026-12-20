// A jump's light on a row kept folded in a section (`data-fold="closed"`): the section opens first,
// for the row asked for and for a fallback alike.
import { afterEach, describe, expect, it } from "vitest";

import { UNFOLD_EVENT, spotlight } from "./spotlight";

/** A folded section holding a row `data-setting="<id>"`, which opens on `UNFOLD_EVENT` as the Live
 *  page's 对局页设置 does. */
function foldedRow(id: string): { fold: HTMLElement; row: HTMLElement } {
  const fold = document.createElement("div");
  fold.dataset.fold = "closed";
  fold.addEventListener(UNFOLD_EVENT, () => {
    fold.dataset.fold = "open";
  });
  const row = document.createElement("div");
  row.dataset.setting = id;
  fold.append(row);
  document.body.append(fold);
  return { fold, row };
}

/** Resolves once `spotlight` lit something or gave up. */
function jump(spot: string | readonly string[]) {
  return new Promise<{ fallback: string | null; missing: boolean }>((resolve) => {
    let fallback: string | null = null;
    spotlight(spot, {
      onFallback: (name) => {
        fallback = name;
      },
      onMissing: () => resolve({ fallback, missing: true }),
    });
    const check = () => {
      if (document.querySelector("[data-spotlit]")) resolve({ fallback, missing: false });
      else requestAnimationFrame(check);
    };
    requestAnimationFrame(check);
  });
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("a jump into a folded section", () => {
  it("opens the section and lights the row asked for", async () => {
    const { fold, row } = foldedRow("general.postGame");
    const result = await jump("general.postGame");
    expect(result.missing).toBe(false);
    expect(fold.dataset.fold).toBe("open");
    expect(row.dataset.spotlit).toBe("on");
  });

  it("opens the section for a fallback too, and lights it once it is drawn", async () => {
    const { fold, row } = foldedRow("general.postGame");
    const result = await jump(["general.postGameHide", "general.postGame"]);
    expect(result, "the fallback lit, not given up on").toEqual({
      fallback: "general.postGame",
      missing: false,
    });
    expect(fold.dataset.fold).toBe("open");
    expect(row.dataset.spotlit).toBe("on");
  });

  it("still gives up where nothing to light is drawn", async () => {
    const result = await jump(["general.postGameHide", "general.postGame"]);
    expect(result).toEqual({ fallback: null, missing: true });
  });
});
