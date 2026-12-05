import { describe, expect, it } from "vitest";

import { ABILITY_MODES, NEUTRAL_AXES, ROLE_ORDER, TABLE_ROWS, trend } from "./ability";
import { demoAbility } from "./demoAbility";

describe("the ability card's rules", () => {
  it("calls a figure better or worse only past a twentieth of the average", () => {
    // The owner's mockup: 1,120 damage against 1,240 worse, 2,050 taken against 1,880 better,
    // 980 gold against 1,010 the same.
    expect(trend(1_120, 1_240)).toBe("worse");
    expect(trend(2_050, 1_880)).toBe("better");
    expect(trend(980, 1_010)).toBeNull();
    // Deaths: fewer is better.
    expect(trend(0.39, 0.47, true)).toBe("better");
    expect(trend(0.6, 0.47, true)).toBe("worse");
    expect(trend(1, 0), "nothing to compare with").toBeNull();
  });

  it("lists the tabs, the chips and the table's rows in the core's order", () => {
    expect(ABILITY_MODES).toEqual(["normal", "swiftplay", "solo", "flex", "aram", "hextech"]);
    expect(ROLE_ORDER).toEqual(["mage", "fighter", "tank", "marksman", "assassin", "support"]);
    expect(TABLE_ROWS.map((row) => row.key)).toEqual([
      "damage",
      "defense",
      "control",
      "assists",
      "survival",
      "gold",
    ]);
    // How much of the team's damage one takes and how long one holds enemies go with winning
    // neither way: they describe how one plays.
    expect([...NEUTRAL_AXES]).toEqual(["defense", "control"]);
  });

  it("gives the demo a card in the core's shape for every tab", () => {
    for (const mode of ABILITY_MODES) {
      const view = demoAbility("demo-me", mode, null);
      expect(view.mode).toBe(mode);
      expect(view.roles.map((entry) => entry.role)).toEqual(ROLE_ORDER);
      expect(view.total).toBe(view.roles.reduce((sum, entry) => sum + entry.games, 0));
      // It opens on the role played most, the chips' order deciding between equals.
      const most = Math.max(0, ...view.roles.map((entry) => entry.games));
      const first = view.roles.find((entry) => entry.games === most && most > 0);
      expect(view.role).toBe(first?.role ?? null);
      expect(view.games).toBe(most);
      expect(view.axes.length === 0).toBe(view.games < view.minGames);
      for (const axis of view.axes) {
        expect(axis.value).toBeGreaterThanOrEqual(0);
        expect(axis.value).toBeLessThanOrEqual(100);
      }
      if (view.damageMix) {
        const { physical, magic, true: pure } = view.damageMix;
        expect(physical + magic + pure).toBeCloseTo(1, 5);
      }
    }
  });
});
