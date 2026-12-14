//! Game data: the names and icons behind every id the views carry.

use lcu::Lcu;
use serde::de::DeserializeOwned;

use crate::{
    model::{ChampionSummary, ClientAugment, Item, Perk, PerkStyles, Queue, SummonerSpell},
    role::Roles,
    settings::Mode,
    view::{
        AssetInfo, AugmentInfo, ChampionInfo, GameData, GameKind, ModeSpells, QueueInfo, Rarity,
    },
};

/// The client's documents the catalog is built from, each by the name [`from_documents`] reads
/// it under.
const DOCUMENTS: [(&str, &str); 7] = [
    (
        "champions",
        "/lol-game-data/assets/v1/champion-summary.json",
    ),
    ("items", "/lol-game-data/assets/v1/items.json"),
    ("spells", "/lol-game-data/assets/v1/summoner-spells.json"),
    ("perks", "/lol-game-data/assets/v1/perks.json"),
    ("styles", "/lol-game-data/assets/v1/perkstyles.json"),
    ("queues", "/lol-game-queues/v1/queues"),
    ("augments", "/lol-game-data/assets/v1/cherry-augments.json"),
];

pub async fn load(lcu: &Lcu) -> GameData {
    load_documents(lcu).await.0
}

/// The catalog and the documents it was built from, as one JSON object: the history cache keeps
/// them (`history_store`), so the games it holds are named and scored with no client.
pub async fn load_documents(lcu: &Lcu) -> (GameData, serde_json::Value) {
    async fn fetch(lcu: &Lcu, path: &str) -> serde_json::Value {
        lcu.get(path).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "game data unavailable");
            serde_json::Value::Null
        })
    }
    let fetched =
        futures_util::future::join_all(DOCUMENTS.iter().map(|(_, path)| fetch(lcu, path))).await;
    let documents: serde_json::Map<String, serde_json::Value> = DOCUMENTS
        .iter()
        .zip(fetched)
        .map(|((name, _), value)| ((*name).to_owned(), value))
        .collect();
    let documents = serde_json::Value::Object(documents);
    (from_documents(&documents), documents)
}

/// The catalog from documents [`load_documents`] read; one missing or not as expected counts as
/// empty.
pub fn from_documents(documents: &serde_json::Value) -> GameData {
    fn read<T: DeserializeOwned + Default>(documents: &serde_json::Value, name: &str) -> T {
        documents
            .get(name)
            .filter(|value| !value.is_null())
            .and_then(|value| {
                T::deserialize(value)
                    .map_err(|error| tracing::warn!(%error, name, "game data unreadable"))
                    .ok()
            })
            .unwrap_or_default()
    }
    let mut data = build(
        read::<Vec<ChampionSummary>>(documents, "champions"),
        read::<Vec<Item>>(documents, "items"),
        read::<Vec<SummonerSpell>>(documents, "spells"),
        read::<Vec<Perk>>(documents, "perks"),
        read::<PerkStyles>(documents, "styles"),
        read::<Vec<Queue>>(documents, "queues"),
    );
    data.augments = augments_of(read::<Vec<ClientAugment>>(documents, "augments"));
    data
}

/// Arena's and Hextech ARAM's augments: the client keeps both in `cherry-augments.json`.
pub fn augments_of(augments: Vec<ClientAugment>) -> Vec<AugmentInfo> {
    augments
        .into_iter()
        .filter(|augment| augment.id > 0)
        .map(|augment| AugmentInfo {
            id: augment.id,
            rarity: Rarity::parse(&augment.rarity),
            name: augment.name,
            icon: augment.augment_small_icon_path,
        })
        .collect()
}

pub fn build(
    champions: Vec<ChampionSummary>,
    items: Vec<Item>,
    spells: Vec<SummonerSpell>,
    perks: Vec<Perk>,
    styles: PerkStyles,
    queues: Vec<Queue>,
) -> GameData {
    let asset = |id: i64, name: String, icon: String| AssetInfo { id, name, icon };
    let roles = Roles::of(&champions, &items);
    let kinds = queues
        .iter()
        .map(|queue| (queue.id, queue_kind(queue)))
        .collect();
    let mode_spells = mode_spells(&spells);
    let mut champions: Vec<ChampionInfo> = champions
        .into_iter()
        .filter(|champion| champion.id > 0)
        .map(|champion| ChampionInfo {
            id: champion.id,
            short_name: if champion.description.is_empty() {
                champion.name.clone()
            } else {
                champion.description
            },
            name: champion.name,
            alias: champion.alias,
            icon: champion.square_portrait_path,
        })
        .collect();
    champions.sort_by(|a, b| a.alias.cmp(&b.alias));

    GameData {
        champions,
        roles,
        kinds,
        items: items
            .into_iter()
            .filter(|item| item.id > 0)
            .map(|item| asset(item.id, item.name, item.icon_path))
            .collect(),
        spells: spells
            .into_iter()
            .map(|spell| asset(spell.id, spell.name, spell.icon_path))
            .collect(),
        perks: perks
            .into_iter()
            .map(|perk| asset(perk.id, perk.name, perk.icon_path))
            .chain(
                styles
                    .styles
                    .into_iter()
                    .map(|style| asset(style.id, style.name, style.icon_path)),
            )
            .collect(),
        augments: Vec::new(),
        queues: queues
            .into_iter()
            .map(|queue| QueueInfo {
                id: queue.id,
                name: [queue.name, queue.description, queue.short_name]
                    .into_iter()
                    .find(|name| !name.is_empty())
                    .unwrap_or_default(),
                game_mode: queue.game_mode,
                ranked: queue.is_ranked,
            })
            .collect(),
        mode_spells,
    }
}

/// The summoner spells each kind of game offers: those whose `gameModes` name its game mode
/// (`CLASSIC` for the Rift, `ARAM`, `KIWI` for Hextech ARAM, `CHERRY` for Arena). The other modes
/// (URF, One for All, …) each offer their own; they are given the Rift's.
pub fn mode_spells(spells: &[SummonerSpell]) -> Vec<ModeSpells> {
    Mode::ALL
        .into_iter()
        .map(|mode| {
            let game_mode = match mode {
                Mode::Ranked | Mode::Normal | Mode::Other => "CLASSIC",
                Mode::Aram => "ARAM",
                Mode::Hextech => "KIWI",
                Mode::Arena => "CHERRY",
            };
            let mut ids: Vec<i64> = Vec::new();
            for spell in spells {
                if spell.id > 0
                    && !ids.contains(&spell.id)
                    && spell
                        .game_modes
                        .iter()
                        .any(|offered| offered.eq_ignore_ascii_case(game_mode))
                {
                    ids.push(spell.id);
                }
            }
            ModeSpells { mode, spells: ids }
        })
        .collect()
}

// ---- History: what a queue's games say about a player ----

/// What a queue's games are, in the catalog's own words (16.19, `docs/platform-notes.md`): its
/// `category` (`PvP`, `VersusAi`, `Custom`) and `isCustom`, and its `type`, which also names the
/// bot queues filed under `PvP`: Doom Bots (`NIGHTMARE_BOT`) and Jade's co-op (`JADE_BOT`).
pub fn queue_kind(queue: &Queue) -> GameKind {
    let kind = queue.kind.to_ascii_uppercase();
    if queue.is_custom || queue.category.eq_ignore_ascii_case("Custom") {
        GameKind::Custom
    } else if queue.category.eq_ignore_ascii_case("VersusAi")
        || kind == "BOT"
        || kind.ends_with("_BOT")
    {
        GameKind::Bots
    } else {
        GameKind::Matched
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fixture;

    /// The history cache keeps the documents the catalog is built from: built again from them,
    /// it is the same catalog, and a document missing leaves its part empty.
    #[test]
    fn a_catalog_built_again_from_its_documents_is_the_same() {
        let documents = serde_json::json!({
            "champions": fixture::<serde_json::Value>("live/static/champion-summary.json"),
            "items": fixture::<serde_json::Value>("live/static/items.json"),
            "queues": fixture::<serde_json::Value>("live/ranked/queues.json"),
        });
        let kept: serde_json::Value =
            serde_json::from_slice(&serde_json::to_vec(&documents).unwrap()).unwrap();
        let data = from_documents(&kept);
        assert!(!data.champions.is_empty() && !data.items.is_empty() && !data.queues.is_empty());
        assert_eq!(data, from_documents(&documents));
        assert!(data.perks.is_empty() && data.augments.is_empty());
        let none = from_documents(&serde_json::Value::Null);
        assert!(none.champions.is_empty() && none.items.is_empty() && none.queues.is_empty());
    }

    #[test]
    fn the_live_catalog_names_champions_the_way_the_client_does() {
        let data = build(
            fixture("live/static/champion-summary.json"),
            fixture("live/static/items.json"),
            fixture("live/static/summoner-spells.json"),
            fixture("live/static/perks.json"),
            fixture("live/static/perkstyles.json"),
            fixture("live/ranked/queues.json"),
        );
        let annie = data
            .champions
            .iter()
            .find(|champion| champion.id == 1)
            .expect("Annie");
        assert_eq!(
            (
                annie.name.as_str(),
                annie.short_name.as_str(),
                annie.alias.as_str()
            ),
            ("黑暗之女", "安妮", "Annie")
        );
        assert_eq!(annie.icon, "/lol-game-data/assets/v1/champion-icons/1.png");
        assert!(data.champions.iter().all(|champion| champion.id > 0));
        assert!(
            data.perks.iter().any(|perk| perk.id == 8000),
            "rune styles are included"
        );
        let solo = data
            .queues
            .iter()
            .find(|queue| queue.id == 420)
            .expect("solo queue");
        assert_eq!(solo.name, "排位赛 单排/双排");
        assert!(data.items.len() > 100 && data.spells.len() > 10);
    }

    #[test]
    fn the_live_catalog_tells_games_against_the_computer_and_custom_lobbies_apart() {
        let queues: Vec<Queue> = fixture("live/ranked/queues.json");
        let kind = |id: i64| {
            queues
                .iter()
                .find(|queue| queue.id == id)
                .map(queue_kind)
                .unwrap_or_else(|| panic!("queue {id} is in the catalog"))
        };
        // Co-op vs AI on SWIFTPLAY and the ARAM bots, filed as VersusAi.
        for id in [870, 880, 890, 860] {
            assert_eq!(kind(id), GameKind::Bots, "{id}");
        }
        // Doom Bots and Jade's co-op are PvP to the catalog; their type says otherwise.
        for id in [4210, 4220, 4320] {
            assert_eq!(kind(id), GameKind::Bots, "{id}");
        }
        for id in [3220, 3270, 3140] {
            assert_eq!(kind(id), GameKind::Custom, "{id}");
        }
        for id in [420, 440, 430, 450, 2400, 1700, 900] {
            assert_eq!(kind(id), GameKind::Matched, "{id}");
        }
        let count = |wanted| {
            queues
                .iter()
                .filter(|queue| queue_kind(queue) == wanted)
                .count()
        };
        assert_eq!(
            (count(GameKind::Bots), count(GameKind::Custom)),
            (21, 20),
            "fifteen VersusAi, five Doom Bots, one Jade co-op; twenty custom"
        );
    }

    #[test]
    fn each_kind_of_game_offers_the_spells_the_client_lists_for_it() {
        let spells: Vec<SummonerSpell> = fixture("live/static/summoner-spells.json");
        let all = mode_spells(&spells);
        let offered = |mode: Mode| {
            all.iter()
                .find(|entry| entry.mode == mode)
                .map(|entry| entry.spells.clone())
                .unwrap()
        };
        assert_eq!(offered(Mode::Ranked), [1, 3, 4, 6, 7, 11, 12, 14, 21]);
        assert_eq!(offered(Mode::Normal), offered(Mode::Ranked));
        assert_eq!(offered(Mode::Other), offered(Mode::Ranked), "the Rift's");
        assert_eq!(offered(Mode::Aram), [1, 3, 4, 6, 7, 13, 14, 21, 32]);
        assert_eq!(
            offered(Mode::Hextech),
            [1, 4, 6, 7, 13, 14, 21, 32],
            "no Exhaust in Hextech ARAM"
        );
        assert_eq!(offered(Mode::Arena), [2201, 2202]);
        assert_eq!(all.len(), Mode::ALL.len());
    }

    #[test]
    fn augments_read_their_text_ids_and_the_clients_rarity() {
        let rows: Vec<ClientAugment> = serde_json::from_value(serde_json::json!([
            {"id": "1004", "nameTRA": "回归基本功", "augmentSmallIconPath": "/lol-game-data/assets/ASSETS/UX/Cherry/Augments/Icons/BackToBasics_small.png", "rarity": "kPrismatic"},
            {"id": 2103, "nameTRA": "狙神飞星", "augmentSmallIconPath": "/x.png", "rarity": "kGold"},
            {"id": "", "nameTRA": "?", "rarity": "kSilver"}
        ]))
        .unwrap();
        let augments = augments_of(rows);
        assert_eq!(augments.len(), 2, "a row without an id is dropped");
        assert_eq!(
            (
                augments[0].id,
                augments[0].name.as_str(),
                augments[0].rarity
            ),
            (1004, "回归基本功", Some(Rarity::Prismatic))
        );
        assert_eq!(
            (augments[1].id, augments[1].rarity),
            (2103, Some(Rarity::Gold))
        );
    }
}
