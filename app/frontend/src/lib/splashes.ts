import type { AppStore } from "./store";

/** Every champion's base splash by champion: one answer lists every skin (2,635 on the client
 *  measured), so it is read once a session and kept. A failed read is asked again next time. */
const splashes = new WeakMap<AppStore, Promise<Map<number, string>>>();

export function baseSplashes(store: AppStore): Promise<Map<number, string>> {
  let read = splashes.get(store);
  if (!read) {
    read = store.backend.call("get_skins").then(
      (skins) =>
        new Map(
          skins
            .filter((skin) => skin.base && skin.splash)
            .map((skin) => [skin.championId, skin.splash] as const),
        ),
      (error: unknown) => {
        splashes.delete(store);
        throw error;
      },
    );
    splashes.set(store, read);
  }
  return read;
}
