import { afterEach, describe, expect, it, vi } from "vitest";

import { HoverCard, setCard } from "./card";
import { h } from "./dom";

/** A champ-select row with winer's line in it, as `decorateRows` leaves it. */
function row(): { row: HTMLElement; line: HTMLElement } {
  const line = h("div", { class: "winer-inline" });
  const host = h("div", { class: "summoner-wrapper visible left" }, line);
  document.body.append(host);
  return { row: host, line };
}

function box(left: number, top: number, width: number, height: number): DOMRect {
  return {
    left,
    top,
    width,
    height,
    right: left + width,
    bottom: top + height,
    x: left,
    y: top,
    toJSON: () => ({}),
  } as DOMRect;
}

function host(): HTMLElement | null {
  return document.querySelector<HTMLElement>(".winer-card");
}

afterEach(() => {
  document.body.replaceChildren();
  vi.restoreAllMocks();
});

describe("hover card", () => {
  it("shows the card of the line under the pointer at once, and goes when the pointer leaves", () => {
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true);

    card.check(line, 10, 10);
    expect(host()?.hidden, "no delay: shown on the first move over the line").toBe(false);
    expect(host()?.textContent).toBe("Ann#1");
    expect(host()?.getAttribute("role")).toBe("tooltip");
    expect(line.getAttribute("title"), "no system tooltip under it").toBeNull();

    card.check(document.body, 900, 600);
    expect(host()?.hidden).toBe(true);
  });

  it("finds the line under Pengu's root, which takes the pointer over parts of the page", () => {
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const overlay = h("div", { id: "pengu-root" });
    document.body.append(overlay);
    Object.defineProperty(document, "elementsFromPoint", {
      configurable: true,
      value: () => [overlay, line, anchor, document.body],
    });
    const card = new HoverCard(document, () => true);

    card.check(overlay, 10, 10);
    expect(host()?.hidden).toBe(false);
    expect(host()?.textContent).toBe("Ann#1");
    Reflect.deleteProperty(document, "elementsFromPoint");
  });

  it("draws a card again only when what it shows changed", () => {
    const { row: anchor, line } = row();
    const build = vi.fn(() => h("p", {}, "Ann#1"));
    setCard(line, "k1", build, anchor);
    const card = new HoverCard(document, () => true);

    card.check(line, 10, 10);
    card.check(line, 12, 11);
    card.sync();
    expect(build, "moving over the same line rewrites nothing").toHaveBeenCalledTimes(1);

    const again = vi.fn(() => h("p", {}, "Ann#1 · 3 连胜"));
    setCard(line, "k2", again, anchor);
    card.sync();
    expect(again).toHaveBeenCalledTimes(1);
    expect(host()?.textContent).toBe("Ann#1 · 3 连胜");
  });

  it("goes away with its line, and when another context draws the page", () => {
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    let draws = true;
    const card = new HoverCard(document, () => draws);

    card.check(line, 10, 10);
    line.remove();
    card.sync();
    expect(host()?.hidden, "the line was taken away").toBe(true);

    const next = row();
    setCard(next.line, "k", () => h("p", {}, "Bo#2"), next.row);
    draws = false;
    card.check(next.line, 10, 10);
    expect(host()?.hidden, "only the drawing context shows it").toBe(true);
  });

  it("is nothing over a line without a card", () => {
    const { line } = row();
    new HoverCard(document, () => true).check(line, 10, 10);
    expect(host()).toBeNull();
  });

  it("sits beside its row, on the left where the right has no room, within the window", () => {
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true);
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(1280);
    vi.spyOn(window, "innerHeight", "get").mockReturnValue(720);

    vi.spyOn(anchor, "getBoundingClientRect").mockReturnValue(box(20, 180, 310, 78));
    card.check(line, 100, 200);
    expect(host()?.style.left, "to the right of the team column").toBe("338px");
    expect(host()?.style.top).toBe("180px");

    card.check(document.body, 900, 600);
    vi.spyOn(anchor, "getBoundingClientRect").mockReturnValue(box(950, 660, 300, 40));
    card.check(line, 1000, 670);
    const left = Number.parseFloat(host()?.style.left ?? "");
    const top = Number.parseFloat(host()?.style.top ?? "");
    expect(left, "on the left of a row at the right edge").toBe(950 - 8 - 300);
    expect(top + 200, "kept inside the window").toBeLessThanOrEqual(720 - 8);
  });
});
