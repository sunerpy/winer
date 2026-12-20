// A jump's light: once the page or the settings section it opened is drawn, the element marked
// `data-spot="<name>"` (新功能介绍's 去看看) or `data-setting="<id>"` (a setting reached from the
// activity feed, a toast, a row's own link or the search) scrolls into view and wears the accent ring
// (`app.css`). A setting's jump also takes the focus to the row's control without changing it. A
// target that is not drawn (the overview's ability card without a client) leaves the page as it
// is; a setting's jump then lands on the first of its fallbacks that is (a parent row). A target
// kept folded in a section (`data-fold="closed"`, the Live page's 对局页设置) has the section open
// first (`UNFOLD_EVENT`), and is lit once it is drawn.

/** How long the ring stays, and how long its fade takes after: 1.5 s for 新功能介绍's 去看看, 2.4 s
 *  for a setting's row, which the eye has to find among its neighbours. */
export const SPOT_MS = 1500;
export const SETTING_SPOT_MS = 2400;
const FADE_MS = 200;
/** Frames to wait for the target to be drawn: a page or a settings section mounts within a few. */
const WAIT_FRAMES = 30;

const CONTROLS = 'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';

/** What a folded section (`data-fold="closed"`) hears when a jump's target is inside it: it opens,
 *  and marks itself `data-fold="open"`. */
export const UNFOLD_EVENT = "winer:unfold";

function reducedMotion(): boolean {
  return (
    document.documentElement.dataset.reduceMotion === "true" ||
    (typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches)
  );
}

function find(spot: string): HTMLElement | null {
  const name = CSS.escape(spot);
  return document.querySelector<HTMLElement>(`[data-spot="${name}"], [data-setting="${name}"]`);
}

/** Whether `element` is drawn rather than folded away; a folded one asks its section to open,
 *  so a later frame finds it drawn. */
function unfolded(element: HTMLElement): boolean {
  const fold = element.closest<HTMLElement>('[data-fold="closed"]');
  if (!fold) return true;
  fold.dispatchEvent(new Event(UNFOLD_EVENT));
  return false;
}

/** The control a lit row hands the focus to: the element itself where it is one, else the first
 *  control inside it that Tab reaches, leaving out the links its help holds to other rows (相关
 *  and what keeps a feature from working) and the question mark beside its label (`Hint`). */
function controlOf(element: HTMLElement): HTMLElement | null {
  if (element.matches(CONTROLS) && element.tabIndex >= 0) return element;
  return (
    [...element.querySelectorAll<HTMLElement>(CONTROLS)].find(
      (control) =>
        control.tabIndex >= 0 &&
        !control.hasAttribute("disabled") &&
        !control.closest("[data-related], [data-attention], [data-hint]"),
    ) ?? null
  );
}

export interface SpotlightOptions {
  /** How long the ring stays (`SPOT_MS` otherwise). */
  duration?: number;
  /** Takes the focus to the lit row's control (never toggling it). */
  focus?: boolean;
  /** The first target was not drawn and this fallback was lit instead. */
  onFallback?: (spot: string) => void;
  /** Nothing to light was drawn. */
  onMissing?: () => void;
}

/** Lights up `spot` once it is drawn, or with a list, the first of them: the next ones are
 *  fallbacks, lit only once the first has had its frames to appear. Returns a cancel, for a second
 *  jump before the first ends. */
export function spotlight(spot: string | readonly string[], options: SpotlightOptions = {}) {
  const [first, ...fallbacks] = typeof spot === "string" ? [spot] : spot;
  let frame = 0;
  let handle = 0;
  const timers: ReturnType<typeof setTimeout>[] = [];
  let lit: HTMLElement | null = null;
  const light = (element: HTMLElement) => {
    lit = element;
    const reduced = reducedMotion();
    element.scrollIntoView?.({ block: "center", behavior: reduced ? "auto" : "smooth" });
    element.dataset.spotlit = "on";
    if (options.focus) controlOf(element)?.focus({ preventScroll: true });
    timers.push(
      setTimeout(() => {
        if (reduced) {
          delete element.dataset.spotlit;
          return;
        }
        element.dataset.spotlit = "off";
        timers.push(setTimeout(() => delete element.dataset.spotlit, FADE_MS));
      }, options.duration ?? SPOT_MS),
    );
  };
  const look = () => {
    const element = first === undefined ? null : find(first);
    if (element && unfolded(element)) {
      light(element);
      return;
    }
    if (++frame < WAIT_FRAMES) {
      handle = requestAnimationFrame(look);
      return;
    }
    for (const fallback of fallbacks) {
      const other = find(fallback);
      if (!other) continue;
      if (unfolded(other)) {
        light(other);
        options.onFallback?.(fallback);
        return;
      }
      // Folded: its section is opening, so a later frame finds it drawn, within as many again.
      if (frame < 2 * WAIT_FRAMES) {
        handle = requestAnimationFrame(look);
        return;
      }
    }
    options.onMissing?.();
  };
  handle = requestAnimationFrame(look);
  return () => {
    cancelAnimationFrame(handle);
    timers.forEach(clearTimeout);
    if (lit) delete lit.dataset.spotlit;
  };
}
