//! User settings: the schema the window edits, and the file that keeps it.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    callout, comeback,
    notes::NoteTag,
    view::{Position, Tier},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub appearance: Appearance,
    pub general: General,
    pub automation: Automation,
    pub plugin: PluginSettings,
    pub profile: ProfileSettings,
    /// The build panel and where its numbers come from (`builds`).
    pub builds: BuildSettings,
    /// History: what the history lists show.
    pub history: HistorySettings,
    /// The Comebacks page (反击): the user's lines, their two shortcuts and the downloaded library;
    /// and the Phrases page's (快捷语) quick phrases, their shortcut and the trade's messages, kept
    /// here where 0.0.19 saved them (`comeback`).
    pub comeback: ComebackSettings,
    /// 玩家标记: the alert when a player the user marked comes into their match, and the marks in
    /// the client (`notes`). Set on that page alone.
    pub marks: MarkSettings,
    /// The experimental switches, each on its feature's page (对局 › WeGame 生涯数据): what is off
    /// until the user turns it on, having read what it risks.
    pub experimental: ExperimentalSettings,
}

/// What is off until the user turns it on, set on its feature's own page (对局 › WeGame 生涯数据).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ExperimentalSettings {
    /// WeGame 生涯数据: each player's games on their champion as WeGame records them, read with
    /// the WeGame login the user makes in winer's own window (`wegame`). Off by default.
    pub wegame: bool,
}

/// 玩家标记 (`notes`): the alert when a player the user marked comes into their match, once a match
/// for each, and the marks in the client's champ select and lobby. A file from before 0.0.28 has
/// none of it and gets these defaults.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MarkSettings {
    /// 进对局时提醒: tell the user once in winer's window (a toast, the activity feed, the 对局
    /// page's banner) and in the client's champ select (with `highlight`): their teammates in champ
    /// select, those whose identity the client hides too, and once the game has loaded the ten. On
    /// by default.
    pub alert: bool,
    /// 提醒哪些标记: the tags that alert; all five by default. A note with text alone never does.
    pub alert_tags: MarkTags,
    /// 对面的玩家也提醒: the enemies too, once the game has loaded, and only in winer's window and the
    /// match details panel, never in the client. Off by default.
    pub enemies: bool,
    /// 在客户端里高亮和提醒: in the client (the plugin), the rows of marked teammates in champ
    /// select, the marked lobby members, and the panel of marked teammates the alert names. On by
    /// default.
    pub highlight: bool,
}

impl Default for MarkSettings {
    fn default() -> Self {
        Self {
            alert: true,
            alert_tags: MarkTags::default(),
            enemies: false,
            highlight: true,
        }
    }
}

/// A switch for each tag, all on by default. Kept as switches rather than a list: a tag a later
/// winer adds is on in a file without it, and a file naming a tag this version does not know
/// still reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MarkTags {
    pub ace: bool,
    pub reliable: bool,
    pub weak: bool,
    pub toxic: bool,
    pub troll: bool,
}

impl Default for MarkTags {
    fn default() -> Self {
        Self {
            ace: true,
            reliable: true,
            weak: true,
            toxic: true,
            troll: true,
        }
    }
}

impl MarkTags {
    pub fn covers(&self, tag: NoteTag) -> bool {
        match tag {
            NoteTag::Ace => self.ace,
            NoteTag::Reliable => self.reliable,
            NoteTag::Weak => self.weak,
            NoteTag::Toxic => self.toxic,
            NoteTag::Troll => self.troll,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    pub theme: Theme,
    pub accent: Accent,
    pub density: Density,
    /// Base font size in px, 12–16.
    pub font_size: u8,
    pub reduce_motion: bool,
    // The desktop card's artwork. Auto uses the theme's own cover.
    pub cover: Cover,
    // The in-client panels follow the desktop theme unless explicitly overridden.
    pub client_theme: Option<Theme>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            accent: Accent::Default,
            density: Density::Comfortable,
            font_size: 13,
            reduce_motion: false,
            cover: Cover::Auto,
            client_theme: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Light or dark, following the OS.
    System,
    Light,
    Dark,
    Graphite,
    /// Navy and gold, after the client itself.
    Hextech,
    #[default]
    Moon,
    Gold,
    Neon,
    Sakura,
    Ink,
    Aurora,
    Mist,
    Ember,
    Arcade,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Cover {
    #[default]
    Auto,
    Moon,
    Gold,
    Neon,
    Sakura,
    Ember,
    Classic,
    Aurora,
    Mist,
    Arcade,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Accent {
    /// The theme's own accent.
    #[default]
    Default,
    Gold,
    Blue,
    Teal,
    Green,
    Orange,
    Pink,
    Purple,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct General {
    /// Closing the window keeps winer in the tray.
    pub close_to_tray: bool,
    pub language: Language,
    /// Fetch what Hextech ARAM's augments do from ARAM.GG; without it they show name and icon only.
    pub augment_details: bool,
    /// The roast titles beside a grade (`rating::FormTitle` and the scoreboard's own).
    pub titles: bool,
    // Social.
    /// The global shortcut that shows and hides the window, in [`normalize_hotkey`]'s form; `None`
    /// turns it off. A file without the field gets the default; `null` keeps it off.
    pub hotkey: Option<String>,
    /// winer checks for updates on its own and downloads what it finds; the title bar then offers
    /// the restart that installs it. Off, it asks the update server only when the user checks.
    pub auto_update: bool,
    /// The shortcut that shows both teams above the game (对局详情), in [`normalize_hotkey`]'s form;
    /// `None`, the default, turns it off. Heard only while a game runs with its window in front,
    /// through the game's keyboard hook, and never registered with the system: outside the game
    /// the combination stays every other program's. Never one another shortcut holds.
    pub details_hotkey: Option<String>,
    /// Whether the panel shows while the shortcut is held, or from one press to the next.
    pub details_mode: DetailsMode,
    /// 赛后战报: the report of each game just ended, in a small window of winer's own.
    pub post_game: PostGameSettings,
}

impl Default for General {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            language: Language::ZhCn,
            augment_details: true,
            titles: true,
            hotkey: Some(DEFAULT_HOTKEY.to_owned()),
            auto_update: true,
            details_hotkey: None,
            details_mode: DetailsMode::Hold,
            post_game: PostGameSettings::default(),
        }
    }
}

/// How the match details shortcut shows the panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DetailsMode {
    /// While the shortcut is held, gone once it is let go, as WeGame's 对局详情.
    #[default]
    Hold,
    /// One press shows it, the next hides it.
    Toggle,
}

/// 赛后战报: once a game matched against other players ends, its report (the user's team's five
/// lines, their scores and the MVP or SVP among them, and the share card a click away) shows in a
/// small window of winer's own at the bottom right of the client's screen, then goes by itself
/// (`Service::post_game`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PostGameSettings {
    /// 每局结束后弹出赛后战报. On by default (the owner's choice, 2026-12-17), for a file from
    /// before it too.
    pub enabled: bool,
    /// 自动收起: the seconds the report stays before it goes, one of
    /// [`PostGameSettings::HIDE_AFTER`]; the pointer over it holds it.
    pub hide_after: u32,
}

impl PostGameSettings {
    /// 10 s, 15 s, 30 s and 60 s.
    pub const HIDE_AFTER: [u32; 4] = [10, 15, 30, 60];
    pub const DEFAULT_HIDE_AFTER: u32 = 15;

    /// A time that is not one of the choices becomes the default.
    fn normalize(&mut self) {
        if !Self::HIDE_AFTER.contains(&self.hide_after) {
            self.hide_after = Self::DEFAULT_HIDE_AFTER;
        }
    }
}

impl Default for PostGameSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            hide_after: Self::DEFAULT_HIDE_AFTER,
        }
    }
}

// ---- Social: the hotkey's combinations ----

/// Not bound by the game, the client or Windows by default. The first choice, Ctrl+Shift+W, was
/// already held by another program on the QA host (2026-10-06), as was Ctrl+Shift+Q; this one was
/// free there.
pub const DEFAULT_HOTKEY: &str = "Alt+Backquote";

/// The match details shortcut the settings page offers to switch it on with: beside the window's,
/// and bound to nothing in the game by default. It is heard only in the game, so the editors that
/// use Ctrl+` outside it keep it.
pub const DETAILS_HOTKEY: &str = "Ctrl+Backquote";

/// The keys a combination can end in besides letters, digits and F1–F24, by the names
/// [`normalize_hotkey`] writes. Each is one the shell's shortcut parser accepts.
pub const HOTKEY_KEYS: &[&str] = &[
    "Space",
    "Insert",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
    "Backquote",
    "Minus",
    "Equal",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "Semicolon",
    "Quote",
    "Comma",
    "Period",
    "Slash",
    "Num0",
    "Num1",
    "Num2",
    "Num3",
    "Num4",
    "Num5",
    "Num6",
    "Num7",
    "Num8",
    "Num9",
    "NumAdd",
    "NumSubtract",
    "NumMultiply",
    "NumDivide",
    "NumDecimal",
    "Pause",
    "ScrollLock",
    "PrintScreen",
];

/// A combination in one spelling, `Ctrl+Alt+Shift+Super+Key` (the modifiers that are there, in that
/// order), or `None` when it is not one. At least one of Ctrl, Alt and Super is required: a key
/// alone, or with Shift alone, is typed in chat and in the game. Accepts the browser's key codes
/// (`KeyW`, `Digit1`, `ArrowUp`, `Numpad1`) and `Win`, `Meta`, `Cmd` for Super.
pub fn normalize_hotkey(text: &str) -> Option<String> {
    let (mut ctrl, mut alt, mut shift, mut super_) = (false, false, false, false);
    let mut key = None;
    for token in text.split('+').map(str::trim) {
        if token.is_empty() || key.is_some() {
            return None;
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "super" | "win" | "meta" | "cmd" | "command" => super_ = true,
            _ => key = Some(hotkey_key(token)?),
        }
    }
    let key = key?;
    if !(ctrl || alt || super_) {
        return None;
    }
    let mut parts: Vec<&str> = [
        (ctrl, "Ctrl"),
        (alt, "Alt"),
        (shift, "Shift"),
        (super_, "Super"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    parts.push(&key);
    Some(parts.join("+"))
}

/// One key's canonical name, from ours or the browser's (`KeyW`, `Digit1`, `ArrowUp`, `Numpad1`).
fn hotkey_key(token: &str) -> Option<String> {
    let upper = token.to_ascii_uppercase();
    let bare = upper
        .strip_prefix("KEY")
        .or_else(|| upper.strip_prefix("DIGIT"))
        .filter(|rest| rest.len() == 1)
        .unwrap_or(&upper);
    if bare.len() == 1 && bare.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(bare.to_owned());
    }
    if let Some(number) = bare.strip_prefix('F').and_then(|n| n.parse::<u8>().ok())
        && (1..=24).contains(&number)
        && !bare.starts_with("F0")
    {
        return Some(format!("F{number}"));
    }
    let named = if let Some(rest) = bare.strip_prefix("ARROW") {
        rest.to_owned()
    } else if let Some(rest) = bare.strip_prefix("NUMPAD") {
        format!("NUM{rest}")
    } else {
        bare.to_owned()
    };
    HOTKEY_KEYS
        .iter()
        .find(|name| name.eq_ignore_ascii_case(&named))
        .map(|name| (*name).to_owned())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum Language {
    #[default]
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en")]
    En,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Automation {
    pub accept: AcceptRule,
    pub pick: PickRule,
    pub ban: BanRule,
    /// Return to the lobby after the post-game screen.
    pub play_again: bool,
    pub callout: CalloutRule,
    pub bench: BenchRule,
    /// The kinds of game each rule acts in; a switched-on rule does nothing elsewhere.
    pub scopes: Scopes,
    /// Runes and summoner spells set up once a champion is the player's: the user's own setup, and
    /// the recommendation where that switch is on (`loadout`).
    pub loadout: LoadoutRule,
    /// Experimental: write winer's item set for a champion once it is locked in (`loadout`).
    pub item_sets: bool,
    /// Claim the rewards that need no choice after connecting and after each game (`rewards`).
    /// Not scoped by mode: the rewards are the account's.
    pub claim_rewards: bool,
}

impl Automation {
    /// Whether to go back to the lobby after a game of `mode`.
    pub fn plays_again(&self, mode: Option<Mode>) -> bool {
        self.play_again && self.scopes.covers(Scoped::PlayAgain, mode)
    }

    /// Whether runes and spells are set up in a game of `mode` (自动应用我的方案).
    pub fn restores_loadout(&self, mode: Option<Mode>) -> bool {
        self.loadout.apply_mine && self.scopes.covers(Scoped::Loadout, mode)
    }

    /// Whether winer's item set is written by itself in a game of `mode`.
    pub fn writes_item_sets(&self, mode: Option<Mode>) -> bool {
        self.item_sets && self.scopes.covers(Scoped::ItemSets, mode)
    }
}

/// A kind of game, as the automation tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Ranked Summoner's Rift.
    Ranked,
    /// Every other Summoner's Rift queue: draft, blind, quickplay, swiftplay.
    Normal,
    /// ARAM.
    Aram,
    /// Hextech ARAM.
    Hextech,
    /// Arena.
    Arena,
    /// The rest: URF, One for All, rotating modes, tutorials.
    Other,
}

impl Mode {
    pub const ALL: [Self; 6] = [
        Self::Ranked,
        Self::Normal,
        Self::Aram,
        Self::Hextech,
        Self::Arena,
        Self::Other,
    ];

    /// The kind of a queue of `game_mode` (`CLASSIC`, `ARAM`, `KIWI`, …), ranked or not.
    pub fn of(game_mode: &str, ranked: bool) -> Self {
        match game_mode.to_ascii_uppercase().as_str() {
            "CLASSIC" | "SWIFTPLAY" if ranked => Self::Ranked,
            "CLASSIC" | "SWIFTPLAY" => Self::Normal,
            "ARAM" => Self::Aram,
            "KIWI" => Self::Hextech,
            "CHERRY" => Self::Arena,
            _ => Self::Other,
        }
    }
}

/// One of the rules that can be limited to some kinds of game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scoped {
    Accept,
    Pick,
    Ban,
    Callout,
    Bench,
    PlayAgain,
    Loadout,
    ItemSets,
}

impl Scoped {
    /// The kinds of game the rule can act in at all: nobody picks or bans in ARAM, and only ARAM
    /// has a bench. Arena has no rune page and hands everyone the same two spells (the client's
    /// spell list offers `CHERRY` two, both fixed), so there is no loadout to set up there.
    pub fn applicable(self) -> &'static [Mode] {
        const PICKED: [Mode; 4] = [Mode::Ranked, Mode::Normal, Mode::Arena, Mode::Other];
        const LOADOUT: [Mode; 5] = [
            Mode::Ranked,
            Mode::Normal,
            Mode::Aram,
            Mode::Hextech,
            Mode::Other,
        ];
        const ITEM_SETS: [Mode; 5] = [
            Mode::Ranked,
            Mode::Normal,
            Mode::Aram,
            Mode::Hextech,
            Mode::Arena,
        ];
        match self {
            Self::Pick | Self::Ban => &PICKED,
            Self::Bench => &[Mode::Aram, Mode::Hextech],
            Self::Accept | Self::Callout | Self::PlayAgain => &Mode::ALL,
            Self::Loadout => &LOADOUT,
            Self::ItemSets => &ITEM_SETS,
        }
    }
}

/// Where each rule acts, by kind of game. Every rule starts out everywhere it can act.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Scopes {
    pub accept: Vec<Mode>,
    pub pick: Vec<Mode>,
    pub ban: Vec<Mode>,
    /// Where the callout goes out by itself; sending it by hand works everywhere.
    pub callout: Vec<Mode>,
    pub bench: Vec<Mode>,
    pub play_again: Vec<Mode>,
    pub loadout: Vec<Mode>,
    pub item_sets: Vec<Mode>,
}

impl Default for Scopes {
    fn default() -> Self {
        let all = |rule: Scoped| rule.applicable().to_vec();
        Self {
            accept: all(Scoped::Accept),
            pick: all(Scoped::Pick),
            ban: all(Scoped::Ban),
            callout: all(Scoped::Callout),
            bench: all(Scoped::Bench),
            play_again: all(Scoped::PlayAgain),
            loadout: all(Scoped::Loadout),
            item_sets: all(Scoped::ItemSets),
        }
    }
}

impl Scopes {
    fn modes(&self, rule: Scoped) -> &[Mode] {
        match rule {
            Scoped::Accept => &self.accept,
            Scoped::Pick => &self.pick,
            Scoped::Ban => &self.ban,
            Scoped::Callout => &self.callout,
            Scoped::Bench => &self.bench,
            Scoped::PlayAgain => &self.play_again,
            Scoped::Loadout => &self.loadout,
            Scoped::ItemSets => &self.item_sets,
        }
    }

    /// Whether `rule` acts in a game of `mode`. A game whose kind is not known counts only for a
    /// rule left on everywhere it can act.
    pub fn covers(&self, rule: Scoped, mode: Option<Mode>) -> bool {
        let modes = self.modes(rule);
        match mode {
            Some(mode) => modes.contains(&mode),
            None => rule.applicable().iter().all(|mode| modes.contains(mode)),
        }
    }

    /// Each list in canonical order, without a mode its rule cannot act in.
    fn normalize(&mut self) {
        for (rule, modes) in [
            (Scoped::Accept, &mut self.accept),
            (Scoped::Pick, &mut self.pick),
            (Scoped::Ban, &mut self.ban),
            (Scoped::Callout, &mut self.callout),
            (Scoped::Bench, &mut self.bench),
            (Scoped::PlayAgain, &mut self.play_again),
            (Scoped::Loadout, &mut self.loadout),
            (Scoped::ItemSets, &mut self.item_sets),
        ] {
            let chosen = std::mem::take(modes);
            *modes = rule
                .applicable()
                .iter()
                .copied()
                .filter(|mode| chosen.contains(mode))
                .collect();
        }
    }
}

/// Rank the team by recent form and say so in champ-select chat, one line per player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CalloutRule {
    /// Send once per champ select, as soon as every teammate's stats are in.
    pub auto: bool,
    /// Hold the automatic callout until [`Self::delay_ms`] after champ select opened; lines ready
    /// only later go as soon as they are.
    pub delay: bool,
    pub delay_ms: u32,
    pub audience: Audience,
    /// How a callout to the team goes out: one message, or a message a line.
    pub delivery: CalloutDelivery,
    pub include_self: bool,
    /// Sent before the players' lines, as written; empty sends none.
    pub header: String,
    /// One line per player, with `{standing}`, `{seat}` (the place in champ select's list: `1L`,
    /// `P1`), `{name}`, `{champion}`, `{games}`, `{winRate}`, `{kda}`, `{score}`, `{title}` and
    /// `{quip}`; a value left blank (a hidden name) takes the brackets around it with it. Empty
    /// means the language's default (`callout::template`); the Chinese default uses seat → tier
    /// → data columns and omits free-form names, titles and quips.
    pub template: String,
    /// How the team is split, and what the tiers are called.
    pub tiers: TierSet,
    /// The user's own tier names, best first, for `TierSet::Custom`: two to five, blanks skipped.
    pub custom_tiers: Vec<String>,
    // ---- The callout's shortcut, and the game's own chat (`callout::press`) ----
    /// The global shortcut that sends the callout, in [`normalize_hotkey`]'s form: in champ select
    /// the team's lines go to its chat, as 发送到队伍 sends them; while the game runs, with
    /// [`Self::in_game`] on, the lines [`Self::game_teams`] chooses are typed into the game's chat.
    /// `None`, the default, holds no combination, and the window's own combination is never taken.
    pub hotkey: Option<String>,
    /// While the game runs, the shortcut types the in-game lines into the game's team chat with
    /// synthesized key presses: the game's chat has no API. Off by default, since third-party input
    /// into the game may break its terms.
    pub in_game: bool,
    /// The line about the enemy to watch, with the placeholders of `template`; empty means the
    /// language's default (`callout::watch_template`).
    pub watch_template: String,
    /// The line about the enemy to go after; empty means `callout::target_template`.
    pub target_template: String,
    // ---- The callout in the game: the team's own lines, and whose lines are typed ----
    /// The line about each teammate in the game, with the placeholders of `template`; empty means
    /// the language's default (`callout::ally_template`), which names the champion.
    pub ally_template: String,
    /// Whose lines a press of the shortcut types in the game.
    pub game_teams: GameTeams,
    // ---- How each player's line reads ----
    /// The default line of each player (`callout::template`) and of each teammate in the game
    /// (`callout::ally_template`): one short line to compare, or emoji, title and quip as well.
    pub style: CalloutStyle,
}

impl Default for CalloutRule {
    fn default() -> Self {
        Self {
            auto: false,
            delay: true,
            delay_ms: 1500,
            audience: Audience::Team,
            delivery: CalloutDelivery::default(),
            include_self: true,
            header: String::new(),
            template: String::new(),
            tiers: TierSet::default(),
            custom_tiers: Vec::new(),
            hotkey: None,
            in_game: false,
            watch_template: String::new(),
            target_template: String::new(),
            ally_template: String::new(),
            game_teams: GameTeams::default(),
            style: CalloutStyle::default(),
        }
    }
}

/// How players are graded, best first; the names per language live in `callout.rs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TierSet {
    /// 峡谷五档: a team of five ranked against itself, one tier each, from 峡谷通天代 to 纯正牛马.
    #[default]
    RiftFive,
    /// 峡谷八档: eight grades, S+ to F, by fixed score bands (`rating::FORM_GRADES`), the same for
    /// everyone.
    Grades,
    /// 马系宇宙: seven horses, the team ranked against itself.
    HorseUniverse,
    /// 上等马 / 中等马 / 下等马.
    Horses,
    /// 独角马 / 上等马 / 中等马 / 下等马 / 纯牛马.
    HorsesFive,
    /// 峡谷之王 / 大腿 / 正常发挥 / 混子 / 提款机.
    Rift,
    /// `CalloutRule::custom_tiers`.
    Custom,
}

impl TierSet {
    /// A score maps to its grade on its own; every other set ranks a team against itself.
    pub fn absolute(self) -> bool {
        self == Self::Grades
    }
}

impl CalloutRule {
    pub const MAX_TIERS: usize = 5;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Audience {
    /// The team's champ-select chat.
    #[default]
    Team,
    /// Shown in this client only.
    Me,
}

/// How a callout to the team goes out (`service::say`). Shown only to the user, it is always one
/// message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CalloutDelivery {
    /// One message, its lines one under another, as a player pastes one.
    #[default]
    Block,
    /// A short message a line, a moment apart: for a team chat that takes a block back once shown,
    /// as was reported on 2026-10-07 (the default from 0.0.13 to 0.0.16).
    Lines,
}

/// How the callout writes each player when the user has not written their own line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CalloutStyle {
    /// One short line a player: seat, tier, win rate, KDA and form in aligned columns.
    Compact,
    /// Adds the tier's emoji and sample size. The Chinese team-safe default still omits free-form
    /// names, titles and quips; a custom template may use them.
    #[default]
    Rich,
}

/// Whose lines the callout's shortcut types into the game's chat (`callout::typed`), at most
/// `callout::GAME_LINE_LIMIT` a press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GameTeams {
    /// The enemy to watch and the one to go after: what one speaks up in a game for.
    #[default]
    Enemies,
    /// Every rated teammate, as in champ select, by champion.
    Allies,
    /// The enemy lines, then the team's.
    Both,
}

/// The Quick chat page (快捷喊话, `comeback`, the Comebacks page up to 0.0.24): a press of either
/// random-line shortcut sends one line at random, and a quick message's own shortcut that message;
/// in champ select to its chat, while the game runs typed into the game's chat (with
/// [`Self::in_game`]). The Phrases page edits [`Self::phrases`], [`Self::phrase_hotkey`] and
/// [`Self::trade`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ComebackSettings {
    /// The user's own lines, one a message: control characters out, trimmed, blanks dropped, at
    /// most [`Self::LINE_LIMIT`] of [`Self::LINE_LENGTH`] characters. winer ships none.
    pub lines: Vec<String>,
    /// The shortcut that sends a line to the team: champ select's chat, or the game's team chat.
    /// In [`normalize_hotkey`]'s form; never one the window or the callout holds.
    pub hotkey: Option<String>,
    /// The shortcut that sends a line to everyone in the game (`/all ` before it); in champ select
    /// to its chat, which only the team reads.
    pub all_hotkey: Option<String>,
    /// While the game runs, the shortcuts type the line into the game's chat with synthesized key
    /// presses. Off by default, as the callout's: third-party input into the game, and abusive
    /// chat, may get the account muted or banned.
    pub in_game: bool,
    /// Champ select's quick phrases (选人快捷语), each sent to one teammate from the Live page, with
    /// `{seat}`, `{champion}` and `{name}`: at most [`Self::PHRASE_LIMIT`] of
    /// [`Self::LINE_LENGTH`] characters. Empty means the language's own
    /// (`comeback::default_phrases`).
    pub phrases: Vec<String>,
    /// The shortcut that sends the first quick phrase, in champ select, to the teammate the user
    /// has just asked to trade champions with (交换). In [`normalize_hotkey`]'s form; never one the
    /// window, the callout or the comebacks hold.
    pub phrase_hotkey: Option<String>,
    /// The library downloaded on the user's request (在线语录), and whether a press picks from it.
    pub library: LibraryRule,
    /// What champ select's trades (交换) send by themselves, off by default: the first quick phrase
    /// when the user asks a teammate, a thank-you once the champions are swapped.
    pub trade: TradeRule,
    /// The Quick chat page's own messages (快捷消息), each sent whole by its own shortcut: at most
    /// [`Self::QUICK_LIMIT`], none blank, of [`Self::LINE_LENGTH`] characters. winer ships none.
    pub messages: Vec<QuickMessage>,
    /// Experimental, off by default (自定义发送间隔): the interval set there spaces every line
    /// instead of `comeback::SPACING`. The test build of 2026-12-06 saved the same switch as
    /// `holdRepeat` (长按连发, since dropped), so that name is read too.
    #[serde(alias = "holdRepeat")]
    pub spacing: CustomSpacing,
    /// 赛后喊话 (the owner's requests of 2026-12-14 and 2026-12-16): the user's sentences, which one
    /// press of its shortcut types into the game's chat for everyone, each its own message, while
    /// the game runs and [`Self::in_game`] is on.
    pub post_game: PostGameRule,
}

/// 赛后喊话: up to [`Self::LIMIT`] sentences of [`ComebackSettings::LINE_LENGTH`] characters, none
/// blank, typed in order into the game's chat for everyone (`/all `) by one press of
/// [`Self::hotkey`] while the game runs, [`Self::interval_ms`] more between every two messages than
/// the typing's own wait for the chat box to close. winer ships none, and no shortcut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PostGameRule {
    pub lines: Vec<String>,
    /// In [`normalize_hotkey`]'s form; never one the window, the callout or another chat shortcut
    /// holds.
    pub hotkey: Option<String>,
    /// Between every two messages typed (two sentences, or two pieces of a long one), on top of
    /// the 0.6 s the typing keeps for the last chat box to close, within the custom spacing's
    /// bounds ([`CustomSpacing::MIN_MS`] to [`CustomSpacing::MAX_MS`]); 0.1 s by default, the
    /// owner's ask (2026-12-14). Whether the game's chat keeps every message that close is not
    /// measured: a user who sees some missing raises it.
    pub interval_ms: u32,
}

impl Default for PostGameRule {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            hotkey: None,
            interval_ms: Self::INTERVAL_MS,
        }
    }
}

impl PostGameRule {
    /// As many as the callout posts one a message.
    pub const LIMIT: usize = 6;
    pub const INTERVAL_MS: u32 = 100;
}

/// The Quick chat page's experimental custom spacing (自定义发送间隔), the owner's request of
/// 2026-12-06: while it is on, [`Self::interval_ms`] replaces `comeback::SPACING` between every two
/// lines the page's shortcuts and a trade send (`comeback::spacing`). One press still sends one
/// line, and a press within the spacing of the last line sends nothing; holding a shortcut down to
/// repeat its line was tried and dropped on 2026-12-07.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomSpacing {
    /// Off by default: a chat flooded by one player gets them reported.
    pub on: bool,
    /// The least time from one line's end to the next one's start, [`Self::MIN_MS`] to
    /// [`Self::MAX_MS`]. In a game two lines are also at least `game_chat::Pause::Message` apart
    /// (the shell's `game_chat::Floor`), whatever this says.
    pub interval_ms: u32,
}

impl CustomSpacing {
    pub const MIN_MS: u32 = 100;
    pub const MAX_MS: u32 = 3000;
}

impl Default for CustomSpacing {
    fn default() -> Self {
        Self {
            on: false,
            interval_ms: 500,
        }
    }
}

/// One of the Quick chat page's messages (快捷消息): in champ select its shortcut posts it in its
/// chat; while the game runs, with [`ComebackSettings::in_game`], it is typed into the game's team
/// chat, or with [`Self::all`] everyone's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct QuickMessage {
    /// One line: control characters out, trimmed.
    pub text: String,
    /// In [`normalize_hotkey`]'s form; never one the window, the callout, the comebacks, the quick
    /// phrase or an earlier message holds.
    pub hotkey: Option<String>,
    /// In the game, to everyone (`/all ` before it) rather than the team.
    pub all: bool,
}

/// The two messages a trade the user asks for (交换) may send without a key press, once each per
/// teammate per champ select (`comeback::trade_events`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct TradeRule {
    /// When the user asks a teammate to trade, the first quick phrase goes to that teammate.
    pub on_ask: bool,
    /// When a trade the user asked for went through, [`Self::thanks`] goes to that teammate.
    pub on_done: bool,
    /// The thank-you, with the quick phrases' `{seat}`, `{champion}` (the champion the user got)
    /// and `{name}`: one line of at most [`ComebackSettings::LINE_LENGTH`] characters. Empty means
    /// the language's own (`comeback::default_thanks`).
    pub thanks: String,
}

impl ComebackSettings {
    pub const LINE_LIMIT: usize = 100;
    pub const LINE_LENGTH: usize = 200;
    pub const PHRASE_LIMIT: usize = 20;
    /// The quick messages there can be, each with a shortcut of its own (the shell holds that many).
    pub const QUICK_LIMIT: usize = 10;
}

/// Whether a comeback may come from the downloaded library (`comeback::Library`), and from which
/// of its two sets. Nothing changes while no library is downloaded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct LibraryRule {
    /// Off by default: the user turns it on after downloading, on the Comebacks page.
    pub enabled: bool,
    pub level: LibraryLevel,
}

/// The library's two sets, as its authors named them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LibraryLevel {
    /// 口吐芬芳: the library's `min` lines.
    #[default]
    Mild,
    /// 火力全开: its `max` lines.
    Strong,
    /// Both sets.
    Both,
}

/// When the ARAM wishlist may act. A missing setting keeps the established swap policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BenchTiming {
    #[default]
    Earliest,
    /// Require an explicit indication that this player can take this champion. Without it,
    /// suggest the champion for a manual choice instead of sending a swap request.
    WhenAvailable,
}

/// ARAM: prefer a champion on the shared bench to a lower-ranked champion in hand.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct BenchRule {
    pub enabled: bool,
    /// Best first.
    pub champions: Vec<i64>,
    pub timing: BenchTiming,
}

impl BenchRule {
    pub const LIMIT: usize = 20;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct AcceptRule {
    pub enabled: bool,
    /// Wait this long before accepting, so a match found by accident can still be declined.
    pub delay_ms: u32,
}

impl Default for AcceptRule {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_ms: 1500,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PickRule {
    pub enabled: bool,
    /// Lock the pick in; otherwise only hover it and leave the lock to the user.
    pub lock_in: bool,
    /// Show the first choice as an intent during the planning phase.
    pub declare_intent: bool,
    pub champions: ChampionPool,
    /// Sent to a lane the player did not ask for (补位), pick from that lane's own list only, never
    /// from `any`: a list for any lane was chosen for the lanes the player plays.
    pub skip_when_filled: bool,
}

impl Default for PickRule {
    fn default() -> Self {
        Self {
            enabled: false,
            lock_in: true,
            declare_intent: true,
            champions: ChampionPool::default(),
            skip_when_filled: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct BanRule {
    pub enabled: bool,
    pub champions: ChampionPool,
}

/// Champions in order of preference, per assigned position, with `any` as the fallback.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ChampionPool {
    pub any: Vec<i64>,
    pub top: Vec<i64>,
    pub jungle: Vec<i64>,
    pub middle: Vec<i64>,
    pub bottom: Vec<i64>,
    pub utility: Vec<i64>,
}

impl ChampionPool {
    pub const LIMIT: usize = 10;

    pub fn list(&self, position: Position) -> &[i64] {
        match position {
            Position::Top => &self.top,
            Position::Jungle => &self.jungle,
            Position::Middle => &self.middle,
            Position::Bottom => &self.bottom,
            Position::Utility => &self.utility,
        }
    }

    /// The position's own list, then `any`, without repeats.
    /// The position's own list alone, without `any`: for a player sent to a lane they did not ask
    /// for.
    pub fn own_candidates(&self, position: Option<Position>) -> Vec<i64> {
        position
            .map(|position| self.list(position).to_vec())
            .unwrap_or_default()
    }

    pub fn candidates(&self, position: Option<Position>) -> Vec<i64> {
        let own = position
            .map(|position| self.list(position))
            .unwrap_or_default();
        let mut seen = Vec::new();
        for &id in own.iter().chain(&self.any) {
            if !seen.contains(&id) {
                seen.push(id);
            }
        }
        seen
    }

    fn normalize(&mut self) {
        for list in [
            &mut self.any,
            &mut self.top,
            &mut self.jungle,
            &mut self.middle,
            &mut self.bottom,
            &mut self.utility,
        ] {
            let mut kept = Vec::with_capacity(list.len());
            for &id in list.iter() {
                if id > 0 && !kept.contains(&id) && kept.len() < Self::LIMIT {
                    kept.push(id);
                }
            }
            *list = kept;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PluginSettings {
    /// Whenever a client connects: link the loader winer ships unless one is already linked,
    /// install the plugin, and keep both current. Off, winer only keeps an installed plugin current.
    pub auto: bool,
    /// The teammate panel in champ select.
    pub team_panel: bool,
    /// Hide the esports pop-ups, and put a short note in place of the home page's news and events
    /// hub; the note brings the hub back until the client restarts.
    pub hide_promotions: bool,
    /// In the client's own champ select, a click on an ARAM bench champion swaps at once: the
    /// plugin lifts the cooldown and winer carries the swap out.
    pub bench_no_cooldown: bool,
    /// Pengu Loader's directory, when it cannot be found from the client.
    pub loader_dir: Option<String>,
    /// Experimental, off by default: while another program launches the client through IFEO (Pengu
    /// Loader 1.2, still a test build), link no loader of winer's own, write nothing into the
    /// configured folder and keep up only a loader the client links already. Off, such a program
    /// is only reported.
    pub pengu_ifeo: bool,
    // Social.
    /// In the client's friends list: the mode and running time of a friend's game, and one colour
    /// for the friends playing together.
    pub friend_status: bool,
    /// In the client's lobby: each member's recent form above their banner, and a click that opens
    /// their history in winer.
    pub lobby_panel: bool,
    // The history panel in the client.
    /// A click on a player in the client's lobby or champ select shows their latest games in a
    /// panel over the client page; off, the click opens their history in winer's window.
    pub history_in_client: bool,
    // Runes and spells (`loadout`).
    /// In the client's champ select, a panel at the bottom right with the runes and spells the
    /// player has, winer's recommendation and their own setup, and buttons that set them up.
    pub loadout_panel: bool,
    /// 每次选人自动展开: that panel starts unfolded at each champ select; off, folded, a click on its
    /// head unfolding it. Either way what the user does with it lasts that champ select only.
    pub loadout_panel_open: bool,
}

impl Default for PluginSettings {
    fn default() -> Self {
        Self {
            auto: true,
            team_panel: true,
            hide_promotions: false,
            bench_no_cooldown: true,
            loader_dir: None,
            pengu_ifeo: false,
            friend_status: true,
            lobby_panel: true,
            // The history panel in the client.
            history_in_client: true,
            loadout_panel: true,
            loadout_panel_open: true,
        }
    }
}

/// What friends see of the player that winer keeps for them: the rank in the friends list and the
/// status put back after the client resets it. Both act on the client by themselves, so both start
/// off. Neither is scoped by mode: the chat presence is the same in and out of every game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ProfileSettings {
    pub rank_disguise: RankDisguise,
    pub presence: PresenceRule,
}

/// The rank friends see in the friends list and on the hover card instead of the real one. Only the
/// chat presence changes: the real rank, matchmaking and the client's own profile do not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RankDisguise {
    pub enabled: bool,
    pub queue: DisguiseQueue,
    pub tier: Tier,
    /// Not shown from Master up, which have no divisions.
    pub division: Division,
}

impl Default for RankDisguise {
    fn default() -> Self {
        Self {
            enabled: false,
            queue: DisguiseQueue::Solo,
            tier: Tier::Diamond,
            division: Division::One,
        }
    }
}

// Runes, spells, builds and item sets (`loadout`, `builds`).

/// In champ select, once the champion is the player's: the user's own setup for it in this kind of
/// game and lane (我的方案) goes up, and winer's recommendation where they saved none, or for a
/// half the setup lacks. Read through `LoadoutRuleFile`, which brings a file from before the rename
/// over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LoadoutRule {
    /// 自动应用我的方案: the user's own setup goes up. On by default.
    pub apply_mine: bool,
    /// 没有我的方案时用推荐: the recommendation goes up where the user saved no setup, and for the
    /// half a setup lacks. Off by default.
    pub recommended: bool,
}

impl Default for LoadoutRule {
    fn default() -> Self {
        Self {
            apply_mine: true,
            recommended: false,
        }
    }
}

/// `automation.loadout` as a file holds it. Up to 0.0.27 the rule was 自动配置符文和召唤师技能,
/// `enabled` (off by default, `recommended` on by default); a file written since names it
/// `applyMine`, which is how the two are told apart. From an older file every user gets their own
/// setups put up, and the recommendation stays only where the old rule was on with it: one who had
/// the rule off does not start getting recommendations.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct LoadoutRuleFile {
    apply_mine: Option<bool>,
    enabled: Option<bool>,
    recommended: Option<bool>,
}

impl From<LoadoutRuleFile> for LoadoutRule {
    fn from(file: LoadoutRuleFile) -> Self {
        match file.apply_mine {
            Some(apply_mine) => Self {
                apply_mine,
                recommended: file.recommended.unwrap_or(Self::default().recommended),
            },
            None => Self {
                apply_mine: true,
                recommended: file.enabled.unwrap_or(false) && file.recommended.unwrap_or(true),
            },
        }
    }
}

impl<'de> Deserialize<'de> for LoadoutRule {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        LoadoutRuleFile::deserialize(deserializer).map(Self::from)
    }
}

/// The queue a disguised rank claims to be from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DisguiseQueue {
    /// Ranked solo/duo, `RANKED_SOLO_5x5`.
    #[default]
    Solo,
    /// Ranked flex, `RANKED_FLEX_SR`.
    Flex,
}

/// A division within a tier, as the client writes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Division {
    #[default]
    #[serde(rename = "I")]
    One,
    #[serde(rename = "II")]
    Two,
    #[serde(rename = "III")]
    Three,
    #[serde(rename = "IV")]
    Four,
}

/// The chat status winer puts back when the client resets it: on connecting to a client and after
/// each game (`profile::Keeper`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PresenceRule {
    pub remember: bool,
    /// `chat`, `away`, `mobile` or `offline`: the states the client takes from winer.
    pub availability: String,
    /// Put back as well when set; `None` leaves the client's own.
    pub status_message: Option<String>,
    /// While the mobile state is chosen and no message of the user's own is set, the status
    /// message says 手机在线: the Tencent client names that state 在线分组, while friends read a
    /// status message as written, in quotation marks (`docs/platform-notes.md`). Another state
    /// takes it away again. Off by default.
    pub mobile_message: bool,
}

impl Default for PresenceRule {
    fn default() -> Self {
        Self {
            remember: false,
            availability: "chat".into(),
            status_message: None,
            mobile_message: false,
        }
    }
}

/// The build panel: what players take on a champion, from public statistics.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct BuildSettings {
    /// Off, the panel is hidden and nothing is fetched.
    pub enabled: bool,
    /// Where Summoner's Rift numbers come from.
    pub rift_source: RiftSource,
    /// Where ARAM's numbers come from, or nowhere.
    pub aram_source: ModeSource,
    /// Where Arena's numbers come from, or nowhere.
    pub arena_source: ModeSource,
    /// Hextech ARAM asks ARAM.GG when Tencent has no numbers; off, Tencent's are the only ones.
    pub hextech_fallback: bool,
    /// Champ select on the Rift shows champions worth considering (`recommend`); shown only.
    pub recommend: bool,
}

impl Default for BuildSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            rift_source: RiftSource::Tencent,
            aram_source: ModeSource::OpGg,
            arena_source: ModeSource::OpGg,
            hextech_fallback: true,
            recommend: true,
        }
    }
}

impl PresenceRule {
    /// The availabilities winer sets. `dnd` is the client's own during a game and a request for it
    /// is ignored (`docs/platform-notes.md`).
    pub const AVAILABILITIES: [&str; 4] = ["chat", "away", "mobile", "offline"];
    /// The client's own limit on a status message is longer; the window's field stops here.
    pub const MESSAGE_LIMIT: usize = 120;
    /// What the status message says for the mobile state under [`Self::mobile_message`], in the
    /// Tencent client's language whatever the window's: it is there for that client's friends.
    pub const MOBILE_MESSAGE: &str = "手机在线";

    /// The status message this rule puts back over `current`, the client's: the user's own when one
    /// is kept; for the mobile state with its message on and no own message, the mobile message,
    /// though only where the client shows none while nothing is kept (`None` leaves the client's
    /// own); otherwise as kept.
    pub fn kept_message(&self, current: &str) -> Option<String> {
        let own = self
            .status_message
            .as_deref()
            .is_some_and(|message| !message.trim().is_empty());
        if !own && self.mobile_message && self.availability == "mobile" {
            let mobile = Self::MOBILE_MESSAGE.to_owned();
            return match self.status_message {
                Some(_) => Some(mobile),
                None => current.trim().is_empty().then_some(mobile),
            };
        }
        self.status_message.clone()
    }
}

// ---- History: the history lists ----

/// What the history lists show. Form leaves custom games out whatever these say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HistorySettings {
    /// Custom games stay out of the lists. On by default: practice and lobbies among friends are
    /// not the games a history is opened for, and they push those down the first page.
    pub hide_custom_games: bool,
    /// Where the share dialog starts each time it opens (战绩 › 更多 › 分享图).
    pub share: ShareDefaults,
    /// The history kept on this machine (设置 › 关于 › 存储空间 › 战绩缓存, `history_store`).
    pub store: HistoryStoreSettings,
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self {
            hide_custom_games: true,
            share: ShareDefaults::default(),
            store: HistoryStoreSettings::default(),
        }
    }
}

/// 战绩缓存: the games of one's own, of the players looked at and of those met in a game, kept on
/// this machine so a history read once opens at once, offline too, and is not read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryStoreSettings {
    /// 在本机保存战绩. On by default (the owner's choice, 2026-12-14); off, the file is removed.
    pub enabled: bool,
    /// 上限, in MB: one of [`HistoryStoreSettings::CAPS`].
    pub cap_mb: u32,
}

impl HistoryStoreSettings {
    /// 128 MB, 256 MB, 512 MB, 1 GB and 2 GB. A game takes about 5.5 KB, so 256 MB holds some
    /// 46,000 games; the owner's whole history of 1,500 games about 8 MB.
    pub const CAPS: [u32; 5] = [128, 256, 512, 1024, 2048];
    pub const DEFAULT_CAP: u32 = 256;

    pub fn cap_bytes(&self) -> u64 {
        u64::from(self.cap_mb) * 1024 * 1024
    }

    /// The cap as one of the choices: another value takes the nearest choice below it, or the
    /// smallest.
    fn normalize(&mut self) {
        if !Self::CAPS.contains(&self.cap_mb) {
            self.cap_mb = Self::CAPS
                .iter()
                .rev()
                .copied()
                .find(|&cap| cap <= self.cap_mb)
                .unwrap_or(Self::CAPS[0]);
        }
    }
}

impl Default for HistoryStoreSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            cap_mb: Self::DEFAULT_CAP,
        }
    }
}

/// The share dialog's switches as it opens; a switch in the dialog changes that share only. No
/// card prints a #tag, a game id, a puuid or a note, whatever these say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ShareDefaults {
    /// 显示我的名字 on one's own history.
    pub own_name: bool,
    /// 显示其他玩家名字: the other players on the full-game card, and the player whose history is
    /// shared when it is not one's own.
    pub other_names: bool,
    /// The card 分享这一局 opens on; a game without a full-game card (Arena) opens on the personal one.
    pub card: ShareGameCard,
}

impl Default for ShareDefaults {
    fn default() -> Self {
        Self {
            own_name: true,
            other_names: false,
            card: ShareGameCard::Personal,
        }
    }
}

/// 分享这一局's two cards: the player's own (个人) or the whole game's (全场).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ShareGameCard {
    #[default]
    Personal,
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RiftSource {
    /// The Tencent shards' own statistics (腾讯 101), the user's own server.
    #[default]
    Tencent,
    /// OP.GG's global statistics.
    OpGg,
}

/// Where a mode with one public source (ARAM, Arena) gets its numbers: that source, or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModeSource {
    /// OP.GG's global statistics.
    #[default]
    OpGg,
    /// Nothing is fetched for the mode.
    Off,
}

impl Settings {
    /// Clamps every value into range. Applied to anything read from disk or sent by the window.
    pub fn normalized(mut self) -> Self {
        self.history.store.normalize();
        self.general.post_game.normalize();
        let appearance = &mut self.appearance;
        appearance.font_size = appearance.font_size.clamp(12, 16);
        let automation = &mut self.automation;
        automation.accept.delay_ms = automation.accept.delay_ms.min(10_000);
        automation.pick.champions.normalize();
        automation.ban.champions.normalize();
        let callout = &mut automation.callout;
        callout.delay_ms = callout.delay_ms.min(10_000);
        callout.header = clip(&callout.header, 200);
        callout.template = clip(&callout.template, 200);
        callout.custom_tiers.truncate(CalloutRule::MAX_TIERS);
        for name in &mut callout.custom_tiers {
            *name = clip(name, 16);
        }
        let mut wishlist = Vec::with_capacity(automation.bench.champions.len());
        for &id in &automation.bench.champions {
            if id > 0 && !wishlist.contains(&id) && wishlist.len() < BenchRule::LIMIT {
                wishlist.push(id);
            }
        }
        automation.bench.champions = wishlist;
        automation.scopes.normalize();
        if let Some(dir) = &self.plugin.loader_dir {
            let dir = dir.trim();
            self.plugin.loader_dir = (!dir.is_empty()).then(|| dir.to_owned());
        }
        let presence = &mut self.profile.presence;
        if !PresenceRule::AVAILABILITIES.contains(&presence.availability.as_str()) {
            presence.availability = PresenceRule::default().availability;
        }
        if let Some(message) = &presence.status_message {
            presence.status_message = Some(clip(message, PresenceRule::MESSAGE_LIMIT));
        }
        // While the mobile message is on, that message is winer's to put up and take down, never one
        // the user keeps: kept, it would come back after the state had moved on.
        if presence.mobile_message
            && presence.status_message.as_deref() == Some(PresenceRule::MOBILE_MESSAGE)
        {
            presence.status_message = None;
        }
        // A combination that is not one turns the shortcut off rather than registering nonsense.
        self.general.hotkey = self.general.hotkey.as_deref().and_then(normalize_hotkey);
        // The callout's shortcut is spelled the same way, and never takes the window's combination:
        // the system holds one combination for one shortcut, and the window's was there first.
        let callout = &mut self.automation.callout;
        callout.hotkey = callout
            .hotkey
            .as_deref()
            .and_then(normalize_hotkey)
            .filter(|combination| self.general.hotkey.as_ref() != Some(combination));
        callout.watch_template = clip(&callout.watch_template, 200);
        callout.target_template = clip(&callout.target_template, 200);
        callout.ally_template = clip(&callout.ally_template, 200);
        // The Quick chat page's two shortcuts, the Phrases page's one and each quick message's are
        // spelled the same way and take no combination held before them: the window's, the
        // callout's, then each earlier one of theirs. A blank message goes, and its shortcut with
        // it, before the combinations are handed out.
        let comeback = &mut self.comeback;
        comeback.messages = std::mem::take(&mut comeback.messages)
            .into_iter()
            .filter_map(|message| {
                let text = comeback::clean_lines(
                    std::slice::from_ref(&message.text),
                    1,
                    ComebackSettings::LINE_LENGTH,
                )
                .pop()?;
                Some(QuickMessage { text, ..message })
            })
            .take(ComebackSettings::QUICK_LIMIT)
            .collect();
        let mut held = vec![self.general.hotkey.clone(), callout.hotkey.clone()];
        for shortcut in [
            &mut comeback.hotkey,
            &mut comeback.all_hotkey,
            &mut comeback.phrase_hotkey,
        ]
        .into_iter()
        .chain(
            comeback
                .messages
                .iter_mut()
                .map(|message| &mut message.hotkey),
        )
        .chain(std::iter::once(&mut comeback.post_game.hotkey))
        {
            *shortcut = shortcut
                .as_deref()
                .and_then(normalize_hotkey)
                .filter(|combination| !held.contains(&Some(combination.clone())));
            held.push(shortcut.clone());
        }
        // Match details: the same spelling, and last, so it never takes a combination a shortcut
        // from before it held. The game's keyboard hook would hear one press as two.
        self.general.details_hotkey = self
            .general
            .details_hotkey
            .as_deref()
            .and_then(normalize_hotkey)
            .filter(|combination| !held.contains(&Some(combination.clone())));
        comeback.lines = comeback::clean_lines(
            &comeback.lines,
            ComebackSettings::LINE_LIMIT,
            ComebackSettings::LINE_LENGTH,
        );
        comeback.phrases = comeback::clean_lines(
            &comeback.phrases,
            ComebackSettings::PHRASE_LIMIT,
            ComebackSettings::LINE_LENGTH,
        );
        comeback.post_game.lines = comeback::clean_lines(
            &comeback.post_game.lines,
            PostGameRule::LIMIT,
            ComebackSettings::LINE_LENGTH,
        );
        comeback.post_game.interval_ms = comeback
            .post_game
            .interval_ms
            .clamp(CustomSpacing::MIN_MS, CustomSpacing::MAX_MS);
        comeback.trade.thanks = comeback::clean_lines(
            std::slice::from_ref(&comeback.trade.thanks),
            1,
            ComebackSettings::LINE_LENGTH,
        )
        .pop()
        .unwrap_or_default();
        let spacing = &mut comeback.spacing;
        spacing.interval_ms = spacing
            .interval_ms
            .clamp(CustomSpacing::MIN_MS, CustomSpacing::MAX_MS);
        self
    }

    /// Brings a file an older winer wrote up to date. Up to 0.0.2 the default callout line named
    /// the champion, up to 0.0.3 it called the form score 评分 and ran the name into the numbers,
    /// the in-game lines first named the champion and the player, up to 0.0.4 the Chinese lines
    /// left names bare, and up to 0.0.7 they still included free-form names, titles and quips. A
    /// template saved as exactly one of those texts becomes the current default of the same style
    /// and language. A template the user changed stays as written.
    fn migrated(mut self) -> Self {
        let language = self.general.language;
        let callout = &mut self.automation.callout;
        let style = callout.style;
        // The lines from before styles were the rich style's (`callout::former_default`).
        migrate(
            &mut callout.template,
            callout::former_default,
            |(style, language)| callout::template(style, language),
            (style, language),
        );
        migrate(
            &mut callout.ally_template,
            callout::former_ally_default,
            |(style, language)| callout::ally_template(style, language),
            (style, language),
        );
        migrate(
            &mut callout.watch_template,
            callout::former_watch_default,
            callout::watch_template,
            language,
        );
        migrate(
            &mut callout.target_template,
            callout::former_target_default,
            callout::target_template,
            language,
        );
        self
    }
}

/// `template` replaced, when `former` finds it a former default line, by the current default of
/// the same kind (a language, or a style and a language): blank, the default itself, where that is
/// the one the callout would use `now`; written out where it is not (the other language's, or the
/// other style's), so the line reads as it did.
fn migrate<K: Copy + PartialEq>(
    template: &mut String,
    former: fn(&str) -> Option<K>,
    current: fn(K) -> &'static str,
    now: K,
) {
    if let Some(written) = former(template) {
        *template = if written == now {
            String::new()
        } else {
            current(written).to_owned()
        };
    }
}

/// Trimmed and cut to `limit` characters (not bytes: names are usually CJK).
fn clip(text: &str, limit: usize) -> String {
    text.trim().chars().take(limit).collect()
}

/// The settings file. Writes are atomic: a crash leaves either the old file or the new one.
pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

// Disk metadata only. Neither the window nor the plugin can reset the migration by
// sending back a Settings value, and a fresh install's first save is already marked.
const MOON_THEME_APPLIED: &str = "_moonThemeApplied";

fn write_settings(path: &Path, mut document: serde_json::Value) -> io::Result<()> {
    document[MOON_THEME_APPLIED] = true.into();
    write_atomic(path, &serde_json::to_vec_pretty(&document)?)
}

/// Validate the file as usual before changing anything. Patch the original JSON, not a
/// normalized Settings, so an upgrade leaves even unknown fields and old templates intact.
fn read_settings(path: &Path, bytes: &[u8]) -> Result<Settings, serde_json::Error> {
    let mut settings: Settings = serde_json::from_slice(bytes)?;
    if let Ok(mut document) = serde_json::from_slice::<serde_json::Value>(bytes)
        && document.is_object()
        && document[MOON_THEME_APPLIED] != true
        && document
            .get("appearance")
            .is_none_or(serde_json::Value::is_object)
    {
        settings.appearance.theme = Theme::Moon;
        document["appearance"]["theme"] = serde_json::to_value(Theme::Moon)?;
        // Persist the theme and marker together even if this run makes no edits.
        // A failed write leaves the original file for a retry on the next launch.
        if let Err(error) = write_settings(path, document) {
            tracing::warn!(%error, "could not save the Moonlight theme upgrade");
        }
    }
    Ok(settings)
}

impl SettingsStore {
    /// Reads `path`, falling back to defaults when it is missing. A file that does not parse is
    /// moved aside rather than overwritten, so a bad edit is never silently lost.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let settings = match fs::read(&path) {
            Ok(bytes) => read_settings(&path, &bytes).unwrap_or_else(|error| {
                let aside = path.with_extension("json.invalid");
                tracing::warn!(%error, aside = %aside.display(), "settings file is invalid, using defaults");
                let _ = fs::rename(&path, aside);
                Settings::default()
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Settings::default(),
            Err(error) => {
                tracing::warn!(%error, "settings file is unreadable, using defaults");
                Settings::default()
            }
        };
        Self {
            path,
            current: Mutex::new(settings.normalized().migrated()),
        }
    }

    pub fn get(&self) -> Settings {
        self.current.lock().expect("settings lock").clone()
    }

    pub fn set(&self, settings: Settings) -> io::Result<Settings> {
        let settings = settings.normalized();
        let mut current = self.current.lock().expect("settings lock");
        write_settings(&self.path, serde_json::to_value(&settings)?)?;
        *current = settings.clone();
        Ok(settings)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Temp file, `sync_all`, then `rename`. On Windows `rename` replaces an open destination where
/// `MoveFileExW` was measured failing (`docs/platform-notes.md`).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        io::Write::write_all(&mut file, bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_gives_defaults_and_a_saved_file_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/settings.json");
        let store = SettingsStore::open(&path);
        assert_eq!(store.get(), Settings::default());

        let mut changed = store.get();
        changed.automation.accept.enabled = true;
        changed.appearance.theme = Theme::Light;
        store.set(changed.clone()).unwrap();
        assert_eq!(SettingsStore::open(&path).get(), changed);
    }

    #[test]
    fn bench_timing_keeps_existing_choices_and_round_trips_the_opt_in() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let old = serde_json::json!({
            "_moonThemeApplied": true,
            "automation": {
                "bench": { "enabled": true, "champions": [22, 10] },
                "scopes": { "bench": ["hextech"] }
            }
        });
        let bytes = serde_json::to_vec(&old).unwrap();
        fs::write(&path, &bytes).unwrap();
        let store = SettingsStore::open(&path);
        let mut settings = store.get();
        let bench = serde_json::to_value(&settings.automation.bench).unwrap();
        assert_eq!(
            bench["timing"], "earliest",
            "missing timing preserves the old rule"
        );
        assert!(settings.automation.bench.enabled);
        assert_eq!(settings.automation.bench.champions, [22, 10]);
        assert_eq!(settings.automation.scopes.bench, [Mode::Hextech]);
        assert_eq!(fs::read(&path).unwrap(), bytes, "no timing migration write");
        assert!(!Settings::default().automation.bench.enabled);

        let mut opt_in = bench;
        opt_in["timing"] = serde_json::json!("whenAvailable");
        settings.automation.bench = serde_json::from_value(opt_in.clone()).unwrap();
        store.set(settings).unwrap();
        let saved = SettingsStore::open(&path).get().automation;
        assert_eq!(serde_json::to_value(saved.bench).unwrap(), opt_in);
        assert_eq!(saved.scopes.bench, [Mode::Hextech]);
    }

    #[test]
    fn appearance_from_an_older_file_keeps_the_palette_and_follows_it_in_the_client() {
        let old: Settings = serde_json::from_str(
            r#"{"appearance":{"theme":"graphite","accent":"teal","density":"compact","fontSize":15,"reduceMotion":true}}"#,
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(old.appearance).unwrap(),
            serde_json::json!({
                "theme": "graphite", "accent": "teal", "cover": "auto", "clientTheme": null,
                "density": "compact", "fontSize": 15, "reduceMotion": true
            })
        );
        let hextech: Settings =
            serde_json::from_str(r#"{"appearance":{"theme":"hextech"}}"#).unwrap();
        assert_eq!(hextech.appearance.theme, Theme::Hextech);
    }

    #[test]
    fn fresh_install_opens_in_moonlight_but_does_not_replace_saved_themes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::open(&path);
        let mut settings = store.get();
        assert!(!path.exists(), "reading defaults must not write a new file");
        assert_eq!(settings.appearance.theme, Theme::Moon);
        assert_eq!(settings.appearance.client_theme, None);
        assert_eq!(settings.appearance.cover, Cover::Auto);
        settings.appearance.theme = Theme::Hextech;
        store.set(settings.clone()).unwrap();
        assert_eq!(SettingsStore::open(&path).get(), settings);
    }

    #[test]
    fn moon_upgrade_overrides_each_unmarked_theme_once_including_an_existing_moon() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for theme in [
            "system", "light", "dark", "graphite", "hextech", "moon", "gold", "neon", "sakura",
            "ink", "aurora", "mist", "ember", "arcade",
        ] {
            let input = serde_json::json!({
                "appearance": {
                    "theme": theme, "accent": "orange", "clientTheme": "mist",
                    "cover": "classic", "fontSize": 15, "density": "compact", "reduceMotion": true
                },
                "general": { "language": "en", "closeToTray": false },
                "automation": { "accept": { "enabled": true } }
            });
            fs::write(&path, input.to_string()).unwrap();
            let mut expected: Settings = serde_json::from_value(input).unwrap();
            expected.appearance.theme = Theme::Moon;
            assert_eq!(SettingsStore::open(&path).get(), expected, "{theme}");

            // Closing without touching a setting still commits the upgrade to disk.
            let upgraded = fs::read(&path).unwrap();
            let written: serde_json::Value = serde_json::from_slice(&upgraded).unwrap();
            assert_eq!(written["appearance"]["theme"], "moon");
            assert_eq!(written["_moonThemeApplied"], true);
            let next = SettingsStore::open(&path);
            assert_eq!(next.get(), expected);
            assert_eq!(fs::read(&path).unwrap(), upgraded);

            expected.appearance.theme = Theme::Graphite;
            next.set(expected.clone()).unwrap();
            let reopened = SettingsStore::open(&path);
            assert_eq!(reopened.get(), expected);
            expected.general.close_to_tray = true;
            reopened.set(expected.clone()).unwrap();
            assert_eq!(SettingsStore::open(&path).get(), expected);
        }
    }

    #[test]
    fn moon_upgrade_changes_only_the_theme_and_disk_marker_in_a_legacy_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for mut input in [
            serde_json::json!({"general": {"closeToTray": false}}),
            serde_json::json!({"appearance": {"accent": "teal"}}),
            serde_json::json!({
                "appearance": {"theme": "dark", "fontSize": 99, "extra": [1, "two"]},
                "automation": {"callout": {"template": ZH_0_0_2}},
                "unknown": {"kept": true}
            }),
        ] {
            fs::write(&path, input.to_string()).unwrap();
            let settings = SettingsStore::open(&path).get();
            assert_eq!(settings.appearance.theme, Theme::Moon);
            if input.get("unknown").is_some() {
                assert_eq!(settings.appearance.font_size, 16);
                assert!(settings.automation.callout.template.is_empty());
            }
            input["appearance"]["theme"] = "moon".into();
            input["_moonThemeApplied"] = true.into();
            let written: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(written, input);
            assert!(
                serde_json::to_value(settings)
                    .unwrap()
                    .get("_moonThemeApplied")
                    .is_none()
            );
        }
    }

    #[test]
    fn moon_upgrade_ignores_invalid_files_and_retries_an_atomic_write_failure() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let bad = br#"{"appearance":{"theme":"dark"},"general":{"closeToTray":"broken"}}"#;
        fs::write(&path, bad).unwrap();
        assert_eq!(SettingsStore::open(&path).get(), Settings::default());
        assert!(!path.exists());
        assert_eq!(fs::read(path.with_extension("json.invalid")).unwrap(), bad);

        let old = br#"{"appearance":{"theme":"graphite","accent":"teal"}}"#;
        fs::write(&path, old).unwrap();
        fs::create_dir(path.with_extension("tmp")).unwrap();
        let loaded = SettingsStore::open(&path).get();
        assert_eq!(loaded.appearance.theme, Theme::Moon);
        assert_eq!(loaded.appearance.accent, Accent::Teal);
        assert_eq!(fs::read(&path).unwrap(), old);
        fs::remove_dir(path.with_extension("tmp")).unwrap();
        assert_eq!(SettingsStore::open(&path).get(), loaded);
        let written: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(written["appearance"]["theme"], "moon");
        assert_eq!(written["_moonThemeApplied"], true);
    }

    #[test]
    fn appearance_round_trips_the_cover_and_client_theme_independently() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = SettingsStore::open(&path);
        let mut settings = store.get();
        for (theme, cover) in [
            ("moon", "gold"),
            ("gold", "neon"),
            ("neon", "sakura"),
            ("sakura", "ember"),
            ("ink", "classic"),
            ("aurora", "mist"),
            ("mist", "arcade"),
            ("ember", "none"),
            ("arcade", "aurora"),
            ("system", "moon"),
        ] {
            let input = serde_json::json!({"theme":theme,"clientTheme":"ink","cover":cover});
            settings.appearance = serde_json::from_value(input.clone()).unwrap();
            store.set(settings.clone()).unwrap();
            let saved = serde_json::to_value(SettingsStore::open(&path).get().appearance).unwrap();
            for field in ["theme", "clientTheme", "cover"] {
                assert_eq!(saved[field], input[field]);
            }
        }
    }

    #[test]
    fn an_invalid_file_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, b"{ not json").unwrap();
        assert_eq!(SettingsStore::open(&path).get(), Settings::default());
        assert!(path.with_extension("json.invalid").exists());
    }

    /// 0.0.2's default lines, as its window could have saved them: they named the champion.
    const ZH_0_0_2: &str =
        "{standing}：{champion} {name} 近{games}场胜率{winRate} KDA {kda} 评分{score}{title}{quip}";
    const EN_0_0_2: &str = "{standing}: {champion} {name}, {winRate} in {games} games, KDA {kda}, score {score} {title}{quip}";
    /// 0.0.3's: the seat, but the form score called 评分 and the name run into the numbers.
    const ZH_0_0_3: &str =
        "{standing}：{seat} {name} 近{games}场胜率{winRate} KDA {kda} 评分{score}{title}{quip}";
    const EN_0_0_3: &str = "{standing}: {seat} {name}, {winRate} in {games} games, KDA {kda}, score {score} {title}{quip}";

    #[test]
    fn a_template_saved_as_the_former_default_becomes_the_new_one_when_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let loaded = |language: &str, template: &str| {
            let file = serde_json::json!({
                "general": { "language": language },
                "automation": { "callout": { "template": template, "header": "冲" } },
            });
            fs::write(&path, file.to_string()).unwrap();
            SettingsStore::open(&path).get().automation.callout
        };

        let callout = loaded("zh-CN", ZH_0_0_2);
        assert_eq!(callout.template, "", "the default, which names the seat");
        assert_eq!(callout.header, "冲", "nothing else moves");
        assert_eq!(loaded("en", EN_0_0_2).template, "");
        assert_eq!(loaded("zh-CN", &format!("  {ZH_0_0_2} ")).template, "");
        assert_eq!(
            loaded("zh-CN", EN_0_0_2).template,
            callout::template(CalloutStyle::Rich, Language::En),
            "an English line under the Chinese window stays English"
        );
        assert_eq!(loaded("zh-CN", ZH_0_0_3).template, "", "0.0.3's line too");
        assert_eq!(loaded("en", EN_0_0_3).template, "");
        assert_eq!(
            loaded("en", ZH_0_0_3).template,
            callout::template(CalloutStyle::Rich, Language::ZhCn)
        );

        for own in [
            "{standing}：{champion} {name}",
            "{standing}：{champion} {name} 近{games}场胜率{winRate}",
            "{name} 玩 {champion}",
        ] {
            assert_eq!(loaded("zh-CN", own).template, own, "changed by the user");
        }
    }

    #[test]
    fn the_0_0_7_chinese_defaults_become_seat_first_safe_columns() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let file = serde_json::json!({
            "general": { "language": "zh-CN" },
            "automation": { "callout": {
                "style": "rich",
                "template": "{emoji}{standing}：{seat}【{name}】，近{games}场胜率{winRate}，KDA {kda}，战力{score}{title}{quip}",
                "watchTemplate": "小心【{champion}】：{standing}，近{games}场胜率{winRate}，KDA {kda}{title}",
                "targetTemplate": "对面【{champion}】：{standing}，近{games}场胜率{winRate}，可以多抓",
                "allyTemplate": "{standing}【{champion}】，近{games}场胜率{winRate}，KDA {kda}，战力{score}{title}{quip}"
            } },
        });
        fs::write(&path, file.to_string()).unwrap();
        let callout = SettingsStore::open(&path).get().automation.callout;
        assert_eq!(
            (
                callout.template.as_str(),
                callout.watch_template.as_str(),
                callout.target_template.as_str(),
                callout.ally_template.as_str(),
            ),
            ("", "", "", ""),
            "saved defaults move with the app; user-written templates stay untouched"
        );
    }

    /// The in-game lines' first defaults, as a window could have saved them: the champion and the
    /// player's name.
    const ZH_WATCH: &str =
        "小心 {champion} {name}：{standing}，近{games}场胜率{winRate}，KDA {kda}{title}";
    const EN_WATCH: &str =
        "Watch {champion} ({name}): {standing}, {winRate} in {games} games, KDA {kda}{title}";
    const ZH_TARGET: &str =
        "对面 {champion} {name}：{standing}，近{games}场胜率{winRate}，可以多抓";
    const EN_TARGET: &str = "Go after {champion} ({name}): {standing}, {winRate} in {games} games";

    #[test]
    fn an_in_game_line_saved_as_its_former_default_becomes_the_new_one_when_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let loaded = |language: &str, watch: &str, target: &str| {
            let file = serde_json::json!({
                "general": { "language": language },
                "automation": { "callout": {
                    "watchTemplate": watch, "targetTemplate": target, "allyTemplate": "{champion}", "inGame": true
                } },
            });
            fs::write(&path, file.to_string()).unwrap();
            SettingsStore::open(&path).get().automation.callout
        };

        let callout = loaded("zh-CN", ZH_WATCH, &format!(" {ZH_TARGET}  "));
        assert_eq!(
            (
                callout.watch_template.as_str(),
                callout.target_template.as_str()
            ),
            ("", ""),
            "the defaults, which name the champion alone"
        );
        assert!(
            callout.in_game && callout.ally_template == "{champion}",
            "nothing else moves"
        );
        let callout = loaded("en", EN_WATCH, EN_TARGET);
        assert_eq!(
            (
                callout.watch_template.as_str(),
                callout.target_template.as_str()
            ),
            ("", "")
        );
        let callout = loaded("zh-CN", EN_WATCH, EN_TARGET);
        assert_eq!(
            (
                callout.watch_template.as_str(),
                callout.target_template.as_str()
            ),
            (
                callout::watch_template(Language::En),
                callout::target_template(Language::En)
            ),
            "English lines under the Chinese window stay English"
        );
        let callout = loaded("zh-CN", ZH_TARGET, ZH_WATCH);
        assert_eq!(
            (
                callout.watch_template.as_str(),
                callout.target_template.as_str()
            ),
            (ZH_TARGET, ZH_WATCH),
            "a line moved to the other's place was the user's doing"
        );
        let own = "小心 {champion} {name}";
        assert_eq!(loaded("zh-CN", own, "").watch_template, own);
    }

    /// 0.0.4's default lines, as its window could have saved them: the Chinese ones put names and
    /// champions after a space or a colon, and the English compact one ran the champion into the
    /// tier.
    const ZH_COMPACT_0_0_4: &str =
        "{seat} {standing}｜胜率{winRate}｜KDA {kda}｜战力{score}｜{name}";
    const ZH_RICH_0_0_4: &str = "{emoji}{standing}：{seat} {name}，近{games}场胜率{winRate}，KDA {kda}，战力{score}{title}{quip}";
    const ZH_ALLY_COMPACT_0_0_4: &str =
        "{standing} {champion}｜胜率{winRate}｜KDA {kda}｜战力{score}";
    const ZH_ALLY_RICH_0_0_4: &str =
        "{standing}：{champion}，近{games}场胜率{winRate}，KDA {kda}，战力{score}{title}{quip}";
    const EN_ALLY_COMPACT_0_0_4: &str =
        "{standing} {champion} | {winRate} | KDA {kda} | form {score}";
    const ZH_WATCH_0_0_4: &str =
        "小心 {champion}：{standing}，近{games}场胜率{winRate}，KDA {kda}{title}";
    const ZH_TARGET_0_0_4: &str = "对面 {champion}：{standing}，近{games}场胜率{winRate}，可以多抓";

    #[test]
    fn a_line_saved_as_a_0_0_4_default_becomes_the_same_styles_new_one_when_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let loaded = |language: &str, style: &str, mut callout: serde_json::Value| {
            callout["style"] = style.into();
            let file = serde_json::json!({
                "general": { "language": language },
                "automation": { "callout": callout },
            });
            fs::write(&path, file.to_string()).unwrap();
            SettingsStore::open(&path).get().automation.callout
        };
        let lines = |template: &str, ally: &str| serde_json::json!({ "template": template, "allyTemplate": ally, "header": "冲" });
        let (compact, rich) = (CalloutStyle::Compact, CalloutStyle::Rich);

        // Saved in the style and language the window uses: the default itself, now in brackets.
        let callout = loaded(
            "zh-CN",
            "compact",
            lines(ZH_COMPACT_0_0_4, ZH_ALLY_COMPACT_0_0_4),
        );
        assert_eq!(
            (callout.template.as_str(), callout.ally_template.as_str()),
            ("", "")
        );
        assert_eq!(
            (callout.style, callout.header.as_str()),
            (compact, "冲"),
            "nothing else moves"
        );
        let callout = loaded("zh-CN", "rich", lines(ZH_RICH_0_0_4, ZH_ALLY_RICH_0_0_4));
        assert_eq!(
            (callout.template.as_str(), callout.ally_template.as_str()),
            ("", "")
        );
        let callout = loaded("en", "compact", lines("", EN_ALLY_COMPACT_0_0_4));
        assert_eq!(callout.ally_template, "");

        // The other style's line, or the other language's, was the user's choice of line: it is
        // written out, in brackets, so the callout reads as it did.
        let callout = loaded(
            "zh-CN",
            "rich",
            lines(ZH_COMPACT_0_0_4, ZH_ALLY_COMPACT_0_0_4),
        );
        assert_eq!(
            (callout.template.as_str(), callout.ally_template.as_str()),
            (
                callout::template(compact, Language::ZhCn),
                callout::ally_template(compact, Language::ZhCn)
            )
        );
        let callout = loaded("zh-CN", "compact", lines(ZH_RICH_0_0_4, ""));
        assert_eq!(callout.template, callout::template(rich, Language::ZhCn));
        let callout = loaded("en", "rich", lines(ZH_RICH_0_0_4, ZH_ALLY_RICH_0_0_4));
        assert_eq!(
            (callout.template.as_str(), callout.ally_template.as_str()),
            (
                callout::template(rich, Language::ZhCn),
                callout::ally_template(rich, Language::ZhCn)
            ),
            "Chinese lines under the English window stay Chinese"
        );
        let callout = loaded("zh-CN", "compact", lines("", EN_ALLY_COMPACT_0_0_4));
        assert_eq!(
            callout.ally_template,
            callout::ally_template(compact, Language::En)
        );
        // A line from before styles was the rich one: under the compact style it stays rich.
        let callout = loaded("zh-CN", "compact", lines(ZH_0_0_3, ""));
        assert_eq!(callout.template, callout::template(rich, Language::ZhCn));

        // The enemy lines, which have no style.
        let callout = loaded(
            "zh-CN",
            "compact",
            serde_json::json!({ "watchTemplate": ZH_WATCH_0_0_4, "targetTemplate": ZH_TARGET_0_0_4 }),
        );
        assert_eq!(
            (
                callout.watch_template.as_str(),
                callout.target_template.as_str()
            ),
            ("", "")
        );
        let callout = loaded(
            "en",
            "rich",
            serde_json::json!({ "watchTemplate": ZH_WATCH_0_0_4, "targetTemplate": ZH_TARGET_0_0_4 }),
        );
        assert_eq!(
            (
                callout.watch_template.as_str(),
                callout.target_template.as_str()
            ),
            (
                callout::watch_template(Language::ZhCn),
                callout::target_template(Language::ZhCn)
            )
        );
        assert!(
            callout.watch_template.contains("小心【{champion}】"),
            "{}",
            callout.watch_template
        );

        // A line the user changed, or put in the other line's place, stays as written.
        for own in [
            "{seat} {standing}｜胜率{winRate}｜{name}",
            "{standing} {champion}",
            ZH_WATCH_0_0_4,
        ] {
            let callout = loaded("zh-CN", "compact", lines(own, own));
            assert_eq!(
                (callout.template.as_str(), callout.ally_template.as_str()),
                (own, own)
            );
        }
    }

    #[test]
    fn a_file_from_before_the_teams_own_lines_in_game_types_the_enemy_lines() {
        let old: Settings = serde_json::from_str(
            r#"{"automation":{"callout":{"inGame":true,"watchTemplate":"注意 {champion}"}}}"#,
        )
        .unwrap();
        let callout = old.normalized().automation.callout;
        assert_eq!(callout.game_teams, GameTeams::Enemies);
        assert_eq!(callout.ally_template, "", "the default, by champion");
        assert!(callout.in_game && callout.watch_template == "注意 {champion}");

        let both: Settings =
            serde_json::from_str(r#"{"automation":{"callout":{"gameTeams":"both"}}}"#).unwrap();
        assert_eq!(both.automation.callout.game_teams, GameTeams::Both);
        assert_eq!(
            serde_json::to_value(GameTeams::Allies).unwrap(),
            serde_json::json!("allies")
        );
        let mut long = Settings::default();
        long.automation.callout.ally_template = format!(" {} ", "队".repeat(300));
        assert_eq!(
            long.normalized()
                .automation
                .callout
                .ally_template
                .chars()
                .count(),
            200
        );
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let settings: Settings =
            serde_json::from_str(r#"{"automation":{"accept":{"enabled":true}},"future":1}"#)
                .unwrap();
        assert!(settings.automation.accept.enabled);
        assert_eq!(settings.automation.accept.delay_ms, 1500);
        // Settings saved before the callout could wait wait the default 1.5 s.
        let callout = &settings.automation.callout;
        assert_eq!((callout.delay, callout.delay_ms), (true, 1500));
        // Settings saved before the delivery could be chosen send one message.
        assert_eq!(callout.delivery, CalloutDelivery::Block);
        // Settings saved before rewards could be claimed claim nothing by themselves.
        assert!(!settings.automation.claim_rewards);
        let lines: Settings =
            serde_json::from_str(r#"{"automation":{"callout":{"delivery":"lines"}}}"#).unwrap();
        assert_eq!(lines.automation.callout.delivery, CalloutDelivery::Lines);
    }

    #[test]
    fn updates_are_checked_and_downloaded_on_their_own_unless_switched_off() {
        assert!(Settings::default().general.auto_update, "on by default");
        // Settings saved before the switch existed keep updating on their own.
        let before: Settings =
            serde_json::from_str(r#"{"general":{"closeToTray":false}}"#).unwrap();
        assert!(before.general.auto_update);
        let off: Settings = serde_json::from_str(r#"{"general":{"autoUpdate":false}}"#).unwrap();
        assert!(!off.general.auto_update);
        assert_eq!(
            serde_json::to_value(&off).unwrap()["general"]["autoUpdate"],
            false,
            "written as the window reads it"
        );
    }

    #[test]
    fn a_file_with_the_removed_download_source_loads_and_drops_it_on_save() {
        // Test builds before 0.0.31 saved 设置 › 关于 › 下载源 as `general.updateSource`.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            br#"{"general":{"autoUpdate":false,"closeToTray":false,"updateSource":"github"},"_moonThemeApplied":true}"#,
        )
        .unwrap();
        let store = SettingsStore::open(&path);
        let read = store.get();
        assert!(!read.general.auto_update, "the rest of the file is kept");
        assert!(!read.general.close_to_tray);
        assert!(
            fs::read_to_string(&path).unwrap().contains("updateSource"),
            "opening rewrites nothing"
        );
        store.set(read).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["general"]["autoUpdate"], false);
        assert!(saved["general"].get("updateSource").is_none(), "{saved}");
        assert!(!SettingsStore::open(&path).get().general.auto_update);
    }

    #[test]
    fn normalizing_clamps_and_deduplicates() {
        let mut settings = Settings::default();
        settings.appearance.font_size = 40;
        settings.automation.accept.delay_ms = 60_000;
        settings.automation.callout.delay_ms = 60_000;
        settings.automation.pick.champions.any = vec![1, 1, 0, -3, 2];
        settings.automation.ban.champions.top = (1..30).collect();
        settings.plugin.loader_dir = Some("   ".into());
        settings.automation.callout.template = format!("  {}  ", "马".repeat(300));
        settings.automation.callout.custom_tiers = vec![
            "  独角马 ".into(),
            String::new(),
            "x".repeat(40),
            "a".into(),
            "b".into(),
            "c".into(),
        ];
        settings.automation.bench.champions = vec![3, 3, 0, 5];
        let settings = settings.normalized();
        assert_eq!(settings.appearance.font_size, 16);
        assert_eq!(settings.automation.accept.delay_ms, 10_000);
        assert_eq!(settings.automation.callout.delay_ms, 10_000);
        assert_eq!(settings.automation.pick.champions.any, vec![1, 2]);
        assert_eq!(
            settings.automation.ban.champions.top.len(),
            ChampionPool::LIMIT
        );
        assert_eq!(settings.plugin.loader_dir, None);
        assert_eq!(settings.automation.callout.template.chars().count(), 200);
        let tiers = &settings.automation.callout.custom_tiers;
        assert_eq!(
            (tiers.len(), tiers[0].as_str(), tiers[2].len()),
            (5, "独角马", 16)
        );
        assert_eq!(settings.automation.bench.champions, vec![3, 5]);
    }

    #[test]
    fn queues_are_told_apart_by_mode_and_ranking() {
        assert_eq!(Mode::of("CLASSIC", true), Mode::Ranked);
        assert_eq!(Mode::of("CLASSIC", false), Mode::Normal);
        assert_eq!(Mode::of("SWIFTPLAY", false), Mode::Normal);
        assert_eq!(Mode::of("aram", false), Mode::Aram);
        assert_eq!(Mode::of("KIWI", false), Mode::Hextech);
        assert_eq!(Mode::of("CHERRY", false), Mode::Arena);
        assert_eq!(Mode::of("URF", false), Mode::Other);
        assert_eq!(Mode::of("", false), Mode::Other);
    }

    #[test]
    fn a_rule_acts_only_in_the_modes_it_is_scoped_to() {
        let scopes = Scopes::default();
        assert!(scopes.covers(Scoped::Pick, Some(Mode::Ranked)));
        assert!(
            !scopes.covers(Scoped::Pick, Some(Mode::Aram)),
            "nobody picks in ARAM"
        );
        assert!(scopes.covers(Scoped::Bench, Some(Mode::Hextech)));
        assert!(!scopes.covers(Scoped::Bench, Some(Mode::Normal)));
        assert!(
            scopes.covers(Scoped::Accept, None),
            "on everywhere, so also where unknown"
        );

        let narrowed = Scopes {
            accept: vec![Mode::Ranked],
            ..Scopes::default()
        };
        assert!(narrowed.covers(Scoped::Accept, Some(Mode::Ranked)));
        assert!(!narrowed.covers(Scoped::Accept, Some(Mode::Hextech)));
        assert!(
            !narrowed.covers(Scoped::Accept, None),
            "unknown is not ranked"
        );
    }

    #[test]
    fn scopes_drop_modes_a_rule_cannot_act_in_and_keep_their_order() {
        let mut settings = Settings::default();
        settings.automation.scopes.pick =
            vec![Mode::Aram, Mode::Normal, Mode::Ranked, Mode::Normal];
        settings.automation.scopes.bench = vec![Mode::Ranked, Mode::Hextech];
        let scopes = settings.normalized().automation.scopes;
        assert_eq!(scopes.pick, vec![Mode::Ranked, Mode::Normal]);
        assert_eq!(scopes.bench, vec![Mode::Hextech]);
        // A file from before scopes existed acts everywhere, as it did.
        let old: Settings =
            serde_json::from_str(r#"{"automation":{"pick":{"enabled":true}}}"#).unwrap();
        assert_eq!(old.automation.scopes, Scopes::default());
    }

    #[test]
    fn what_winer_keeps_in_the_presence_starts_off_and_stays_in_range() {
        let settings = Settings::default();
        assert!(!settings.profile.rank_disguise.enabled);
        assert!(!settings.profile.presence.remember);
        // A file from before the profile tools has them off.
        let old: Settings = serde_json::from_str(r#"{"general":{"titles":false}}"#).unwrap();
        assert_eq!(old.profile, ProfileSettings::default());

        let mut settings = Settings::default();
        settings.profile.presence = PresenceRule {
            remember: true,
            availability: "dnd".into(),
            status_message: Some(format!("  {}  ", "签".repeat(200))),
            mobile_message: false,
        };
        let presence = settings.normalized().profile.presence;
        assert_eq!(presence.availability, "chat", "the client sets dnd itself");
        assert_eq!(
            presence
                .status_message
                .map(|message| message.chars().count()),
            Some(PresenceRule::MESSAGE_LIMIT)
        );
        let mut mobile = Settings::default();
        mobile.profile.presence.availability = "mobile".into();
        assert_eq!(mobile.normalized().profile.presence.availability, "mobile");
    }

    #[test]
    fn the_mobile_message_starts_off_and_is_never_kept_as_the_users_own() {
        assert!(!Settings::default().profile.presence.mobile_message);
        // A file from before the switch has it off.
        let old: Settings = serde_json::from_str(
            r#"{"profile":{"presence":{"remember":true,"availability":"mobile","statusMessage":null}}}"#,
        )
        .unwrap();
        assert!(!old.profile.presence.mobile_message);

        let mut settings = Settings::default();
        settings.profile.presence = PresenceRule {
            remember: true,
            availability: "mobile".into(),
            status_message: Some(PresenceRule::MOBILE_MESSAGE.into()),
            mobile_message: true,
        };
        assert_eq!(
            settings
                .clone()
                .normalized()
                .profile
                .presence
                .status_message,
            None,
            "the message on screen when remembering was winer's"
        );
        settings.profile.presence.mobile_message = false;
        assert_eq!(
            settings
                .normalized()
                .profile
                .presence
                .status_message
                .as_deref(),
            Some(PresenceRule::MOBILE_MESSAGE),
            "with the switch off it is the user's"
        );
    }

    #[test]
    fn the_kept_message_is_the_users_own_before_the_mobile_states() {
        let rule = |status_message: Option<&str>, mobile_message: bool| PresenceRule {
            remember: true,
            availability: "mobile".into(),
            status_message: status_message.map(str::to_owned),
            mobile_message,
        };
        let mobile = Some(PresenceRule::MOBILE_MESSAGE.to_owned());
        assert_eq!(
            rule(Some("下班了"), true).kept_message(""),
            Some("下班了".into())
        );
        assert_eq!(rule(None, true).kept_message(""), mobile);
        assert_eq!(
            rule(None, true).kept_message("今晚上分"),
            None,
            "nothing kept: the client's own stays"
        );
        assert_eq!(rule(Some(""), true).kept_message("今晚上分"), mobile);
        assert_eq!(
            rule(Some(""), false).kept_message("今晚上分"),
            Some(String::new())
        );
        assert_eq!(rule(None, false).kept_message(""), None);
        let away = PresenceRule {
            availability: "away".into(),
            ..rule(None, true)
        };
        assert_eq!(away.kept_message(""), None);
    }

    #[test]
    fn a_disguise_is_written_as_the_window_reads_it() {
        let disguise = RankDisguise {
            enabled: true,
            queue: DisguiseQueue::Flex,
            tier: Tier::Master,
            division: Division::Two,
        };
        let json = serde_json::to_value(&disguise).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "enabled": true, "queue": "flex", "tier": "MASTER", "division": "II"
            })
        );
        assert_eq!(
            serde_json::from_value::<RankDisguise>(json).unwrap(),
            disguise
        );
    }

    #[test]
    fn hotkeys_are_written_one_way_and_need_a_real_modifier() {
        let cases = [
            ("Ctrl+Shift+W", Some("Ctrl+Shift+W")),
            (" shift + ctrl + w ", Some("Ctrl+Shift+W")),
            ("Control+KeyQ", Some("Ctrl+Q")),
            ("Alt+Digit1", Some("Alt+1")),
            ("Win+Alt+ArrowUp", Some("Alt+Super+Up")),
            ("Meta+F5", Some("Super+F5")),
            ("Ctrl+Numpad7", Some("Ctrl+Num7")),
            ("Ctrl+NumpadAdd", Some("Ctrl+NumAdd")),
            ("ctrl+backquote", Some("Ctrl+Backquote")),
            ("Ctrl+F24", Some("Ctrl+F24")),
            ("Ctrl+F", Some("Ctrl+F")),
            ("Shift+W", None),
            ("W", None),
            ("Ctrl+Shift", None),
            ("Ctrl+W+Q", None),
            ("Ctrl++W", None),
            ("Ctrl+F25", None),
            ("Ctrl+F0", None),
            ("Ctrl+Enter", None),
            ("Ctrl+NumpadEnter", None),
            ("", None),
        ];
        for (text, expected) in cases {
            assert_eq!(normalize_hotkey(text).as_deref(), expected, "{text:?}");
        }
        for key in HOTKEY_KEYS {
            assert_eq!(
                normalize_hotkey(&format!("Ctrl+{key}")),
                Some(format!("Ctrl+{key}")),
                "a listed key is its own spelling"
            );
        }
    }

    #[test]
    fn the_hotkey_starts_on_can_be_switched_off_and_a_bad_one_is_dropped() {
        assert_eq!(
            Settings::default().general.hotkey.as_deref(),
            Some(DEFAULT_HOTKEY)
        );
        let old: Settings = serde_json::from_str(r#"{"general":{"titles":false}}"#).unwrap();
        assert_eq!(
            old.general.hotkey.as_deref(),
            Some(DEFAULT_HOTKEY),
            "a file from before the hotkey gets the default"
        );
        let off: Settings = serde_json::from_str(r#"{"general":{"hotkey":null}}"#).unwrap();
        assert_eq!(off.normalized().general.hotkey, None);
        let mut settings = Settings::default();
        settings.general.hotkey = Some("alt + q".into());
        assert_eq!(
            settings.clone().normalized().general.hotkey.as_deref(),
            Some("Alt+Q")
        );
        settings.general.hotkey = Some("Q".into());
        assert_eq!(settings.normalized().general.hotkey, None);
        let plugin = PluginSettings::default();
        assert!(
            plugin.friend_status && plugin.lobby_panel,
            "both in-client additions start on"
        );
        let old: Settings = serde_json::from_str(r#"{"plugin":{"teamPanel":false}}"#).unwrap();
        assert!(
            old.plugin.friend_status && old.plugin.lobby_panel && !old.plugin.team_panel,
            "a file from before them gets them on and keeps its own switches"
        );
    }

    // The history panel in the client.
    #[test]
    fn the_runes_panel_in_the_client_starts_on_and_a_file_from_before_it_gets_it() {
        assert!(PluginSettings::default().loadout_panel);
        let old: Settings = serde_json::from_str(r#"{"plugin":{"teamPanel":false}}"#).unwrap();
        assert!(old.plugin.loadout_panel && !old.plugin.team_panel);
        let off: Settings = serde_json::from_str(r#"{"plugin":{"loadoutPanel":false}}"#).unwrap();
        assert!(!off.normalized().plugin.loadout_panel);
    }

    #[test]
    fn the_runes_panel_unfolds_at_each_champ_select_unless_switched_off() {
        assert!(PluginSettings::default().loadout_panel_open);
        let old: Settings = serde_json::from_str(r#"{"plugin":{"loadoutPanel":true}}"#).unwrap();
        assert!(
            old.plugin.loadout_panel_open,
            "a file from before it gets it on"
        );
        let off: Settings =
            serde_json::from_str(r#"{"plugin":{"loadoutPanelOpen":false}}"#).unwrap();
        assert!(!off.normalized().plugin.loadout_panel_open);
    }

    /// The rule's two switches as a file `json` gives them (`automation.loadout`).
    fn loadout_rule(json: &str) -> (bool, bool) {
        let settings: Settings = serde_json::from_str(json).unwrap();
        let rule = settings.automation.loadout;
        (rule.apply_mine, rule.recommended)
    }

    #[test]
    fn my_setups_go_up_by_default_and_a_file_from_before_the_rename_is_brought_over() {
        // A fresh install: my setups go up, the recommendation does not.
        let rule = Settings::default().automation.loadout;
        assert_eq!((rule.apply_mine, rule.recommended), (true, false));
        let dir = tempfile::tempdir().unwrap();
        let fresh = SettingsStore::open(dir.path().join("settings.json")).get();
        let rule = fresh.automation.loadout;
        assert_eq!((rule.apply_mine, rule.recommended), (true, false));

        // Up to 0.0.27 the rule was 自动配置符文和召唤师技能 (`enabled`): everyone gets their setups
        // put up now; the recommendation stays only where that rule was on with it.
        let old = |rule: &str| loadout_rule(&format!(r#"{{"automation":{{"loadout":{rule}}}}}"#));
        assert_eq!(
            old(r#"{"enabled":false,"recommended":true}"#),
            (true, false),
            "the rule off: no recommendation starts now"
        );
        assert_eq!(old(r#"{"enabled":true,"recommended":true}"#), (true, true));
        assert_eq!(
            old(r#"{"enabled":true,"recommended":false}"#),
            (true, false)
        );
        assert_eq!(
            old(r#"{"enabled":true}"#),
            (true, true),
            "the recommendation was on by default then"
        );
        assert_eq!(old(r#"{"recommended":true}"#), (true, false));
        assert_eq!(old("{}"), (true, false));
        assert_eq!(
            loadout_rule(r#"{"automation":{"scopes":{"accept":["ranked"]}}}"#),
            (true, false),
            "a file from before the rule"
        );

        // A file this version wrote keeps both switches as the user left them, both off too.
        for (apply_mine, recommended) in
            [(false, false), (false, true), (true, true), (true, false)]
        {
            let mut settings = Settings::default();
            settings.automation.loadout = LoadoutRule {
                apply_mine,
                recommended,
            };
            let written = serde_json::to_value(&settings).unwrap();
            let loadout = &written["automation"]["loadout"];
            assert_eq!(loadout["applyMine"], apply_mine);
            assert!(
                loadout.get("enabled").is_none(),
                "the old name is not written"
            );
            let read: Settings = serde_json::from_value(written).unwrap();
            let rule = read.automation.loadout;
            assert_eq!(
                (rule.apply_mine, rule.recommended),
                (apply_mine, recommended)
            );
        }
        // The new name wins over an old one beside it.
        assert_eq!(
            old(r#"{"applyMine":false,"enabled":true,"recommended":true}"#),
            (false, true)
        );

        // Through the store: an old file is brought over as it is read, and written in the new
        // form once the settings are saved.
        let path = dir.path().join("old.json");
        std::fs::write(
            &path,
            r#"{"automation":{"loadout":{"enabled":false,"recommended":true}}}"#,
        )
        .unwrap();
        let store = SettingsStore::open(&path);
        let rule = store.get().automation.loadout;
        assert_eq!((rule.apply_mine, rule.recommended), (true, false));
        let mut settings = store.get();
        settings.automation.loadout.apply_mine = false;
        store.set(settings).unwrap();
        let rule = SettingsStore::open(&path).get().automation.loadout;
        assert_eq!(
            (rule.apply_mine, rule.recommended),
            (false, false),
            "switched off since: it stays off"
        );
    }

    #[test]
    fn the_history_panel_in_the_client_starts_on_and_can_be_switched_off() {
        assert!(PluginSettings::default().history_in_client);
        let old: Settings =
            serde_json::from_str(r#"{"plugin":{"lobbyPanel":false,"teamPanel":true}}"#).unwrap();
        assert!(
            old.plugin.history_in_client && !old.plugin.lobby_panel,
            "a file from before it gets it on and keeps its own switches"
        );
        let off: Settings =
            serde_json::from_str(r#"{"plugin":{"historyInClient":false}}"#).unwrap();
        assert!(!off.normalized().plugin.history_in_client);
    }

    #[test]
    fn my_setups_start_on_item_sets_off_and_each_acts_only_where_it_can() {
        let settings = Settings::default();
        let automation = &settings.automation;
        assert!(automation.loadout.apply_mine && !automation.loadout.recommended);
        assert!(!automation.item_sets);
        assert!(
            settings.builds.enabled,
            "the panel only reads public numbers"
        );
        assert_eq!(settings.builds.rift_source, RiftSource::Tencent);
        assert!(
            !Scoped::Loadout.applicable().contains(&Mode::Arena),
            "Arena has no rune page and fixed spells"
        );
        assert!(!Scoped::ItemSets.applicable().contains(&Mode::Other));

        let mut on = Settings::default();
        on.automation.loadout.apply_mine = true;
        on.automation.item_sets = true;
        on.automation.scopes.loadout = vec![Mode::Arena, Mode::Aram, Mode::Ranked];
        let on = on.normalized();
        assert_eq!(on.automation.scopes.loadout, vec![Mode::Ranked, Mode::Aram]);
        assert!(on.automation.restores_loadout(Some(Mode::Aram)));
        assert!(!on.automation.restores_loadout(Some(Mode::Normal)));
        assert!(
            !on.automation.restores_loadout(None),
            "narrowed, so not where unknown"
        );
        assert!(on.automation.writes_item_sets(Some(Mode::Arena)));
        assert!(!on.automation.writes_item_sets(Some(Mode::Other)));

        // A file from before these existed gets them scoped everywhere they can act.
        let old: Settings =
            serde_json::from_str(r#"{"automation":{"scopes":{"accept":["ranked"]}}}"#).unwrap();
        assert_eq!(old.automation.scopes.loadout, Scoped::Loadout.applicable());
        assert_eq!(old.builds, BuildSettings::default());
        // A file from before the per-mode sources keeps every source it had.
        let before: Settings =
            serde_json::from_str(r#"{"builds":{"enabled":true,"riftSource":"opGg"}}"#).unwrap();
        assert_eq!(
            before.builds,
            BuildSettings {
                rift_source: RiftSource::OpGg,
                ..BuildSettings::default()
            }
        );
        assert_eq!(
            (
                before.builds.aram_source,
                before.builds.arena_source,
                before.builds.hextech_fallback
            ),
            (ModeSource::OpGg, ModeSource::OpGg, true)
        );
    }

    #[test]
    fn candidates_put_the_position_first_then_any() {
        let pool = ChampionPool {
            any: vec![1, 2, 3],
            middle: vec![3, 4],
            ..ChampionPool::default()
        };
        assert_eq!(pool.candidates(Some(Position::Middle)), vec![3, 4, 1, 2]);
        assert_eq!(pool.candidates(None), vec![1, 2, 3]);
    }

    // ---- The callout's shortcut and the game's chat ----

    #[test]
    fn a_file_from_before_the_callouts_shortcut_has_none_and_types_nothing_in_game() {
        let old: Settings = serde_json::from_str(
            r#"{"automation":{"callout":{"auto":true,"template":"{name}","tiers":"horses"}}}"#,
        )
        .unwrap();
        let callout = old.normalized().automation.callout;
        assert_eq!(callout.hotkey, None, "no combination is taken by itself");
        assert!(!callout.in_game, "nothing is typed into the game unasked");
        assert_eq!(
            (
                callout.watch_template.as_str(),
                callout.target_template.as_str()
            ),
            ("", ""),
            "the enemy lines start as the defaults"
        );
        assert!(callout.auto && callout.template == "{name}" && callout.tiers == TierSet::Horses);
        let defaults = CalloutRule::default();
        assert!(defaults.hotkey.is_none() && !defaults.in_game);
    }

    #[test]
    fn a_trades_messages_are_off_in_an_old_file_and_the_thank_you_is_one_clean_line() {
        let old: Settings = serde_json::from_value(serde_json::json!({
            "comeback": { "lines": ["泉水见"], "phrases": [] }
        }))
        .unwrap();
        assert_eq!(old.comeback.trade, TradeRule::default());
        assert!(!old.comeback.trade.on_ask && !old.comeback.trade.on_done);
        let mut settings = Settings::default();
        settings.comeback.trade.thanks = format!("  谢谢\n{{seat}}\t大佬  {}", "！".repeat(300));
        let thanks = settings.normalized().comeback.trade.thanks;
        assert!(thanks.starts_with("谢谢 {seat} 大佬 ！"), "{thanks}");
        assert_eq!(thanks.chars().count(), ComebackSettings::LINE_LENGTH);
        let mut blank = Settings::default();
        blank.comeback.trade.thanks = " \n ".into();
        assert_eq!(
            blank.normalized().comeback.trade.thanks,
            "",
            "blank is the default"
        );
    }

    #[test]
    fn the_comebacks_shortcuts_are_spelled_one_way_and_never_take_one_held_before() {
        let with = |team: &str, all: &str, phrase: &str| {
            let mut settings = Settings::default();
            settings.general.hotkey = Some("Alt+Backquote".into());
            settings.automation.callout.hotkey = Some("Alt+3".into());
            settings.comeback.hotkey = Some(team.into());
            settings.comeback.all_hotkey = Some(all.into());
            settings.comeback.phrase_hotkey = Some(phrase.into());
            let comeback = settings.normalized().comeback;
            (comeback.hotkey, comeback.all_hotkey, comeback.phrase_hotkey)
        };
        assert_eq!(
            with("alt+5", " ctrl + alt + 5 ", "alt + digit6"),
            (
                Some("Alt+5".into()),
                Some("Ctrl+Alt+5".into()),
                Some("Alt+6".into())
            )
        );
        assert_eq!(
            with("Alt+3", "Alt+Backquote", "Alt+6").0,
            None,
            "the callout keeps its combination"
        );
        assert_eq!(
            with("Alt+3", "Alt+Backquote", "Alt+6").1,
            None,
            "and the window its own"
        );
        assert_eq!(
            with("Alt+5", "Alt+6", "alt+5"),
            (Some("Alt+5".into()), Some("Alt+6".into()), None),
            "the quick phrase's never takes a comeback's"
        );
        assert_eq!(
            with("Alt+5", "Alt+6", "Alt+6").2,
            None,
            "nor the all-chat one's"
        );
        assert_eq!(with("Alt+5", "Alt+6", "7").2, None, "a key alone is typed");
    }

    #[test]
    fn quick_messages_are_cleaned_capped_and_their_shortcuts_never_take_one_held_before() {
        let message = |text: &str, hotkey: Option<&str>, all: bool| QuickMessage {
            text: text.into(),
            hotkey: hotkey.map(str::to_owned),
            all,
        };
        let mut settings = Settings::default();
        settings.general.hotkey = Some("Alt+Backquote".into());
        settings.automation.callout.hotkey = Some("Alt+3".into());
        settings.comeback.hotkey = Some("Alt+5".into());
        settings.comeback.messages = vec![
            message("  集合\n打龙  ", Some(" alt + 1 "), false),
            message("   ", Some("Alt+2"), true),
            message(&"长".repeat(250), Some("Alt+5"), true),
            message("撤退", Some("alt+1"), false),
            message("推塔", Some("Alt+3"), false),
            message("等我", Some("7"), true),
        ];
        let messages = settings.normalized().comeback.messages;
        assert_eq!(
            messages,
            vec![
                message("集合 打龙", Some("Alt+1"), false),
                message(&"长".repeat(ComebackSettings::LINE_LENGTH), None, true),
                message("撤退", None, false),
                message("推塔", None, false),
                message("等我", None, true),
            ],
            "a blank message goes with its shortcut; a combination held before, by another \
             shortcut or an earlier message, and a key alone are dropped"
        );

        let mut settings = Settings::default();
        settings.comeback.messages = (0..15)
            .map(|n| {
                message(
                    &format!("第 {n} 条"),
                    Some(&format!("Ctrl+Alt+F{}", n + 1)),
                    false,
                )
            })
            .collect();
        let messages = settings.normalized().comeback.messages;
        assert_eq!(messages.len(), ComebackSettings::QUICK_LIMIT);
        assert_eq!(messages[9].hotkey.as_deref(), Some("Ctrl+Alt+F10"));

        // The others never take a message's combination either: they were there first.
        let mut settings = Settings::default();
        settings.comeback.messages = vec![message("集合", Some("Alt+6"), false)];
        settings.comeback.phrase_hotkey = Some("Alt+6".into());
        let comeback = settings.normalized().comeback;
        assert_eq!(comeback.phrase_hotkey.as_deref(), Some("Alt+6"));
        assert_eq!(comeback.messages[0].hotkey, None);

        // A file from before quick messages reads as none.
        let old: Settings = serde_json::from_str(r#"{"comeback":{"lines":["hi"]}}"#).unwrap();
        assert!(old.comeback.messages.is_empty());
        let partial: Settings =
            serde_json::from_str(r#"{"comeback":{"messages":[{"text":"集合"}]}}"#).unwrap();
        assert_eq!(
            partial.comeback.messages,
            vec![message("集合", None, false)],
            "a message without a shortcut or a target goes to the team"
        );
    }

    #[test]
    fn the_post_game_sentences_are_cleaned_and_their_shortcut_takes_no_combination_held_before() {
        let mut settings = Settings::default();
        settings.comeback.post_game = PostGameRule {
            lines: ["  gg  ", "", "下把继续", "\u{7}", "1", "2", "3", "4", "5"]
                .map(str::to_owned)
                .to_vec(),
            hotkey: Some("ctrl+alt+g".into()),
            interval_ms: 20,
        };
        let rule = settings.normalized().comeback.post_game;
        assert_eq!(
            rule.interval_ms,
            CustomSpacing::MIN_MS,
            "0.1 s at the least"
        );
        assert_eq!(
            rule.lines,
            ["gg", "下把继续", "1", "2", "3", "4"],
            "trimmed, blanks dropped, at most six"
        );
        assert_eq!(rule.hotkey.as_deref(), Some("Ctrl+Alt+G"));

        let mut settings = Settings::default();
        settings.comeback.messages = vec![QuickMessage {
            text: "集合".into(),
            hotkey: Some("Alt+6".into()),
            all: false,
        }];
        settings.comeback.post_game.hotkey = Some("Alt+6".into());
        settings.general.details_hotkey = Some("Alt+7".into());
        settings.comeback.post_game.lines = vec!["gg".into()];
        let normalized = settings.clone().normalized();
        assert_eq!(
            normalized.comeback.post_game.hotkey, None,
            "the quick message had it first"
        );
        settings.comeback.post_game.hotkey = Some("Alt+7".into());
        let normalized = settings.normalized();
        assert_eq!(
            normalized.comeback.post_game.hotkey.as_deref(),
            Some("Alt+7")
        );
        assert_eq!(
            normalized.general.details_hotkey, None,
            "match details comes after every chat shortcut"
        );

        let old: Settings = serde_json::from_str(r#"{"comeback":{"lines":["hi"]}}"#).unwrap();
        assert_eq!(old.comeback.post_game, PostGameRule::default());
        assert_eq!(
            old.comeback.post_game.interval_ms, 100,
            "0.1 s apart by default"
        );
        let partial: Settings =
            serde_json::from_str(r#"{"comeback":{"postGame":{"lines":["gg"]}}}"#).unwrap();
        assert_eq!(partial.comeback.post_game.interval_ms, 100);
    }

    #[test]
    fn the_wegame_source_is_off_by_default_and_in_files_from_before_it() {
        assert!(!Settings::default().experimental.wegame);
        let old: Settings = serde_json::from_str(r#"{"general":{}}"#).unwrap();
        assert!(!old.experimental.wegame);
        let mut on = Settings::default();
        on.experimental.wegame = true;
        let saved = serde_json::to_value(&on).unwrap();
        assert_eq!(saved["experimental"], serde_json::json!({"wegame": true}));
        let read: Settings = serde_json::from_value(saved).unwrap();
        assert!(read.normalized().experimental.wegame);
    }

    #[test]
    fn the_custom_spacing_starts_off_at_half_a_second_and_is_kept_within_its_bounds() {
        let rule = Settings::default().comeback.spacing;
        assert_eq!(
            rule,
            CustomSpacing {
                on: false,
                interval_ms: 500
            },
            "experimental, off by default"
        );
        let old: Settings = serde_json::from_str(r#"{"comeback":{"lines":["hi"]}}"#).unwrap();
        assert_eq!(
            old.normalized().comeback.spacing,
            rule,
            "a file from before it"
        );
        let partial: Settings =
            serde_json::from_str(r#"{"comeback":{"spacing":{"on":true}}}"#).unwrap();
        assert_eq!(
            partial.comeback.spacing,
            CustomSpacing {
                on: true,
                interval_ms: 500
            }
        );
        let with = |interval_ms: u32| {
            let mut settings = Settings::default();
            settings.comeback.spacing = CustomSpacing {
                on: true,
                interval_ms,
            };
            settings.normalized().comeback.spacing.interval_ms
        };
        assert_eq!(
            with(0),
            CustomSpacing::MIN_MS,
            "a tenth of a second at least"
        );
        assert_eq!(with(50), 100);
        assert_eq!(with(100), 100);
        assert_eq!(with(1234), 1234);
        assert_eq!(with(3000), 3000);
        assert_eq!(with(60_000), CustomSpacing::MAX_MS, "three seconds at most");
        // Read from disk under the test build's name, and clamped there too.
        let store_dir = tempfile::tempdir().unwrap();
        let path = store_dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"comeback":{"holdRepeat":{"on":true,"intervalMs":5}}}"#,
        )
        .unwrap();
        assert_eq!(
            SettingsStore::open(&path).get().comeback.spacing,
            CustomSpacing {
                on: true,
                interval_ms: 100
            },
            "clamped when read from disk"
        );
    }

    #[test]
    fn the_custom_spacing_is_saved_as_spacing_and_takes_the_hold_to_repeat_builds_value() {
        let comeback =
            |settings: &Settings| serde_json::to_value(settings).unwrap()["comeback"].clone();
        assert_eq!(
            comeback(&Settings::default())["spacing"],
            serde_json::json!({ "on": false, "intervalMs": 500 }),
            "experimental, off by default: three seconds"
        );
        // The test build of 2026-12-06 (长按连发) saved the same switch as `holdRepeat`.
        let test_build: Settings =
            serde_json::from_str(r#"{"comeback":{"holdRepeat":{"on":true,"intervalMs":200}}}"#)
                .unwrap();
        let written = comeback(&test_build.normalized());
        assert_eq!(
            written["spacing"],
            serde_json::json!({ "on": true, "intervalMs": 200 }),
            "its value kept"
        );
        assert!(
            written.get("holdRepeat").is_none(),
            "written under the new name alone"
        );
        let read: Settings =
            serde_json::from_str(r#"{"comeback":{"spacing":{"on":true,"intervalMs":5}}}"#).unwrap();
        assert_eq!(
            comeback(&read.normalized())["spacing"]["intervalMs"],
            100,
            "a tenth of a second at least"
        );
    }

    #[test]
    fn the_match_details_shortcut_starts_off_and_takes_no_combination_another_holds() {
        let defaults = Settings::default().general;
        assert_eq!(defaults.details_hotkey, None, "off until the user sets it");
        assert_eq!(
            defaults.details_mode,
            DetailsMode::Hold,
            "held, as WeGame's"
        );
        let old: Settings = serde_json::from_str(r#"{"general":{"hotkey":"Alt+Q"}}"#).unwrap();
        assert_eq!(old.general.details_hotkey, None, "a file from before it");
        assert_eq!(old.general.details_mode, DetailsMode::Hold);
        assert_eq!(
            normalize_hotkey(DETAILS_HOTKEY).as_deref(),
            Some(DETAILS_HOTKEY),
            "the suggested one is spelled as the settings write it"
        );
        let with = |details: &str| {
            let mut settings = Settings::default();
            settings.general.hotkey = Some("Alt+Backquote".into());
            settings.automation.callout.hotkey = Some("Alt+3".into());
            settings.comeback.hotkey = Some("Alt+5".into());
            settings.comeback.all_hotkey = Some("Alt+6".into());
            settings.comeback.phrase_hotkey = Some("Alt+7".into());
            settings.comeback.messages = vec![QuickMessage {
                text: "集合".into(),
                hotkey: Some("Alt+1".into()),
                all: false,
            }];
            settings.general.details_hotkey = Some(details.into());
            settings.normalized().general.details_hotkey
        };
        assert_eq!(
            with(" ctrl + backquote ").as_deref(),
            Some("Ctrl+Backquote")
        );
        for taken in ["alt+backquote", "Alt+3", "Alt+5", "Alt+6", "Alt+7", "Alt+1"] {
            assert_eq!(with(taken), None, "{taken} is another shortcut's");
        }
        assert_eq!(with("Backquote"), None, "a key alone is typed in the game");
        let toggle: Settings =
            serde_json::from_str(r#"{"general":{"detailsMode":"toggle"}}"#).unwrap();
        assert_eq!(toggle.general.details_mode, DetailsMode::Toggle);
    }

    /// 赛后战报 is on by default and goes after 15 s, for a file from before it too; a time that is
    /// not one of the choices becomes 15 s.
    #[test]
    fn the_post_game_report_is_on_and_goes_after_one_of_its_choices() {
        let defaults = Settings::default().general.post_game;
        assert_eq!(
            defaults,
            PostGameSettings {
                enabled: true,
                hide_after: 15
            }
        );
        let older: Settings = serde_json::from_str(r#"{"general":{"hotkey":"Alt+Q"}}"#).unwrap();
        assert_eq!(
            older.normalized().general.post_game,
            defaults,
            "a 0.0.27 file"
        );
        for (asked, kept) in [
            (10, 10),
            (15, 15),
            (30, 30),
            (60, 60),
            (0, 15),
            (20, 15),
            (600, 15),
        ] {
            let mut settings = Settings::default();
            settings.general.post_game.hide_after = asked;
            assert_eq!(
                settings.normalized().general.post_game.hide_after,
                kept,
                "{asked}"
            );
        }
        let off: Settings =
            serde_json::from_str(r#"{"general":{"postGame":{"enabled":false}}}"#).unwrap();
        assert_eq!(
            off.normalized().general.post_game,
            PostGameSettings {
                enabled: false,
                hide_after: 15
            }
        );
        let written = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(
            written["general"]["postGame"],
            serde_json::json!({ "enabled": true, "hideAfter": 15 })
        );
    }

    #[test]
    fn a_file_with_the_test_builds_full_screen_switch_loads_and_is_written_back_without_it() {
        // Test builds had `detailsFullScreenForce`, an experimental switch removed before any
        // release: a file one of them saved opens with everything else it holds, and the next
        // save leaves the switch out.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let file = serde_json::json!({
            "general": {
                "detailsHotkey": "Ctrl+Backquote",
                "detailsMode": "toggle",
                "detailsFullScreenForce": true,
            },
        });
        fs::write(&path, file.to_string()).unwrap();
        let store = SettingsStore::open(&path);
        assert!(
            !path.with_extension("json.invalid").exists(),
            "not moved aside as invalid"
        );
        let general = store.get().general;
        assert_eq!(general.details_hotkey.as_deref(), Some("Ctrl+Backquote"));
        assert_eq!(general.details_mode, DetailsMode::Toggle);

        store.set(store.get()).unwrap();
        let written: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(written["general"]["detailsHotkey"], "Ctrl+Backquote");
        assert_eq!(written["general"]["detailsMode"], "toggle");
        assert!(
            written["general"].get("detailsFullScreenForce").is_none(),
            "written back without it"
        );
        assert_eq!(
            SettingsStore::open(&path).get(),
            store.get(),
            "and read back the same"
        );
    }

    #[test]
    fn the_callouts_shortcut_is_spelled_one_way_and_never_takes_the_windows() {
        let with = |window: Option<&str>, callout: Option<&str>| {
            let mut settings = Settings::default();
            settings.general.hotkey = window.map(str::to_owned);
            settings.automation.callout.hotkey = callout.map(str::to_owned);
            let settings = settings.normalized();
            (settings.general.hotkey, settings.automation.callout.hotkey)
        };
        assert_eq!(
            with(Some("Alt+Backquote"), Some(" shift + ctrl + x ")),
            (Some("Alt+Backquote".into()), Some("Ctrl+Shift+X".into()))
        );
        assert_eq!(
            with(Some("Alt+Backquote"), Some("alt+backquote")),
            (Some("Alt+Backquote".into()), None),
            "the window keeps its combination"
        );
        assert_eq!(
            with(Some("alt + q"), Some("Alt+Q")),
            (Some("Alt+Q".into()), None),
            "compared once both are spelled the same way"
        );
        assert_eq!(
            with(None, Some("Alt+Backquote")).1.as_deref(),
            Some("Alt+Backquote")
        );
        assert_eq!(
            with(None, Some("X")).1,
            None,
            "a key alone is typed in chat"
        );

        let mut settings = Settings::default();
        settings.automation.callout.watch_template = format!("  {}  ", "小".repeat(300));
        settings.automation.callout.target_template = " {name} ".into();
        let callout = settings.normalized().automation.callout;
        assert_eq!(callout.watch_template.chars().count(), 200);
        assert_eq!(callout.target_template, "{name}");
    }

    // History.

    #[test]
    fn custom_games_start_hidden_and_a_file_keeps_them_shown_once_chosen() {
        assert!(Settings::default().history.hide_custom_games);
        let older: Settings = serde_json::from_str(r#"{"general":{"titles":false}}"#).unwrap();
        assert!(
            older.history.hide_custom_games,
            "a file from before the switch"
        );
        let shown: Settings =
            serde_json::from_str(r#"{"history":{"hideCustomGames":false}}"#).unwrap();
        assert!(!shown.normalized().history.hide_custom_games);
    }

    #[test]
    fn the_share_dialog_starts_with_the_own_name_and_the_personal_card() {
        let share = Settings::default().history.share;
        assert_eq!(
            share,
            ShareDefaults {
                own_name: true,
                other_names: false,
                card: ShareGameCard::Personal,
            }
        );
        // Files from before the defaults existed: without the history, or with it but no share.
        for older in [
            r#"{"general":{"titles":false}}"#,
            r#"{"history":{"hideCustomGames":false}}"#,
        ] {
            let older: Settings = serde_json::from_str(older).unwrap();
            assert_eq!(older.history.share, share, "{older:?}");
        }
        // A share block missing a field keeps the others and takes the default for it.
        let partial: Settings =
            serde_json::from_str(r#"{"history":{"share":{"otherNames":true}}}"#).unwrap();
        assert_eq!(
            partial.normalized().history,
            HistorySettings {
                hide_custom_games: true,
                share: ShareDefaults {
                    own_name: true,
                    other_names: true,
                    card: ShareGameCard::Personal,
                },
                store: HistoryStoreSettings::default(),
            }
        );
    }

    /// 战绩缓存 is on and holds 256 MB by default, older files included; a cap that is not a
    /// choice becomes the nearest choice below it.
    #[test]
    fn the_history_cache_is_on_with_a_cap_among_the_choices() {
        let store = Settings::default().history.store;
        assert!(store.enabled);
        assert_eq!((store.cap_mb, store.cap_bytes()), (256, 256 * 1024 * 1024));
        let older: Settings =
            serde_json::from_str(r#"{"history":{"hideCustomGames":false}}"#).unwrap();
        assert_eq!(older.normalized().history.store, store);
        for (asked, kept) in [
            (128, 128),
            (1024, 1024),
            (2048, 2048),
            (300, 256),
            (5000, 2048),
            (0, 128),
            (100, 128),
        ] {
            let mut settings = Settings::default();
            settings.history.store.cap_mb = asked;
            assert_eq!(settings.normalized().history.store.cap_mb, kept, "{asked}");
        }
        let off: Settings =
            serde_json::from_str(r#"{"history":{"store":{"enabled":false}}}"#).unwrap();
        assert_eq!(
            off.normalized().history.store,
            HistoryStoreSettings {
                enabled: false,
                cap_mb: 256
            }
        );
        let written = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(
            written["history"]["store"],
            serde_json::json!({ "enabled": true, "capMb": 256 })
        );
    }

    #[test]
    fn the_share_defaults_are_written_as_the_window_reads_them() {
        let mut settings = Settings::default();
        settings.history.share = ShareDefaults {
            own_name: false,
            other_names: true,
            card: ShareGameCard::Full,
        };
        let written = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            written["history"]["share"],
            serde_json::json!({ "ownName": false, "otherNames": true, "card": "full" })
        );
        let read: Settings = serde_json::from_value(written).unwrap();
        assert_eq!(read.normalized().history.share, settings.history.share);
    }
    #[test]
    fn the_marks_alert_starts_on_for_every_tag_and_a_file_from_before_it_gets_it() {
        let marks = Settings::default().marks;
        assert_eq!(
            (marks.alert, marks.enemies, marks.highlight),
            (true, false, true),
            "the alert and the client's marks on, the enemies off"
        );
        assert!(
            NoteTag::ALL
                .into_iter()
                .all(|tag| marks.alert_tags.covers(tag))
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // A file 0.0.27 wrote: no `marks` at all.
        fs::write(
            &path,
            r#"{"general": {"language": "en"}, "plugin": {"teamPanel": true}}"#,
        )
        .unwrap();
        let read = SettingsStore::open(&path).get();
        assert_eq!(read.marks, MarkSettings::default());
        assert_eq!(read.general.language, Language::En, "the rest as it was");

        // Part of it, and a tag a later winer knows: the rest default, nothing moved aside.
        fs::write(
            &path,
            r#"{"marks": {"alert": false, "alertTags": {"toxic": false, "legend": true}, "later": 1}}"#,
        )
        .unwrap();
        let marks = SettingsStore::open(&path).get().marks;
        assert!(!path.with_extension("json.invalid").exists());
        assert_eq!(
            marks,
            MarkSettings {
                alert: false,
                alert_tags: MarkTags {
                    toxic: false,
                    ..MarkTags::default()
                },
                enemies: false,
                highlight: true,
            }
        );
        assert!(!marks.alert_tags.covers(NoteTag::Toxic));
        assert!(marks.alert_tags.covers(NoteTag::Ace));
    }

    #[test]
    fn the_marks_settings_are_written_as_the_window_reads_them_and_round_trip() {
        let settings = Settings {
            marks: MarkSettings {
                alert: true,
                alert_tags: MarkTags {
                    ace: false,
                    ..MarkTags::default()
                },
                enemies: true,
                highlight: false,
            },
            ..Settings::default()
        };
        let written = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            written["marks"],
            serde_json::json!({
                "alert": true,
                "alertTags": {"ace": false, "reliable": true, "weak": true, "toxic": true, "troll": true},
                "enemies": true,
                "highlight": false
            })
        );
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(dir.path().join("settings.json"));
        store.set(settings.clone()).unwrap();
        assert_eq!(
            SettingsStore::open(dir.path().join("settings.json"))
                .get()
                .marks,
            settings.marks
        );
    }
}
