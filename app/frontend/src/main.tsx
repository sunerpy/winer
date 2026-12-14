import { isTauri } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { applyAppearanceHint } from "./lib/appearance";
import { type Backend, tauriBackend } from "./lib/backend";
import { installContextMenuPolicy } from "./lib/contextMenu";
import "./styles/app.css";

applyAppearanceHint();

/** The match details panel's window loads this page with `?details` (app/src-tauri/src/details.rs);
 *  so can a browser tab under `pnpm dev`, which then shows the demo's game. */
const details = new URLSearchParams(window.location.search).has("details");

async function backend(): Promise<Backend> {
  // A browser tab under `pnpm dev` gets an in-memory demo; `import.meta.env.DEV` is a build-time
  // constant, so a release bundle carries neither this branch nor the demo module.
  if (import.meta.env.DEV && !isTauri()) {
    const { demoBackend, demoOnboardingFrom } = await import("./lib/demo");
    const onboarding = demoOnboardingFrom(window.location.search);
    return demoBackend({
      inGame: details,
      // The onboarding prompts show only at rest (`?idle` alone shows the idle overview).
      idle: !details && (Object.keys(onboarding).length > 0 || location.search.includes("idle")),
      setups: true,
      // `?offline`: no client, the history cache showing what it kept; `?kept`: the cache keeps
      // the user's history, drawn from it at once and confirmed behind it.
      offline: new URLSearchParams(window.location.search).has("offline"),
      kept: ["offline", "kept"].some((flag) =>
        new URLSearchParams(window.location.search).has(flag),
      ),
      onboarding,
      // `?telemetry=none`: a build without a statistics server.
      telemetryServer: new URLSearchParams(window.location.search).get("telemetry") !== "none",
    });
  }
  return tauriBackend;
}

if (isTauri()) installContextMenuPolicy(document);

const container = document.getElementById("root");
if (!container) throw new Error("#root is missing");
createRoot(container).render(
  <StrictMode>
    <App backend={await backend()} view={details ? "details" : "main"} />
  </StrictMode>,
);
