import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";

import { App } from "../App";
import { demoBackend } from "../lib/demo";

it("offers all nine styles in the quick menu and keeps the current route when switching", async () => {
  const user = userEvent.setup();
  render(<App backend={demoBackend()} />);
  const nav = await screen.findByRole("navigation", { name: "主导航" });
  await user.click(within(nav).getByRole("button", { name: "战绩" }));
  const quick = () => within(nav).getByRole("button", { name: /^主题/ });
  await user.click(quick());
  const menu = await screen.findByRole("menu", { name: "主题" });
  expect(within(menu).getAllByRole("menuitemradio")).toHaveLength(14);
  await user.click(within(menu).getByRole("menuitemradio", { name: "极光" }));
  expect(document.documentElement).toHaveAttribute("data-theme", "aurora");
  expect(document.documentElement).toHaveAttribute("data-cover", "aurora");
  expect(within(nav).getByRole("button", { name: "战绩" })).toHaveAttribute("aria-current", "page");
  await user.click(quick());
  expect(screen.getByRole("menuitemradio", { name: "极光" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await user.click(screen.getByRole("menuitemradio", { name: "青岚" }));
  expect(document.documentElement).toHaveAttribute("data-mode", "light");
  await user.click(quick());
  await user.click(screen.getByRole("menuitemradio", { name: "海克斯" }));
  expect(document.documentElement).toHaveAttribute("data-theme", "hextech");
  expect(document.documentElement).toHaveAttribute("data-cover", "none");
});

it("opens a fresh Moonlight session with an automatic cover and lets the user go back to the classic UI", async () => {
  const user = userEvent.setup();
  render(<App backend={demoBackend({ theme: "moon" })} />);
  const nav = await screen.findByRole("navigation", { name: "主导航" });
  expect(document.documentElement).toHaveAttribute("data-theme", "moon");
  expect(document.documentElement).toHaveAttribute("data-cover", "moon");
  expect(document.querySelector(".overview-profile")).toBeInTheDocument();
  await user.click(within(nav).getByRole("button", { name: /^主题/ }));
  await user.click(screen.getByRole("menuitemradio", { name: "海克斯" }));
  expect(document.querySelector(".overview-profile")).not.toBeInTheDocument();
  expect(document.documentElement).not.toHaveAttribute("data-showcase");
});
