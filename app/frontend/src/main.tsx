import { isTauri } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App, type View } from "./App";
import { applyAppearanceHint, THEMES } from "./lib/appearance";
import { type Backend, tauriBackend } from "./lib/backend";
import { installContextMenuPolicy } from "./lib/contextMenu";
import "./styles/app.css";

applyAppearanceHint();

/** The match details panel's window loads this page with `?details` (app/src-tauri/src/details.rs),
 *  the post-game report's with `?postgame` (app/src-tauri/src/postgame.rs); so can a browser tab
 *  under `pnpm dev`, which then shows the demo's game, or its report: a win, or a loss with
 *  `&loss`, scored from the client's own copy with `&client`. `?ingame` (dev only) puts the main
 *  window's demo in that game, every seat of both teams with its lane, so the Live page's board
 *  can be tried in both layouts. */
const params = new URLSearchParams(window.location.search);
const view: View = params.has("details") ? "details" : params.has("postgame") ? "postgame" : "main";

async function backend(): Promise<Backend> {
  // A browser tab under `pnpm dev` gets an in-memory demo; `import.meta.env.DEV` is a build-time
  // constant, so a release bundle carries neither this branch nor the demo module.
  if (import.meta.env.DEV && !isTauri()) {
    const { demoBackend, demoOnboardingFrom } = await import("./lib/demo");
    const onboarding = demoOnboardingFrom(window.location.search);
    const lanes = view === "main" && params.has("ingame");
    return demoBackend({
      inGame: view === "details" || lanes,
      lanes,
      theme: THEMES.find((theme) => theme === params.get("theme")) ?? "moon",
      postGame:
        view === "postgame"
          ? { result: params.has("loss") ? "loss" : "win", fromClient: params.has("client") }
          : undefined,
      // The onboarding prompts show only at rest (`?idle` alone shows the idle overview).
      idle:
        view === "main" && (Object.keys(onboarding).length > 0 || location.search.includes("idle")),
      setups: true,
      // `?offline`: no client, the history cache showing what it kept; `?kept`: the cache keeps
      // the user's history, drawn from it at once and confirmed behind it.
      offline: params.has("offline"),
      kept: ["offline", "kept"].some((flag) => params.has(flag)),
      onboarding,
    });
  }
  return tauriBackend;
}

if (isTauri()) installContextMenuPolicy(document);

const container = document.getElementById("root");
if (!container) throw new Error("#root is missing");
createRoot(container).render(
  <StrictMode>
    <App backend={await backend()} view={view} />
  </StrictMode>,
);
