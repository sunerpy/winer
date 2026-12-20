// A player's card beside their row while the pointer is on it: champ select's party rows, the line
// under each teammate's name included, and the rows of its fallback panel (`team.ts`). Shown at
// once, unlike the system tooltip a `title` gives, which waits about a second; a click on the row
// (the history card, `history.ts`) works as before.

import type { Language } from "@winer/shared";

import { pointerTarget } from "./dom";
import { text } from "./i18n";

/** On an element with a card: its card is registered (`setCard`). */
export const CARD_ATTRIBUTE = "data-winer-card";
const CARD_SELECTOR = `[${CARD_ATTRIBUTE}]`;
/** The card's width in `style.css`, and about its height, for placing it before it is laid out. */
const WIDTH = 300;
const ESTIMATED_HEIGHT = 200;
/** Between the card and what it sits beside, and between the card and the window's edges. */
const GAP = 8;
const MARGIN = 8;
/** The new cards use full-width rows for the details. Leave the skin name and the action bar
 *  beneath it clear in a 1280×720 select, as far as the position of the row allows. */
const PICKER_SPACE = 188;
/** How long a card stays once the pointer has left its row and the card, so that the pointer can
 *  cross from the row into it. */
export const GRACE_MS = 300;
/** How long a card stays while the pointer, on its way into it, is on another element with a card
 *  (the next teammate's row, crossed on the way down to the card's foot): the other's card shows
 *  once the pointer rests there that long, or at once when it moves on away from the card. */
export const SWITCH_MS = 150;
/** Room above and below the card's near edge that still counts as the pointer heading into it. */
const AIM_SLACK = 24;
/** How many of the pointer's latest points are kept: the oldest says where it heads, as a menu
 *  reads a pointer's aim, so that one step straight down on the way does not count. */
const TRAIL = 3;

interface Point {
  x: number;
  y: number;
}

/** Whether `p` is strictly inside the triangle `a`, `b`, `c`: never at `a` itself. */
function inside(p: Point, a: Point, b: Point, c: Point): boolean {
  const side = (u: Point, v: Point) => (v.x - u.x) * (p.y - u.y) - (v.y - u.y) * (p.x - u.x);
  const [one, two, three] = [side(a, b), side(b, c), side(c, a)];
  return (one > 0 && two > 0 && three > 0) || (one < 0 && two < 0 && three < 0);
}

/** What the card's owner gives it: the language of its controls, and whether a part of an element
 *  with a card is on what is the page's own to act on in it (champ select's rows, `onRowControl` in
 *  `team.ts`): the pointer there shows no card, its own hover being the page's, and a press there
 *  is not one on the element. Without it, every part of the element is the element's. */
export interface CardOptions {
  language?: () => Language;
  onControl?: (part: Element, element: Element) => boolean;
}

interface Card {
  /** What the card shows, so an unchanged card is not drawn again. */
  key: string;
  build: () => HTMLElement;
  /** What the card goes beside: the player's whole row. */
  anchor: Element;
  /** Whose card it is, across the element being drawn again (a seat's cell): a pinned card
   *  follows it. */
  id?: string;
}

/** Each element's card, as the drawing context registered it last. */
const cards = new WeakMap<Element, Card>();

/** Gives `element` a card: `build` draws it when the pointer comes onto the element, again only once
 *  `key` changed; it is placed beside `anchor`. `id` names whose card it is, for a pinned card to
 *  follow onto an element drawn again. Writes the element only the first time. */
export function setCard(
  element: Element,
  key: string,
  build: () => HTMLElement,
  anchor: Element,
  id?: string,
) {
  if (!element.hasAttribute(CARD_ATTRIBUTE)) element.setAttribute(CARD_ATTRIBUTE, "");
  cards.set(element, { key, build, anchor, id });
}

/** Takes `element`'s card away, as from a seat with nothing to show. */
export function clearCard(element: Element): void {
  if (element.hasAttribute(CARD_ATTRIBUTE)) element.removeAttribute(CARD_ATTRIBUTE);
  cards.delete(element);
}

const SVG = "http://www.w3.org/2000/svg";
/** Lucide's pin, 14px, in the control's colour (filled while pinned, `style.css`). */
const PIN_PATHS = [
  "M12 17v5",
  "M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z",
];

/** An element with a card, and whether the pointer is on one of the page's controls in it. */
interface Holder {
  element: Element;
  control: boolean;
}

/** A card held on screen by its pin: the element whose card it is, and what it showed. */
interface Pinned {
  host: HTMLElement;
  element: Element;
  key: string;
}

/** The cards on the page, drawn by the context that draws: the one following the pointer, and one
 *  the user pinned. The pointer can go from a row into its card (within [`GRACE_MS`]), whose pin
 *  holds it until it is unpinned or closed, its player's row goes, or another context draws; held,
 *  it stays through presses elsewhere, scrolling (it follows its row) and the window losing the
 *  focus, as it does for a screenshot. Its texts are then shown whole (`style.css`). Unpinned, only
 *  its pin and its foot take the pointer, so that a press or the wheel over the rest of it reaches
 *  the client; it is kept while the pointer is within it. Pinned, it takes the pointer, below
 *  winer's panels (a history its foot or its row opens draws over it). */
export class HoverCard {
  #host: HTMLElement | null = null;
  /** The element whose card shows, and what it showed. */
  #shown: Element | null = null;
  #key = "";
  #pinned: Pinned | null = null;
  #frame = 0;
  #leaving = 0;
  /** The element a press was on: its card makes way for what the press opened (the history card,
   *  in the same place) until the pointer leaves it. */
  #pressed: Element | null = null;
  #pointer: { target: Element | null; x: number; y: number } | null = null;
  /** The pointer's latest points, oldest first, and where it was looked at last. */
  #trail: Point[] = [];
  #last: { target: Element | null; x: number; y: number } | null = null;
  /** The look again once the pointer rests on another element on its way into the card. */
  #switching = 0;

  constructor(
    private readonly doc: Document,
    /** Whether this context draws the page: only that one shows a card. */
    private readonly draws: () => boolean,
    private readonly options: CardOptions = {},
  ) {}

  /** Follows the pointer from now on, one look a frame; returns what stops it. */
  start(): () => void {
    const view = this.doc.defaultView;
    const move = (event: PointerEvent) => {
      this.#pointer = {
        target: event.target instanceof Element ? event.target : null,
        x: event.clientX,
        y: event.clientY,
      };
      if (this.#frame || !view) return;
      this.#frame = view.requestAnimationFrame(() => {
        this.#frame = 0;
        const pointer = this.#pointer;
        if (pointer) this.check(pointer.target, pointer.x, pointer.y);
      });
    };
    const leave = (event: PointerEvent) => {
      if (event.relatedTarget === null) this.hide();
    };
    // A press opens the history card, or acts on the client: the card makes way, unless the press
    // is on a card.
    const press = (event: PointerEvent) => {
      const target = this.#target(event);
      if (this.#hit(this.#host, target)) return;
      if (this.#hit(this.#pinned?.host ?? null, target)) return;
      const found = target && this.#holder(target);
      this.#pressed = found && !found.control ? found.element : null;
      this.hide();
    };
    const scroll = () => {
      this.hide();
      this.#placePinned();
    };
    const hide = () => this.hide();
    const click = (event: MouseEvent) => this.#click(event);
    this.doc.addEventListener("pointermove", move, { capture: true, passive: true });
    this.doc.addEventListener("pointerout", leave, { capture: true, passive: true });
    this.doc.addEventListener("pointerdown", press, { capture: true, passive: true });
    this.doc.addEventListener("scroll", scroll, { capture: true, passive: true });
    this.doc.addEventListener("click", click, true);
    view?.addEventListener("blur", hide);
    return () => {
      this.doc.removeEventListener("pointermove", move, { capture: true });
      this.doc.removeEventListener("pointerout", leave, { capture: true });
      this.doc.removeEventListener("pointerdown", press, { capture: true });
      this.doc.removeEventListener("scroll", scroll, { capture: true });
      this.doc.removeEventListener("click", click, true);
      view?.removeEventListener("blur", hide);
      if (this.#frame) view?.cancelAnimationFrame(this.#frame);
      this.#frame = 0;
      this.hide();
      this.#closePinned();
    };
  }

  /** The pointer is over `target`, at `x`, `y`: shows the card of the element there; keeps the one
   *  shown while the pointer is on it, or on its way to it (over another element with a card too,
   *  for [`SWITCH_MS`] at a time); else lets it go after [`GRACE_MS`]. */
  check(target: Element | null, x: number, y: number): void {
    this.#look(target, x, y, true);
  }

  /** As `check`; without `aim`, the pointer's way is not read: it rested where it is. */
  #look(target: Element | null, x: number, y: number, aim: boolean): void {
    this.#holdSwitch();
    const from = this.#trail[0];
    this.#trail = [...this.#trail, { x, y }].slice(-TRAIL);
    this.#last = { target, x, y };
    if (!this.draws()) {
      this.hide();
      this.#closePinned();
      return;
    }
    const part = pointerTarget(this.doc, target, x, y, CARD_SELECTOR);
    const found = part && this.#holder(part);
    const element = found && !found.control ? found.element : null;
    // The pressed element's card makes way wherever on it the pointer is, its controls included.
    if (found?.element !== this.#pressed) this.#pressed = null;
    else if (found) {
      this.hide();
      return;
    }
    if (element && element === this.#pinned?.element) {
      // Its card is held already: no second one.
      this.hide();
      return;
    }
    if (element && aim && element !== this.#shown && from && this.#heading(from, { x, y })) {
      // Crossing another element on the way into the card shown: that one stays.
      this.#stay();
      this.#switching =
        this.doc.defaultView?.setTimeout(() => {
          this.#switching = 0;
          const last = this.#last;
          if (last) this.#look(last.target, last.x, last.y, false);
        }, SWITCH_MS) ?? 0;
      return;
    }
    if (element) {
      this.#stay();
      this.#show(element);
      return;
    }
    if (this.#over(this.#host, part, x, y)) {
      this.#stay();
      return;
    }
    this.#leave();
  }

  /** After a render: a card whose element went away goes, and one whose element shows something
   *  else is drawn again. */
  sync(): void {
    this.#syncPinned();
    const shown = this.#shown;
    if (!shown) return;
    const card = cards.get(shown);
    if (!shown.isConnected || !card || !this.draws()) {
      this.hide();
      return;
    }
    if (card.key !== this.#key) this.#draw(shown, card);
  }

  /** Takes every card away, a pinned one too: the context no longer draws the page. */
  close(): void {
    this.hide();
    this.#closePinned();
  }

  /** A theme change can resize both cards even when neither needs new content. */
  reposition(): void {
    this.#placePinned();
    const card = this.#shown ? cards.get(this.#shown) : undefined;
    if (this.#host && card) this.#place(this.#host, card.anchor);
  }

  /** Hides the card following the pointer; a pinned one stays. */
  hide(): void {
    this.#stay();
    this.#holdSwitch();
    this.#shown = null;
    this.#key = "";
    if (this.#host && !this.#host.hidden) this.#host.hidden = true;
  }

  #stay(): void {
    if (!this.#leaving) return;
    this.doc.defaultView?.clearTimeout(this.#leaving);
    this.#leaving = 0;
  }

  /** Drops the look again a crossing waits for. */
  #holdSwitch(): void {
    if (!this.#switching) return;
    this.doc.defaultView?.clearTimeout(this.#switching);
    this.#switching = 0;
  }

  /** Whether the pointer, from `from` to `to`, heads into the card shown: `to` is inside the
   *  triangle between `from` and the card's near edge, [`AIM_SLACK`] beyond its corners. */
  #heading(from: Point, to: Point): boolean {
    const host = this.#host;
    if (!this.#shown || !host || host.hidden || !host.isConnected) return false;
    const box = host.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) return false;
    const edge = from.x < box.left ? box.left : from.x > box.right ? box.right : null;
    if (edge === null) return false;
    return inside(
      to,
      from,
      { x: edge, y: box.top - AIM_SLACK },
      { x: edge, y: box.bottom + AIM_SLACK },
    );
  }

  #leave(): void {
    if (!this.#shown || this.#leaving) return;
    const view = this.doc.defaultView;
    if (!view) {
      this.hide();
      return;
    }
    this.#leaving = view.setTimeout(() => {
      this.#leaving = 0;
      this.hide();
    }, GRACE_MS);
  }

  #target(event: MouseEvent): Element | null {
    const target = event.target instanceof Element ? event.target : null;
    return pointerTarget(this.doc, target, event.clientX, event.clientY, CARD_SELECTOR);
  }

  #hit(host: HTMLElement | null, target: Element | null): boolean {
    return !!host && !host.hidden && host.isConnected && host.contains(target);
  }

  /** Whether the pointer at `x`, `y` is over `host`, shown: on what of it takes the pointer, or
   *  within its box, where its face lets the pointer through to the client. */
  #over(host: HTMLElement | null, target: Element | null, x: number, y: number): boolean {
    if (this.#hit(host, target)) return true;
    if (!host || host.hidden || !host.isConnected) return false;
    const box = host.getBoundingClientRect();
    return box.width > 0 && x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
  }

  /** The element with a card that `part` is in, and whether `part` is on one of the page's controls
   *  inside it (`CardOptions.onControl`). */
  #holder(part: Element): Holder | null {
    const element = part.closest(CARD_SELECTOR);
    if (!element || !cards.has(element)) return null;
    return { element, control: this.options.onControl?.(part, element) ?? false };
  }

  /** A click on a card: its pin, its close, or its foot, which opens the player's history. */
  #click(event: MouseEvent): void {
    const target = this.#target(event);
    if (!this.#hit(this.#host, target) && !this.#hit(this.#pinned?.host ?? null, target)) return;
    const found = (selector: string) => target?.closest<HTMLElement>(selector) ?? null;
    const control = found("[data-winer-card-action]");
    const foot = control ? null : found(".winer-card-foot");
    if (!control && !foot) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const host = (control ?? foot)?.closest<HTMLElement>(".winer-card") ?? null;
    const pinned = host !== null && host === this.#pinned?.host;
    if (foot) {
      // As a click on the card's own row: that opens the player's history.
      const element = pinned ? this.#pinned?.element : this.#shown;
      if (!pinned) {
        this.hide();
        this.#pressed = element ?? null;
      }
      if (element instanceof HTMLElement) element.click();
      return;
    }
    const action = control?.dataset.winerCardAction;
    if (action === "close") this.#closePinned();
    else if (action === "pin") {
      if (pinned) this.#unpin();
      else this.#pin();
    }
  }

  /** The card following the pointer is held where it is. */
  #pin(): void {
    const host = this.#host;
    const element = this.#shown;
    const card = element ? cards.get(element) : undefined;
    if (!host || !element || !card) return;
    this.#stay();
    this.#closePinned();
    this.#pinned = { host, element, key: this.#key };
    this.#host = null;
    this.#shown = null;
    this.#key = "";
    host.classList.add("winer-card--pinned");
    host.setAttribute("role", "dialog");
    this.#fill(host, card, true);
    this.#place(host, card.anchor);
  }

  /** The pinned card follows the pointer again, in the place of the one that did. */
  #unpin(): void {
    const pinned = this.#pinned;
    const card = pinned ? cards.get(pinned.element) : undefined;
    if (!pinned || !card) {
      this.#closePinned();
      return;
    }
    // The card it takes the place of was on its way out: not this one.
    this.#stay();
    this.#pinned = null;
    this.#host?.remove();
    this.#host = pinned.host;
    this.#shown = pinned.element;
    this.#key = pinned.key;
    pinned.host.classList.remove("winer-card--pinned");
    pinned.host.setAttribute("role", "tooltip");
    this.#fill(pinned.host, card, false);
    this.#place(pinned.host, card.anchor);
  }

  #closePinned(): void {
    this.#pinned?.host.remove();
    this.#pinned = null;
  }

  /** The pinned card after a render: gone with its element or the drawing role, drawn again when
   *  its element shows something else. */
  #syncPinned(): void {
    const pinned = this.#pinned;
    if (!pinned) return;
    const id = cards.get(pinned.element)?.id;
    if (!pinned.element.isConnected && id !== undefined) {
      const again = [...this.doc.querySelectorAll(CARD_SELECTOR)].find(
        (element) => element.isConnected && cards.get(element)?.id === id,
      );
      if (again) pinned.element = again;
    }
    const card = cards.get(pinned.element);
    if (!pinned.element.isConnected || !card || !this.draws()) {
      this.#closePinned();
      return;
    }
    if (card.key === pinned.key) return;
    pinned.key = card.key;
    this.#fill(pinned.host, card, true);
    this.#place(pinned.host, card.anchor);
  }

  /** The pinned card beside its row again, as the page scrolled. */
  #placePinned(): void {
    const pinned = this.#pinned;
    const card = pinned ? cards.get(pinned.element) : undefined;
    if (pinned && card) this.#place(pinned.host, card.anchor);
  }

  #show(element: Element): void {
    const card = cards.get(element);
    if (!card) return;
    if (element === this.#shown && card.key === this.#key) return;
    this.#draw(element, card);
  }

  #draw(element: Element, card: Card): void {
    if (!this.#host?.isConnected) {
      this.#host = this.doc.createElement("div");
      this.#host.className = "winer-card";
      this.#host.setAttribute("role", "tooltip");
      this.#host.hidden = true;
      this.doc.body.append(this.#host);
    }
    const host = this.#host;
    this.#fill(host, card, false);
    this.#shown = element;
    this.#key = card.key;
    host.hidden = false;
    this.#place(host, card.anchor);
  }

  /** `host` showing `card`, with its controls: the pin, and once pinned the close. */
  #fill(host: HTMLElement, card: Card, pinned: boolean): void {
    host.replaceChildren(this.#controls(pinned), card.build());
  }

  #controls(pinned: boolean): HTMLElement {
    const language = this.options.language?.() ?? "zh-CN";
    const button = (action: string, label: string, content: Node) => {
      const element = this.doc.createElement("button");
      element.type = "button";
      element.className = `winer-card-control winer-card-control--${action}`;
      element.dataset.winerCardAction = action;
      element.setAttribute("aria-label", label);
      element.title = label;
      element.append(content);
      return element;
    };
    const pin = button("pin", text(language, pinned ? "cardUnpin" : "cardPin"), this.#pinGlyph());
    pin.setAttribute("aria-pressed", String(pinned));
    const controls = this.doc.createElement("div");
    controls.className = "winer-card-controls";
    controls.append(pin);
    if (pinned)
      controls.append(button("close", text(language, "cardClose"), this.doc.createTextNode("✕")));
    return controls;
  }

  #pinGlyph(): SVGElement {
    const svg = this.doc.createElementNS(SVG, "svg");
    for (const [name, value] of Object.entries({
      viewBox: "0 0 24 24",
      width: "14",
      height: "14",
      fill: "none",
      stroke: "currentColor",
      "stroke-width": "2",
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
      "aria-hidden": "true",
    }))
      svg.setAttribute(name, value);
    for (const d of PIN_PATHS) {
      const path = this.doc.createElementNS(SVG, "path");
      path.setAttribute("d", d);
      svg.append(path);
    }
    return svg;
  }

  /** Beside `anchor`, on its right where there is room, else on its left; within the window. */
  #place(host: HTMLElement, anchor: Element): void {
    const view = this.doc.defaultView;
    const width = host.offsetWidth || WIDTH;
    const height = host.offsetHeight || ESTIMATED_HEIGHT;
    const room = { width: view?.innerWidth ?? 1280, height: view?.innerHeight ?? 720 };
    const rect = anchor.getBoundingClientRect();
    let left = rect.right + GAP;
    if (left + width > room.width - MARGIN) left = rect.left - GAP - width;
    left = Math.max(MARGIN, Math.min(left, room.width - MARGIN - width));
    const bottom = this.doc.documentElement.dataset.winerTheme
      ? Math.min(room.height - MARGIN, Math.max(rect.bottom, room.height - PICKER_SPACE))
      : room.height - MARGIN;
    const top = Math.max(MARGIN, Math.min(rect.top, bottom - height));
    host.style.left = `${Math.round(left)}px`;
    host.style.top = `${Math.round(top)}px`;
  }
}
