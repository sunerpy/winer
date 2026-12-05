//! What a player was in one game: the one place that decides a line's role. The history's chips,
//! the ability radar's role filter and the game score's role weights all ask here ([`decide`]).
//!
//! A line's role is its champion's and this game's: the champion's roles in the client's list are
//! the prior, the build (what its items are worth in each kind of stat, [`ItemProfile`]) and the
//! damage it dealt are the evidence, and on the Rift its position comes first: a support's
//! position is a support whatever the build (the owner's rule). The same champion built another way
//! plays another role, as a Galio built for ability power is a mage and one built to soak is a
//! tank. The rules and their thresholds were fitted and checked by hand on games sampled in
//! December 2026; `fixtures/rating/classifier-vectors.json` pins every step of them.

use std::collections::HashMap;

use crate::{
    model::{ChampionSummary, Game, Item, Participant, Stats},
    rating::Role,
    view::{ModeFamily, Position},
};

// ---- What each item is worth ----

/// The stat groups, in this order everywhere (`groups[i]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Ap,
    Ad,
    Crit,
    AttackSpeed,
    Lethality,
    Defence,
    Support,
}

/// One gold in group units: a group's sum is in UNIT-ths of a gold.
pub const UNIT: i64 = 3900;
/// Sterak's Gage and its kind (`Damage` category, no AD or AP stat): this much gold of AD.
pub const SILENT_DAMAGE: i64 = 1000;

/// Gold per point of each `<stats>` line the zh_CN client prints (a `%` stat's name ends in `%`),
/// times 39 so that every price is a whole number. Each is priced from a basic item: attack damage
/// from the Long Sword (350 for 10, 35 a point), ability power from the Amplifying Tome (20),
/// armour from the Cloth Armor and magic resistance from the Null-Magic Mantle (20), health from
/// the Ruby Crystal (8/3), attack speed from the Dagger (25 a percent), critical strike chance from
/// the Cloak of Agility (40) and its damage at half that, lethality from the Serrated Dirk (30),
/// armour penetration from Last Whisper (750/18), magic penetration from Blighting Jewel (600/13)
/// and Sorcerer's Shoes (560/12), heal and shield power from the Forbidden Idol (50), base mana
/// regeneration from the Faerie Charm (4).
pub const GOLD_UNITS: [(&str, Group, i64); 14] = [
    ("攻击力", Group::Ad, 1365),
    ("法术强度", Group::Ap, 780),
    ("护甲", Group::Defence, 780),
    ("魔法抗性", Group::Defence, 780),
    ("生命值", Group::Defence, 104),
    ("攻击速度%", Group::AttackSpeed, 975),
    ("暴击几率%", Group::Crit, 1560),
    ("暴击伤害%", Group::Crit, 780),
    ("穿甲", Group::Lethality, 1170),
    ("护甲穿透%", Group::Lethality, 1625),
    ("法术穿透%", Group::Ap, 1800),
    ("法术穿透", Group::Ap, 1820),
    ("治疗和护盾强度%", Group::Support, 1950),
    ("基础法力回复%", Group::Support, 156),
];

/// What the classifier knows of an item, derived once from the client's `items.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemProfile {
    pub price: i64,
    /// Priced, and neither a consumable nor a trinket.
    pub read: bool,
    /// The support item line (`GoldPer` and `Lane` together).
    pub support: bool,
    pub boots: bool,
    /// UNIT-ths of a gold per group, in [`Group`] order.
    pub groups: [i64; 7],
}

/// The `<stats>` lines of an item's description: each line's first stat (its name with a trailing
/// `%` for a percentage, its value in hundredths), a name seen twice added up. Only the zh_CN
/// client's names are priced ([`GOLD_UNITS`]); another language's price nothing, so its items read
/// as no stat at all ([`item_profile`]).
pub fn stats_of(description: &str) -> Vec<(String, i64)> {
    let mut out: Vec<(String, i64)> = Vec::new();
    let Some(start) = description.find("<stats>") else {
        return out;
    };
    let body = &description[start + "<stats>".len()..];
    let Some(end) = body.find("</stats>") else {
        return out;
    };
    for part in split_br(&body[..end]) {
        if let Some((name, hundredths)) = first_stat(part) {
            match out.iter_mut().find(|(known, _)| *known == name) {
                Some((_, sum)) => *sum += hundredths,
                None => out.push((name, hundredths)),
            }
        }
    }
    out
}

/// `text` split at each `<br>`, `<br/>` or `<br />`.
fn split_br(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (bytes, mut from, mut at) = (text.as_bytes(), 0, 0);
    while let Some(found) = text[at..].find("<br") {
        let open = at + found;
        let mut next = open + 3;
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        if next < bytes.len() && bytes[next] == b'/' {
            next += 1;
        }
        if next < bytes.len() && bytes[next] == b'>' {
            parts.push(&text[from..open]);
            from = next + 1;
            at = from;
        } else {
            at = open + 3;
        }
    }
    parts.push(&text[from..]);
    parts
}

/// The first `<attention>N</attention>name` or `<ornnBonus>N</ornnBonus>name` of a line: `N` an
/// optionally signed decimal, optionally with `%` before the closing tag.
fn first_stat(part: &str) -> Option<(String, i64)> {
    let mut at = 0;
    while let Some(found) = part[at..].find('<') {
        let open = at + found;
        for tag in ["attention", "ornnBonus"] {
            let opening = format!("<{tag}>");
            if part[open..].starts_with(&opening)
                && let Some(stat) = stat_at(&part[open + opening.len()..], tag)
            {
                return Some(stat);
            }
        }
        at = open + 1;
    }
    None
}

fn stat_at(rest: &str, tag: &str) -> Option<(String, i64)> {
    let closing = format!("</{tag}>");
    let end = rest.find(&closing)?;
    let inner = rest[..end].trim();
    let (number, percent) = match inner.strip_suffix('%') {
        Some(number) => (number.trim_end(), "%"),
        None => (inner, ""),
    };
    let digits = number.strip_prefix(['+', '-']).unwrap_or(number);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.is_empty()
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let value: f64 = number.parse().ok()?;
    let after = &rest[end + closing.len()..];
    let name_end = after.find('<').unwrap_or(after.len());
    let name = format!("{}{percent}", after[..name_end].trim());
    // The client's numbers carry two decimals at most.
    Some((name, (value * 100.0).round() as i64))
}

/// An item's profile from its `priceTotal`, `description` and `categories`.
pub fn item_profile(price_total: i64, description: &str, categories: &[String]) -> ItemProfile {
    let has = |word: &str| categories.iter().any(|category| category == word);
    let stats = stats_of(description);
    let mut groups = [0i64; 7];
    let mut priced = false;
    for (name, hundredths) in &stats {
        if let Some((_, group, units)) = GOLD_UNITS.iter().find(|(known, _, _)| known == name) {
            groups[*group as usize] += hundredths * units;
            priced = true;
        }
    }
    // Only where the description was read: another language's prices nothing, damage included.
    if priced && has("Damage") && groups[Group::Ad as usize] == 0 && groups[Group::Ap as usize] == 0
    {
        groups[Group::Ad as usize] = SILENT_DAMAGE * UNIT;
    }
    ItemProfile {
        price: price_total,
        read: price_total > 0 && !has("Consumable") && !has("Trinket"),
        support: has("GoldPer") && has("Lane"),
        boots: has("Boots"),
        groups,
    }
}

// ---- What the catalog says ----

/// What decides a line's role, from the client's catalog: each champion's roles in the client's
/// order (its words it does not know left out), and what each item is worth ([`ItemProfile`]).
/// Empty until a client has been read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roles {
    pub champions: HashMap<i64, Vec<Role>>,
    pub items: HashMap<i64, ItemProfile>,
}

impl Roles {
    pub fn new() -> Self {
        Self::default()
    }

    /// From the client's champion list and items (`catalog::build`).
    pub fn of(champions: &[ChampionSummary], items: &[Item]) -> Self {
        Self {
            champions: champions
                .iter()
                .filter(|champion| champion.id > 0)
                .map(|champion| (champion.id, champion_roles(&champion.roles)))
                .collect(),
            items: items
                .iter()
                .filter(|item| item.id > 0)
                .map(|item| {
                    let profile =
                        item_profile(item.price_total, &item.description, &item.categories);
                    (item.id, profile)
                })
                .collect(),
        }
    }

    /// Champions' roles and no item: every build reads as too thin to say, so a line plays its
    /// champion's first role but where its position says otherwise.
    pub fn from_champions(champions: impl IntoIterator<Item = (i64, Vec<Role>)>) -> Self {
        Self {
            champions: champions.into_iter().collect(),
            items: HashMap::new(),
        }
    }
}

/// A champion's client roles in the client's order, the words winer does not know left out.
pub fn champion_roles(listed: &[String]) -> Vec<Role> {
    listed.iter().filter_map(|role| Role::parse(role)).collect()
}

// ---- The classifier ----

const MIN_GOLD: i64 = 3_000;
const TANK_SWITCH: f64 = 0.12;
const TANK_HOLD: f64 = 0.33;
const TANK_OFF_LIST: f64 = 0.10;
const MAGE_OVER_TANK: f64 = 0.50;
const CARRY_SWITCH: f64 = 0.55;
const FIGHTER_SWITCH: f64 = 0.45;
const AP_SWITCH: f64 = 0.60;
const AP_MARKSMAN: f64 = 0.50;
const AP_MAGE_HOLD: f64 = 0.30;
const HYBRID_BAND: f64 = 0.10;
const LETHALITY: f64 = 0.12;
const CRIT_LOW: f64 = 0.20;
const CRIT_HIGH: f64 = 0.30;
const SUPPORT_SWITCH: f64 = 0.20;
const SUPPORT_HOLD: f64 = 0.10;
const SUPPORT_LEAVE: f64 = 0.15;
const SUPPORT_TANK: f64 = 0.50;
const SUPPORT_CARRY: f64 = 0.50;
const OFF_LIST_CARRY: f64 = 0.70;
const OFF_LIST_AP: f64 = 0.75;
const OFF_LIST_MAGIC: f64 = 0.40;
const OFF_LIST_SUPPORT: f64 = 0.30;
const OFF_LIST_GOLD: i64 = 5_000;

/// The role-bound slot (`roleBoundItem`): the role quest, its reward, or what the quest keeps
/// there (the support's control ward).
pub const ROLE_BOUND: [(i64, Position); 16] = [
    (1200, Position::Top),
    (1220, Position::Top),
    (1221, Position::Top),
    (1222, Position::Top),
    (1204, Position::Jungle),
    (1205, Position::Jungle),
    (1209, Position::Jungle),
    (1210, Position::Jungle),
    (1211, Position::Jungle),
    (1201, Position::Middle),
    (1206, Position::Middle),
    (1202, Position::Bottom),
    (1207, Position::Bottom),
    (1203, Position::Utility),
    (1208, Position::Utility),
    (2055, Position::Utility),
];

/// Which listed roles can play a build of a kind without it being called something else.
fn compatible(kind: Role) -> &'static [Role] {
    use Role::*;
    match kind {
        Tank => &[Tank],
        Mage => &[Mage, Assassin, Fighter],
        Marksman => &[Marksman, Fighter, Assassin],
        Assassin => &[Assassin, Marksman, Fighter],
        Support => &[Support],
        Fighter => &[Fighter],
    }
}

/// Which rule decided a line's role, in the order they are tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A support's position on the Rift.
    Position,
    /// A champion the catalog lists no role for: the build alone.
    Unlisted,
    /// Too little bought to say (under one finished item's gold): the first role.
    Thin,
    /// A build entirely of one kind that no listed role plays.
    OffList,
    /// A build that leans to the second listed role.
    Second,
    First,
}

impl Step {
    /// The test vectors' word for it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Position => "position",
            Self::Unlisted => "unlisted",
            Self::Thin => "thin",
            Self::OffList => "off_list",
            Self::Second => "second",
            Self::First => "first",
        }
    }
}

/// The build's sums and the shares the rules read, each an integer over an integer (zero over
/// zero is zero).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Profile {
    /// UNIT-ths of a gold per group, in [`Group`] order.
    pub groups: [i64; 7],
    /// Ability power, attack damage, critical strike, attack speed and lethality.
    pub off: i64,
    /// `off`, defence and support stats.
    pub all: i64,
    pub price: i64,
    pub support_item: bool,
    /// `off`'s, defence's, support stats' and ability power's shares of `all`.
    pub s_off: f64,
    pub s_def: f64,
    pub s_sup: f64,
    pub s_ap: f64,
    /// Ability power's, critical strike and attack speed's, and lethality's shares of `off`.
    pub a: f64,
    pub k: f64,
    pub l: f64,
    /// Magic damage's share of the damage dealt to champions.
    pub magic: f64,
}

fn share(part: i64, whole: i64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64
    }
}

/// What a line's eight slots (`item0`..`item6` and the role-bound one) add up to.
fn profile(stats: &Stats, items: &HashMap<i64, ItemProfile>) -> Profile {
    let mut groups = [0i64; 7];
    let (mut price, mut support_item) = (0, false);
    for id in stats.items().iter().chain([&stats.role_bound_item]) {
        let Some(item) = items.get(id).filter(|item| item.read) else {
            continue;
        };
        for (sum, value) in groups.iter_mut().zip(item.groups) {
            *sum += value;
        }
        support_item |= item.support;
        price += item.price;
    }
    let off: i64 = groups[..5].iter().sum();
    let all = off + groups[Group::Defence as usize] + groups[Group::Support as usize];
    Profile {
        groups,
        off,
        all,
        price,
        support_item,
        s_off: share(off, all),
        s_def: share(groups[Group::Defence as usize], all),
        s_sup: share(groups[Group::Support as usize], all),
        s_ap: share(groups[Group::Ap as usize], all),
        a: share(groups[Group::Ap as usize], off),
        k: share(
            groups[Group::Crit as usize] + groups[Group::AttackSpeed as usize],
            off,
        ),
        l: share(groups[Group::Lethality as usize], off),
        magic: share(
            stats.magic_damage_dealt_to_champions,
            stats.total_damage_dealt_to_champions,
        ),
    }
}

/// `teamPosition`'s five words; anything else (`""`, `AFK`) says nothing.
fn team_position(value: &str) -> Option<Position> {
    Some(match value {
        "TOP" => Position::Top,
        "JUNGLE" => Position::Jungle,
        "MIDDLE" => Position::Middle,
        "BOTTOM" => Position::Bottom,
        "UTILITY" => Position::Utility,
        _ => return None,
    })
}

/// The Rift position: `teamPosition`, else the role-bound slot (boots there are the bottom lane's
/// quest reward), else UTILITY with a support item.
fn rift_position(
    participant: &Participant,
    items: &HashMap<i64, ItemProfile>,
    support_item: bool,
) -> Option<Position> {
    if let Some(position) = team_position(&participant.team_position) {
        return Some(position);
    }
    let bound = participant.stats.role_bound_item;
    if let Some((_, position)) = ROLE_BOUND.iter().find(|(id, _)| *id == bound) {
        return Some(*position);
    }
    if items.get(&bound).is_some_and(|item| item.boots) {
        return Some(Position::Bottom);
    }
    support_item.then_some(Position::Utility)
}

fn is_support(p: &Profile) -> bool {
    p.support_item || p.s_sup >= SUPPORT_SWITCH
}

fn is_ap_carry(p: &Profile) -> bool {
    p.s_off >= CARRY_SWITCH && p.a >= AP_SWITCH
}

fn is_lethality(p: &Profile) -> bool {
    p.l >= LETHALITY && p.k < CRIT_LOW && p.a < AP_SWITCH
}

/// On-hit hybrids near half ability power: the damage dealt counts as much as the build.
fn ap_marksman_split(p: &Profile) -> bool {
    if (p.a - AP_MARKSMAN).abs() <= HYBRID_BAND {
        (p.a + p.magic) / 2.0 >= AP_MARKSMAN
    } else {
        p.a >= AP_MARKSMAN
    }
}

fn thin(p: &Profile) -> bool {
    p.price < MIN_GOLD || p.all <= 0
}

/// A champion the client lists no role for: the build alone.
fn unlisted(p: &Profile) -> Option<Role> {
    use Role::*;
    if thin(p) {
        return None;
    }
    Some(if is_support(p) {
        Support
    } else if p.s_off <= TANK_SWITCH {
        Tank
    } else if p.s_off <= FIGHTER_SWITCH {
        Fighter
    } else if p.a >= AP_SWITCH {
        Mage
    } else if p.k >= CRIT_HIGH {
        Marksman
    } else if is_lethality(p) {
        Assassin
    } else {
        Fighter
    })
}

/// What the build is when it is entirely one thing.
fn kind(p: &Profile) -> Option<Role> {
    use Role::*;
    if p.price < OFF_LIST_GOLD || p.all <= 0 {
        return None;
    }
    if p.s_sup >= OFF_LIST_SUPPORT {
        return Some(Support);
    }
    if p.s_off <= TANK_OFF_LIST {
        return Some(Tank);
    }
    if p.s_off >= OFF_LIST_CARRY {
        if p.a >= OFF_LIST_AP && p.magic >= OFF_LIST_MAGIC {
            return Some(Mage);
        }
        if p.a < 1.0 - OFF_LIST_AP && p.k >= CRIT_HIGH {
            return Some(Marksman);
        }
        if p.a < 1.0 - OFF_LIST_AP && p.l >= LETHALITY && p.k < CRIT_LOW {
            return Some(Assassin);
        }
    }
    None
}

fn off_list(roles: &[Role], p: &Profile) -> Option<Role> {
    if roles.first() == Some(&Role::Support) {
        return None;
    }
    let build = kind(p)?;
    if roles.contains(&build) || roles.iter().any(|role| compatible(build).contains(role)) {
        return None;
    }
    Some(build)
}

/// Whether the build is the second role's rather than the first's: each pair on its own axis.
fn switch(first: Role, second: Role, p: &Profile) -> bool {
    use Role::*;
    let x = p.s_off;
    if second == Support {
        return is_support(p);
    }
    if first == Support {
        if p.support_item || p.s_sup >= SUPPORT_HOLD {
            return false;
        }
        return match second {
            // Thresh, Taric.
            Tank => x < SUPPORT_TANK,
            // Morgana.
            Mage => x >= SUPPORT_LEAVE && p.a >= AP_SWITCH,
            // Senna, Pyke.
            _ => x >= SUPPORT_CARRY && p.a < AP_SWITCH,
        };
    }
    match (first, second) {
        (Fighter, Tank) => x <= TANK_SWITCH,
        (Tank, Fighter) => x > TANK_HOLD,
        (Tank, Mage) => p.s_ap >= MAGE_OVER_TANK,
        (_, Tank) => x <= TANK_SWITCH,
        (Tank, _) => x >= CARRY_SWITCH,
        (Fighter, Mage) => is_ap_carry(p),
        (Assassin, Mage) => false,
        (Mage, Fighter) | (Assassin, Fighter) => x <= FIGHTER_SWITCH,
        (Fighter, Assassin) => x >= CARRY_SWITCH && (is_lethality(p) || p.a >= AP_SWITCH),
        (Marksman, Mage) => ap_marksman_split(p),
        (Mage, Marksman) => p.a <= AP_MAGE_HOLD,
        (Marksman, Assassin) => is_lethality(p) || is_ap_carry(p),
        (Mage, Assassin) => is_lethality(p),
        (Assassin, Marksman) | (Fighter, Marksman) => p.k >= CRIT_HIGH && p.a < AP_SWITCH,
        (Marksman, Fighter) => x <= FIGHTER_SWITCH,
        _ => false,
    }
}

/// How one line was read: its role, the rule that gave it, the build's sums and the Rift position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decision {
    /// `None` only for a champion the catalog lists no role for, with too little bought to say.
    pub role: Option<Role>,
    pub step: Step,
    pub profile: Profile,
    /// On the Rift (`CLASSIC`, `SWIFTPLAY`): `teamPosition`, which only the shard's server sends,
    /// else the role-bound slot, else UTILITY for a support item. `None` elsewhere.
    pub position: Option<Position>,
}

/// How `participant`'s line of `game` is read: the rules in order, the first that holds decides.
///
/// 1. On the Rift, a support's position is a support.
/// 2. A champion without a listed role: its build alone.
/// 3. Under 3,000 gold of items, or no stat at all: its first role.
/// 4. A build entirely of one kind (5,000 gold or more) that none of its roles plays, unless its
///    first role is a support: that kind.
/// 5. A build that leans to its second role, each pair of roles read on its own: the second.
/// 6. Its first role.
pub fn decide(game: &Game, participant: &Participant, roles: &Roles) -> Decision {
    let listed = roles
        .champions
        .get(&participant.champion_id)
        .map_or(&[][..], Vec::as_slice);
    let profile = profile(&participant.stats, &roles.items);
    let position = (ModeFamily::of(&game.game_mode) == ModeFamily::Rift)
        .then(|| rift_position(participant, &roles.items, profile.support_item))
        .flatten();
    let decided = |role: Option<Role>, step: Step| Decision {
        role,
        step,
        profile,
        position,
    };
    if position == Some(Position::Utility) {
        return decided(Some(Role::Support), Step::Position);
    }
    let Some(&first) = listed.first() else {
        return decided(unlisted(&profile), Step::Unlisted);
    };
    if thin(&profile) {
        return decided(Some(first), Step::Thin);
    }
    if let Some(other) = off_list(listed, &profile) {
        return decided(Some(other), Step::OffList);
    }
    if listed.len() >= 2 && switch(first, listed[1], &profile) {
        return decided(Some(listed[1]), Step::Second);
    }
    decided(Some(first), Step::First)
}

/// The role `participant` played `game` in ([`decide`]).
pub fn game_role(game: &Game, participant: &Participant, roles: &Roles) -> Option<Role> {
    decide(game, participant, roles).role
}

/// Where `participant` played on the Rift, as the role and the game score read it ([`decide`]).
pub fn position(game: &Game, participant: &Participant, roles: &Roles) -> Option<Position> {
    decide(game, participant, roles).position
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::test_support::fixture;

    /// The live catalog's champions and items (16.19).
    fn live() -> Roles {
        let champions: Vec<ChampionSummary> = fixture("live/static/champion-summary.json");
        let items: Vec<Item> = fixture("live/static/items.json");
        Roles::of(&champions, &items)
    }

    const GROUP_KEYS: [&str; 7] = ["ap", "ad", "crit", "as", "leth", "def", "sup"];

    fn int(value: &Value, key: &str) -> i64 {
        value.get(key).and_then(Value::as_i64).unwrap_or(0)
    }

    fn text<'a>(value: &'a Value, key: &str) -> &'a str {
        value.get(key).and_then(Value::as_str).unwrap_or("")
    }

    #[test]
    fn every_items_worth_is_what_the_analysis_derived() {
        let items = live().items;
        let expected: Value = fixture("rating/item-profiles.json");
        let expected = expected["items"].as_object().unwrap();
        assert_eq!((items.len(), expected.len()), (868, 868));
        for (id, want) in expected {
            let got = &items[&id.parse::<i64>().unwrap()];
            let groups = GROUP_KEYS.map(|key| int(&want["groups"], key));
            assert_eq!(
                (got.price, got.read, got.support, got.boots, got.groups),
                (
                    int(want, "price"),
                    want["read"].as_bool().unwrap(),
                    want["support"].as_bool().unwrap(),
                    want["boots"].as_bool().unwrap(),
                    groups
                ),
                "item {id}"
            );
        }
        let read = items.values().filter(|item| item.read).count();
        let priced = items.values().filter(|item| item.groups != [0; 7]).count();
        assert_eq!((read, priced), (690, 611));
    }

    /// A vector's line: its mode and the classifier's fields, its champion listed with the roles
    /// the vector gives.
    fn vector_line(input: &Value, items: &Roles) -> (Game, Participant, Roles) {
        let champion = int(input, "championId");
        let listed: Vec<String> = input["championRoles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|role| role.as_str().unwrap().to_owned())
            .collect();
        let game = Game {
            game_mode: text(input, "mode").to_owned(),
            ..Game::default()
        };
        let slot = |index: usize| int(input, &format!("item{index}"));
        let participant = Participant {
            champion_id: champion,
            team_position: text(input, "teamPosition").to_owned(),
            stats: Stats {
                role_bound_item: int(input, "roleBoundItem"),
                item0: slot(0),
                item1: slot(1),
                item2: slot(2),
                item3: slot(3),
                item4: slot(4),
                item5: slot(5),
                item6: slot(6),
                total_damage_dealt_to_champions: int(input, "totalDamageDealtToChampions"),
                magic_damage_dealt_to_champions: int(input, "magicDamageDealtToChampions"),
                ..Stats::default()
            },
            ..Participant::default()
        };
        let roles = Roles {
            champions: HashMap::from([(champion, champion_roles(&listed))]),
            items: items.items.clone(),
        };
        (game, participant, roles)
    }

    fn position_key(position: Option<Position>) -> &'static str {
        position.map_or("", Position::key)
    }

    #[test]
    fn every_classifier_vector_is_read_as_the_analysis_read_it() {
        let items = live();
        let vectors: Value = fixture("rating/classifier-vectors.json");
        let mut steps = HashMap::new();
        for vector in vectors["vectors"].as_array().unwrap() {
            let (id, expected) = (&vector["id"], &vector["expected"]);
            let (game, participant, roles) = vector_line(&vector["input"], &items);
            let decision = decide(&game, &participant, &roles);
            assert_eq!(
                decision.role.map(Role::key),
                expected["role"].as_str(),
                "{id}: role"
            );
            assert_eq!(
                decision.step.key(),
                expected["step"].as_str().unwrap(),
                "{id}: step"
            );
            if let Some(want) = expected["position"].as_str() {
                assert_eq!(position_key(decision.position), want, "{id}: position");
            }
            let (p, want) = (decision.profile, &expected["profile"]);
            assert_eq!(
                (p.groups, p.off, p.all, p.price, p.support_item),
                (
                    GROUP_KEYS.map(|key| int(want, key)),
                    int(want, "off"),
                    int(want, "all"),
                    int(want, "price"),
                    want["support_item"].as_bool().unwrap()
                ),
                "{id}: profile"
            );
            for (name, ours) in [
                ("s_off", p.s_off),
                ("s_def", p.s_def),
                ("s_sup", p.s_sup),
                ("s_ap", p.s_ap),
                ("a", p.a),
                ("k", p.k),
                ("l", p.l),
                ("magic", p.magic),
            ] {
                let theirs = want[name].as_f64().unwrap();
                assert!((ours - theirs).abs() < 1e-6, "{id}: {name} {ours} {theirs}");
            }
            *steps.entry(decision.step.key()).or_insert(0) += 1;
        }
        assert_eq!(steps.values().sum::<i32>(), 149);
        assert_eq!(
            [
                "position", "unlisted", "thin", "off_list", "second", "first"
            ]
            .map(|step| steps.get(step).copied().unwrap_or(0)),
            [13, 2, 9, 7, 43, 75]
        );
    }

    /// A line of `champion` in `mode` with `items` and `damage` (magic, of all) to champions.
    fn line(
        mode: &str,
        champion: i64,
        position: &str,
        items: [i64; 6],
        damage: (i64, i64),
    ) -> (Game, Participant) {
        let game = Game {
            game_mode: mode.to_owned(),
            ..Game::default()
        };
        let participant = Participant {
            champion_id: champion,
            team_position: position.to_owned(),
            stats: Stats {
                item0: items[0],
                item1: items[1],
                item2: items[2],
                item3: items[3],
                item4: items[4],
                item5: items[5],
                magic_damage_dealt_to_champions: damage.0,
                total_damage_dealt_to_champions: damage.1,
                ..Stats::default()
            },
            ..Participant::default()
        };
        (game, participant)
    }

    #[test]
    fn the_same_champion_built_another_way_plays_another_role() {
        let roles = live();
        assert_eq!(roles.champions[&3], [Role::Tank, Role::Mage], "Galio");
        // Galio with Luden's Echo, Shadowflame, Rabadon's Deathcap and Sorcerer's Shoes:
        // ability power, magic damage.
        let (game, mage) = line(
            "KIWI",
            3,
            "",
            [6655, 4645, 3089, 3020, 0, 0],
            (30_000, 32_000),
        );
        assert_eq!(game_role(&game, &mage, &roles), Some(Role::Mage));
        // With Sunfire Aegis, Thornmail, Spirit Visage and Plated Steelcaps: a tank.
        let (game, tank) = line(
            "KIWI",
            3,
            "",
            [3068, 3075, 3065, 3047, 0, 0],
            (12_000, 15_000),
        );
        assert_eq!(game_role(&game, &tank, &roles), Some(Role::Tank));
        // Nothing bought yet says nothing: the first role.
        let (game, bare) = line("KIWI", 3, "", [1001, 0, 0, 0, 0, 0], (0, 0));
        let read = decide(&game, &bare, &roles);
        assert_eq!((read.role, read.step), (Some(Role::Tank), Step::Thin));
    }

    #[test]
    fn on_the_rift_a_supports_position_is_a_support_whatever_the_build() {
        let roles = live();
        // Galio's mage build again, at UTILITY.
        let (game, galio) = line(
            "CLASSIC",
            3,
            "UTILITY",
            [6655, 4645, 3089, 3020, 0, 0],
            (30_000, 32_000),
        );
        let read = decide(&game, &galio, &roles);
        assert_eq!(
            (read.role, read.step, read.position),
            (Some(Role::Support), Step::Position, Some(Position::Utility))
        );
        // Without a position the role-bound slot says where: the support's control ward.
        let (game, mut warded) = line("CLASSIC", 3, "", [0; 6], (0, 0));
        warded.stats.role_bound_item = 2055;
        assert_eq!(position(&game, &warded, &roles), Some(Position::Utility));
        // ARAM has no positions.
        let (game, aram) = line("ARAM", 3, "UTILITY", [0; 6], (0, 0));
        assert_eq!(position(&game, &aram, &roles), None);
        assert_ne!(decide(&game, &aram, &roles).step, Step::Position);
    }

    #[test]
    fn without_a_catalog_a_line_has_no_role_but_its_position_still_counts() {
        let (game, line) = line("CLASSIC", 98, "TOP", [3068, 3075, 3065, 3047, 0, 0], (0, 0));
        assert_eq!(game_role(&game, &line, &Roles::new()), None);
        let support = Participant {
            team_position: "UTILITY".into(),
            ..line
        };
        assert_eq!(
            game_role(&game, &support, &Roles::new()),
            Some(Role::Support)
        );
        // Champions alone: the first role, as nothing bought can be read.
        let shen = Roles::from_champions([(98, vec![Role::Tank])]);
        let (game, top) = self::line("CLASSIC", 98, "TOP", [0; 6], (0, 0));
        assert_eq!(game_role(&game, &top, &shen), Some(Role::Tank));
    }

    #[test]
    fn an_items_stats_are_read_from_its_description() {
        let stats = stats_of(
            "<mainText><stats><attention>45</attention> 攻击力<br><attention>20%</attention> 暴击几率<br/>\
             <ornnBonus>+300</ornnBonus> 生命值<br />没有数字<br><attention>5</attention> 攻击力</stats>…</mainText>",
        );
        assert_eq!(
            stats,
            [
                ("攻击力".to_owned(), 5000),
                ("暴击几率%".to_owned(), 2000),
                ("生命值".to_owned(), 30_000),
            ]
        );
        assert_eq!(stats_of("<stats></stats>"), []);
        assert_eq!(stats_of("no stats"), []);
        // Sterak's Gage's kind: damage without a damage stat is priced as a thousand gold of it.
        let silent = item_profile(
            3200,
            "<stats><attention>400</attention> 生命值</stats>",
            &["Damage".into(), "Health".into()],
        );
        assert_eq!(silent.groups[Group::Ad as usize], SILENT_DAMAGE * UNIT);
        assert!(silent.read && !silent.support && !silent.boots);
        // Another language's client: no stat is priced, so the damage is not either, and its
        // builds are too thin to read (Black Cleaver as an en_US client describes it).
        let english = item_profile(
            3000,
            "<mainText><stats><attention>40</attention> Attack Damage<br><attention>400</attention> \
             Health<br><attention>20</attention> Ability Haste</stats></mainText>",
            &["Damage".into(), "Health".into()],
        );
        assert_eq!(english.groups, [0; 7]);
        let ward = item_profile(0, "", &["Trinket".into()]);
        assert!(!ward.read);
    }
}
