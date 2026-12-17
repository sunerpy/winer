import { useEffect, useState } from "react";

import { applyAppearance, useSystemDark } from "./lib/appearance";
import type { Backend } from "./lib/backend";
import { useObservable } from "./lib/observable";
import { MatchDetails } from "./game/MatchDetails";
import { PostGameReport } from "./game/PostGameReport";
import { AppStore, StoreContext } from "./lib/store";
import { Shell } from "./shell/Shell";

function Appearance({ store }: { store: AppStore }) {
  const settings = useObservable(store.settings);
  const systemDark = useSystemDark();
  useEffect(() => {
    if (settings) applyAppearance(settings.appearance, systemDark);
  }, [settings, systemDark]);
  return null;
}

/** The window's whole page (`main`), the match details panel shown above the game (`details`,
 *  app/src-tauri/src/details.rs), or the post-game report in its own window (`postgame`,
 *  app/src-tauri/src/postgame.rs). */
export type View = "main" | "details" | "postgame";

/** Each view's page: the two small windows' have no shell around them. */
function Page({ view }: { view: View }) {
  if (view === "details") return <MatchDetails />;
  if (view === "postgame") return <PostGameReport />;
  return <Shell />;
}

export function App({ backend, view = "main" }: { backend: Backend; view?: View }) {
  const [store] = useState(() => new AppStore(backend));
  const settings = useObservable(store.settings);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let disposed = false;
    store
      .start()
      .then((unsubscribe) => {
        if (disposed) unsubscribe();
        else stop = unsubscribe;
      })
      .catch((error: unknown) => console.error("could not reach the core", error));
    return () => {
      disposed = true;
      stop?.();
    };
  }, [store]);

  return (
    <StoreContext value={store}>
      <Appearance store={store} />
      {/* Nothing renders before the settings arrive: every page may rely on them. */}
      {settings && <Page view={view} />}
    </StoreContext>
  );
}
