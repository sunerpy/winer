import { describe, expect, it } from "vitest";

import { translate } from "../../lib/i18n";
import { plainNotes, updateLine } from "./UpdateDialog";

it("explains an update signature failure in both languages and keeps other errors", () => {
  const failed = { state: "failed", message: "update signature verification failed" } as const;
  expect(updateLine(failed, (key, params) => translate("zh-CN", key, params))).toContain(
    "更新包签名校验失败",
  );
  expect(updateLine(failed, (key, params) => translate("en", key, params))).toMatch(
    /signature verification failed.*No package was installed/,
  );
  expect(
    updateLine({ ...failed, message: "request timeout" }, (key, params) =>
      translate("en", key, params),
    ),
  ).toContain("request timeout");
});

describe("update release notes", () => {
  it("drops a leading heading that repeats the version and keeps safe text", () => {
    expect(
      plainNotes(
        "## [0.0.8](https://example.invalid/release) (2026-10-07)\n- **应用内更新**\n- [完整说明](https://example.invalid/release)",
        "0.0.8",
      ),
    ).toEqual(["- 应用内更新", "- 完整说明"]);
  });
});
