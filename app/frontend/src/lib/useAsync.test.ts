import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { useAsync } from "./useAsync";

// React can silently discard a dispatch to an unmounted hook. Observe the call itself so
// the test doesn't have to race the teardown of the window.
const dispatch = vi.hoisted(() => vi.fn());
vi.mock("react", async (importOriginal) => {
  const react = await importOriginal<typeof import("react")>();
  return {
    ...react,
    useState(initial: unknown) {
      const [value, setValue] = react.useState(initial);
      return [
        value,
        (next: unknown) => {
          dispatch(next);
          setValue(next);
        },
      ];
    },
  };
});

describe("useAsync", () => {
  it.each(["resolve", "reject"])(
    "does not dispatch after unmount when a request settles (%s)",
    async (outcome) => {
      dispatch.mockClear();
      let finish!: () => void;
      const request = new Promise<string>((resolve, reject) => {
        finish = () => (outcome === "resolve" ? resolve("done") : reject(new Error("offline")));
      });
      const { unmount } = renderHook(() => useAsync(() => request, []));
      expect(dispatch).toHaveBeenCalledOnce();
      unmount();
      dispatch.mockClear();
      await act(async () => {
        finish();
        await request.catch(() => undefined);
      });
      expect(dispatch).not.toHaveBeenCalled();
    },
  );

  it("keeps the newer result when an earlier load finishes last", async () => {
    let finish!: (data: string) => void;
    const first = new Promise<string>((resolve) => {
      finish = resolve;
    });
    const { result, rerender } = renderHook(
      (name) => useAsync(() => (name === "first" ? first : Promise.resolve("second")), [name]),
      { initialProps: "first" },
    );
    await act(async () => {
      rerender("second");
    });
    expect(result.current.data).toBe("second");
    await act(async () => {
      finish("first");
      await first;
    });
    expect(result.current.data).toBe("second");
  });
});
