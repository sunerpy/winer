import { afterEach, describe, expect, it, vi } from "vitest";

import { GRACE_MS, HoverCard, SWITCH_MS, setCard } from "./card";
import { h } from "./dom";
import { onRowControl } from "./team";

/** A champ-select row with winer's line in it, as `decorateRows` leaves it. */
function row(): { row: HTMLElement; line: HTMLElement } {
  const line = h("div", { class: "winer-inline" });
  const host = h("div", { class: "summoner-wrapper visible left" }, line);
  document.body.append(host);
  return { row: host, line };
}

/** A party row whose details column is drawn as the 16.19 client draws it (docs/platform-notes.md),
 *  winer's line at its end. Beside the column, controls in the forms `ROW_CONTROLS` guesses, none
 *  of them measured on the client: a trade button, its spells made a button, a swap icon, and a
 *  custom element of the client's whose tag names a button, one the list does not name. The
 *  container around them all has the class `container`. `part` finds what is in the row. */
function clientRow(container = "summoner-container expanded"): {
  row: HTMLElement;
  part: (selector: string) => HTMLElement;
} {
  const party = h("div", { class: "party visible" });
  party.innerHTML = `
    <div class="summoner-wrapper visible left"><div class="summoner-object left">
      <div class="summoner-container-wrapper"><div class="${container}">
        <div class="champion-icon"></div>
        <div class="player-details">
          <div class="summoner-name"><span class="name-text"><div class="player-name-wrapper">Ann</div></span></div>
          <div class="winer-inline" data-winer-puuid="ann"><span class="winer-line"><span class="winer-pill">近20场 60%</span></span></div>
        </div>
        <button class="trade">⇄</button>
        <div class="summoner-spells" role="button"><img class="spell" alt=""></div>
        <div class="pick-order-swap-icon"><span class="glyph"></span></div>
        <lol-uikit-flat-button-tertiary class="reroll"><span class="label">↻</span></lol-uikit-flat-button-tertiary>
      </div></div>
    </div></div>`;
  document.body.append(party);
  const found = party.querySelector<HTMLElement>(".summoner-wrapper");
  if (!found) throw new Error("no row");
  const part = (selector: string) => {
    const element = found.querySelector<HTMLElement>(selector);
    if (!element) throw new Error(`no ${selector} in the row`);
    return element;
  };
  return { row: found, part };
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

/** A card's control, by what it does: `pin` or `close`; the first one, or the one in `card`. */
function control(action: string, card: ParentNode = document): HTMLElement | null {
  return card.querySelector<HTMLElement>(`[data-winer-card-action="${action}"]`);
}

function click(element: Element, x = 0, y = 0): void {
  element.dispatchEvent(
    new MouseEvent("click", { bubbles: true, cancelable: true, clientX: x, clientY: y }),
  );
}

/** What each card on screen shows, and whether it is pinned. */
function shown(): string[] {
  return [...document.querySelectorAll<HTMLElement>(".winer-card")]
    .filter((card) => !card.hidden)
    .map(
      (card) =>
        `${card.querySelector("p")?.textContent ?? ""}${card.classList.contains("winer-card--pinned") ? " (pinned)" : ""}`,
    );
}

afterEach(() => {
  document.body.replaceChildren();
  vi.restoreAllMocks();
  vi.useRealTimers();
  Reflect.deleteProperty(document, "elementsFromPoint");
});

describe("hover card", () => {
  it("shows the card of the line under the pointer at once, and goes when the pointer leaves", () => {
    vi.useFakeTimers();
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true);

    card.check(line, 10, 10);
    expect(host()?.hidden, "no delay: shown on the first move over the line").toBe(false);
    expect(host()?.querySelector("p")?.textContent).toBe("Ann#1");
    expect(host()?.getAttribute("role")).toBe("tooltip");
    expect(line.getAttribute("title"), "no system tooltip under it").toBeNull();

    card.check(document.body, 900, 600);
    vi.advanceTimersByTime(GRACE_MS);
    expect(host()?.hidden).toBe(true);
  });

  it("stays while the pointer crosses from its line into it, and goes a moment after it leaves both", () => {
    vi.useFakeTimers();
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true);

    card.check(line, 10, 10);
    card.check(anchor, 200, 10);
    vi.advanceTimersByTime(GRACE_MS - 100);
    expect(host()?.hidden, "on its way over the row to the card").toBe(false);
    card.check(host(), 340, 20);
    vi.advanceTimersByTime(5000);
    expect(host()?.hidden, "the pointer is on the card").toBe(false);

    card.check(document.body, 900, 600);
    vi.advanceTimersByTime(GRACE_MS - 1);
    expect(host()?.hidden).toBe(false);
    vi.advanceTimersByTime(1);
    expect(host()?.hidden).toBe(true);
  });

  it("is pinned with its pin button, and stays then until it is closed", () => {
    vi.useFakeTimers();
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true);
    const stop = card.start();

    card.check(line, 10, 10);
    expect(control("close"), "nothing to close before it is pinned").toBeNull();
    const pin = control("pin");
    expect(pin?.getAttribute("aria-label")).toBe("固定卡片");
    expect(pin?.getAttribute("aria-pressed")).toBe("false");
    pin?.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    expect(host()?.hidden, "a press on the card is not a press elsewhere").toBe(false);
    if (pin) click(pin);
    expect(shown()).toEqual(["Ann#1 (pinned)"]);
    expect(control("pin")?.getAttribute("aria-pressed")).toBe("true");
    expect(control("pin")?.getAttribute("aria-label")).toBe("取消固定");
    expect(control("close")?.getAttribute("aria-label")).toBe("关闭");

    card.check(document.body, 900, 600);
    vi.advanceTimersByTime(5000);
    document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    document.dispatchEvent(new Event("scroll"));
    window.dispatchEvent(new Event("blur"));
    expect(shown(), "through the pointer leaving, a press, a scroll and a screenshot").toEqual([
      "Ann#1 (pinned)",
    ]);

    const close = control("close");
    if (close) click(close);
    expect(shown()).toEqual([]);
    stop();
  });

  it("with one pinned, shows another line's card beside it, and pins that one in its place", () => {
    vi.useFakeTimers();
    const a = row();
    const b = row();
    setCard(a.line, "a", () => h("p", {}, "Ann#1"), a.row);
    setCard(b.line, "b", () => h("p", {}, "Bo#2"), b.row);
    const card = new HoverCard(document, () => true);
    const stop = card.start();

    card.check(a.line, 10, 10);
    const pin = control("pin");
    if (pin) click(pin);
    card.check(a.line, 10, 10);
    expect(shown(), "no second card of the one pinned").toEqual(["Ann#1 (pinned)"]);
    card.check(b.line, 10, 100);
    expect(shown()).toEqual(["Ann#1 (pinned)", "Bo#2"]);

    const other = [...document.querySelectorAll<HTMLElement>(".winer-card")].find(
      (element) => !element.classList.contains("winer-card--pinned") && !element.hidden,
    );
    const pinOther = other ? control("pin", other) : null;
    if (pinOther) click(pinOther);
    expect(shown()).toEqual(["Bo#2 (pinned)"]);
    stop();
  });

  it("unpinned, is a hover card again, gone once the pointer leaves", () => {
    vi.useFakeTimers();
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true);
    const stop = card.start();

    card.check(line, 10, 10);
    const pin = control("pin");
    if (pin) click(pin);
    const unpin = control("pin");
    if (unpin) click(unpin);
    expect(shown()).toEqual(["Ann#1"]);
    expect(control("close")).toBeNull();
    card.check(document.body, 900, 600);
    vi.advanceTimersByTime(GRACE_MS);
    expect(shown()).toEqual([]);
    stop();
  });

  it("pinned, follows what its line shows, and goes with its line or the drawing role", () => {
    const { row: anchor, line } = row();
    setCard(line, "k1", () => h("p", {}, "Ann#1"), anchor);
    let draws = true;
    const card = new HoverCard(document, () => draws);
    const stop = card.start();

    card.check(line, 10, 10);
    const pin = control("pin");
    if (pin) click(pin);
    setCard(line, "k2", () => h("p", {}, "Ann#1 · 3 连胜"), anchor);
    card.sync();
    expect(shown()).toEqual(["Ann#1 · 3 连胜 (pinned)"]);
    expect(control("pin")?.getAttribute("aria-pressed")).toBe("true");
    line.remove();
    card.sync();
    expect(shown(), "its line went").toEqual([]);

    const next = row();
    setCard(next.line, "k", () => h("p", {}, "Bo#2"), next.row);
    card.check(next.line, 10, 10);
    const pinNext = control("pin");
    if (pinNext) click(pinNext);
    draws = false;
    card.sync();
    expect(shown(), "another context draws the page").toEqual([]);
    stop();
  });

  it("takes the pointer and a click on its controls under Pengu's root", () => {
    vi.useFakeTimers();
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const overlay = h("div", { id: "pengu-root" });
    document.body.append(overlay);
    const card = new HoverCard(document, () => true);
    const stop = card.start();
    card.check(line, 10, 10);
    const pin = control("pin");
    Object.defineProperty(document, "elementsFromPoint", {
      configurable: true,
      value: () => [overlay, pin, host(), document.body],
    });

    card.check(overlay, 350, 20);
    vi.advanceTimersByTime(GRACE_MS * 2);
    expect(shown(), "the pointer is on the card, under the root").toEqual(["Ann#1"]);
    click(overlay, 350, 20);
    expect(shown()).toEqual(["Ann#1 (pinned)"]);
    stop();
  });

  it("opens the player's history from its foot as a click on its line does, and makes way for it", () => {
    vi.useFakeTimers();
    const { row: anchor, line } = row();
    setCard(
      line,
      "k",
      () =>
        h(
          "div",
          {},
          h("p", {}, "Ann#1"),
          h("div", { class: "winer-card-foot" }, "点击查看完整战绩"),
        ),
      anchor,
    );
    const clicks = vi.fn();
    line.addEventListener("click", clicks);
    const card = new HoverCard(document, () => true);
    const stop = card.start();

    card.check(line, 10, 10);
    const foot = document.querySelector(".winer-card .winer-card-foot");
    if (foot) click(foot);
    expect(clicks, "the line's own click opens the history").toHaveBeenCalledTimes(1);
    expect(shown()).toEqual([]);
    card.check(line, 10, 10);
    expect(shown(), "it makes way for the history, as after a press on the line").toEqual([]);

    card.check(document.body, 900, 600);
    card.check(line, 10, 10);
    const pin = control("pin");
    if (pin) click(pin);
    const pinnedFoot = document.querySelector(".winer-card--pinned .winer-card-foot");
    if (pinnedFoot) click(pinnedFoot);
    expect(clicks).toHaveBeenCalledTimes(2);
    expect(shown(), "a pinned card stays").toEqual(["Ann#1 (pinned)"]);
    stop();
  });

  it("makes way for what a press on its line opens, until the pointer leaves the line", () => {
    vi.useFakeTimers();
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true);
    const stop = card.start();

    card.check(line, 10, 10);
    line.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    expect(shown()).toEqual([]);
    card.check(line, 11, 10);
    expect(shown(), "not back over the history card the press opened").toEqual([]);
    card.check(document.body, 900, 600);
    card.check(line, 10, 10);
    expect(shown(), "the pointer left the line and came back").toEqual(["Ann#1"]);
    stop();
  });

  it("unpinned, is kept by the pointer over it but lets a press through it reach the client", () => {
    vi.useFakeTimers();
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const grid = h("div", { class: "champion-grid" });
    document.body.append(grid);
    const card = new HoverCard(document, () => true);
    const stop = card.start();

    card.check(line, 10, 10);
    const drawn = host();
    if (drawn) vi.spyOn(drawn, "getBoundingClientRect").mockReturnValue(box(338, 180, 300, 200));
    // The card's face takes no pointer (style.css): over it, the client's grid is the target.
    card.check(grid, 400, 250);
    vi.advanceTimersByTime(GRACE_MS * 3);
    expect(shown(), "the pointer is over the card").toEqual(["Ann#1"]);
    grid.dispatchEvent(
      new PointerEvent("pointerdown", { bubbles: true, clientX: 400, clientY: 250 }),
    );
    expect(shown(), "the press went to the client: the card makes way").toEqual([]);
    stop();
  });

  it("pinned, follows its player onto a row drawn again", () => {
    const first = row();
    setCard(first.line, "k1", () => h("p", {}, "Ann#1"), first.row, "cell:3");
    const card = new HoverCard(document, () => true);
    const stop = card.start();
    card.check(first.line, 10, 10);
    const pin = control("pin");
    if (pin) click(pin);

    first.row.remove();
    const again = row();
    setCard(again.line, "k2", () => h("p", {}, "Ann#1 · 3 连胜"), again.row, "cell:3");
    card.sync();
    expect(shown(), "the same player's row, drawn again").toEqual(["Ann#1 · 3 连胜 (pinned)"]);
    card.check(again.line, 10, 10);
    expect(shown(), "no second card of the one pinned").toEqual(["Ann#1 · 3 连胜 (pinned)"]);

    again.row.remove();
    const other = row();
    setCard(other.line, "k", () => h("p", {}, "Bo#2"), other.row, "cell:4");
    card.sync();
    expect(shown(), "another player's row: the pin goes with its own").toEqual([]);
    stop();
  });

  it("unpinned, is not hidden by the grace of the card it took the place of", () => {
    vi.useFakeTimers();
    const a = row();
    const b = row();
    setCard(a.line, "a", () => h("p", {}, "Ann#1"), a.row);
    setCard(b.line, "b", () => h("p", {}, "Bo#2"), b.row);
    const card = new HoverCard(document, () => true);
    const stop = card.start();
    card.check(a.line, 10, 10);
    const pin = control("pin");
    if (pin) click(pin);
    card.check(b.line, 10, 100);
    const pinned = document.querySelector<HTMLElement>(".winer-card--pinned");
    // On the pinned card, the hover card's grace runs.
    if (pinned) card.check(pinned, 350, 20);
    vi.advanceTimersByTime(100);
    const unpin = pinned ? control("pin", pinned) : null;
    if (unpin) click(unpin);
    vi.advanceTimersByTime(GRACE_MS);
    expect(shown()).toEqual(["Ann#1"]);
    stop();
  });

  it("closes, pinned card and all, when the context stops drawing the page", () => {
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true);
    const stop = card.start();
    card.check(line, 10, 10);
    const pin = control("pin");
    if (pin) click(pin);
    card.close();
    expect(shown()).toEqual([]);
    expect(document.querySelectorAll(".winer-card--pinned")).toHaveLength(0);
    stop();
  });

  it("names its controls in the client's language", () => {
    const { row: anchor, line } = row();
    setCard(line, "k", () => h("p", {}, "Ann#1"), anchor);
    const card = new HoverCard(document, () => true, { language: () => "en" });
    const stop = card.start();
    card.check(line, 10, 10);
    expect(control("pin")?.getAttribute("aria-label")).toBe("Pin the card");
    const pin = control("pin");
    if (pin) click(pin);
    expect(control("pin")?.getAttribute("aria-label")).toBe("Unpin");
    expect(control("close")?.getAttribute("aria-label")).toBe("Close");
    stop();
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
    expect(host()?.querySelector("p")?.textContent).toBe("Ann#1");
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
    expect(host()?.querySelector("p")?.textContent).toBe("Ann#1 · 3 连胜");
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

  it("shows a teammate's card wherever the pointer is on their row, the line too, but not on the client's own controls in it", () => {
    vi.useFakeTimers();
    const { row: whole, part } = clientRow();
    setCard(whole, "k", () => h("p", {}, "Ann#1"), whole);
    const card = new HoverCard(document, () => true, { onControl: onRowControl });

    for (const target of [
      part(".player-name-wrapper"),
      part(".champion-icon"),
      part(".summoner-container"),
      whole,
      part(".winer-pill"),
    ]) {
      card.hide();
      card.check(target, 10, 10);
      expect(shown(), `on ${target.className}`).toEqual(["Ann#1"]);
    }
    for (const target of [
      part(".trade"),
      part(".spell"),
      part(".pick-order-swap-icon .glyph"),
      part(".reroll .label"),
    ]) {
      card.hide();
      card.check(target, 200, 10);
      expect(shown(), `the client's own: ${target.className}`).toEqual([]);
    }

    // Shown, it goes a moment after the pointer reaches one of them, as after leaving the row.
    card.check(part(".player-name-wrapper"), 10, 10);
    card.check(part(".trade"), 200, 10);
    vi.advanceTimersByTime(GRACE_MS - 1);
    expect(shown()).toEqual(["Ann#1"]);
    vi.advanceTimersByTime(1);
    expect(shown()).toEqual([]);
  });

  it("makes way for a press on the row until the pointer leaves it, not for one on the client's control in it", () => {
    vi.useFakeTimers();
    const { row: whole, part } = clientRow();
    setCard(whole, "k", () => h("p", {}, "Ann#1"), whole);
    const card = new HoverCard(document, () => true, { onControl: onRowControl });
    const stop = card.start();

    card.check(part(".player-name-wrapper"), 10, 10);
    part(".trade").dispatchEvent(new Event("pointerdown", { bubbles: true }));
    card.check(part(".champion-icon"), 40, 10);
    expect(shown(), "the client's button had the press: the row's card comes back").toEqual([
      "Ann#1",
    ]);

    part(".summoner-container").dispatchEvent(new Event("pointerdown", { bubbles: true }));
    expect(shown()).toEqual([]);
    card.check(part(".player-name-wrapper"), 12, 10);
    expect(shown(), "anywhere on the row: what the press opened is there").toEqual([]);
    card.check(document.body, 900, 600);
    card.check(part(".player-name-wrapper"), 10, 10);
    expect(shown(), "the pointer left the row and came back").toEqual(["Ann#1"]);
    stop();
  });

  it("finds the row under Pengu's root, but not where one of the client's controls in it is on top", () => {
    const { row: whole, part } = clientRow();
    setCard(whole, "k", () => h("p", {}, "Ann#1"), whole);
    const overlay = h("div", { id: "pengu-root" });
    document.body.append(overlay);
    let under: Element[] = [];
    Object.defineProperty(document, "elementsFromPoint", {
      configurable: true,
      value: () => [overlay, ...under, document.body],
    });
    const card = new HoverCard(document, () => true, { onControl: onRowControl });

    under = [part(".trade"), part(".summoner-container"), whole];
    card.check(overlay, 200, 10);
    expect(shown(), "the trade button is on top").toEqual([]);
    under = [part(".champion-icon"), part(".summoner-container"), whole];
    card.check(overlay, 40, 10);
    expect(shown()).toEqual(["Ann#1"]);
  });

  it("takes no container of the name or the line for one of the client's controls, whatever its class mentions", () => {
    for (const container of [
      "summoner-container trade-enabled",
      "summoner-container show-swap-button",
      "summoner-container dropdown-open",
    ]) {
      document.body.replaceChildren();
      const { row: whole, part } = clientRow(container);
      setCard(whole, "k", () => h("p", {}, "Ann#1"), whole);
      const card = new HoverCard(document, () => true, { onControl: onRowControl });
      for (const target of [
        part(".player-name-wrapper"),
        part(".winer-pill"),
        part(".champion-icon"),
        part(".summoner-container"),
      ]) {
        card.hide();
        card.check(target, 10, 10);
        expect(shown(), `${container}: on ${target.className}`).toEqual(["Ann#1"]);
      }
      card.hide();
      card.check(part(".trade"), 200, 10);
      expect(shown(), `${container}: the trade button is still the client's`).toEqual([]);
    }
  });

  it("after a press on the row, shows no card while the pointer stays on the row, over its controls too", () => {
    const { row: whole, part } = clientRow();
    setCard(whole, "k", () => h("p", {}, "Ann#1"), whole);
    const card = new HoverCard(document, () => true, { onControl: onRowControl });
    const stop = card.start();

    card.check(part(".player-name-wrapper"), 10, 10);
    part(".player-name-wrapper").dispatchEvent(new Event("pointerdown", { bubbles: true }));
    for (const target of [
      part(".trade"),
      part(".spell"),
      part(".champion-icon"),
      part(".player-name-wrapper"),
    ]) {
      card.check(target, 20, 10);
      expect(shown(), `over ${target.className}: what the press opened is there`).toEqual([]);
    }
    card.check(document.body, 900, 600);
    card.check(part(".champion-icon"), 40, 10);
    expect(shown(), "the pointer left the row and came back").toEqual(["Ann#1"]);
    stop();
  });

  it("keeps a card while the pointer crosses the next row on its way into it", () => {
    vi.useFakeTimers();
    const a = clientRow();
    const b = clientRow();
    setCard(a.row, "a", () => h("p", {}, "Ann#1"), a.row);
    setCard(b.row, "b", () => h("p", {}, "Bo#2"), b.row);
    const card = new HoverCard(document, () => true, { onControl: onRowControl });

    // Ann's row at y 180–258, Bo's below it; Ann's card beside hers (x 338–638, y 180–380), as
    // "sits beside its row" places it.
    card.check(a.part(".player-name-wrapper"), 100, 200);
    const drawn = host();
    if (drawn) vi.spyOn(drawn, "getBoundingClientRect").mockReturnValue(box(338, 180, 300, 200));
    // Down and to the right, towards the card's foot: over Bo's champion, then his row's empty part.
    card.check(b.part(".champion-icon"), 180, 262);
    card.check(b.part(".summoner-container"), 270, 330);
    expect(shown(), "on its way into Ann's card").toEqual(["Ann#1"]);
    vi.advanceTimersByTime(SWITCH_MS - 1);
    // Over the card's face, which lets the pointer through to the client.
    card.check(document.body, 345, 365);
    vi.advanceTimersByTime(GRACE_MS * 3);
    expect(shown(), "the pointer reached the card").toEqual(["Ann#1"]);
  });

  it("shows the next row's card at once when the pointer goes onto it away from the card, or once it rests there", () => {
    vi.useFakeTimers();
    const a = clientRow();
    const b = clientRow();
    setCard(a.row, "a", () => h("p", {}, "Ann#1"), a.row);
    setCard(b.row, "b", () => h("p", {}, "Bo#2"), b.row);
    const card = new HoverCard(document, () => true, { onControl: onRowControl });

    card.check(a.part(".player-name-wrapper"), 100, 200);
    const drawn = host();
    if (drawn) vi.spyOn(drawn, "getBoundingClientRect").mockReturnValue(box(338, 180, 300, 200));
    card.check(b.part(".player-name-wrapper"), 100, 280);
    expect(shown(), "straight down onto Bo's row").toEqual(["Bo#2"]);

    const again = new HoverCard(document, () => true, { onControl: onRowControl });
    card.hide();
    again.check(a.part(".player-name-wrapper"), 100, 200);
    const next = [...document.querySelectorAll<HTMLElement>(".winer-card")].find(
      (one) => !one.hidden,
    );
    if (next) vi.spyOn(next, "getBoundingClientRect").mockReturnValue(box(338, 180, 300, 200));
    again.check(b.part(".champion-icon"), 180, 262);
    expect(shown(), "on its way into Ann's card").toEqual(["Ann#1"]);
    vi.advanceTimersByTime(SWITCH_MS - 1);
    expect(shown()).toEqual(["Ann#1"]);
    vi.advanceTimersByTime(1);
    expect(shown(), "the pointer rests on Bo's row").toEqual(["Bo#2"]);
  });

  it("is nothing over a line without a card", () => {
    const { line } = row();
    new HoverCard(document, () => true).check(line, 10, 10);
    expect(host()).toBeNull();
  });

  it("sits beside its row, on the left where the right has no room, within the window", () => {
    vi.useFakeTimers();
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
    vi.advanceTimersByTime(GRACE_MS);
    vi.spyOn(anchor, "getBoundingClientRect").mockReturnValue(box(950, 660, 300, 40));
    card.check(line, 1000, 670);
    const left = Number.parseFloat(host()?.style.left ?? "");
    const top = Number.parseFloat(host()?.style.top ?? "");
    expect(left, "on the left of a row at the right edge").toBe(950 - 8 - 300);
    expect(top + 200, "kept inside the window").toBeLessThanOrEqual(720 - 8);
  });
});
