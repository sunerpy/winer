// A player's card beside their line while the pointer is on it: champ select's lines under the
// teammates' names and the rows of its fallback panel (`team.ts`). Shown at once, unlike the system
// tooltip a `title` gives, which waits about a second; it never takes the pointer, so the client and
// a click on the line (the history card, `history.ts`) work as before.

/** On an element with a card: its card is registered (`setCard`). */
export const CARD_ATTRIBUTE = "data-winer-card";
/** Pengu Loader's root, measured lying over parts of the client page (docs/platform-notes.md). */
const OVERLAY = "#pengu-root";
/** The card's width in `style.css`, and about its height, for placing it before it is laid out. */
const WIDTH = 300;
const ESTIMATED_HEIGHT = 200;
/** Between the card and what it sits beside, and between the card and the window's edges. */
const GAP = 8;
const MARGIN = 8;

interface Card {
  /** What the card shows, so an unchanged card is not drawn again. */
  key: string;
  build: () => HTMLElement;
  /** What the card goes beside: the line's whole row. */
  anchor: Element;
}

/** Each element's card, as the drawing context registered it last. */
const cards = new WeakMap<Element, Card>();

/** Gives `element` a card: `build` draws it when the pointer comes onto the element, again only once
 *  `key` changed; it is placed beside `anchor`. Writes the element only the first time. */
export function setCard(element: Element, key: string, build: () => HTMLElement, anchor: Element) {
  if (!element.hasAttribute(CARD_ATTRIBUTE)) element.setAttribute(CARD_ATTRIBUTE, "");
  cards.set(element, { key, build, anchor });
}

/** Takes `element`'s card away, as from a seat with nothing to show. */
export function clearCard(element: Element): void {
  if (element.hasAttribute(CARD_ATTRIBUTE)) element.removeAttribute(CARD_ATTRIBUTE);
  cards.delete(element);
}

/** The card on the page: one, drawn by the context that draws, following the pointer. */
export class HoverCard {
  #host: HTMLElement | null = null;
  /** The element whose card shows, and what it showed. */
  #shown: Element | null = null;
  #key = "";
  #frame = 0;
  #pointer: { target: Element | null; x: number; y: number } | null = null;

  constructor(
    private readonly doc: Document,
    /** Whether this context draws the page: only that one shows a card. */
    private readonly draws: () => boolean,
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
    const hide = () => this.hide();
    this.doc.addEventListener("pointermove", move, { capture: true, passive: true });
    this.doc.addEventListener("pointerout", leave, { capture: true, passive: true });
    // A press opens the history card, or acts on the client: the card makes way.
    this.doc.addEventListener("pointerdown", hide, { capture: true, passive: true });
    this.doc.addEventListener("scroll", hide, { capture: true, passive: true });
    view?.addEventListener("blur", hide);
    return () => {
      this.doc.removeEventListener("pointermove", move, { capture: true });
      this.doc.removeEventListener("pointerout", leave, { capture: true });
      this.doc.removeEventListener("pointerdown", hide, { capture: true });
      this.doc.removeEventListener("scroll", hide, { capture: true });
      view?.removeEventListener("blur", hide);
      if (this.#frame) view?.cancelAnimationFrame(this.#frame);
      this.#frame = 0;
      this.hide();
    };
  }

  /** The pointer is over `target`, at `x`, `y`: shows the card of the element there, or none. */
  check(target: Element | null, x: number, y: number): void {
    if (!this.draws()) {
      this.hide();
      return;
    }
    const element = this.#under(target, x, y);
    if (element) this.#show(element);
    else this.hide();
  }

  /** After a render: a card whose element went away goes, and one whose element shows something
   *  else is drawn again. */
  sync(): void {
    const shown = this.#shown;
    if (!shown) return;
    const card = cards.get(shown);
    if (!shown.isConnected || !card || !this.draws()) {
      this.hide();
      return;
    }
    if (card.key !== this.#key) this.#draw(shown, card);
  }

  hide(): void {
    this.#shown = null;
    this.#key = "";
    if (this.#host && !this.#host.hidden) this.#host.hidden = true;
  }

  /** The element with a card under the pointer: from the pointer's target, or, where Pengu's root
   *  took the pointer, at its point (as the clicks on the lines are found, `history.ts`). */
  #under(target: Element | null, x: number, y: number): Element | null {
    const direct = target?.closest(`[${CARD_ATTRIBUTE}]`) ?? null;
    if (direct && cards.has(direct)) return direct;
    if (!target?.closest(OVERLAY) || typeof this.doc.elementsFromPoint !== "function") return null;
    for (const element of this.doc.elementsFromPoint(x, y)) {
      const found = element.closest(`[${CARD_ATTRIBUTE}]`);
      if (found && cards.has(found)) return found;
    }
    return null;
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
    host.replaceChildren(card.build());
    this.#shown = element;
    this.#key = card.key;
    host.hidden = false;
    this.#place(host, card.anchor);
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
    const top = Math.max(MARGIN, Math.min(rect.top, room.height - MARGIN - height));
    host.style.left = `${Math.round(left)}px`;
    host.style.top = `${Math.round(top)}px`;
  }
}
