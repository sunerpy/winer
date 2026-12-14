// 新功能介绍's 去看看: once the page or the settings section it opened is drawn, the element marked
// `data-spot="<name>"` scrolls into view and wears the accent ring for 1.5 s (`app.css`). A target
// that is not drawn (the overview's ability card without a client) leaves the page as it is.

/** How long the ring stays, and how long its fade takes after. */
export const SPOT_MS = 1500;
const FADE_MS = 200;
/** Frames to wait for the target to be drawn: a page or a settings section mounts within a few. */
const WAIT_FRAMES = 30;

function reducedMotion(): boolean {
  return (
    document.documentElement.dataset.reduceMotion === "true" ||
    (typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches)
  );
}

function find(spot: string): HTMLElement | null {
  return document.querySelector<HTMLElement>(`[data-spot="${CSS.escape(spot)}"]`);
}

/** Lights up `spot` once it is drawn. Returns a cancel, for a second jump before the first ends. */
export function spotlight(spot: string): () => void {
  let frame = 0;
  let handle = 0;
  const timers: ReturnType<typeof setTimeout>[] = [];
  let lit: HTMLElement | null = null;
  const look = () => {
    const element = find(spot);
    if (!element) {
      if (++frame < WAIT_FRAMES) handle = requestAnimationFrame(look);
      return;
    }
    lit = element;
    const reduced = reducedMotion();
    element.scrollIntoView?.({ block: "center", behavior: reduced ? "auto" : "smooth" });
    element.dataset.spotlit = "on";
    timers.push(
      setTimeout(() => {
        if (reduced) {
          delete element.dataset.spotlit;
          return;
        }
        element.dataset.spotlit = "off";
        timers.push(setTimeout(() => delete element.dataset.spotlit, FADE_MS));
      }, SPOT_MS),
    );
  };
  handle = requestAnimationFrame(look);
  return () => {
    cancelAnimationFrame(handle);
    timers.forEach(clearTimeout);
    if (lit) delete lit.dataset.spotlit;
  };
}
