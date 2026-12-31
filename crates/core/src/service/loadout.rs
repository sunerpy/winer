//! Runes, summoner spells, builds and item sets, carried out against the client: the champ-select
//! hooks that set up the champion in hand (the user's own setup, else winer's recommendation),
//! leaving what the player changed themselves (`Changes`), and write its item set; the view of it
//! the window's and the client's panels draw, the current rune page read for it, and what those
//! panels ask for; the build panel's commands; and the 我的方案 dialog's, on the user's setups one by
//! one. What to do is decided in `crate::loadout`; the numbers come from `crate::builds`.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use lcu::{Lcu, Method};
use serde_json::{Value, json};
use tokio::time::sleep;
use tracing::{debug, info};

use super::{Client, CoreError, SUMMONER, Service, lock, now_ms, queue_mode};
use crate::{
    builds::{self, Build, BuildSource, Known, Query, RunePage, StyleBook},
    loadout::{
        self, AppliedLoadout, ItemBuild, ItemSets, ItemsLeft, LoadoutAction, LoadoutCurrent,
        LoadoutDone, LoadoutOrigin, LoadoutPart, LoadoutRecommendation, LoadoutStore,
        LoadoutSummary, LoadoutTarget, LoadoutView, Mark, PageOutcome, PageTarget, PerkInventory,
        PerkPage, Plan, PresetKey, RecommendationState, RecommendedPage, SavedSetup, Setup,
        SetupUpdate, Watch,
    },
    model::{ChampSelectSession, PerkStyles, Summoner},
    settings::{BuildSettings, Mode, Settings},
    view::{AssetInfo, GameData, ModeSpells, NoticeKind, Phase, Position},
};

const PAGES: &str = "/lol-perks/v1/pages";
/// Also an event the service subscribes to.
pub(super) const CURRENT_PAGE: &str = "/lol-perks/v1/currentpage";
const INVENTORY: &str = "/lol-perks/v1/inventory";
const MY_SELECTION: &str = "/lol-champ-select/v1/session/my-selection";

/// How often the current rune page is read while champ select lasts: the panels show it, and the
/// client's own event for it is not measured on Tencent's shards.
const PAGE_POLL: Duration = Duration::from_secs(2);

/// How long one source's numbers for one champion are reused. The sources recount once a day.
const BUILD_TTL: Duration = Duration::from_secs(6 * 60 * 60);
/// Cached lookups at most (a build is a few to a few tens of kilobytes): past it the stale ones go,
/// then the oldest, never one being fetched.
const BUILD_ENTRIES: usize = 256;

/// One source's numbers for a champion in a kind of game, lane and patch (Tencent's only; the
/// others say theirs in the answer).
type BuildKey = (BuildSource, i64, Mode, Option<Position>, String);
/// Locked across the fetch, so two views asking at once make one request.
type BuildSlot = Arc<tokio::sync::Mutex<Option<(Instant, Arc<Build>)>>>;

/// What the service keeps for the whole run.
pub(super) struct LoadoutState {
    /// The user's own setups (我的方案), `loadout-presets.json`.
    presets: LoadoutStore,
    /// `loadouts.json`, where winer up to 0.0.24 remembered each game's setup by itself: counted for
    /// the automation page and deleted when the user asks, never read to set anything up.
    legacy: PathBuf,
    /// Every loadout view's revision comes from here, so no two views with other contents share one.
    revisions: AtomicU32,
    /// Plugin contexts connected to the bridge now: the client's runes panel is drawn only while
    /// there is one, so only then is the recommendation looked up for it.
    plugins: AtomicU32,
    builds: Mutex<HashMap<BuildKey, BuildSlot>>,
    patches: tokio::sync::Mutex<Option<(Instant, Arc<Vec<String>>)>>,
    /// What the client's catalog knows, with the catalog it was read from.
    known: Mutex<Option<(Arc<GameData>, Arc<Known>)>>,
    /// The spells each kind of game offers, by the last catalog read in this run: the 我的方案 dialog
    /// goes by them once its client has gone (`Service::offered_spells`).
    offered: Mutex<Vec<ModeSpells>>,
    /// One change to the client's runes, spells or item sets at a time: a swap during a write must
    /// not leave the champion before it on the page.
    acting: tokio::sync::Mutex<()>,
    /// The champ select under way as winer saw it, across connections. Taken after the
    /// connection's own state where both are held (`client.live`, then this).
    memory: Mutex<Memory>,
}

impl LoadoutState {
    pub(super) fn new(presets: PathBuf, legacy: PathBuf) -> Self {
        Self {
            presets: LoadoutStore::open(presets),
            legacy,
            revisions: AtomicU32::new(0),
            plugins: AtomicU32::new(0),
            builds: Mutex::new(HashMap::new()),
            patches: tokio::sync::Mutex::new(None),
            known: Mutex::new(None),
            offered: Mutex::new(Vec::new()),
            acting: tokio::sync::Mutex::new(()),
            memory: Mutex::new(Memory::default()),
        }
    }
}

/// What a recommendation was asked for: a champion in a champ select, kind of game and lane, under
/// the build panel's sources then.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RecommendationKey {
    game_id: i64,
    champion: i64,
    mode: Mode,
    lane: Option<Position>,
    builds: BuildSettings,
}

/// What a set-up decides from (`Service::decision`).
struct Decision {
    page: Option<PerkPage>,
    spells: [i64; 2],
    asked: Option<Asked>,
    made: Option<Made>,
}

/// What the client held when a set-up decided (`Decision`), which a write of the rule's goes over
/// only while it still does: the player may change one half while winer writes the other
/// (`Service::carry_out`).
#[derive(Clone, Copy)]
struct Decided {
    /// The current page's id; `None` where none was read.
    page: Option<i64>,
    spells: [i64; 2],
}

/// Whether another page than `decided`, the one current when a set-up decided, is current in
/// `pages` now: the player's choice since.
fn page_moved(pages: &[PerkPage], decided: Option<i64>) -> bool {
    decided.is_some_and(|id| pages.iter().any(|page| page.current && page.id != id))
}

/// Whether the player changed their spells from `decided`, the two a set-up decided on, to `now`;
/// a read with a spell unset says nothing.
fn spells_moved(decided: [i64; 2], now: [i64; 2]) -> bool {
    decided.iter().chain(&now).all(|&spell| spell > 0) && !loadout::same_spells(decided, now)
}

/// A half of a set-up's plan the player changed after it decided: left as they have it.
fn moved() -> CoreError {
    CoreError::Stale("the player changed it after the set-up decided".into())
}

/// What a panel's request looked up before winer's turn, each for the actions that need it.
#[derive(Default)]
struct Looked {
    /// Back to recommended's recommendation.
    recommended: Option<LoadoutRecommendation>,
    /// Back to recommended's item set: the build it is written from, or why there is none
    /// (`Service::recommended_build`).
    recommended_set: Option<Result<Arc<Build>, ItemsLeft>>,
    /// The build an item set is written from.
    build: Option<Arc<Build>>,
    /// The items a save keeps (`Service::items_to_save`).
    items: Option<ItemBuild>,
}

/// What winer put on the client in a champ select, so a change of the player's is told from its own.
/// Kept as each write is sent, before the client answers: the event of the change can come first.
/// A half goes once the player changes it (`Memory::spells_read`, `Memory::page_read`): going
/// back to winer's is their change then.
#[derive(Clone, Debug, Default)]
struct Written {
    game_id: i64,
    /// The page written and the runes on it; id 0 for a new page the client has not named yet.
    page: Option<(i64, RunePage)>,
    spells: Option<[i64; 2]>,
}

/// What the player changed themselves in the champ select under way, by the champion in hand when
/// they did, before or after it was locked in: the rule leaves each such half while the client
/// still holds it as they made it, and puts it back once it does not (`settle_made`). A change
/// with no champion in hand (a blind pick before a champion is clicked, a draft before any hover)
/// counts for the first champion that becomes theirs. Told from every read of the local player's
/// spells (each session) and of the current rune page (`Service::note_page`); what winer wrote is
/// not theirs (`Written`), nor the client's own temporary page following the champion in hand
/// (`page_change`).
#[derive(Clone, Debug, Default)]
struct Changes {
    game_id: i64,
    /// The last two spells read, both set, with the champion in hand then.
    spells: Option<(Option<i64>, [i64; 2])>,
    /// The last current page read, with the champion in hand then.
    page: Option<(Option<i64>, PerkPage)>,
    /// The player's latest change of each half, by the champion in hand when they made it.
    made: HashMap<i64, Made>,
    /// Their latest change of each half with no champion in hand, until the first champion that
    /// becomes theirs takes it (`Self::claim`).
    unheld: Made,
    /// That champion, once one has become theirs: a change with none in hand after that counts for
    /// no champion.
    claimed: Option<i64>,
    /// Which of the player's changes each half of `made` (by champion) and of `unheld` (`None`)
    /// was, counted as they come: where both hold a half for one champion, the later stands.
    order: HashMap<(Option<i64>, LoadoutPart), u64>,
    changes: u64,
}

/// What the player made for one champion: the page they changed or made current, with its runes
/// then (whole or not), and the two spells they took.
#[derive(Clone, Debug, Default, PartialEq)]
struct Made {
    page: Option<(i64, RunePage)>,
    spells: Option<[i64; 2]>,
}

/// Who changed the current page between two reads in one champ select.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageChange {
    /// The same page with the same runes.
    None,
    /// The page winer wrote, with the runes it wrote.
    Winers,
    /// The client's temporary page, made for the champion in hand as it comes or goes.
    Clients,
    /// Any other change: the player's.
    Players,
}

impl Changes {
    /// Starts over for another champ select.
    fn follow(&mut self, game_id: i64) {
        if self.game_id != game_id {
            *self = Self {
                game_id,
                ..Self::default()
            };
        }
    }

    /// Takes the local player's spells in `session`. A change from the last two read is the
    /// player's, for the champion in hand now, unless it is the two winer set; whether there was
    /// one. A read with a spell unset says nothing: the client fills them in. The first champion
    /// that is theirs in it takes what they changed with none in hand.
    fn spells_read(&mut self, session: &ChampSelectSession, written: &Written) -> bool {
        self.follow(session.game_id);
        let now = spells_of(session);
        let mut theirs = false;
        if now[0] > 0 && now[1] > 0 {
            let held = loadout::champion_in_hand(session);
            if let Some((_, before)) = self.spells
                && changed_spells(before, now, written, session.game_id)
            {
                self.record(held, LoadoutPart::Spells, |made| made.spells = Some(now));
                theirs = true;
            }
            self.spells = Some((held, now));
        }
        if self.claimed.is_none()
            && let Some(held) = loadout::held_champion(session)
        {
            self.claim(held);
        }
        theirs
    }

    /// Takes a read of the current page in champ select `game_id`, `held` in hand then; whether it
    /// was a change of the player's. A read that failed, or found no page, says nothing.
    fn page_read(
        &mut self,
        game_id: i64,
        held: Option<i64>,
        page: Option<&PerkPage>,
        written: &Written,
    ) -> bool {
        self.follow(game_id);
        let Some(page) = page else {
            return false;
        };
        let theirs = self.page.as_ref().is_some_and(|(held_before, before)| {
            page_change((*held_before, before), (held, page), written, game_id)
                == PageChange::Players
        });
        if theirs {
            let made = (page.id, page.choices());
            self.record(held, LoadoutPart::Runes, |theirs| theirs.page = Some(made));
        }
        self.page = Some((held, page.clone()));
        theirs
    }

    /// The player put `half` up from a panel for `champion`: what they changed of it before, for
    /// the champion or with none in hand (which the first champion that becomes theirs would
    /// take), is theirs no more.
    fn forget(&mut self, champion: i64, half: LoadoutPart) {
        let drop_half = |made: &mut Made| match half {
            LoadoutPart::Runes => made.page = None,
            LoadoutPart::Spells => made.spells = None,
        };
        if let Some(made) = self.made.get_mut(&champion) {
            drop_half(made);
            if *made == Made::default() {
                self.made.remove(&champion);
            }
        }
        drop_half(&mut self.unheld);
        self.order.remove(&(Some(champion), half));
        self.order.remove(&(None, half));
    }

    /// Keeps a change of the player's to `half`, for the champion `held` in hand, else for the
    /// first one that becomes theirs; with none in hand after that, for no champion.
    fn record(&mut self, held: Option<i64>, half: LoadoutPart, change: impl FnOnce(&mut Made)) {
        let made = match held {
            Some(champion) => self.made.entry(champion).or_default(),
            None if self.claimed.is_none() => &mut self.unheld,
            None => return,
        };
        change(made);
        self.changes += 1;
        self.order.insert((held, half), self.changes);
    }

    /// `champion` became theirs, the first in this champ select: it takes each half they changed
    /// with no champion in hand, where they did not change it later with the champion in hand.
    fn claim(&mut self, champion: i64) {
        self.claimed = Some(champion);
        let unheld = std::mem::take(&mut self.unheld);
        let later = |order: &HashMap<_, u64>, half| {
            order.get(&(None, half)) > order.get(&(Some(champion), half))
        };
        let (page, spells) = (
            later(&self.order, LoadoutPart::Runes),
            later(&self.order, LoadoutPart::Spells),
        );
        let made = self.made.entry(champion).or_default();
        if let Some(theirs) = unheld.page.filter(|_| page) {
            made.page = Some(theirs);
        }
        if let Some(theirs) = unheld.spells.filter(|_| spells) {
            made.spells = Some(theirs);
        }
        if *made == Made::default() {
            self.made.remove(&champion);
        }
    }

    /// What the player made for `champion` in champ select `game_id`.
    fn made(&self, game_id: i64, champion: i64) -> Option<&Made> {
        self.made.get(&champion).filter(|_| self.game_id == game_id)
    }
}

/// Who changed the current page from `before` to `now`, each with the champion in hand when it was
/// read. The client keeps a temporary page (`isTemporary`) with its recommended runes for the
/// champion in hand and makes it over for the next one: a change that lands on it is the client's
/// when it comes with another champion in hand, or when the temporary page before named another
/// champion (`recommendationChampionId`), whichever of the session and the page came first. Pages
/// of the player's own the client is not known to change by itself. Neither is measured on a live
/// client (`docs/platform-notes.md`). Where the two cannot be told apart, the change is taken for
/// the player's: left standing, it costs a half not set up, which the notice says, where taken for
/// the client's it would be written over.
fn page_change(
    before: (Option<i64>, &PerkPage),
    now: (Option<i64>, &PerkPage),
    written: &Written,
    game_id: i64,
) -> PageChange {
    let ((held_before, before), (held_now, now)) = (before, now);
    if loadout::same_page(Some(before), Some(now)) {
        return PageChange::None;
    }
    let winers = written.game_id == game_id
        && written.page.as_ref().is_some_and(|(id, runes)| {
            (*id == 0 || now.id == *id) && now.runes().as_ref() == Some(runes)
        });
    if winers {
        return PageChange::Winers;
    }
    let clients = now.is_temporary
        && (held_before != held_now
            || (before.is_temporary
                && before.recommendation_champion_id != now.recommendation_champion_id));
    if clients {
        PageChange::Clients
    } else {
        PageChange::Players
    }
}

/// What `settle_made` left as the player has it, and the page it puts back.
#[derive(Debug, Default, PartialEq)]
struct Settled {
    /// The halves left as the player made them where the rule would have put up something else.
    kept: Vec<LoadoutPart>,
    /// The player's own page to make current again, where it still holds their runes, before
    /// writing them on winer's page (`Service::restore_page`).
    page: Option<i64>,
}

/// Settles `plan` against what the player changed themselves for the champion (`made`), half by
/// half. A half the client still holds as they made it is left out of the plan: their page with
/// the runes then, their two spells; a read of the page that failed (`page` `None`) counts as
/// holding it. A half it no longer holds, as after the champion was swapped away and back, goes
/// back up in place of the plan (`LoadoutOrigin::Yours`): their runes, from their own page made
/// current again where it still holds them (`Settled::page`) else on winer's page, and their two
/// spells. A page they were still making cannot go back up, and takes the plan as a half they made
/// nothing for does. Only the halves `runes` and `spells_open` say are looked at.
fn settle_made(
    plan: &mut Plan,
    made: &Made,
    page: Option<&PerkPage>,
    spells: [i64; 2],
    runes: bool,
    spells_open: bool,
) -> Settled {
    let mut settled = Settled::default();
    if runes && let Some((id, theirs)) = &made.page {
        let held = page.is_none_or(|page| page.id == *id && page.choices() == *theirs);
        if held {
            if plan
                .runes
                .as_ref()
                .is_some_and(|(wanted, _)| wanted != theirs)
            {
                settled.kept.push(LoadoutPart::Runes);
            }
            plan.runes = None;
        } else if theirs.is_complete() {
            plan.runes = Some((theirs.clone(), LoadoutOrigin::Yours));
            settled.page = Some(*id);
        }
    }
    if spells_open && let Some(theirs) = made.spells {
        if loadout::same_spells(spells, theirs) {
            if plan
                .spells
                .is_some_and(|(wanted, _)| !loadout::same_spells(wanted, theirs))
            {
                settled.kept.push(LoadoutPart::Spells);
            }
            plan.spells = None;
        } else {
            plan.spells = Some((theirs, LoadoutOrigin::Yours));
        }
    }
    settled
}

/// What winer keeps of the champ select under way across its connections to the client, by game
/// id: a websocket that drops and comes back in the same champ select must not set a champion up
/// again, nor lose what the player changed, what winer wrote, or what the player asked for.
#[derive(Default)]
struct Memory {
    game_id: i64,
    watch: Watch,
    written: Written,
    changes: Changes,
    /// What the player put up from a panel, by the champion it was for.
    asked: HashMap<i64, Asked>,
    /// winer's item sets written in this champ select: champion, kind of game, and the lane on the
    /// Rift of the last one written for the two, which the client's set holds then (its uid names
    /// no lane). A save reads one back from the client only for the same three (`items_to_save`).
    item_sets: Vec<(i64, Mode, Option<Position>)>,
}

impl Memory {
    /// Champ select `game_id`'s memory, another one's let go; whether it was another's.
    fn follow(&mut self, game_id: i64) -> bool {
        if self.game_id == game_id {
            return false;
        }
        *self = Self {
            game_id,
            written: Written {
                game_id,
                ..Written::default()
            },
            ..Self::default()
        };
        true
    }

    /// Takes the local player's spells in `session` (`Changes::spells_read`). A change of theirs
    /// leaves winer's last spells behind: going back to those is a change of theirs too.
    fn spells_read(&mut self, session: &ChampSelectSession) {
        if self.changes.spells_read(session, &self.written) {
            self.written.spells = None;
        }
    }

    /// Takes a read of the current page (`Changes::page_read`); a change of the player's leaves
    /// winer's last page behind, as for the spells.
    fn page_read(&mut self, game_id: i64, held: Option<i64>, page: Option<&PerkPage>) {
        if self.changes.page_read(game_id, held, page, &self.written) {
            self.written.page = None;
        }
    }

    /// What the player asked for from a panel for `champion` in champ select `game_id`.
    fn asked_for(&self, game_id: i64, champion: i64) -> Option<Asked> {
        self.asked
            .get(&champion)
            .filter(|_| self.game_id == game_id)
            .cloned()
    }
}

/// A lane as a setup is kept for it: on the Rift only.
fn rift_lane(mode: Mode, lane: Option<Position>) -> Option<Position> {
    lane.filter(|_| matches!(mode, Mode::Ranked | Mode::Normal))
}

/// What the player put up from a panel for a champion: the rule leaves each half as it is while the
/// client still has it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Asked {
    runes: Option<RunePage>,
    spells: Option<[i64; 2]>,
}

/// The champ select under way and the champion in hand in it, for a write the build panel asked.
fn in_hand(client: &Client) -> Option<(i64, i64)> {
    let live = lock(&client.live);
    let session = live.champ_select.as_ref()?;
    Some((session.game_id, loadout::champion_in_hand(session)?))
}

/// The champ select under way, by its game id.
fn champ_select_id(client: &Client) -> Option<i64> {
    lock(&client.live)
        .champ_select
        .as_ref()
        .map(|session| session.game_id)
}

/// What one client connection's champ selects have left to do, and what their view is drawn from.
/// What has to outlive the connection is the service's (`Memory`).
#[derive(Default)]
pub(super) struct LoadoutLive {
    /// The current rune page as last read, in champ select `.0`; `None` inside where there is none.
    page: Option<(i64, Option<PerkPage>)>,
    /// Reads of the current page, counted as each one starts: one that started before the read
    /// kept last answers about an older page, and is dropped (`Service::note_page`).
    reads: u64,
    /// The read the page above came from.
    page_read: u64,
    /// A task reads the current page for this champ select (`Service::poll_pages`).
    polling: Option<i64>,
    /// winer's recommendation for the champion in hand: what it is for, and what came of it.
    recommendation: Option<(RecommendationKey, RecommendationState)>,
    /// What winer set up in champ select `.0` for champion `.1`.
    applied: Option<(i64, i64, AppliedLoadout)>,
    /// The view drawn last, with revision 0, and the revision it was given.
    last_view: Option<(LoadoutView, u32)>,
}

impl LoadoutLive {
    /// Forgets what was read and done for one champ select; the service's memory follows game ids
    /// itself.
    pub(super) fn reset_champ_select(&mut self) {
        self.page = None;
        self.page_read = 0;
        self.recommendation = None;
        self.applied = None;
        self.last_view = None;
    }

    /// The next read of the current page, as it starts.
    fn start_read(&mut self) -> u64 {
        self.reads += 1;
        self.reads
    }
}

/// The champ select under way, while it is still `game_id` and the local player still holds
/// `champion`.
fn holding(client: &Client, game_id: i64, champion: i64) -> Option<ChampSelectSession> {
    lock(&client.live).champ_select.clone().filter(|session| {
        session.game_id == game_id && loadout::held_champion(session) == Some(champion)
    })
}

/// The lane a champion is set up for: the one assigned, on the Rift.
fn lane_of(session: &ChampSelectSession, mode: Mode) -> Option<Position> {
    session
        .local_player()
        .and_then(|me| Position::parse(&me.assigned_position))
        .filter(|_| matches!(mode, Mode::Ranked | Mode::Normal))
}

fn spells_of(session: &ChampSelectSession) -> [i64; 2] {
    session
        .local_player()
        .map_or([0, 0], |me| [me.spell1_id, me.spell2_id])
}

/// Whether winer's recommendation and the current page are wanted for a game of `mode`: the rule
/// sets them up, or the client's panel shows them (`plugins`, the contexts connected).
fn wants_loadout(settings: &Settings, mode: Mode, plugins: u32) -> bool {
    loadout::shows(mode)
        && (settings.automation.restores_loadout(Some(mode))
            || (settings.plugin.loadout_panel && plugins > 0))
}

/// The client's current rune page; `None` where there is none or it could not be read.
async fn current_page(lcu: &Lcu) -> Option<PerkPage> {
    lcu.get_optional::<PerkPage>(CURRENT_PAGE)
        .await
        .unwrap_or_else(|error| {
            debug!(%error, "current rune page unavailable");
            None
        })
}

/// Whether the player changed their spells between two reads; winer's own change is not theirs.
fn changed_spells(before: [i64; 2], now: [i64; 2], written: &Written, game_id: i64) -> bool {
    if loadout::same_spells(before, now) {
        return false;
    }
    let winers = written.game_id == game_id
        && written
            .spells
            .is_some_and(|spells| loadout::same_spells(spells, now));
    !winers
}

/// The runes, styles and spells `current`, `mine` and `recommendation` name, as the catalog names
/// and draws them; ids the catalog does not know are left out.
fn loadout_assets(
    data: Option<&GameData>,
    current: &LoadoutCurrent,
    mine: Option<&Setup>,
    recommendation: Option<&LoadoutRecommendation>,
) -> Vec<AssetInfo> {
    let Some(data) = data else {
        return Vec::new();
    };
    let mut perks: Vec<i64> = Vec::new();
    let mut spells: Vec<i64> = Vec::new();
    let mut page = |runes: &RunePage| {
        perks.extend([runes.primary_style, runes.sub_style]);
        perks.extend(&runes.perks);
    };
    current.runes.iter().for_each(&mut page);
    mine.and_then(|mine| mine.runes.as_ref())
        .into_iter()
        .for_each(&mut page);
    if let Some(recommendation) = recommendation {
        recommendation
            .runes
            .iter()
            .for_each(|option| page(&option.page));
        spells.extend(
            recommendation
                .spells
                .iter()
                .flat_map(|option| option.spells),
        );
    }
    spells.extend(current.spells);
    spells.extend(mine.and_then(|mine| mine.spells).into_iter().flatten());
    let mut items: Vec<i64> = Vec::new();
    let mut augments: Vec<i64> = Vec::new();
    if let Some(recommendation) = recommendation {
        items.extend(
            recommendation
                .core
                .iter()
                .chain(&recommendation.boots)
                .flat_map(|option| option.items.iter().copied()),
        );
        augments.extend(recommendation.augments.iter().map(|augment| augment.id));
    }
    let mut assets: Vec<AssetInfo> = Vec::new();
    let mut add = |catalog: &[AssetInfo], ids: &[i64]| {
        for &id in ids {
            if id > 0
                && !assets.iter().any(|asset| asset.id == id)
                && let Some(asset) = catalog.iter().find(|asset| asset.id == id)
            {
                assets.push(asset.clone());
            }
        }
    };
    add(&data.perks, &perks);
    add(&data.spells, &spells);
    add(&data.items, &items);
    for id in augments {
        if !assets.iter().any(|asset| asset.id == id)
            && let Some(augment) = data.augments.iter().find(|augment| augment.id == id)
        {
            assets.push(AssetInfo {
                id: augment.id,
                name: augment.name.clone(),
                icon: augment.icon.clone(),
            });
        }
    }
    assets
}

impl Service {
    /// Called with every champ-select session: sets up the runes and spells, and writes the item
    /// set, of a champion that has just become the player's, where those rules are on; and keeps
    /// the current rune page read for the panels.
    pub(super) fn loadout_champ_select(&self, client: &Client, session: &ChampSelectSession) {
        let settings = self.settings();
        // Without the catalog the kind of game is not known yet; the next event asks again.
        let Some(mode) = queue_mode(client, session.queue_id) else {
            return;
        };
        if wants_loadout(&settings, mode, self.plugins()) && loadout::takes_runes(mode) {
            self.poll_pages(client, session.game_id);
        }
        let lane = session
            .local_player()
            .and_then(|me| Position::parse(&me.assigned_position));
        // An item set goes up for the champion just taken: the items of the user's own setup with
        // the rule on, else winer's recommended set where that switch is on.
        let item_set_wanted = (settings.builds.enabled
            && settings.automation.writes_item_sets(Some(mode)))
            || loadout::held_champion(session)
                .is_some_and(|champion| self.saved_items(champion, mode, lane).is_some());
        let (setup, item_set) = {
            let mut memory = lock(&self.inner.loadout.memory);
            memory.follow(session.game_id);
            let setup = if settings.automation.restores_loadout(Some(mode)) {
                memory.watch.loadout_due(session)
            } else {
                None
            };
            let item_set = if item_set_wanted {
                memory.watch.item_set_due(session)
            } else {
                None
            };
            (setup, item_set)
        };
        if let Some(mark) = setup {
            self.set_up(client, mark.champion, mode, session.game_id, Some(mark.seq));
        }
        if let Some(mark) = item_set {
            self.write_item_set_by_rule(
                client,
                mark.champion,
                mode,
                lane,
                session.game_id,
                Some(mark.seq),
            );
        }
    }

    /// The items of the user's own setup for `champion` in a game of `mode` (and `lane`, on the
    /// Rift), where the rule that sets up their setups acts in that mode and the mode has a shop's
    /// map for an item set (`loadout::has_item_sets`).
    fn saved_items(&self, champion: i64, mode: Mode, lane: Option<Position>) -> Option<ItemBuild> {
        if !loadout::has_item_sets(mode) || !self.settings().automation.restores_loadout(Some(mode))
        {
            return None;
        }
        self.mine(&loadout::preset_keys(champion, mode, lane))?
            .items
            .filter(|items| !items.is_empty())
    }

    /// Takes the champ-select session that is the client's now, as it becomes so (under the
    /// connection's lock): a change of spells in it may be the player's own (`Changes`). The first
    /// session of a champ select this process joined under way (`joined`: the connection found the
    /// client in champ select) leaves the champion already the player's alone (`Watch::joined`). A
    /// champ select seen before, by an earlier connection, goes on where it was.
    pub(super) fn loadout_session(&self, session: &ChampSelectSession, joined: bool) {
        let mut memory = lock(&self.inner.loadout.memory);
        if memory.follow(session.game_id) && joined {
            memory.watch.joined(session);
            match loadout::held_champion(session) {
                Some(champion) => info!(
                    game_id = session.game_id,
                    champion,
                    "champ select joined under way: the champion already locked in is left as it is"
                ),
                None => info!(
                    game_id = session.game_id,
                    "champ select joined under way: nothing locked in yet, set up once it is"
                ),
            }
        }
        memory.spells_read(session);
    }

    /// Keeps what the player asked winer to put up for `champion` in champ select `game_id`, from a
    /// panel or the build panel: the rule leaves those halves while the client still has them, and
    /// what the player changed of them before is theirs no more (`Changes::forget`): put back after
    /// a swap away and back, it would undo the request.
    fn note_asked(
        &self,
        game_id: i64,
        champion: i64,
        runes: Option<&RunePage>,
        spells: Option<[i64; 2]>,
    ) {
        if runes.is_none() && spells.is_none() {
            return;
        }
        let mut memory = lock(&self.inner.loadout.memory);
        memory.follow(game_id);
        let asked = memory.asked.entry(champion).or_default();
        if let Some(runes) = runes {
            asked.runes = Some(runes.clone());
        }
        if spells.is_some() {
            asked.spells = spells;
        }
        if runes.is_some() {
            memory.changes.forget(champion, LoadoutPart::Runes);
        }
        if spells.is_some() {
            memory.changes.forget(champion, LoadoutPart::Spells);
        }
    }

    /// Keeps what winer is about to write in the champ select under way (`change`), so the change
    /// it makes is not taken for the player's; nothing outside champ select.
    fn note_written(&self, client: &Client, change: impl FnOnce(&mut Written)) {
        let Some(game_id) = champ_select_id(client) else {
            return;
        };
        let mut memory = lock(&self.inner.loadout.memory);
        memory.follow(game_id);
        change(&mut memory.written);
    }

    /// Keeps that winer wrote its item set for `champion` in a game of `mode` (`lane` on the Rift)
    /// in the champ select under way; nothing outside champ select.
    fn note_item_set(&self, client: &Client, champion: i64, mode: Mode, lane: Option<Position>) {
        let Some(game_id) = champ_select_id(client) else {
            return;
        };
        let mut memory = lock(&self.inner.loadout.memory);
        memory.follow(game_id);
        memory
            .item_sets
            .retain(|&(held, written, _)| (held, written) != (champion, mode));
        memory
            .item_sets
            .push((champion, mode, rift_lane(mode, lane)));
    }

    /// Whether winer wrote its item set for `champion` in a game of `mode` (`lane` on the Rift) in
    /// champ select `game_id`.
    fn wrote_item_set(
        &self,
        game_id: i64,
        champion: i64,
        mode: Mode,
        lane: Option<Position>,
    ) -> bool {
        let memory = lock(&self.inner.loadout.memory);
        memory.game_id == game_id
            && memory
                .item_sets
                .contains(&(champion, mode, rift_lane(mode, lane)))
    }

    /// A task `client` sent off for `champion` in champ select `game_id` (its set-up, or its item
    /// set) under the watch's mark `seq` found in its turn that another connection took its place,
    /// or none has yet: it did nothing, so its mark comes off while it is still the one held
    /// (`Watch::release_loadout`; a later one, as after a swap away and back, is the next
    /// connection's), and the connection there now takes the champ select up from its own session.
    /// Without one yet, the next one does with its first session. A task no mark sent off has
    /// nothing to hand over.
    fn hand_over(
        &self,
        client: &Client,
        game_id: i64,
        champion: i64,
        seq: Option<u64>,
        item_set: bool,
    ) {
        let Some(seq) = seq else {
            return;
        };
        {
            let mut memory = lock(&self.inner.loadout.memory);
            if memory.game_id != game_id {
                return;
            }
            let mark = Mark { champion, seq };
            if item_set {
                memory.watch.release_item_set(game_id, mark);
            } else {
                memory.watch.release_loadout(game_id, mark);
            }
        }
        let Ok(current) = self.client() else {
            return;
        };
        if Arc::ptr_eq(&current.live, &client.live) {
            return;
        }
        let session = lock(&current.live).champ_select.clone();
        if let Some(session) = session.filter(|session| session.game_id == game_id) {
            self.loadout_champ_select(&current, &session);
        }
    }

    /// Called with every gameflow phase: outside champ select the memory of it starts over, so the
    /// next champ select sets its champion up even where the client numbers both games alike. A
    /// connection that ends keeps it: the next one may find the same champ select.
    pub(super) fn loadout_phase(&self, phase: Phase) {
        if phase != Phase::ChampSelect {
            *lock(&self.inner.loadout.memory) = Memory::default();
        }
    }

    /// Reads the current rune page every [`PAGE_POLL`] while champ select `game_id` lasts and the
    /// panels want it, one task a champ select; each change draws the views again.
    fn poll_pages(&self, client: &Client, game_id: i64) {
        {
            let mut live = lock(&client.live);
            if live.loadout.polling == Some(game_id) {
                return;
            }
            live.loadout.polling = Some(game_id);
        }
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            // A connection that has ended keeps its last phase: it is told by being replaced.
            while service.is_current(&client) {
                let mode = {
                    let live = lock(&client.live);
                    let on = live.phase == Phase::ChampSelect
                        && live
                            .champ_select
                            .as_ref()
                            .is_some_and(|session| session.game_id == game_id);
                    on.then(|| {
                        live.champ_select
                            .as_ref()
                            .map_or(0, |session| session.queue_id)
                    })
                };
                let Some(queue_id) = mode else { break };
                let wanted = queue_mode(&client, queue_id).is_some_and(|mode| {
                    wants_loadout(&service.settings(), mode, service.plugins())
                });
                if !wanted {
                    break;
                }
                let read = lock(&client.live).loadout.start_read();
                let page = current_page(&client.lcu).await;
                if !service.is_current(&client) {
                    break;
                }
                if service.note_page(&client, game_id, page, "poll", read) {
                    service.render(&client);
                }
                sleep(PAGE_POLL).await;
            }
            let mut live = lock(&client.live);
            if live.loadout.polling == Some(game_id) {
                live.loadout.polling = None;
            }
        });
    }

    /// The client said its current rune page changed (`CURRENT_PAGE`'s event).
    pub(super) fn on_current_page(&self, client: &Client, page: Option<PerkPage>) {
        let game_id = {
            let mut live = lock(&client.live);
            let game_id = live
                .champ_select
                .as_ref()
                .filter(|_| live.phase == Phase::ChampSelect)
                .map(|session| session.game_id);
            game_id.map(|game_id| (game_id, live.loadout.start_read()))
        };
        if let Some((game_id, read)) = game_id
            && self.note_page(client, game_id, page, "event", read)
        {
            self.render(client);
        }
    }

    /// Keeps `page`, read from `source` by read `read` (`LoadoutLive::start_read`), as champ select
    /// `game_id`'s current page, and tells a change of the player's in it from winer's and the
    /// client's (`Changes`); whether it is another than the one kept. A read that started before
    /// the one kept answers about an older page, and is dropped.
    fn note_page(
        &self,
        client: &Client,
        game_id: i64,
        page: Option<PerkPage>,
        source: &str,
        read: u64,
    ) -> bool {
        let mut live = lock(&client.live);
        let held = live
            .champ_select
            .as_ref()
            .filter(|session| session.game_id == game_id)
            .map(loadout::champion_in_hand);
        let Some(held) = held else {
            return false;
        };
        let state = &mut live.loadout;
        if read < state.page_read {
            return false;
        }
        state.page_read = read;
        {
            let mut memory = lock(&self.inner.loadout.memory);
            memory.follow(game_id);
            memory.page_read(game_id, held, page.as_ref());
        }
        // Kept whatever it holds, a page still being made included, as a set-up compares it with
        // what the player made (`Service::decision`); the views draw only its name and full runes,
        // so only a change of those draws them again.
        let changed = match &state.page {
            Some((game, kept)) if *game == game_id => {
                kept.as_ref()
                    .map(|page| (page.id, &page.name, page.runes()))
                    != page
                        .as_ref()
                        .map(|page| (page.id, &page.name, page.runes()))
            }
            _ => true,
        };
        if changed {
            debug!(
                source,
                page = page.as_ref().map(|page| page.id),
                "the current rune page"
            );
        }
        state.page = Some((game_id, page));
        changed
    }

    /// Reads the current page now, keeps it (`note_page`, as from `source`) and returns it.
    async fn read_page(&self, client: &Client, game_id: i64, source: &str) -> Option<PerkPage> {
        let read = lock(&client.live).loadout.start_read();
        let page = current_page(&client.lcu).await;
        self.note_page(client, game_id, page.clone(), source, read);
        page
    }

    /// Reads the current page again now, after a write.
    async fn refresh_page(&self, client: &Client, game_id: i64) {
        self.read_page(client, game_id, "write").await;
    }

    /// The view of the local player's champion in champ select (`LoadoutView`), from what is known
    /// now; the recommendation not asked for yet is looked up in the background, its answer drawing
    /// the views again. `None` where the kind of game has no runes to choose, or before a champion
    /// is in hand.
    pub(super) fn loadout_view(
        &self,
        client: &Client,
        session: &ChampSelectSession,
        mode: Option<Mode>,
        settings: &Settings,
    ) -> Option<LoadoutView> {
        let mode = mode.filter(|&mode| loadout::shows(mode))?;
        let champion = loadout::champion_in_hand(session)?;
        let lane = lane_of(session, mode);
        let held = loadout::held_champion(session) == Some(champion);
        let found = self
            .inner
            .loadout
            .presets
            .find(&loadout::preset_keys(champion, mode, lane));
        // The lane's own setup, or the one every lane falls back to: the panels name which.
        let mine_lane = found
            .as_ref()
            .and_then(|(key, _)| PresetKey::parse(key))
            .and_then(|key| key.lane);
        let mine = found.map(|(_, setup)| setup);
        let key = RecommendationKey {
            game_id: session.game_id,
            champion,
            mode,
            lane,
            builds: settings.builds.clone(),
        };
        let wanted = wants_loadout(settings, mode, self.plugins());
        let (recommendation, fetch, page, applied) = {
            let mut live = lock(&client.live);
            let state = &mut live.loadout;
            let (recommendation, fetch) = if !wanted {
                (RecommendationState::Off, false)
            } else {
                match &state.recommendation {
                    Some((asked, answer)) if *asked == key => (answer.clone(), false),
                    _ => {
                        state.recommendation = Some((key.clone(), RecommendationState::Loading));
                        (RecommendationState::Loading, true)
                    }
                }
            };
            let page = state
                .page
                .as_ref()
                .filter(|(game, _)| *game == session.game_id)
                .and_then(|(_, page)| page.clone());
            let applied = state
                .applied
                .as_ref()
                .filter(|(game, held, _)| *game == session.game_id && *held == champion)
                .map(|(_, _, applied)| applied.clone());
            (recommendation, fetch, page, applied)
        };
        if fetch {
            self.fetch_loadout_recommendation(client, key, session.clone());
        }
        // A kind of game without rune pages shows none, whatever page the client keeps current.
        let page = page.filter(|_| loadout::takes_runes(mode));
        let current = LoadoutCurrent {
            runes: page.as_ref().and_then(PerkPage::runes),
            page: page.map(|page| page.name).unwrap_or_default(),
            spells: spells_of(session),
        };
        let assets = loadout_assets(
            lock(&client.data).as_deref(),
            &current,
            mine.as_ref(),
            recommendation.ready(),
        );
        let mut view = LoadoutView {
            game_id: session.game_id,
            champion_id: champion,
            mode,
            lane,
            held,
            revision: 0,
            auto: loadout::LoadoutAuto::of(&settings.automation, mode),
            takes_runes: loadout::takes_runes(mode),
            current,
            mine,
            mine_lane,
            recommendation,
            applied,
            assets,
        };
        // A view with other contents takes the next revision; the same one keeps its own.
        let mut live = lock(&client.live);
        let last = &mut live.loadout.last_view;
        match last {
            Some((drawn, revision)) if *drawn == view => view.revision = *revision,
            _ => {
                let revision = self.inner.loadout.revisions.fetch_add(1, Ordering::Relaxed) + 1;
                *last = Some((view.clone(), revision));
                view.revision = revision;
            }
        }
        Some(view)
    }

    /// Looks up the recommendation `key` names and keeps it while it is still the one asked for.
    fn fetch_loadout_recommendation(
        &self,
        client: &Client,
        key: RecommendationKey,
        session: ChampSelectSession,
    ) {
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            let answer = match service
                .recommend(
                    &client,
                    key.champion,
                    key.mode,
                    key.lane,
                    &key.builds,
                    &session,
                )
                .await
            {
                Ok(recommendation) if recommendation.is_empty() => RecommendationState::Nothing,
                Ok(recommendation) => RecommendationState::Ready { recommendation },
                Err(error) => {
                    debug!(%error, champion = key.champion, "no runes or spells to recommend");
                    RecommendationState::Failed {
                        message: error.to_string(),
                    }
                }
            };
            let kept = {
                let mut live = lock(&client.live);
                match &mut live.loadout.recommendation {
                    Some((asked, slot)) if *asked == key => {
                        *slot = answer;
                        true
                    }
                    _ => false,
                }
            };
            if kept {
                service.render_current(&client);
            }
        });
    }

    /// What winer recommends for `champion`: its numbers where the build panel has a source for the
    /// mode with runes and spells (the Rift's and ARAM's), else, or for a half they lack, the
    /// client's own recommended pages.
    async fn recommend(
        &self,
        client: &Client,
        champion: i64,
        mode: Mode,
        lane: Option<Position>,
        builds: &BuildSettings,
        session: &ChampSelectSession,
    ) -> Result<LoadoutRecommendation, CoreError> {
        let build = if matches!(
            mode,
            Mode::Ranked | Mode::Normal | Mode::Aram | Mode::Hextech
        ) {
            match self.build_with(builds, champion, mode, lane).await {
                Ok(build) => Some(build),
                Err(error) => {
                    debug!(%error, champion, ?mode, "no numbers for the recommendation");
                    None
                }
            }
        } else {
            None
        };
        let runes = loadout::takes_runes(mode);
        let mut recommendation = loadout::recommendation(build.as_deref(), &[]);
        if (runes && recommendation.runes_from.is_none()) || recommendation.spells_from.is_none() {
            let pages = client_pages(&client.lcu, champion, mode, session).await?;
            recommendation = loadout::recommendation(build.as_deref(), &pages);
        }
        // Hextech ARAM takes no rune page: its augments and items instead.
        if !runes {
            recommendation.runes.clear();
            recommendation.runes_from = None;
        }
        loadout::hextech_advice(&mut recommendation, build.as_deref());
        // What each augment does, for the panel's hover card, where those descriptions are on.
        if !recommendation.augments.is_empty() {
            match self.augment_details().await {
                Ok(details) => {
                    for augment in &mut recommendation.augments {
                        augment.description = details
                            .iter()
                            .find(|detail| detail.id == augment.id)
                            .map(|detail| detail.description.clone());
                    }
                }
                Err(error) => debug!(%error, "no augment descriptions for the runes panel"),
            }
        }
        Ok(recommendation)
    }

    /// The recommendation the view holds for `key`, or a fresh lookup where it holds none.
    async fn recommendation_for(
        &self,
        client: &Client,
        key: RecommendationKey,
        session: &ChampSelectSession,
    ) -> Result<LoadoutRecommendation, CoreError> {
        let held = lock(&client.live)
            .loadout
            .recommendation
            .as_ref()
            .filter(|(asked, _)| *asked == key)
            .and_then(|(_, answer)| answer.ready().cloned());
        match held {
            Some(recommendation) => Ok(recommendation),
            None => {
                self.recommend(
                    client,
                    key.champion,
                    key.mode,
                    key.lane,
                    &key.builds,
                    session,
                )
                .await
            }
        }
    }

    /// Sets up `champion`, now that it is the player's: each half from the user's own setup where it
    /// has that half, else the recommendation (`loadout::plan`). A half the player changed
    /// themselves for the champion (`Changes`: while it was in hand, before or after it was locked
    /// in, or with none in hand before it became theirs), or put up from a panel, stays as it is
    /// while the client still holds it; a half of their own the client no longer holds, as after a
    /// swap away and back, goes back up in place of the plan (`settle_made`). A half they change
    /// while winer writes the other stays too (`Decided`). A set-up whose connection ended before
    /// its turn hands the champion to the next one (`hand_over`), by `mark`, the number of the
    /// watch's mark it went off under (`Watch::loadout_due`; `None` where none sent it).
    fn set_up(&self, client: &Client, champion: i64, mode: Mode, game_id: i64, mark: Option<u64>) {
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            let Some(session) = holding(&client, game_id, champion) else {
                return;
            };
            let settings = service.settings();
            if !settings.automation.restores_loadout(Some(mode)) {
                return;
            }
            let lane = lane_of(&session, mode);
            let keys = loadout::preset_keys(champion, mode, lane);
            let mine = service.mine(&keys);
            let recommended =
                if loadout::whole(mine.as_ref()) || !settings.automation.loadout.recommended {
                    None
                } else {
                    let key = RecommendationKey {
                        game_id,
                        champion,
                        mode,
                        lane,
                        builds: settings.builds.clone(),
                    };
                    match service.recommendation_for(&client, key, &session).await {
                        Ok(recommendation) => Some(recommendation),
                        Err(error) => {
                            service.notice(NoticeKind::Failed {
                                action: "loadout".into(),
                                message: error.to_string(),
                            });
                            None
                        }
                    }
                };
            let _turn = service.inner.loadout.acting.lock().await;
            // Asked again: meanwhile the champion may have changed, or the rule been turned off,
            // or the connection ended. An ended one's session stays as it last was, while the
            // champ select goes on under the next one, which is handed the set-up.
            if !service.is_current(&client) {
                service.hand_over(&client, game_id, champion, mark, false);
                return;
            }
            if holding(&client, game_id, champion).is_none() {
                return;
            }
            if !service.settings().automation.restores_loadout(Some(mode)) {
                return;
            }
            // A setup saved or deleted meanwhile counts as it is now.
            let mut plan =
                loadout::plan(service.mine(&keys).as_ref(), recommended.as_ref()).for_mode(mode);
            // Nothing to put up, and nothing the player made for the champion to put back.
            if plan.is_empty() && !service.made_for(game_id, champion) {
                return;
            }
            // Read through `note_page`, so a change of the player's in it counts; then the
            // decision takes what is known once the read is in, not what this read returned.
            if loadout::takes_runes(mode) {
                service.read_page(&client, game_id, "set-up").await;
            }
            let Some(Decision {
                page: page_now,
                spells: spells_now,
                asked,
                made,
            }) = service.decision(&client, game_id, champion, mode)
            else {
                // The connection may have ended while the page was read.
                if !service.is_current(&client) {
                    service.hand_over(&client, game_id, champion, mark, false);
                }
                return;
            };
            let mut kept = Vec::new();
            // What the player put up from a panel for this champion, and still has, stays; it is
            // news only where the rule would have put up something else. That half is theirs as
            // it is: nothing they made before it goes back up over it.
            let (mut runes_open, mut spells_open) = (loadout::takes_runes(mode), true);
            if let Some(asked) = asked {
                let runes_now = page_now.as_ref().and_then(PerkPage::runes);
                if let Some(wanted) = &asked.runes
                    && runes_now.as_ref() == Some(wanted)
                {
                    runes_open = false;
                    if plan
                        .runes
                        .as_ref()
                        .is_some_and(|(runes, _)| runes != wanted)
                    {
                        kept.push(LoadoutPart::Runes);
                    }
                    plan.runes = None;
                }
                if let Some(wanted) = asked.spells
                    && loadout::same_spells(spells_now, wanted)
                {
                    spells_open = false;
                    if plan
                        .spells
                        .is_some_and(|(spells, _)| !loadout::same_spells(spells, wanted))
                    {
                        kept.push(LoadoutPart::Spells);
                    }
                    plan.spells = None;
                }
            }
            // What the player changed themselves for this champion: left while the client holds
            // it, put back once it does not.
            let mut restore = None;
            if let Some(made) = made {
                let settled = settle_made(
                    &mut plan,
                    &made,
                    page_now.as_ref(),
                    spells_now,
                    runes_open,
                    spells_open,
                );
                kept.extend(settled.kept);
                restore = settled.page;
            }
            if plan.is_empty() && kept.is_empty() {
                return;
            }
            let decided = Decided {
                page: page_now.as_ref().map(|page| page.id),
                spells: spells_now,
            };
            let (applied, left, errors) = service
                .carry_out(&client, game_id, champion, &plan, restore, Some(decided))
                .await;
            kept.extend(left);
            if !errors.is_empty() {
                service.notice(NoticeKind::Failed {
                    action: "loadout".into(),
                    message: errors.join("; "),
                });
            }
            service.refresh_page(&client, game_id).await;
            service.render_current(&client);
            if applied.runes.is_some()
                || applied.spells.is_some()
                || applied.no_page
                || !kept.is_empty()
            {
                info!(champion, ?mode, ?applied, ?kept, "loadout set up");
                service.notice(NoticeKind::LoadoutApplied {
                    champion_id: champion,
                    runes: applied.runes,
                    spells: applied.spells,
                    no_page: applied.no_page,
                    kept,
                });
            }
        });
    }

    /// What a set-up of `champion` in champ select `game_id` decides from, all at one moment: the
    /// current page as last kept (`note_page`, which drops a read that started before the one it
    /// kept), the spells of the session the client has now, and what the player asked for and
    /// changed themselves. `None` once the champion is not the player's any more, or `client` is
    /// a connection another has replaced: its session stays as it last was, while what the
    /// player changed since comes in through the next one.
    fn decision(
        &self,
        client: &Client,
        game_id: i64,
        champion: i64,
        mode: Mode,
    ) -> Option<Decision> {
        if !self.is_current(client) {
            return None;
        }
        let live = lock(&client.live);
        let session = live.champ_select.as_ref().filter(|session| {
            session.game_id == game_id && loadout::held_champion(session) == Some(champion)
        })?;
        let page = live
            .loadout
            .page
            .as_ref()
            .filter(|(game, _)| loadout::takes_runes(mode) && *game == game_id)
            .and_then(|(_, page)| page.clone());
        let memory = lock(&self.inner.loadout.memory);
        Some(Decision {
            page,
            spells: spells_of(session),
            asked: memory.asked_for(game_id, champion),
            made: memory.changes.made(game_id, champion).cloned(),
        })
    }

    /// The build back to recommended writes winer's item set from for `champion` in a game of
    /// `mode` (and `lane`, on the Rift): the build panel's numbers, where the mode has a map an item
    /// set shows on and the panel is on. Else why the item sets stay as they are.
    async fn recommended_build(
        &self,
        champion: i64,
        mode: Mode,
        lane: Option<Position>,
    ) -> Result<Arc<Build>, ItemsLeft> {
        if !loadout::has_item_sets(mode) {
            return Err(ItemsLeft::NoItemSets);
        }
        let builds = self.settings().builds;
        if !builds.enabled {
            return Err(ItemsLeft::BuildsOff);
        }
        self.build_with(&builds, champion, mode, lane)
            .await
            .map_err(|error| {
                debug!(%error, champion, ?mode, "no recommended item set to write");
                ItemsLeft::NoBuild
            })
    }

    /// Whether the player changed anything themselves for `champion` in champ select `game_id`.
    fn made_for(&self, game_id: i64, champion: i64) -> bool {
        lock(&self.inner.loadout.memory)
            .changes
            .made(game_id, champion)
            .is_some()
    }

    /// The user's own setup under the first of `keys` there is one under.
    fn mine(&self, keys: &[String]) -> Option<Setup> {
        self.inner
            .loadout
            .presets
            .find(keys)
            .map(|(_, setup)| setup)
    }

    /// Draws the views from `client`, unless another connection has taken its place: a task of an
    /// ended one must not draw its last champ select back.
    fn render_current(&self, client: &Client) {
        if self.is_current(client) {
            self.render(client);
        }
    }

    /// Plugin contexts connected to the bridge now.
    fn plugins(&self) -> u32 {
        self.inner.loadout.plugins.load(Ordering::Acquire)
    }

    /// A plugin context connected to the bridge. The first one makes the client's runes panel
    /// drawable, so the views are drawn again for it.
    pub(crate) fn plugin_attached(&self) {
        if self.inner.loadout.plugins.fetch_add(1, Ordering::AcqRel) == 0
            && let Ok(client) = self.client()
        {
            self.render(&client);
        }
    }

    /// A plugin context left the bridge; after the last one, nothing is looked up for the panel.
    pub(crate) fn plugin_detached(&self) {
        let _ =
            self.inner
                .loadout
                .plugins
                .try_update(Ordering::AcqRel, Ordering::Acquire, |plugins| {
                    plugins.checked_sub(1)
                });
    }

    /// Puts `plan` on the client for `champion` in champ select `game_id`: the rune page first, then
    /// the spells; a failure of one does not keep the other back. The runes go on winer's page, or
    /// back to the player's own page `restore` where it still holds them. A set-up of the rule's
    /// passes what it `decided` on: a half the player changed since is left as they have it (the
    /// page they made current, the spells they took while the page was written). What went up is
    /// kept for the view; returns it, the halves so left, and the failures.
    async fn carry_out(
        &self,
        client: &Client,
        game_id: i64,
        champion: i64,
        plan: &Plan,
        restore: Option<i64>,
        decided: Option<Decided>,
    ) -> (AppliedLoadout, Vec<LoadoutPart>, Vec<String>) {
        let mut errors = Vec::new();
        let mut left = Vec::new();
        let mut applied = AppliedLoadout::default();
        if let Some((runes, origin)) = &plan.runes {
            let current = decided.and_then(|decided| decided.page);
            let written = match restore {
                Some(page) => {
                    self.restore_page(client, champion, page, runes, current)
                        .await
                }
                None => self.write_page(client, champion, runes, current).await,
            };
            match written {
                Ok(PageOutcome::Written) => applied.runes = Some(*origin),
                Ok(PageOutcome::NoPage) => applied.no_page = true,
                Err(CoreError::Stale(_)) if decided.is_some() => left.push(LoadoutPart::Runes),
                Err(error) => errors.push(error.to_string()),
            }
        }
        if let Some((spells, origin)) = plan.spells {
            let current = decided.map(|decided| decided.spells);
            match self.set_spells(client, spells, current).await {
                Ok(()) => applied.spells = Some(origin),
                Err(CoreError::Stale(_)) if decided.is_some() => left.push(LoadoutPart::Spells),
                Err(error) => errors.push(error.to_string()),
            }
        }
        self.note_applied(client, game_id, champion, &applied);
        (applied, left, errors)
    }

    /// What went up for `champion` in champ select `game_id`, beside what went up before: a request
    /// for one half leaves the other's origin as it was.
    fn note_applied(&self, client: &Client, game_id: i64, champion: i64, now: &AppliedLoadout) {
        let mut live = lock(&client.live);
        let slot = &mut live.loadout.applied;
        let mut applied = match slot.take() {
            Some((game, held, applied)) if game == game_id && held == champion => applied,
            _ => AppliedLoadout::default(),
        };
        if now.runes.is_some() || now.no_page {
            applied.runes = now.runes;
            applied.no_page = now.no_page;
        }
        if now.spells.is_some() {
            applied.spells = now.spells;
        }
        *slot = Some((game_id, champion, applied));
    }

    /// The view `target` names, while it is still the view drawn last and the champ select it was
    /// drawn for: else the request is stale, and nothing is done.
    fn loadout_target(
        &self,
        client: &Client,
        target: &LoadoutTarget,
    ) -> Result<(LoadoutView, ChampSelectSession), CoreError> {
        let (phase, view) = {
            let state = lock(&self.inner.state);
            (
                state.phase,
                state
                    .champ_select
                    .as_ref()
                    .and_then(|view| view.loadout.as_deref().cloned()),
            )
        };
        if phase != Phase::ChampSelect {
            return Err(CoreError::Busy("not in champ select".into()));
        }
        let stale = || CoreError::Stale("champ select has changed since".into());
        let view = view.ok_or_else(stale)?;
        let session = lock(&client.live).champ_select.clone().ok_or_else(stale)?;
        if !loadout::names(target, &view, &session) {
            return Err(stale());
        }
        Ok((view, session))
    }

    /// The champ select `target` names, still under way with its champion in hand and in `lane`:
    /// what a request that had to wait for a lookup checks again in winer's turn. Its view may have
    /// moved on meanwhile (the recommendation came, the page was read), so not its revision.
    fn still_on(
        &self,
        client: &Client,
        target: &LoadoutTarget,
        mode: Mode,
        lane: Option<Position>,
    ) -> Result<ChampSelectSession, CoreError> {
        if lock(&self.inner.state).phase != Phase::ChampSelect {
            return Err(CoreError::Busy("not in champ select".into()));
        }
        lock(&client.live)
            .champ_select
            .clone()
            .filter(|session| {
                session.game_id == target.game_id
                    && loadout::champion_in_hand(session) == Some(target.champion_id)
                    && lane_of(session, mode) == lane
            })
            .ok_or_else(|| CoreError::Stale("champ select has changed since".into()))
    }

    /// What the window's or the client's panel asks for, on the view `target` names: checked before
    /// winer's turn and again in it, so a request made against an older view does nothing. The
    /// runes and spells come from the view, never from the request. The views are drawn again
    /// afterwards, whatever came of it.
    pub async fn loadout_action(
        &self,
        target: LoadoutTarget,
        action: LoadoutAction,
    ) -> Result<LoadoutDone, CoreError> {
        let client = self.client()?;
        let (view, session) = self.loadout_target(&client, &target)?;
        // Back to recommended looks the recommendation up before winer's turn: it can take
        // seconds, and the champion is checked again once it is back.
        let recommended = match action {
            LoadoutAction::RestoreRecommended => {
                let key = RecommendationKey {
                    game_id: view.game_id,
                    champion: view.champion_id,
                    mode: view.mode,
                    lane: view.lane,
                    builds: self.settings().builds,
                };
                Some(self.recommendation_for(&client, key, &session).await?)
            }
            _ => None,
        };
        let build = match action {
            LoadoutAction::WriteItemSet => Some(
                self.build_with(
                    &self.settings().builds,
                    view.champion_id,
                    view.mode,
                    view.lane,
                )
                .await?,
            ),
            _ => None,
        };
        // A save keeps the items with the runes and spells: winer's set written in this champ
        // select, else those of the setup the panel shows (the lane's own, else the one every
        // lane falls back to), else the build panel's numbers, which can take seconds too
        // (`items_to_save`).
        let items = match action {
            LoadoutAction::SaveMine => {
                let saved = self
                    .mine(&loadout::preset_keys(
                        view.champion_id,
                        view.mode,
                        view.lane,
                    ))
                    .and_then(|setup| setup.items);
                self.items_to_save(
                    &client,
                    view.game_id,
                    view.champion_id,
                    view.mode,
                    view.lane,
                    saved,
                )
                .await
            }
            _ => None,
        };
        // Back to recommended writes winer's recommended item set too: its numbers, looked up now.
        let recommended_set = match action {
            LoadoutAction::RestoreRecommended => Some(
                self.recommended_build(view.champion_id, view.mode, view.lane)
                    .await,
            ),
            _ => None,
        };
        let looked = Looked {
            recommended,
            recommended_set,
            build,
            items,
        };
        let _turn = self.inner.loadout.acting.lock().await;
        let done = self.act_on(&client, &target, &view, action, looked).await;
        self.refresh_page(&client, target.game_id).await;
        self.render_current(&client);
        done
    }

    /// [`Self::loadout_action`] in winer's turn.
    async fn act_on(
        &self,
        client: &Client,
        target: &LoadoutTarget,
        asked_on: &LoadoutView,
        action: LoadoutAction,
        looked: Looked,
    ) -> Result<LoadoutDone, CoreError> {
        let stale = || CoreError::Stale("that option is not in the view any more".into());
        let (game_id, champion) = (target.game_id, target.champion_id);
        let Looked {
            recommended,
            recommended_set,
            build,
            items,
        } = looked;
        if let LoadoutAction::WriteItemSet = action {
            let build = build.ok_or_else(stale)?;
            self.still_on(client, target, asked_on.mode, asked_on.lane)?;
            self.put_item_set(client, &build, asked_on.lane).await?;
            info!(champion, mode = ?asked_on.mode, "item set written from the runes panel");
            return Ok(LoadoutDone {
                item_set: true,
                ..LoadoutDone::default()
            });
        }
        if let LoadoutAction::RestoreRecommended = action {
            let recommendation = recommended.ok_or_else(stale)?;
            let (mode, lane) = (asked_on.mode, asked_on.lane);
            let session = self.still_on(client, target, mode, lane)?;
            // What the press was made on must still hold: the setup it showed, and the runes and
            // spells the player had then. A save or an apply made meanwhile is theirs to keep.
            let shown = self
                .inner
                .loadout
                .presets
                .find(&loadout::preset_keys(champion, mode, lane));
            let page = current_page(&client.lcu).await;
            if shown.as_ref().map(|(_, setup)| setup) != asked_on.mine.as_ref()
                || page.as_ref().and_then(PerkPage::runes) != asked_on.current.runes
                || !loadout::same_spells(spells_of(&session), asked_on.current.spells)
            {
                return Err(stale());
            }
            // Only the setup the view showed: a lane's own goes, and the one saved with no lane,
            // which every lane falls back to, stays for the next press.
            if let Some((key, _)) = shown {
                let service = self.clone();
                tokio::task::spawn_blocking(move || service.inner.loadout.presets.remove(&[key]))
                    .await
                    .map_err(|error| CoreError::Io(std::io::Error::other(error)))??;
            }
            let plan = loadout::plan(None, Some(&recommendation)).for_mode(mode);
            let mut done = if plan.is_empty() {
                LoadoutDone::default()
            } else {
                self.carry_out_asked(client, game_id, champion, &plan)
                    .await?
            };
            // winer's recommended item set for the champion in hand, as at lock-in with the
            // item-set switch on; a full list fails only that part, as for my setup's items.
            match recommended_set.ok_or_else(stale)? {
                Ok(build) => {
                    let wrote = self.put_item_set(client, &build, lane).await;
                    took_items(&mut done, wrote)?;
                }
                Err(left) => done.items_left = Some(left),
            }
            return Ok(done);
        }
        if let LoadoutAction::SaveMine = action {
            // The items were looked up before the turn, so the view may have moved on; what is
            // kept is read now.
            let (mode, lane) = (asked_on.mode, asked_on.lane);
            let session = self.still_on(client, target, mode, lane)?;
            // No rune page is kept where the game takes none.
            let page = if loadout::takes_runes(mode) {
                current_page(&client.lcu).await
            } else {
                None
            };
            let mut setup = loadout::current_setup(page.as_ref(), spells_of(&session), now_ms())
                .ok_or_else(|| {
                    CoreError::Invalid("no full rune page nor two spells to keep".into())
                })?;
            let key = loadout::preset_key(champion, mode, lane);
            // Where neither the client's set nor the numbers answered, the items of the setup the
            // panel shows stay; a mode without a shop's map for an item set keeps none.
            setup.items = items
                .or_else(|| {
                    self.mine(&loadout::preset_keys(champion, mode, lane))
                        .and_then(|saved| saved.items)
                })
                .filter(|_| loadout::has_item_sets(mode));
            let with_items = setup.items.is_some();
            let service = self.clone();
            tokio::task::spawn_blocking(move || service.inner.loadout.presets.put(key, setup))
                .await
                .map_err(|error| CoreError::Io(std::io::Error::other(error)))??;
            info!(champion, ?mode, with_items, "the player's setup kept");
            return Ok(LoadoutDone::default());
        }
        let (view, _) = self.loadout_target(client, target)?;
        match action {
            LoadoutAction::ApplyRunes { index } => {
                let recommendation = view.recommendation.ready().ok_or_else(stale)?;
                let option = recommendation
                    .runes
                    .get(usize::from(index))
                    .ok_or_else(stale)?;
                let origin = recommendation.runes_from.ok_or_else(stale)?.origin();
                let plan = Plan {
                    runes: Some((option.page.clone(), origin)),
                    spells: None,
                };
                self.carry_out_asked(client, game_id, champion, &plan).await
            }
            LoadoutAction::ApplySpells { index } => {
                let recommendation = view.recommendation.ready().ok_or_else(stale)?;
                let option = recommendation
                    .spells
                    .get(usize::from(index))
                    .ok_or_else(stale)?;
                let origin = recommendation.spells_from.ok_or_else(stale)?.origin();
                let plan = Plan {
                    runes: None,
                    spells: Some((option.spells, origin)),
                };
                self.carry_out_asked(client, game_id, champion, &plan).await
            }
            LoadoutAction::ApplyMine => {
                let mine = view.mine.as_ref().ok_or_else(stale)?;
                let plan = loadout::plan(Some(mine), None).for_mode(view.mode);
                let mut done = self
                    .carry_out_asked(client, game_id, champion, &plan)
                    .await?;
                // The items kept with it go up as winer's item set, as at lock-in, where the mode
                // has a shop's map for one. A full list of item sets fails only that part: the
                // runes and spells are up.
                if let Some(items) = mine
                    .items
                    .as_ref()
                    .filter(|items| !items.is_empty() && loadout::has_item_sets(view.mode))
                {
                    let wrote = self
                        .put_items(client, champion, view.mode, view.lane, items)
                        .await;
                    took_items(&mut done, wrote)?;
                }
                Ok(done)
            }
            LoadoutAction::RestoreRecommended
            | LoadoutAction::WriteItemSet
            | LoadoutAction::SaveMine => {
                unreachable!("handled above")
            }
        }
    }

    /// [`Self::carry_out`] for a request, whose failure is the answer.
    async fn carry_out_asked(
        &self,
        client: &Client,
        game_id: i64,
        champion: i64,
        plan: &Plan,
    ) -> Result<LoadoutDone, CoreError> {
        let (applied, _, errors) = self
            .carry_out(client, game_id, champion, plan, None, None)
            .await;
        self.note_asked(
            game_id,
            champion,
            plan.runes
                .as_ref()
                .filter(|_| applied.runes.is_some())
                .map(|(runes, _)| runes),
            plan.spells
                .filter(|_| applied.spells.is_some())
                .map(|(spells, _)| spells),
        );
        if let Some(error) = errors.into_iter().next() {
            return Err(CoreError::Invalid(error));
        }
        Ok(LoadoutDone {
            runes: if applied.no_page {
                Some(PageOutcome::NoPage)
            } else {
                applied.runes.map(|_| PageOutcome::Written)
            },
            spells: applied.spells.is_some(),
            ..LoadoutDone::default()
        })
    }

    /// Writes `runes` to winer's own page (`loadout::page_target`) and makes it the current one;
    /// for a set-up that `decided` with that page current, only while it still is (else
    /// `CoreError::Stale`, nothing written).
    async fn write_page(
        &self,
        client: &Client,
        champion: i64,
        runes: &RunePage,
        decided: Option<i64>,
    ) -> Result<PageOutcome, CoreError> {
        let lcu = &client.lcu;
        let (pages, inventory) = tokio::join!(
            lcu.get::<Vec<Value>>(PAGES),
            lcu.get::<PerkInventory>(INVENTORY)
        );
        let (pages, inventory) = (pages?, inventory?);
        let read: Vec<PerkPage> = pages
            .iter()
            .map(|page| serde_json::from_value(page.clone()).unwrap_or_default())
            .collect();
        if page_moved(&read, decided) {
            return Err(moved());
        }
        let name = loadout::page_name(&self.champion_name(client, champion));
        let id = match loadout::page_target(&read, &inventory) {
            PageTarget::Own(id) | PageTarget::Temporary(id) => {
                let page = pages
                    .iter()
                    .find(|page| page.get("id").and_then(Value::as_i64) == Some(id))
                    .ok_or_else(|| CoreError::Invalid(format!("rune page {id} is gone")))?;
                self.note_written(client, |written| written.page = Some((id, runes.clone())));
                lcu.put(
                    &format!("{PAGES}/{id}"),
                    &loadout::page_body(page, &name, runes),
                )
                .await?;
                id
            }
            PageTarget::New => {
                // Not named until the client answers: any page with these runes is winer's.
                self.note_written(client, |written| written.page = Some((0, runes.clone())));
                let created: Option<PerkPage> = lcu
                    .call(Method::POST, PAGES, &loadout::new_page_body(&name, runes))
                    .await?;
                let id = match created.map(|page| page.id).filter(|&id| id > 0) {
                    Some(id) => id,
                    // An answer without the page: it is found again by its name.
                    None => lcu
                        .get::<Vec<PerkPage>>(PAGES)
                        .await?
                        .into_iter()
                        .find(|page| page.name == name)
                        .map(|page| page.id)
                        .ok_or_else(|| {
                            CoreError::Invalid("the new rune page did not appear".into())
                        })?,
                };
                self.note_written(client, |written| written.page = Some((id, runes.clone())));
                id
            }
            PageTarget::Full => return Ok(PageOutcome::NoPage),
        };
        // `current: true` in the write normally makes it current; where it did not, say so.
        let current: Option<PerkPage> = lcu.get_optional(CURRENT_PAGE).await?;
        if current.is_none_or(|page| page.id != id) {
            lcu.put(CURRENT_PAGE, &id).await?;
        }
        Ok(PageOutcome::Written)
    }

    /// Puts the player's own `runes` for `champion` back: page `id`, where they made them, made
    /// current again while it still holds them; else those runes written on winer's page
    /// (`write_page`). Only while the page a set-up `decided` with is still current, as there.
    async fn restore_page(
        &self,
        client: &Client,
        champion: i64,
        id: i64,
        runes: &RunePage,
        decided: Option<i64>,
    ) -> Result<PageOutcome, CoreError> {
        let pages: Vec<PerkPage> = client.lcu.get(PAGES).await?;
        if page_moved(&pages, decided) {
            return Err(moved());
        }
        if pages
            .iter()
            .any(|page| page.id == id && page.choices() == *runes)
        {
            // winer's change, though the page is theirs: it is not taken for a new one of theirs.
            self.note_written(client, |written| written.page = Some((id, runes.clone())));
            client.lcu.put(CURRENT_PAGE, &id).await?;
            return Ok(PageOutcome::Written);
        }
        self.write_page(client, champion, runes, decided).await
    }

    /// Puts `wanted` on the player's spell keys in the champ select under way; for a set-up that
    /// `decided` on the spells held then, only while they still are (else `CoreError::Stale`,
    /// nothing written).
    async fn set_spells(
        &self,
        client: &Client,
        wanted: [i64; 2],
        decided: Option<[i64; 2]>,
    ) -> Result<(), CoreError> {
        if wanted[0] <= 0 || wanted[1] <= 0 || wanted[0] == wanted[1] {
            return Err(CoreError::Invalid(format!(
                "not two summoner spells: {wanted:?}"
            )));
        }
        let current = lock(&client.live)
            .champ_select
            .as_ref()
            .and_then(|session| session.local_player())
            .map(|me| [me.spell1_id, me.spell2_id])
            .ok_or_else(|| CoreError::Invalid("not in champ select".into()))?;
        if decided.is_some_and(|decided| spells_moved(decided, current)) {
            return Err(moved());
        }
        let spells = loadout::arrange_spells(current, wanted);
        // Kept first: the session that shows them can come before the client's answer.
        self.note_written(client, |written| written.spells = Some(spells));
        if spells != current {
            client
                .lcu
                .patch(
                    MY_SELECTION,
                    &json!({ "spell1Id": spells[0], "spell2Id": spells[1] }),
                )
                .await?;
        }
        Ok(())
    }

    /// Writes winer's item set for the champion now that it is the player's, once: the items of the
    /// user's own setup for it where it has some and the rule acts in the mode, else the
    /// recommended build where the item-set switch acts in it. A setup saved or deleted meanwhile
    /// counts as it is in winer's turn. `mark` numbers the watch's mark it went off under
    /// (`Watch::item_set_due`), as for a set-up.
    fn write_item_set_by_rule(
        &self,
        client: &Client,
        champion: i64,
        mode: Mode,
        lane: Option<Position>,
        game_id: i64,
        mark: Option<u64>,
    ) {
        // No shop shows an item set in a kind of game whose map the queue does not say.
        if !loadout::has_item_sets(mode) {
            return;
        }
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            let recommends = || {
                let settings = service.settings();
                settings.builds.enabled && settings.automation.writes_item_sets(Some(mode))
            };
            // The numbers first, outside the turn: the rune page does not wait for the internet.
            let build = if service.saved_items(champion, mode, lane).is_none() && recommends() {
                Some(service.build(champion, mode, lane).await)
            } else {
                None
            };
            let _turn = service.inner.loadout.acting.lock().await;
            // A connection that ended keeps its last session, while the champ select goes on under
            // the next one, which is handed the item set.
            if !service.is_current(&client) {
                service.hand_over(&client, game_id, champion, mark, true);
                return;
            }
            if holding(&client, game_id, champion).is_none() {
                return;
            }
            let (origin, result) = match (service.saved_items(champion, mode, lane), build) {
                (Some(items), _) => (
                    LoadoutOrigin::Mine,
                    service
                        .put_items(&client, champion, mode, lane, &items)
                        .await,
                ),
                (None, Some(build)) if recommends() => (
                    LoadoutOrigin::Recommended,
                    match build {
                        Ok(build) => service.put_item_set(&client, &build, lane).await,
                        Err(error) => Err(error),
                    },
                ),
                // Nothing is to go up any more: the setup went meanwhile, or the switch did.
                _ => return,
            };
            match result {
                Ok(()) => service.notice(NoticeKind::ItemSetWritten {
                    champion_id: champion,
                    origin,
                }),
                Err(CoreError::Full(_)) => service.notice(NoticeKind::ItemSetsFull),
                Err(error) => service.notice(NoticeKind::Failed {
                    action: "itemSet".into(),
                    message: error.to_string(),
                }),
            }
        });
    }

    /// Reads the client's item sets, puts winer's for `build` in, and writes them all back; `lane`
    /// is the champ select's, on the Rift.
    async fn put_item_set(
        &self,
        client: &Client,
        build: &Build,
        lane: Option<Position>,
    ) -> Result<(), CoreError> {
        let language = self.settings().general.language;
        let items = loadout::item_build(build, language);
        self.put_items(client, build.champion_id, build.mode, lane, &items)
            .await
    }

    /// Reads the client's item sets, puts winer's holding `items` for `champion` in a game of
    /// `mode` in (`ItemSets::with`), and writes them all back. Kept for the champ select under way
    /// with its `lane` (on the Rift), so a save there reads the set back (`items_to_save`).
    async fn put_items(
        &self,
        client: &Client,
        champion: i64,
        mode: Mode,
        lane: Option<Position>,
        items: &ItemBuild,
    ) -> Result<(), CoreError> {
        let set =
            loadout::item_set_of(champion, mode, &self.champion_name(client, champion), items);
        let (path, sets) = item_sets(&client.lcu).await?;
        let sets = sets.with(champion, mode, set, now_ms().max(0) as u64);
        client
            .lcu
            .put(&path, &sets)
            .await
            .map_err(item_sets_refused)?;
        self.note_item_set(client, champion, mode, lane);
        Ok(())
    }

    /// The items to keep with a setup the user saves for `champion` in a game of `mode` and
    /// `lane` (on the Rift), in champ select `game_id`, the setup shown there holding `saved` now
    /// (the lane's own, else the one every lane falls back to). Where
    /// winer wrote its item set for the same champion, mode and lane in this champ select, that set
    /// as the client holds it now, edits in the client's editor included (`ItemSets::ours_for`).
    /// Else the items saved stay, the player's to keep; only a setup with none yet takes what
    /// winer would write now from the build panel's numbers for that mode and lane
    /// (`loadout::item_build`). A set the client keeps from another mode or lane, or from an
    /// earlier champ select (before winer restarted, too), is not taken: its uid does not name the
    /// lane. `None` where there is none of these, and in a mode whose shop has no map for an item
    /// set (`loadout::has_item_sets`).
    async fn items_to_save(
        &self,
        client: &Client,
        game_id: i64,
        champion: i64,
        mode: Mode,
        lane: Option<Position>,
        saved: Option<ItemBuild>,
    ) -> Option<ItemBuild> {
        if !loadout::has_item_sets(mode) {
            return None;
        }
        if self.wrote_item_set(game_id, champion, mode, lane) {
            match item_sets(&client.lcu).await {
                Ok((_, sets)) => {
                    if let Some(items) = sets.ours_for(champion, mode) {
                        return Some(items);
                    }
                }
                Err(error) => debug!(%error, "the item sets did not read for a setup"),
            }
        }
        if let Some(saved) = saved.filter(|items| !items.is_empty()) {
            return Some(saved);
        }
        let settings = self.settings();
        match self
            .build_with(&settings.builds, champion, mode, lane)
            .await
        {
            Ok(build) => Some(loadout::item_build(&build, settings.general.language))
                .filter(|items| !items.is_empty()),
            Err(error) => {
                debug!(%error, champion, ?mode, "no items to keep with the setup");
                None
            }
        }
    }

    fn champion_name(&self, client: &Client, champion: i64) -> String {
        lock(&client.data)
            .as_ref()
            .and_then(|data| data.champions.iter().find(|entry| entry.id == champion))
            .map_or_else(|| champion.to_string(), |entry| entry.short_name.clone())
    }

    /// What the client's catalog knows, which every build is checked against.
    async fn known(&self, client: &Client) -> Result<Arc<Known>, CoreError> {
        let data = lock(&client.data)
            .clone()
            .filter(|data| !data.items.is_empty())
            .ok_or_else(|| CoreError::Invalid("the client's game data has not arrived".into()))?;
        if let Some((of, known)) = lock(&self.inner.loadout.known).as_ref()
            && Arc::ptr_eq(of, &data)
        {
            return Ok(known.clone());
        }
        // The catalog keeps the styles' names and icons only; which rune belongs to which style is
        // read here.
        let styles: PerkStyles = client
            .lcu
            .get("/lol-game-data/assets/v1/perkstyles.json")
            .await?;
        let known = Arc::new(Known {
            items: data.items.iter().map(|item| item.id).collect(),
            augments: data
                .augments
                .iter()
                .filter_map(|augment| Some((augment.id, augment.rarity?)))
                .collect(),
            styles: StyleBook::new(&styles),
        });
        *lock(&self.inner.loadout.known) = Some((data, known.clone()));
        Ok(known)
    }

    /// Tencent's patches, newest first, read again every few hours.
    async fn tencent_patches(&self) -> Result<Arc<Vec<String>>, CoreError> {
        let mut cache = self.inner.loadout.patches.lock().await;
        if let Some((at, patches)) = cache.as_ref()
            && at.elapsed() < BUILD_TTL
        {
            return Ok(patches.clone());
        }
        let patches = Arc::new(
            builds::fetch_tencent_patches()
                .await
                .map_err(CoreError::Remote)?,
        );
        *cache = Some((Instant::now(), patches.clone()));
        Ok(patches)
    }

    /// One source's numbers, from the cache while they are fresh. A failure is not cached, so a
    /// retry asks again.
    async fn source_build(
        &self,
        source: BuildSource,
        query: Query,
        known: &Known,
    ) -> Result<Arc<Build>, CoreError> {
        let patches = match source {
            BuildSource::Tencent => Some(self.tencent_patches().await?),
            _ => None,
        };
        let patch = patches
            .as_ref()
            .and_then(|patches| patches.first().cloned())
            .unwrap_or_default();
        let slot = {
            let mut cache = lock(&self.inner.loadout.builds);
            let key = (source, query.champion_id, query.mode, query.lane, patch);
            if !cache.contains_key(&key) {
                make_room(&mut cache, Instant::now());
            }
            cache.entry(key).or_default().clone()
        };
        let mut entry = slot.lock().await;
        if let Some((at, build)) = entry.as_ref()
            && at.elapsed() < BUILD_TTL
        {
            return Ok(build.clone());
        }
        let champion = query.champion_id;
        let build = match source {
            BuildSource::Tencent => {
                let patches = patches.as_deref().map_or(&[][..], Vec::as_slice);
                builds::fetch_tencent(query, patches, known).await
            }
            BuildSource::TencentHextech => builds::fetch_tencent_hextech(champion, known).await,
            BuildSource::OpGg => builds::fetch_opgg(query, known).await,
            BuildSource::AramGg => builds::fetch_aramgg(champion, known).await,
        }
        .map_err(CoreError::Remote)?;
        if build.is_empty() {
            return Err(CoreError::Remote(format!(
                "{source:?} has no numbers for champion {champion}"
            )));
        }
        let build = Arc::new(build);
        *entry = Some((Instant::now(), build.clone()));
        Ok(build)
    }

    /// What players take on `champion_id` in a game of `mode` (and `lane`, on the Rift; `None`
    /// takes the lane it is played in most), from the first source that answers
    /// (`builds::sources`).
    pub async fn build(
        &self,
        champion_id: i64,
        mode: Mode,
        lane: Option<Position>,
    ) -> Result<Build, CoreError> {
        let settings = self.settings().builds;
        let build = self.build_with(&settings, champion_id, mode, lane).await?;
        Ok((*build).clone())
    }

    /// [`Self::build`] by the sources `settings` name, as passed rather than as saved now: a
    /// lookup started under one source answers for that source.
    pub(crate) async fn build_with(
        &self,
        settings: &BuildSettings,
        champion_id: i64,
        mode: Mode,
        lane: Option<Position>,
    ) -> Result<Arc<Build>, CoreError> {
        if !settings.enabled {
            return Err(CoreError::Invalid("the build panel is switched off".into()));
        }
        if champion_id <= 0 {
            return Err(CoreError::Invalid(format!("no champion {champion_id}")));
        }
        let sources = builds::sources(mode, settings);
        if sources.is_empty() {
            return Err(CoreError::Invalid(format!("no numbers for {mode:?} games")));
        }
        let client = self.client()?;
        let known = self.known(&client).await?;
        let query = Query {
            champion_id,
            mode,
            lane: lane.filter(|_| matches!(mode, Mode::Ranked | Mode::Normal)),
        };
        let mut failure = None;
        for &source in sources {
            match self.source_build(source, query, &known).await {
                Ok(build) => return Ok(build),
                Err(error) => {
                    debug!(%error, ?source, "no build from this source");
                    failure = Some(error);
                }
            }
        }
        Err(failure.unwrap_or_else(|| CoreError::Remote("no source answered".into())))
    }

    /// Writes `runes` to winer's rune page, named after `champion_id`, and makes it current.
    pub async fn apply_runes(
        &self,
        champion_id: i64,
        runes: RunePage,
    ) -> Result<PageOutcome, CoreError> {
        if !runes.is_complete() {
            return Err(CoreError::Invalid("not a full rune page".into()));
        }
        let client = self.client()?;
        let _turn = self.inner.loadout.acting.lock().await;
        let outcome = self.write_page(&client, champion_id, &runes, None).await?;
        // The player's own choice for the champion in hand: the rule leaves it at lock-in.
        if outcome == PageOutcome::Written
            && let Some((game_id, champion)) = in_hand(&client)
            && champion == champion_id
        {
            self.note_asked(game_id, champion, Some(&runes), None);
        }
        Ok(outcome)
    }

    /// Takes `spells` in the champ select under way, on the keys the player already uses for them.
    pub async fn apply_spells(&self, spells: [i64; 2]) -> Result<(), CoreError> {
        let client = self.client()?;
        let _turn = self.inner.loadout.acting.lock().await;
        self.set_spells(&client, spells, None).await?;
        if let Some((game_id, champion)) = in_hand(&client) {
            self.note_asked(game_id, champion, None, Some(spells));
        }
        Ok(())
    }

    /// Writes winer's item set for `champion_id` in a game of `mode` from the build panel's numbers.
    pub async fn write_item_set(
        &self,
        champion_id: i64,
        mode: Mode,
        lane: Option<Position>,
    ) -> Result<(), CoreError> {
        let build = self.build(champion_id, mode, lane).await?;
        let client = self.client()?;
        let _turn = self.inner.loadout.acting.lock().await;
        self.put_item_set(&client, &build, lane).await
    }

    /// Takes every one of winer's item sets out of the client's list; returns how many went.
    pub async fn clear_item_sets(&self) -> Result<u32, CoreError> {
        let client = self.client()?;
        let _turn = self.inner.loadout.acting.lock().await;
        let (path, sets) = item_sets(&client.lcu).await?;
        let (sets, removed) = sets.without_ours(now_ms().max(0) as u64);
        if removed > 0 {
            client.lcu.put(&path, &sets).await?;
        }
        Ok(removed)
    }

    /// The user's own setups and the old file's, for the automation page. Reads the old file:
    /// call it off the async runtime.
    pub fn loadout_summary(&self) -> LoadoutSummary {
        LoadoutSummary {
            presets: u32::try_from(self.inner.loadout.presets.len()).unwrap_or(u32::MAX),
            legacy: loadout::legacy_count(&self.inner.loadout.legacy),
        }
    }

    /// Forgets every setup of the user's own. Blocking: the file is written before it returns.
    pub fn clear_loadout_presets(&self) -> Result<LoadoutSummary, CoreError> {
        self.inner.loadout.presets.clear()?;
        // A view still showing one would let a request apply what is gone.
        if let Ok(client) = self.client() {
            self.render(&client);
        }
        Ok(self.loadout_summary())
    }

    /// Deletes `loadouts.json`, the setups winer up to 0.0.24 remembered by itself. Blocking.
    pub fn clear_loadouts(&self) -> Result<LoadoutSummary, CoreError> {
        loadout::remove_legacy(&self.inner.loadout.legacy)?;
        Ok(self.loadout_summary())
    }

    /// Where the user's own setups are kept, for the storage report.
    pub fn loadout_presets_path(&self) -> PathBuf {
        self.inner.loadout.presets.path().to_path_buf()
    }

    // The 我的方案 dialog: the user's setups one by one.

    /// Every setup of the user's own, with what each is for.
    pub fn loadout_presets(&self) -> Vec<SavedSetup> {
        self.inner.loadout.presets.all()
    }

    /// The views drawn again after a setup changed: one still showing it would let a request act on
    /// what is gone.
    fn presets_changed(&self) {
        if let Ok(client) = self.client() {
            self.render(&client);
        }
    }

    /// Keeps the spells each kind of game offers by a catalog just read, past its connection; a
    /// catalog that lists none (a client still starting up) leaves the last ones.
    pub(super) fn keep_offered_spells(&self, data: &GameData) {
        if data
            .mode_spells
            .iter()
            .any(|entry| !entry.spells.is_empty())
        {
            *lock(&self.inner.loadout.offered) = data.mode_spells.clone();
        }
    }

    /// The spells a kind of game offers: by the connected client's catalog, else by the last one
    /// read in this run, the client gone since; `None` where winer has read none yet.
    fn offered_spells(&self, mode: Mode) -> Option<Vec<i64>> {
        let of = |lists: &[ModeSpells]| {
            lists
                .iter()
                .find(|entry| entry.mode == mode)
                .map(|entry| entry.spells.clone())
                .filter(|spells| !spells.is_empty())
        };
        let connected = self
            .client()
            .ok()
            .and_then(|client| lock(&client.data).clone());
        connected
            .and_then(|data| of(&data.mode_spells))
            .or_else(|| of(&lock(&self.inner.loadout.offered)))
    }

    /// Deletes the setup `key` names. Blocking: the file is written before it returns.
    pub fn delete_loadout_preset(&self, key: PresetKey) -> Result<Vec<SavedSetup>, CoreError> {
        let key = PresetKey::new(key.champion_id, key.mode, key.lane);
        if !self.inner.loadout.presets.remove(&[key.key()])? {
            return Err(gone());
        }
        info!(champion = key.champion_id, mode = ?key.mode, "a setup of the player's deleted");
        self.presets_changed();
        Ok(self.loadout_presets())
    }

    /// Copies the setup `from` names to `to`, in place of any there, as a setup for `to`'s kind of
    /// game: without runes where it takes none, and without spells it does not offer
    /// (`loadout::for_mode`), which a catalog read in this run must say (`offered_spells`; else
    /// `CoreError::NotConnected`, for a setup with spells copied to another kind of game; to
    /// another lane of its own kind, its spells go as they are). Blocking.
    pub fn copy_loadout_preset(
        &self,
        from: PresetKey,
        to: PresetKey,
    ) -> Result<Vec<SavedSetup>, CoreError> {
        let from = PresetKey::new(from.champion_id, from.mode, from.lane);
        let to = PresetKey::new(from.champion_id, to.mode, to.lane);
        if !to.is_valid() || to == from {
            return Err(CoreError::Invalid(format!(
                "a setup cannot be copied to {:?} {:?}",
                to.mode, to.lane
            )));
        }
        let (_, setup) = self
            .inner
            .loadout
            .presets
            .find(&[from.key()])
            .ok_or_else(gone)?;
        let allowed = self.offered_spells(to.mode);
        // Spells go to another kind of game only where winer knows what it offers, from a client
        // connected in this run.
        if setup.spells.is_some() && to.mode != from.mode && allowed.is_none() {
            return Err(CoreError::NotConnected);
        }
        let setup = loadout::for_mode(setup, to.mode, allowed.as_deref()).ok_or_else(|| {
            CoreError::Invalid("nothing of the setup is for that kind of game".into())
        })?;
        self.inner.loadout.presets.put(
            to.key(),
            Setup {
                saved_at: now_ms(),
                ..setup
            },
        )?;
        info!(champion = from.champion_id, from = ?from.mode, to = ?to.mode, "a setup of the player's copied");
        self.presets_changed();
        Ok(self.loadout_presets())
    }

    /// Puts `spells` in the setup `key` names: two different spells its kind of game offers, by a
    /// catalog read in this run (`offered_spells`; else `CoreError::NotConnected`). Blocking.
    pub fn set_loadout_preset_spells(
        &self,
        key: PresetKey,
        spells: [i64; 2],
    ) -> Result<Vec<SavedSetup>, CoreError> {
        let key = PresetKey::new(key.champion_id, key.mode, key.lane);
        let wrong = || {
            CoreError::Invalid(format!(
                "not two summoner spells of {:?} games: {spells:?}",
                key.mode
            ))
        };
        if spells[0] <= 0 || spells[1] <= 0 || spells[0] == spells[1] {
            return Err(wrong());
        }
        if self.inner.loadout.presets.find(&[key.key()]).is_none() {
            return Err(gone());
        }
        let offered = self
            .offered_spells(key.mode)
            .ok_or(CoreError::NotConnected)?;
        if !spells.iter().all(|spell| offered.contains(spell)) {
            return Err(wrong());
        }
        let now = now_ms();
        let found = self.inner.loadout.presets.update(&key.key(), |setup| {
            setup.spells = Some(spells);
            setup.saved_at = now;
        })?;
        if !found && self.inner.loadout.presets.find(&[key.key()]).is_none() {
            return Err(gone());
        }
        self.presets_changed();
        Ok(self.loadout_presets())
    }

    /// Takes what the client has now into the setup `key` names: the current rune page where it is
    /// a full one, the two spells, and the items as a save takes them (`items_to_save`: winer's set
    /// written in this champ select, else the items saved stay); a half the client has none of
    /// stays as saved, and the answer says which went in. Only in champ select with the setup's
    /// champion in hand, in a game of its kind.
    pub async fn update_loadout_preset(&self, key: PresetKey) -> Result<SetupUpdate, CoreError> {
        let key = PresetKey::new(key.champion_id, key.mode, key.lane);
        let client = self.client()?;
        let on = |client: &Client| {
            if lock(&self.inner.state).phase != Phase::ChampSelect {
                return Err(CoreError::Busy("not in champ select".into()));
            }
            lock(&client.live)
                .champ_select
                .clone()
                .filter(|session| {
                    loadout::champion_in_hand(session) == Some(key.champion_id)
                        && queue_mode(client, session.queue_id) == Some(key.mode)
                })
                .ok_or_else(|| {
                    CoreError::Stale("champ select has another champion or kind of game".into())
                })
        };
        let session = on(&client)?;
        let Some((_, setup)) = self.inner.loadout.presets.find(&[key.key()]) else {
            return Err(gone());
        };
        let lane = key.lane.or_else(|| lane_of(&session, key.mode));
        let items = self
            .items_to_save(
                &client,
                session.game_id,
                key.champion_id,
                key.mode,
                lane,
                setup.items,
            )
            .await;
        let _turn = self.inner.loadout.acting.lock().await;
        let session = on(&client)?;
        let page = if loadout::takes_runes(key.mode) {
            current_page(&client.lcu).await
        } else {
            None
        };
        let at = now_ms();
        let now = loadout::current_setup(page.as_ref(), spells_of(&session), at);
        if now.is_none() && items.is_none() {
            return Err(CoreError::Invalid(
                "no full rune page, two spells nor items to take".into(),
            ));
        }
        let (runes, spells) = now.as_ref().map_or((false, false), |now| {
            (now.runes.is_some(), now.spells.is_some())
        });
        let service = self.clone();
        let saved = key.key();
        let found = tokio::task::spawn_blocking(move || {
            service.inner.loadout.presets.update(&saved, |setup| {
                if let Some(now) = now {
                    setup.runes = now.runes.or(setup.runes.take());
                    setup.spells = now.spells.or(setup.spells);
                }
                if items.is_some() {
                    setup.items = items;
                }
                if !loadout::has_item_sets(key.mode) {
                    setup.items = None;
                }
                setup.saved_at = at;
            })
        })
        .await
        .map_err(|error| CoreError::Io(std::io::Error::other(error)))??;
        if !found && self.inner.loadout.presets.find(&[key.key()]).is_none() {
            return Err(gone());
        }
        info!(champion = key.champion_id, mode = ?key.mode, runes, spells, "a setup of the player's taken from the client");
        self.presets_changed();
        Ok(SetupUpdate {
            setups: self.loadout_presets(),
            runes,
            spells,
        })
    }
}

/// What came of the items a request put up beside its runes and spells (`wrote`): written, or kept
/// back by a list of item sets the client holds full, which fails that part alone and is said in
/// the answer (`LoadoutDone::item_sets_full`), as the panel that asked shows it; any other failure
/// is the request's.
fn took_items(done: &mut LoadoutDone, wrote: Result<(), CoreError>) -> Result<(), CoreError> {
    match wrote {
        Ok(()) => done.item_set = true,
        Err(CoreError::Full(error)) => {
            info!(%error, "the setup's items did not go up");
            done.item_sets_full = true;
        }
        Err(error) => return Err(error),
    }
    Ok(())
}

/// A setup named by the window that is not there any more.
fn gone() -> CoreError {
    CoreError::Stale("that setup is not there any more".into())
}

/// The client's recommended pages for the champion, position and map; none for a map it has none
/// for, or a kind of game whose map is not known.
async fn client_pages(
    lcu: &Lcu,
    champion: i64,
    mode: Mode,
    session: &ChampSelectSession,
) -> Result<Vec<RecommendedPage>, CoreError> {
    let Some(map) = loadout::recommendation_map(mode) else {
        return Ok(Vec::new());
    };
    let position = loadout::recommendation_position(session);
    let pages: Option<Vec<RecommendedPage>> = lcu
        .get_optional(&format!(
            "/lol-perks/v1/recommended-pages/champion/{champion}/position/{position}/map/{map}"
        ))
        .await?;
    Ok(pages.unwrap_or_default())
}

/// The local player's item sets as the client keeps them, and where they are written back.
/// The client answers 413 to a list of item sets past the size it takes (64,881 bytes went, about
/// 66 KB did not, 2026-10-31). winer's own older sets have gone by then, so the player's fill it.
fn item_sets_refused(error: lcu::Error) -> CoreError {
    if error.status() == Some(413) {
        CoreError::Full(format!("the client's item sets are full: {error}"))
    } else {
        error.into()
    }
}

async fn item_sets(lcu: &Lcu) -> Result<(String, ItemSets), CoreError> {
    let summoner: Summoner = lcu.get(SUMMONER).await?;
    if summoner.summoner_id <= 0 {
        return Err(CoreError::Invalid("the client named no summoner".into()));
    }
    let path = format!("/lol-item-sets/v1/item-sets/{}/sets", summoner.summoner_id);
    // Read as bytes, so the sets that are not winer's go back exactly as they came.
    let (_, body) = lcu.bytes(&path).await?;
    let sets = serde_json::from_slice(&body)
        .map_err(|error| CoreError::Invalid(format!("unexpected item sets: {error}")))?;
    Ok((path, sets))
}

// ---- Storage: the sweep and the cleanup (`service/caches.rs`) ----

/// Lets the lookups go that are past [`BUILD_TTL`] or never got an answer, keeping those being
/// fetched. Returns how many went.
fn sweep_builds(cache: &mut HashMap<BuildKey, BuildSlot>, now: Instant) -> usize {
    let before = cache.len();
    cache.retain(|_, slot| {
        slot.try_lock().map_or(true, |entry| {
            entry
                .as_ref()
                .is_some_and(|(at, _)| now.saturating_duration_since(*at) < BUILD_TTL)
        })
    });
    before - cache.len()
}

/// Makes room for one more lookup within [`BUILD_ENTRIES`]: the stale ones go, then the oldest.
fn make_room(cache: &mut HashMap<BuildKey, BuildSlot>, now: Instant) {
    if cache.len() < BUILD_ENTRIES {
        return;
    }
    sweep_builds(cache, now);
    while cache.len() >= BUILD_ENTRIES {
        let oldest = cache
            .iter()
            .filter_map(|(key, slot)| {
                let at = slot.try_lock().ok()?.as_ref().map(|(at, _)| *at);
                Some((at, key))
            })
            .min_by_key(|(at, _)| *at)
            .map(|(_, key)| key.clone());
        // Every one is being fetched: they are few, and each ends in an answer.
        let Some(oldest) = oldest else { break };
        cache.remove(&oldest);
    }
}

impl LoadoutState {
    /// Numbers past their time, and Tencent's patch list once it is that old. Returns how many
    /// went.
    pub(super) fn sweep(&self, now: Instant) -> usize {
        let mut went = sweep_builds(&mut lock(&self.builds), now);
        if let Ok(mut patches) = self.patches.try_lock()
            && patches
                .as_ref()
                .is_some_and(|(at, _)| now.saturating_duration_since(*at) >= BUILD_TTL)
        {
            *patches = None;
            went += 1;
        }
        went
    }

    /// Lets go of every number, the patch list and what was read from the catalog, keeping only
    /// what is being fetched. Returns how many entries went.
    pub(super) fn clear(&self) -> usize {
        let mut went = {
            let mut builds = lock(&self.builds);
            let before = builds.len();
            builds.retain(|_, slot| slot.try_lock().is_err());
            before - builds.len()
        };
        if let Ok(mut patches) = self.patches.try_lock()
            && patches.take().is_some()
        {
            went += 1;
        }
        if lock(&self.known).take().is_some() {
            went += 1;
        }
        went
    }

    /// Lookups, the patch list and the catalog's reading kept now.
    pub(super) fn entries(&self) -> usize {
        let patches = self
            .patches
            .try_lock()
            .map_or(0, |patches| usize::from(patches.is_some()));
        lock(&self.builds).len() + patches + usize::from(lock(&self.known).is_some())
    }
}

#[cfg(test)]
mod tests {
    use lcu::Credentials;
    use tokio::runtime::Handle;

    use super::*;
    use crate::{
        test_support::fixture,
        view::{Event, GameData, QueueInfo},
    };

    fn service(dir: &tempfile::TempDir) -> Service {
        Service::new(dir.path().join("settings.json"), Handle::current())
    }

    /// A client that answers nothing: each request fails at once ([`closing_port`]). The captured
    /// locked-in champ select is a custom game with a bench (queue 3120); its catalog names that
    /// queue ARAM.
    fn client(queues: &[i64]) -> Client {
        let credentials = Credentials::new(closing_port(), "t");
        let data = GameData {
            queues: queues
                .iter()
                .map(|&id| QueueInfo {
                    id,
                    name: "自定义".into(),
                    game_mode: "ARAM".into(),
                    ranked: false,
                })
                .collect(),
            ..GameData::default()
        };
        Client {
            lcu: Lcu::new(&credentials).unwrap(),
            credentials,
            platform_id: String::new(),
            data: Arc::new(Mutex::new(Some(Arc::new(data)))),
            live: Arc::default(),
        }
    }

    fn locked() -> ChampSelectSession {
        fixture("lcu-rest/lol-champ-select-v1-session--champ-select-finalization.json")
    }

    /// Whether the champion would still be set up, and its item set still written, by the watch.
    fn still_due(service: &Service, session: &ChampSelectSession) -> (bool, bool) {
        let mut watch = lock(&service.inner.loadout.memory).watch.clone();
        (
            watch.loadout_due(session).is_some(),
            watch.item_set_due(session).is_some(),
        )
    }

    #[tokio::test]
    async fn nothing_is_remembered_when_a_game_starts_and_the_old_file_is_never_opened() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("loadouts.json");
        std::fs::write(&old, b"{ not json").unwrap();
        let (service, client) = (service(&dir), client(&[3120]));
        let mut settings = service.settings();
        settings.automation.loadout.apply_mine = true;
        service.set_settings(settings).unwrap();
        service.loadout_champ_select(&client, &locked());
        service.loadout_phase(Phase::GameStart);
        assert_eq!(
            service.loadout_summary(),
            LoadoutSummary {
                presets: 0,
                legacy: Some(0)
            },
            "an unreadable old file counts none"
        );
        assert!(old.exists(), "not moved aside");
        assert!(!old.with_extension("json.invalid").exists());
        assert!(!dir.path().join("loadout-presets.json").exists());
    }

    #[tokio::test]
    async fn a_champion_is_set_up_only_while_its_rule_acts_in_the_mode() {
        let dir = tempfile::tempdir().unwrap();
        let (service, client) = (service(&dir), client(&[3120]));
        let session = locked();
        assert_eq!(queue_mode(&client, session.queue_id), Some(Mode::Aram));
        // Off: the champion is not used up, so turning the rules on still acts on it.
        let mut off = service.settings();
        off.automation.loadout.apply_mine = false;
        service.set_settings(off).unwrap();
        service.loadout_champ_select(&client, &session);
        assert_eq!(still_due(&service, &session), (true, true));

        let mut settings = service.settings();
        settings.automation.loadout.apply_mine = true;
        settings.automation.item_sets = true;
        settings.automation.scopes.loadout = vec![Mode::Ranked];
        settings.automation.scopes.item_sets = vec![Mode::Ranked];
        service.set_settings(settings.clone()).unwrap();
        service.loadout_champ_select(&client, &session);
        assert_eq!(
            still_due(&service, &session),
            (true, true),
            "ARAM is out of both rules' modes"
        );

        // Where the kind of game is not known yet, nothing acts, whatever the scopes.
        let unknown = Client {
            data: Arc::default(),
            ..client.clone()
        };
        let mut everywhere = settings.clone();
        everywhere.automation.scopes = crate::settings::Scopes::default();
        service.set_settings(everywhere).unwrap();
        service.loadout_champ_select(&unknown, &session);
        assert_eq!(still_due(&service, &session), (true, true));

        settings.automation.scopes.loadout = vec![Mode::Aram];
        settings.automation.scopes.item_sets = vec![Mode::Aram];
        settings.builds.enabled = false;
        service.set_settings(settings).unwrap();
        service.loadout_champ_select(&client, &session);
        assert_eq!(
            still_due(&service, &session),
            (false, true),
            "set up once; the item set needs the build panel's numbers"
        );
        // Out of champ select the watch starts over, whatever the next game's id.
        service.loadout_phase(Phase::None);
        assert_eq!(still_due(&service, &session), (true, true));
    }

    #[tokio::test]
    async fn the_build_panel_says_why_it_has_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        assert!(matches!(
            service.build(202, Mode::Ranked, None).await,
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service.build(202, Mode::Other, None).await,
            Err(CoreError::Invalid(_))
        ));
        let mut settings = service.settings();
        settings.builds.enabled = false;
        service.set_settings(settings).unwrap();
        assert!(matches!(
            service.build(202, Mode::Ranked, None).await,
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service
                .apply_runes(
                    202,
                    RunePage {
                        primary_style: 8000,
                        sub_style: 8000,
                        perks: vec![]
                    }
                )
                .await,
            Err(CoreError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn the_users_setups_live_beside_the_settings_and_the_old_file_goes_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("loadouts.json");
        std::fs::write(
            &old,
            br#"{"202:ranked":{"runes":null,"spells":[4,7]},"22:aram":{"runes":null,"spells":[4,32]}}"#,
        )
        .unwrap();
        let service = service(&dir);
        assert_eq!(
            service.loadout_summary(),
            LoadoutSummary {
                presets: 0,
                legacy: Some(2)
            }
        );
        assert_eq!(service.clear_loadouts().unwrap().legacy, None);
        assert!(!old.exists());
        assert_eq!(service.clear_loadout_presets().unwrap().presets, 0);
        assert_eq!(
            service.loadout_presets_path(),
            dir.path().join("loadout-presets.json")
        );
    }

    /// Champ select 9 on the Rift, the player in cell 0 holding `champion`, with `spells`.
    fn rift(champion: i64, spells: [i64; 2]) -> ChampSelectSession {
        serde_json::from_value(serde_json::json!({
            "gameId": 9,
            "queueId": 420,
            "localPlayerCellId": 0,
            "myTeam": [{
                "cellId": 0,
                "championId": champion,
                "assignedPosition": "bottom",
                "spell1Id": spells[0],
                "spell2Id": spells[1]
            }],
            "actions": [[{"id": 1, "actorCellId": 0, "type": "pick", "completed": true, "championId": champion}]]
        }))
        .unwrap()
    }

    /// A port on this machine that takes each connection and closes it at once, so every request
    /// to it fails at once: a connect to a port nothing listens on keeps Windows waiting about two
    /// seconds, and a set-up makes a few of them.
    fn closing_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                drop(stream);
            }
        });
        port
    }

    /// The local player's item sets on [`FakeLcu`], whose summoner is 7.
    const FAKE_ITEM_SETS: &str = "/lol-item-sets/v1/item-sets/7/sets";

    /// What [`FakeLcu`] holds, and what it was asked.
    #[derive(Default)]
    struct Answers {
        /// Every request as it came: its method, its path and its body.
        asked: Vec<(String, String, String)>,
        /// The local player's item sets, as the client keeps them.
        item_sets: String,
        /// A write of the item sets is refused with this status, 413 for a full list.
        refuse_item_sets: Option<u16>,
        /// Requests that wait while held, by method and path (`FakeLcu::hold`, `FakeLcu::release`).
        held: Vec<(String, String)>,
        /// The rune pages as the client lists them, and the current one's id.
        pages: Vec<Value>,
        current: Option<i64>,
    }

    /// A rune page as the client lists it, `id` named `name`, holding `runes`.
    fn page_json(id: i64, name: &str, runes: &RunePage) -> Value {
        json!({
            "id": id,
            "name": name,
            "isEditable": true,
            "isDeletable": true,
            "isTemporary": false,
            "isValid": true,
            "primaryStyleId": runes.primary_style,
            "subStyleId": runes.sub_style,
            "selectedPerkIds": runes.perks,
        })
    }

    /// A stand-in for the client on this machine, over plain HTTP (`Lcu::plain`): it answers what
    /// the loadout asks of it, the summoner, the item sets (read and written), the spells (taken),
    /// the rune styles (none) and the current rune page (none, or held open), and keeps each
    /// request. Anything else is not there (404).
    struct FakeLcu {
        port: u16,
        answers: Arc<(Mutex<Answers>, std::sync::Condvar)>,
    }

    impl FakeLcu {
        fn start() -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let answers = Arc::new((
                Mutex::new(Answers {
                    item_sets: r#"{"accountId":7,"itemSets":[],"timestamp":0}"#.into(),
                    ..Answers::default()
                }),
                std::sync::Condvar::new(),
            ));
            let shared = answers.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let shared = shared.clone();
                    std::thread::spawn(move || fake_answer(stream, &shared));
                }
            });
            Self { port, answers }
        }

        fn with<T>(&self, read: impl FnOnce(&mut Answers) -> T) -> T {
            read(&mut lock(&self.answers.0))
        }

        /// The requests so far, each its method and path.
        fn asked(&self) -> Vec<(String, String)> {
            self.with(|answers| {
                answers
                    .asked
                    .iter()
                    .map(|(method, path, _)| (method.clone(), path.clone()))
                    .collect()
            })
        }

        fn was_asked(&self, method: &str, path: &str) -> bool {
            self.asked()
                .iter()
                .any(|(asked, at)| asked == method && at == path)
        }

        fn item_sets(&self) -> Value {
            self.with(|answers| serde_json::from_str(&answers.item_sets).unwrap())
        }

        fn set_item_sets(&self, sets: &Value) {
            self.with(|answers| answers.item_sets = sets.to_string());
        }

        /// Holds every read of the current rune page open until [`Self::release`].
        fn hold_page(&self) {
            self.hold("GET", CURRENT_PAGE);
        }

        /// Holds every request to `method` `path` open until [`Self::release`].
        fn hold(&self, method: &str, path: &str) {
            self.with(|answers| answers.held.push((method.to_owned(), path.to_owned())));
        }

        fn release(&self) {
            self.with(|answers| answers.held.clear());
            self.answers.1.notify_all();
        }

        /// The bodies of the requests so far to `method` `path`.
        fn bodies(&self, method: &str, path: &str) -> Vec<Value> {
            self.with(|answers| {
                answers
                    .asked
                    .iter()
                    .filter(|(asked, at, _)| asked == method && at == path)
                    .map(|(_, _, body)| serde_json::from_str(body).unwrap_or(Value::Null))
                    .collect()
            })
        }

        /// Rune page `id` as the client lists it now.
        fn page(&self, id: i64) -> Value {
            self.with(|answers| {
                answers
                    .pages
                    .iter()
                    .find(|page| page["id"] == id)
                    .cloned()
                    .unwrap_or(Value::Null)
            })
        }

        /// The current rune page as a read of it gives it, `None` where there is none.
        fn current_page(&self) -> Option<PerkPage> {
            let id = self.with(|answers| answers.current)?;
            serde_json::from_value(self.page(id)).ok()
        }
    }

    /// `pages` with `current`'s marked so, as the client lists them.
    fn listed(pages: &[Value], current: Option<i64>) -> Value {
        Value::Array(
            pages
                .iter()
                .map(|page| {
                    let mut page = page.clone();
                    page["current"] = json!(current.is_some_and(|id| page["id"] == id));
                    page
                })
                .collect(),
        )
    }

    /// Answers one request on `stream`, then closes it.
    fn fake_answer(stream: std::net::TcpStream, shared: &(Mutex<Answers>, std::sync::Condvar)) {
        use std::io::{BufRead as _, Read as _, Write as _};
        let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let mut words = line.split_whitespace();
        let method = words.next().unwrap_or_default().to_owned();
        let path = words.next().unwrap_or_default().to_owned();
        let mut length = 0;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                break;
            }
            if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let body = String::from_utf8_lossy(&body).into_owned();
        let (held, released) = shared;
        let mut answers = lock(held);
        answers
            .asked
            .push((method.clone(), path.clone(), body.clone()));
        while answers
            .held
            .iter()
            .any(|(asked, at)| *asked == method && *at == path)
        {
            answers = released
                .wait(answers)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        let none = || r#"{"message":"not here"}"#.to_owned();
        let (status, reply) = match (method.as_str(), path.as_str()) {
            ("GET", SUMMONER) => (200, r#"{"summonerId":7,"puuid":"me"}"#.to_owned()),
            ("GET", FAKE_ITEM_SETS) => (200, answers.item_sets.clone()),
            ("PUT", FAKE_ITEM_SETS) => match answers.refuse_item_sets {
                Some(status) => (
                    status,
                    r#"{"message":"Content length is too large"}"#.into(),
                ),
                None => {
                    answers.item_sets = body;
                    (201, String::new())
                }
            },
            ("PATCH", MY_SELECTION) => (204, String::new()),
            ("GET", "/lol-game-data/assets/v1/perkstyles.json") => {
                (200, r#"{"styles":[]}"#.to_owned())
            }
            ("GET", CURRENT_PAGE) => {
                let current = answers.current;
                let listed = listed(&answers.pages, current);
                match listed
                    .as_array()
                    .and_then(|pages| pages.iter().find(|page| page["current"] == true))
                {
                    Some(page) => (200, page.to_string()),
                    None => (404, none()),
                }
            }
            ("PUT", CURRENT_PAGE) => {
                answers.current = body.trim().parse().ok();
                (201, String::new())
            }
            ("GET", PAGES) => (200, listed(&answers.pages, answers.current).to_string()),
            ("GET", INVENTORY) => (
                200,
                r#"{"canAddCustomPage":false,"customPageCount":2,"ownedPageCount":2}"#.into(),
            ),
            ("PUT", at) if at.starts_with("/lol-perks/v1/pages/") => {
                let id: i64 = at
                    .rsplit('/')
                    .next()
                    .and_then(|id| id.parse().ok())
                    .unwrap_or(0);
                let written: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                if let Some(page) = answers.pages.iter_mut().find(|page| page["id"] == id) {
                    for field in ["name", "primaryStyleId", "subStyleId", "selectedPerkIds"] {
                        page[field] = written[field].clone();
                    }
                    if written["current"] == true {
                        answers.current = Some(id);
                    }
                    (201, String::new())
                } else {
                    (404, none())
                }
            }
            _ => (404, none()),
        };
        drop(answers);
        let reason = match status {
            200 => "OK",
            201 => "Created",
            204 => "No Content",
            413 => "Payload Too Large",
            _ => "Not Found",
        };
        let mut stream = stream;
        let _ = write!(
            stream,
            "HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
            reply.len()
        );
    }

    /// Waits, a few seconds at most, until `done` holds.
    async fn until(what: &str, done: impl Fn() -> bool) {
        tokio::time::timeout(Duration::from_secs(10), async {
            while !done() {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("timed out waiting until {what}"));
    }

    /// Waits until every task that took `client` has let it go: the test's own handle is the last.
    async fn tasks_done(client: &Client) {
        until("the tasks on the connection end", || {
            Arc::strong_count(&client.live) == 1
        })
        .await;
    }

    /// OP.GG's numbers for Jhin on the Rift in `lane`, with `core` as their core items, as if just
    /// looked up: a lookup with the Rift's numbers from OP.GG finds them without the internet.
    fn seed_build(service: &Service, lane: Position, core: &[i64]) -> Build {
        let mut build = Build::new(BuildSource::OpGg, 202, Mode::Ranked);
        build.lane = Some(lane);
        build.core = vec![builds::ItemOption {
            items: core.to_vec(),
            rates: builds::Rates::default(),
        }];
        let key = (
            BuildSource::OpGg,
            202,
            Mode::Ranked,
            Some(lane),
            String::new(),
        );
        lock(&service.inner.loadout.builds).insert(
            key,
            Arc::new(tokio::sync::Mutex::new(Some((
                Instant::now(),
                Arc::new(build.clone()),
            )))),
        );
        build
    }

    /// The build panel on, the Rift's numbers from OP.GG, and no pick suggestions to look up.
    fn builds_from_opgg(service: &Service) {
        let mut settings = service.settings();
        settings.builds.enabled = true;
        settings.builds.rift_source = crate::settings::RiftSource::OpGg;
        settings.builds.recommend = false;
        service.set_settings(settings).unwrap();
    }

    /// A service in champ select `session` on a client that answers nothing, the view drawn.
    fn in_champ_select(dir: &tempfile::TempDir, session: &ChampSelectSession) -> (Service, Client) {
        let credentials = Credentials::new(closing_port(), "t");
        let lcu = Lcu::new(&credentials).unwrap();
        in_champ_select_on(dir, session, credentials, lcu)
    }

    /// [`in_champ_select`] on `fake`, a stand-in for the client that answers.
    fn in_champ_select_on_fake(
        dir: &tempfile::TempDir,
        session: &ChampSelectSession,
        fake: &FakeLcu,
    ) -> (Service, Client) {
        let credentials = Credentials::new(fake.port, "t");
        let lcu = Lcu::plain(&credentials).unwrap();
        in_champ_select_on(dir, session, credentials, lcu)
    }

    fn in_champ_select_on(
        dir: &tempfile::TempDir,
        session: &ChampSelectSession,
        credentials: Credentials,
        lcu: Lcu,
    ) -> (Service, Client) {
        let service = service(dir);
        let mut settings = service.settings();
        // Nothing to look up in a test, on the internet or in the client: no recommendation is
        // asked for, and no page read in the background. Nothing is set up either, unless a test
        // turns the rule on.
        settings.builds.enabled = false;
        settings.plugin.loadout_panel = false;
        settings.automation.loadout.apply_mine = false;
        service.set_settings(settings).unwrap();
        let data = GameData {
            queues: vec![
                QueueInfo {
                    id: 420,
                    name: "单双排".into(),
                    game_mode: "CLASSIC".into(),
                    ranked: true,
                },
                QueueInfo {
                    id: 450,
                    name: "极地大乱斗".into(),
                    game_mode: "ARAM".into(),
                    ranked: false,
                },
            ],
            // An item, so the catalog counts as arrived for a build (`Service::known`).
            items: vec![AssetInfo {
                id: 3031,
                name: "无尽之刃".into(),
                icon: String::new(),
            }],
            ..GameData::default()
        };
        let client = Client {
            lcu,
            credentials,
            platform_id: String::new(),
            data: Arc::new(Mutex::new(Some(Arc::new(data)))),
            live: Arc::default(),
        };
        {
            let mut live = lock(&client.live);
            live.phase = Phase::ChampSelect;
            live.champ_select = Some(session.clone());
        }
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client.clone());
        lock(&service.inner.state).phase = Phase::ChampSelect;
        let mode = queue_mode(&client, session.queue_id);
        let view = service.loadout_view(&client, session, mode, &service.settings());
        show(&service, session, view);
        (service, client)
    }

    /// Puts `view` in the snapshot as champ select's, as `render` does.
    fn show(service: &Service, session: &ChampSelectSession, view: Option<LoadoutView>) {
        let mut state = lock(&service.inner.state);
        state.champ_select = Some(crate::view::ChampSelectView {
            game_id: session.game_id,
            queue_id: session.queue_id,
            timer: crate::view::TimerView::default(),
            my_team: Vec::new(),
            their_team: Vec::new(),
            my_bans: Vec::new(),
            their_bans: Vec::new(),
            bench_enabled: false,
            bench: Vec::new(),
            manual_bench_wish: None,
            rerolls_remaining: 0,
            callout: Vec::new(),
            side: None,
            recommendations: Vec::new(),
            loadout: view.map(Box::new),
            marked: Vec::new(),
        });
    }

    fn target(view: &LoadoutView) -> LoadoutTarget {
        LoadoutTarget {
            game_id: view.game_id,
            champion_id: view.champion_id,
            revision: view.revision,
        }
    }

    fn drawn(service: &Service) -> LoadoutView {
        lock(&service.inner.state)
            .champ_select
            .as_ref()
            .and_then(|view| view.loadout.as_deref().cloned())
            .expect("a loadout view")
    }

    #[tokio::test]
    async fn the_view_names_the_champion_its_lane_and_a_revision_that_follows_its_contents() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        let view = drawn(&service);
        assert_eq!(
            (
                view.game_id,
                view.champion_id,
                view.mode,
                view.lane,
                view.held
            ),
            (9, 202, Mode::Ranked, Some(Position::Bottom), true)
        );
        assert_eq!(view.current.spells, [4, 7]);
        assert!(view.revision > 0);
        // Drawn again unchanged, it keeps its revision; another lane takes a new one.
        let settings = service.settings();
        let again = service.loadout_view(&client, &session, Some(Mode::Ranked), &settings);
        assert_eq!(
            again.as_ref().map(|view| view.revision),
            Some(view.revision)
        );
        let mut top = session.clone();
        top.my_team[0].assigned_position = "top".into();
        lock(&client.live).champ_select = Some(top.clone());
        let moved = service
            .loadout_view(&client, &top, Some(Mode::Ranked), &settings)
            .unwrap();
        assert_eq!(moved.lane, Some(Position::Top));
        assert_ne!(moved.revision, view.revision, "only the lane changed");
        // Arena has no runes to choose; nobody holds a champion before one is hovered.
        assert!(
            service
                .loadout_view(&client, &top, Some(Mode::Arena), &settings)
                .is_none()
        );
        let empty = rift(0, [4, 7]);
        assert!(
            service
                .loadout_view(&client, &empty, Some(Mode::Ranked), &settings)
                .is_none()
        );
    }

    #[tokio::test]
    async fn a_request_made_against_an_older_view_does_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        let stale =
            |result: Result<LoadoutDone, CoreError>| matches!(result, Err(CoreError::Stale(_)));
        let kept = || service.loadout_summary().presets;

        // The view as drawn: carried out. The page could not be read from this client, so the
        // spells alone are kept as the player's own setup, and the view is drawn again with it.
        let view = drawn(&service);
        let saved = service
            .loadout_action(target(&view), LoadoutAction::SaveMine)
            .await;
        assert_eq!(saved.unwrap(), LoadoutDone::default());
        assert_eq!(kept(), 1);
        let view = drawn(&service);
        assert_eq!(
            view.mine.as_ref().and_then(|mine| mine.spells),
            Some([4, 7])
        );
        assert!(
            stale(
                service
                    .loadout_action(target(&view), LoadoutAction::ApplyRunes { index: 0 })
                    .await
            ),
            "no recommendation in the view to apply"
        );

        // Another champ select, another champion, an older revision.
        for wrong in [
            LoadoutTarget {
                game_id: 8,
                ..target(&view)
            },
            LoadoutTarget {
                champion_id: 22,
                ..target(&view)
            },
            LoadoutTarget {
                revision: view.revision.wrapping_sub(1),
                ..target(&view)
            },
        ] {
            assert!(stale(
                service
                    .loadout_action(wrong, LoadoutAction::RestoreRecommended)
                    .await
            ));
        }
        assert_eq!(kept(), 1, "nothing was taken out");

        // The lane changed after the panel was drawn: its revision names the view before.
        let mut top = session.clone();
        top.my_team[0].assigned_position = "top".into();
        lock(&client.live).champ_select = Some(top.clone());
        let redrawn = service.loadout_view(&client, &top, Some(Mode::Ranked), &service.settings());
        show(&service, &top, redrawn);
        assert!(stale(
            service
                .loadout_action(target(&view), LoadoutAction::SaveMine)
                .await
        ));
        assert_eq!(kept(), 1, "nothing kept for the other lane");

        // The champion swapped in the client before the view was drawn again.
        let now = drawn(&service);
        lock(&client.live).champ_select = Some(rift(22, [4, 7]));
        assert!(stale(
            service
                .loadout_action(target(&now), LoadoutAction::SaveMine)
                .await
        ));
        assert_eq!(kept(), 1);

        // Outside champ select nothing is asked of the client at all.
        lock(&client.live).champ_select = Some(top);
        lock(&service.inner.state).phase = Phase::InProgress;
        assert!(matches!(
            service
                .loadout_action(target(&now), LoadoutAction::SaveMine)
                .await,
            Err(CoreError::Busy(_))
        ));
        assert_eq!(kept(), 1);
    }

    #[tokio::test]
    async fn a_setup_of_the_users_own_shows_in_the_view_for_its_lane_then_without_one() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        assert_eq!(drawn(&service).mine, None);
        let setup = Setup {
            runes: None,
            spells: Some([4, 6]),
            items: None,
            saved_at: 1,
        };
        service
            .inner
            .loadout
            .presets
            .put(loadout::preset_key(202, Mode::Ranked, None), setup.clone())
            .unwrap();
        let settings = service.settings();
        let view = service
            .loadout_view(&client, &session, Some(Mode::Ranked), &settings)
            .unwrap();
        assert_eq!(
            view.mine.as_ref(),
            Some(&setup),
            "the one without a lane, for bottom too"
        );
        assert_eq!(view.mine_lane, None, "and the view says it is that one");
        let lane = Setup {
            spells: Some([4, 21]),
            ..setup
        };
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                lane.clone(),
            )
            .unwrap();
        let view = service
            .loadout_view(&client, &session, Some(Mode::Ranked), &settings)
            .unwrap();
        assert_eq!(view.mine, Some(lane), "the lane's own first");
        assert_eq!(view.mine_lane, Some(Position::Bottom));
        assert_eq!(
            service
                .loadout_view(&client, &session, Some(Mode::Normal), &settings)
                .unwrap()
                .mine,
            None,
            "ranked and normal games are kept apart"
        );
    }

    /// The rule on for ranked games, with an empty recommendation in hand for `session`'s champion
    /// first, so the views drawn as the rule goes on look nothing up.
    fn rule_on(service: &Service, client: &Client, session: &ChampSelectSession) {
        let key = RecommendationKey {
            game_id: session.game_id,
            champion: loadout::champion_in_hand(session).unwrap(),
            mode: Mode::Ranked,
            lane: lane_of(session, Mode::Ranked),
            builds: service.settings().builds,
        };
        lock(&client.live).loadout.recommendation = Some((
            key,
            RecommendationState::Ready {
                recommendation: LoadoutRecommendation::default(),
            },
        ));
        let mut settings = service.settings();
        settings.automation.loadout.apply_mine = true;
        settings.automation.scopes.loadout = vec![Mode::Ranked];
        service.set_settings(settings).unwrap();
    }

    #[tokio::test]
    async fn back_to_recommended_takes_out_only_the_setup_shown_and_checks_the_champion_again() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        rule_on(&service, &client, &session);
        let bare = Setup {
            runes: None,
            spells: Some([4, 6]),
            items: None,
            saved_at: 1,
        };
        let lane = Setup {
            spells: Some([4, 21]),
            ..bare.clone()
        };
        let presets = &service.inner.loadout.presets;
        presets
            .put(loadout::preset_key(202, Mode::Ranked, None), bare.clone())
            .unwrap();
        presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                lane.clone(),
            )
            .unwrap();
        service.render(&client);
        let view = drawn(&service);
        assert_eq!(view.mine.as_ref(), Some(&lane));

        // The champion changed while the recommendation was looked up: in winer's turn nothing
        // is done.
        lock(&client.live).champ_select = Some(rift(22, [4, 7]));
        let done = service
            .act_on(
                &client,
                &target(&view),
                &view,
                LoadoutAction::RestoreRecommended,
                Looked {
                    recommended: Some(LoadoutRecommendation::default()),
                    ..Looked::default()
                },
            )
            .await;
        assert!(matches!(done, Err(CoreError::Stale(_))));
        assert_eq!(presets.len(), 2, "nothing taken out");

        // Pressed on the view: the lane's own goes, the one every lane falls back to stays, and
        // the views are drawn again with it.
        lock(&client.live).champ_select = Some(session.clone());
        let done = service
            .loadout_action(target(&view), LoadoutAction::RestoreRecommended)
            .await;
        assert_eq!(
            done.unwrap(),
            LoadoutDone {
                items_left: Some(loadout::ItemsLeft::BuildsOff),
                ..LoadoutDone::default()
            },
            "nothing recommended to put up, and the item sets left: the build panel is off"
        );
        assert_eq!(presets.len(), 1);
        let shown = drawn(&service);
        assert_eq!(shown.mine, Some(bare));

        // Cleared from the automation page: drawn again too, so a request made on the view that
        // still showed a setup applies nothing.
        service.clear_loadout_presets().unwrap();
        let cleared = drawn(&service);
        assert_eq!(cleared.mine, None);
        assert_ne!(cleared.revision, shown.revision);
        assert!(matches!(
            service
                .loadout_action(target(&shown), LoadoutAction::ApplyMine)
                .await,
            Err(CoreError::Stale(_))
        ));
    }

    #[tokio::test]
    async fn back_to_recommended_undoes_nothing_done_while_it_looked_up() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        rule_on(&service, &client, &session);
        let presets = &service.inner.loadout.presets;
        let key = loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom));
        let first = Setup {
            runes: None,
            spells: Some([4, 6]),
            items: None,
            saved_at: 1,
        };
        presets.put(key.clone(), first).unwrap();
        service.render(&client);
        let view = drawn(&service);
        // Saved again from the other panel while the recommendation was looked up.
        let again = Setup {
            runes: None,
            spells: Some([4, 7]),
            items: None,
            saved_at: 2,
        };
        presets.put(key, again.clone()).unwrap();
        let done = service
            .act_on(
                &client,
                &target(&view),
                &view,
                LoadoutAction::RestoreRecommended,
                Looked {
                    recommended: Some(LoadoutRecommendation::default()),
                    ..Looked::default()
                },
            )
            .await;
        assert!(matches!(done, Err(CoreError::Stale(_))));
        assert_eq!(
            service.mine(&loadout::preset_keys(
                202,
                Mode::Ranked,
                Some(Position::Bottom)
            )),
            Some(again),
            "the save made meanwhile stays"
        );
        // Spells changed meanwhile, the setup as shown: nothing is done either.
        service.render(&client);
        let view = drawn(&service);
        lock(&client.live).champ_select = Some(rift(202, [4, 21]));
        let done = service
            .act_on(
                &client,
                &target(&view),
                &view,
                LoadoutAction::RestoreRecommended,
                Looked {
                    recommended: Some(LoadoutRecommendation::default()),
                    ..Looked::default()
                },
            )
            .await;
        assert!(matches!(done, Err(CoreError::Stale(_))));
        assert_eq!(presets.len(), 1);
    }

    #[tokio::test]
    async fn the_rule_leaves_what_the_player_put_up_from_a_panel() {
        let dir = tempfile::tempdir().unwrap();
        // Barrier taken from the panel's second spell pair while the champion was hovered.
        let session = rift(202, [4, 21]);
        let (service, client) = in_champ_select(&dir, &session);
        rule_on(&service, &client, &session);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        service.note_asked(9, 202, None, Some([21, 4]));
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Ranked, 9, None);
        let notice = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let Ok(Event::Notice(notice)) = events.recv().await
                    && matches!(
                        notice.kind,
                        NoticeKind::LoadoutApplied { .. } | NoticeKind::Failed { .. }
                    )
                {
                    break notice.kind;
                }
            }
        })
        .await
        .expect("the set-up says what it did");
        assert_eq!(
            notice,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: None,
                no_page: false,
                kept: vec![LoadoutPart::Spells],
            },
            "nothing asked of the client, which would have failed"
        );
    }

    /// What the set-up of `champion` said it did, or that it failed.
    async fn set_up_notice(service: &Service, client: &Client, champion: i64) -> NoticeKind {
        let mut events = service.subscribe();
        service.set_up(client, champion, Mode::Ranked, 9, None);
        loadout_notice(&mut events).await
    }

    /// The next notice that a set-up did something, or failed.
    async fn loadout_notice(events: &mut tokio::sync::broadcast::Receiver<Event>) -> NoticeKind {
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let Ok(Event::Notice(notice)) = events.recv().await
                    && matches!(
                        notice.kind,
                        NoticeKind::LoadoutApplied { .. } | NoticeKind::Failed { .. }
                    )
                {
                    break notice.kind;
                }
            }
        })
        .await
        .expect("the set-up says what it did")
    }

    /// `sessions` become the client's one after another, as `on_champ_select` takes them.
    fn sessions(service: &Service, client: &Client, sessions: &[ChampSelectSession]) {
        let mut live = lock(&client.live);
        for session in sessions {
            service.loadout_session(session, live.joined_champ_select);
            live.champ_select = Some(session.clone());
        }
    }

    #[tokio::test]
    async fn the_rule_leaves_what_the_player_set_up_before_the_champion_was_locked_in() {
        let dir = tempfile::tempdir().unwrap();
        let hovered = pick(202, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &hovered);
        rule_on(&service, &client, &hovered);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        // Hovering Jhin, the player swaps Heal for Barrier by hand, then locks him in.
        sessions(
            &service,
            &client,
            &[
                hovered.clone(),
                pick(202, [4, 21], false),
                pick(202, [4, 21], true),
            ],
        );
        assert_eq!(
            set_up_notice(&service, &client, 202).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: None,
                no_page: false,
                kept: vec![LoadoutPart::Spells],
            },
            "the saved Ghost does not go over the Barrier they chose; nothing asked of the client"
        );

        // Another champion locked in after the change: it is set up as before, which this client
        // refuses.
        let dir = tempfile::tempdir().unwrap();
        let (service, client) = in_champ_select(&dir, &hovered);
        rule_on(&service, &client, &rift(22, [4, 21]));
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(22, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        sessions(
            &service,
            &client,
            &[hovered, pick(202, [4, 21], false), pick(22, [4, 21], true)],
        );
        assert!(matches!(
            set_up_notice(&service, &client, 22).await,
            NoticeKind::Failed { .. }
        ));
    }

    #[tokio::test]
    async fn a_half_put_up_from_a_panel_stays_over_an_older_change_of_the_players() {
        let dir = tempfile::tempdir().unwrap();
        let hovered = pick(202, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &hovered);
        rule_on(&service, &client, &hovered);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        // Hovering Jhin, the player takes Barrier, then Ignite from the panel, and locks him in.
        sessions(&service, &client, &[hovered, pick(202, [4, 21], false)]);
        service.note_written(&client, |written| written.spells = Some([4, 14]));
        service.note_asked(9, 202, None, Some([4, 14]));
        sessions(
            &service,
            &client,
            &[pick(202, [4, 14], false), pick(202, [4, 14], true)],
        );
        assert_eq!(
            set_up_notice(&service, &client, 202).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: None,
                no_page: false,
                kept: vec![LoadoutPart::Spells],
            },
            "Ignite, the later choice, stays; Barrier does not go back up over it"
        );
    }

    #[tokio::test]
    async fn a_half_put_up_from_a_panel_stays_after_a_request_for_another_champion() {
        let dir = tempfile::tempdir().unwrap();
        let hovered = pick(202, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &hovered);
        rule_on(&service, &client, &hovered);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        // Hovering Jhin, the player takes Ignite from the panel; hovering Ashe, a rune page for
        // her; then Jhin again, locked in, Ignite still on.
        sessions(&service, &client, std::slice::from_ref(&hovered));
        service.note_written(&client, |written| written.spells = Some([4, 14]));
        service.note_asked(9, 202, None, Some([4, 14]));
        sessions(
            &service,
            &client,
            &[pick(202, [4, 14], false), pick(22, [4, 14], false)],
        );
        service.note_asked(9, 22, Some(&precision()), None);
        sessions(&service, &client, &[pick(202, [4, 14], true)]);
        assert_eq!(
            service
                .decision(&client, 9, 202, Mode::Ranked)
                .unwrap()
                .asked,
            Some(Asked {
                runes: None,
                spells: Some([4, 14]),
            }),
            "Ashe's request leaves Jhin's"
        );
        assert_eq!(
            set_up_notice(&service, &client, 202).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: None,
                no_page: false,
                kept: vec![LoadoutPart::Spells],
            },
            "the saved Ghost does not go over the Ignite put up for Jhin"
        );
    }

    #[tokio::test]
    async fn the_rule_leaves_what_the_player_set_up_before_any_champion_was_in_hand() {
        let dir = tempfile::tempdir().unwrap();
        let nothing = pick(0, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &nothing);
        rule_on(&service, &client, &rift(202, [4, 21]));
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        // Blind pick: Barrier taken before a champion is clicked, then Jhin, locked in.
        sessions(
            &service,
            &client,
            &[
                nothing,
                pick(0, [4, 21], false),
                pick(202, [4, 21], false),
                pick(202, [4, 21], true),
            ],
        );
        assert_eq!(
            set_up_notice(&service, &client, 202).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: None,
                no_page: false,
                kept: vec![LoadoutPart::Spells],
            },
            "the saved Ghost does not go over the Barrier they chose; nothing asked of the client"
        );
    }

    #[tokio::test]
    async fn a_page_read_that_started_before_the_one_kept_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let session = pick(202, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &session);
        let (older, newer) = {
            let mut live = lock(&client.live);
            (live.loadout.start_read(), live.loadout.start_read())
        };
        assert!(service.note_page(&client, 9, Some(own_page(5, 8005)), "poll", newer));
        // A poll's answer from before winer's write arrives after the write's own read.
        assert!(!service.note_page(&client, 9, Some(own_page(5, 8010)), "poll", older));
        let live = lock(&client.live);
        assert_eq!(
            live.loadout
                .page
                .as_ref()
                .and_then(|(_, page)| page.as_ref())
                .map(|page| page.selected_perk_ids[0]),
            Some(8005)
        );
        drop(live);
        assert_eq!(
            lock(&service.inner.loadout.memory).changes.made(9, 202),
            None,
            "nothing of theirs"
        );
        assert!(
            !service.note_page(&client, 8, Some(own_page(5, 8010)), "poll", newer + 1),
            "another champ select"
        );
    }

    #[tokio::test]
    async fn a_set_up_decides_from_what_is_known_once_its_read_is_in() {
        let dir = tempfile::tempdir().unwrap();
        let hovered = pick(202, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &hovered);
        // Hovering Jhin, the player takes Barrier, then locks him in.
        sessions(
            &service,
            &client,
            &[hovered, pick(202, [4, 21], false), pick(202, [4, 21], true)],
        );
        service.note_asked(9, 202, Some(&precision()), None);
        // The set-up's own read started first and answers last: the poll's later read stands.
        let (own, poll) = {
            let mut live = lock(&client.live);
            (live.loadout.start_read(), live.loadout.start_read())
        };
        service.note_page(&client, 9, Some(own_page(5, 8010)), "poll", poll);
        service.note_page(&client, 9, Some(own_page(5, 8005)), "set-up", own);
        let decision = service.decision(&client, 9, 202, Mode::Ranked).unwrap();
        assert_eq!(
            decision.page.map(|page| page.selected_perk_ids[0]),
            Some(8010),
            "the latest page kept, not the set-up's older answer"
        );
        assert_eq!(decision.spells, [4, 21], "the session the client has now");
        assert_eq!(
            decision.asked,
            Some(Asked {
                runes: Some(precision()),
                spells: None,
            })
        );
        assert_eq!(
            decision.made,
            Some(Made {
                page: None,
                spells: Some([4, 21]),
            })
        );
        assert_eq!(
            service
                .decision(&client, 9, 202, Mode::Hextech)
                .unwrap()
                .page,
            None,
            "no page where the game takes no runes"
        );
        // Swapped for another champion meanwhile: nothing to decide for this one.
        sessions(&service, &client, &[pick(22, [4, 21], true)]);
        assert!(service.decision(&client, 9, 202, Mode::Ranked).is_none());
    }

    #[tokio::test]
    async fn a_set_up_takes_the_page_as_last_read_while_the_player_is_still_making_it() {
        let dir = tempfile::tempdir().unwrap();
        let session = pick(202, [4, 7], true);
        let (service, client) = in_champ_select(&dir, &session);
        sessions(&service, &client, std::slice::from_ref(&session));
        // Two reads of the player's page while they are still making it: neither is a full page.
        let making = |perks: &[i64]| PerkPage {
            id: 5,
            name: "我的符文".into(),
            primary_style_id: 8000,
            sub_style_id: 8100,
            selected_perk_ids: perks.to_vec(),
            ..PerkPage::default()
        };
        let (first, second) = {
            let mut live = lock(&client.live);
            (live.loadout.start_read(), live.loadout.start_read())
        };
        service.note_page(&client, 9, Some(making(&[8005])), "poll", first);
        service.note_page(&client, 9, Some(making(&[8005, 9111])), "event", second);
        let decision = service.decision(&client, 9, 202, Mode::Ranked).unwrap();
        assert_eq!(
            decision.page.as_ref().map(PerkPage::choices),
            Some(making(&[8005, 9111]).choices()),
            "the second read, though the page is no fuller"
        );
        // So what they made holds as the client has it, and the rule leaves it.
        let made = decision.made.expect("the player's change");
        assert_eq!(made.page, Some((5, making(&[8005, 9111]).choices())));
        let mut plan = Plan {
            runes: Some((precision(), loadout::LoadoutOrigin::Recommended)),
            spells: None,
        };
        let settled = settle_made(
            &mut plan,
            &made,
            decision.page.as_ref(),
            decision.spells,
            true,
            true,
        );
        assert_eq!(plan.runes, None);
        assert_eq!(settled.kept, [LoadoutPart::Runes]);
    }

    #[tokio::test]
    async fn a_set_up_decides_from_the_session_and_page_that_came_while_its_read_was_out() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let locked = pick(202, [4, 7], true);
        let (service, client) = in_champ_select_on_fake(&dir, &locked, &fake);
        rule_on(&service, &client, &locked);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        sessions(&service, &client, std::slice::from_ref(&locked));
        fake.hold_page();
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Ranked, 9, None);
        until("the set-up reads the page", || {
            fake.was_asked("GET", CURRENT_PAGE)
        })
        .await;
        // While its read is out, the player takes Barrier, and a read started after it answers.
        sessions(&service, &client, &[pick(202, [4, 21], true)]);
        let later = lock(&client.live).loadout.start_read();
        service.note_page(&client, 9, Some(own_page(5, 8010)), "event", later);
        fake.release();
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: None,
                no_page: false,
                kept: vec![LoadoutPart::Spells],
            },
            "the saved Ghost does not go over the Barrier taken meanwhile"
        );
        assert!(!fake.was_asked("PATCH", MY_SELECTION), "no spells written");
    }

    #[tokio::test]
    async fn spells_the_player_takes_while_the_page_is_written_are_left_as_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let winers = 10;
        fake.with(|answers| {
            answers.pages = vec![page_json(winers, "winer · 烬", &runes_with(8005))];
            answers.current = Some(winers);
        });
        let locked = pick(202, [4, 7], true);
        let (service, client) = in_champ_select_on_fake(&dir, &locked, &fake);
        rule_on(&service, &client, &locked);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: Some(precision()),
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        sessions(&service, &client, std::slice::from_ref(&locked));
        let page = format!("{PAGES}/{winers}");
        fake.hold("PUT", &page);
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Ranked, 9, None);
        until("the set-up writes the page", || {
            fake.was_asked("PUT", &page)
        })
        .await;
        // While the page is written, the player takes Barrier.
        sessions(&service, &client, &[pick(202, [4, 21], true)]);
        fake.release();
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: Some(loadout::LoadoutOrigin::Mine),
                spells: None,
                no_page: false,
                kept: vec![LoadoutPart::Spells],
            },
            "the setup's runes, and the Barrier they took meanwhile"
        );
        assert!(!fake.was_asked("PATCH", MY_SELECTION), "no spells written");
    }

    #[tokio::test]
    async fn a_page_the_player_makes_current_while_winer_reads_the_pages_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let (winers, theirs) = (10, 11);
        fake.with(|answers| {
            answers.pages = vec![
                page_json(winers, "winer · 烬", &runes_with(8005)),
                page_json(theirs, "我的征服者", &runes_with(8010)),
            ];
            answers.current = Some(winers);
        });
        let locked = pick(202, [4, 7], true);
        let (service, client) = in_champ_select_on_fake(&dir, &locked, &fake);
        rule_on(&service, &client, &locked);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: Some(precision()),
                    spells: None,
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        sessions(&service, &client, std::slice::from_ref(&locked));
        fake.hold("GET", PAGES);
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Ranked, 9, None);
        until("the set-up reads the pages to write", || {
            fake.was_asked("GET", PAGES)
        })
        .await;
        // Meanwhile the player makes a page of their own current.
        fake.with(|answers| answers.current = Some(theirs));
        fake.release();
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: None,
                no_page: false,
                kept: vec![LoadoutPart::Runes],
            }
        );
        assert!(
            !fake.was_asked("PUT", &format!("{PAGES}/{winers}")),
            "winer's page left as it is"
        );
        assert_eq!(fake.with(|answers| answers.current), Some(theirs));
    }

    #[tokio::test]
    async fn a_connection_replaced_by_another_decides_nothing_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let locked = pick(202, [4, 7], true);
        let (service, client) = in_champ_select_on_fake(&dir, &locked, &fake);
        rule_on(&service, &client, &locked);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        sessions(&service, &client, std::slice::from_ref(&locked));
        assert!(service.decision(&client, 9, 202, Mode::Ranked).is_some());
        // The websocket drops, and the next connection is in the next champ select already.
        let again = Client {
            live: Arc::default(),
            ..client.clone()
        };
        lock(&again.live).phase = Phase::ChampSelect;
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(again.clone());
        let mut next = pick(22, [4, 14], true);
        next.game_id = 10;
        sessions(&service, &again, &[next]);
        assert!(
            service.decision(&client, 9, 202, Mode::Ranked).is_none(),
            "the old connection's champ select is not the client's any more"
        );
        // A set-up and an item set the old connection sent off before it ended touch nothing.
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Ranked, 9, None);
        service.write_item_set_by_rule(&client, 202, Mode::Ranked, Some(Position::Bottom), 9, None);
        tasks_done(&client).await;
        assert_eq!(
            fake.asked(),
            Vec::<(String, String)>::new(),
            "nothing asked of the client"
        );
        assert_eq!(
            lock(&service.inner.loadout.memory).game_id,
            10,
            "the next champ select's memory stays"
        );
        while let Ok(event) = events.try_recv() {
            assert!(
                !matches!(event, Event::Notice(_)),
                "no notice of what did not happen: {event:?}"
            );
        }
    }

    // Swapped away and back.

    /// `precision` with `keystone` first.
    fn runes_with(keystone: i64) -> RunePage {
        let mut runes = precision();
        runes.perks[0] = keystone;
        runes
    }

    /// The rule on for ARAM without the recommendation: a set-up puts up only `mine`, Jhin's
    /// setup, and what the player made.
    fn aram_rule(service: &Service, mine: Setup) {
        let mut settings = service.settings();
        settings.automation.loadout.apply_mine = true;
        settings.automation.loadout.recommended = false;
        settings.automation.scopes.loadout = vec![Mode::Aram];
        service.set_settings(settings).unwrap();
        service
            .inner
            .loadout
            .presets
            .put(loadout::preset_key(202, Mode::Aram, None), mine)
            .unwrap();
    }

    /// A read of the current page in champ select 9 as the poll makes it, answered `page`.
    fn read(service: &Service, client: &Client, page: Option<PerkPage>) {
        let read = lock(&client.live).loadout.start_read();
        service.note_page(client, 9, page, "poll", read);
    }

    #[tokio::test]
    async fn a_champion_swapped_away_and_back_gets_the_runes_the_player_made_on_winers_page_back() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let winers = 10;
        fake.with(|answers| {
            answers.pages = vec![page_json(winers, "winer · 烬", &runes_with(8005))];
            answers.current = Some(winers);
        });
        let jhin = bench(202, [4, 7]);
        let (service, client) = in_champ_select_on_fake(&dir, &jhin, &fake);
        aram_rule(
            &service,
            Setup {
                runes: Some(runes_with(8021)),
                spells: None,
                items: None,
                saved_at: 1,
            },
        );
        sessions(&service, &client, std::slice::from_ref(&jhin));
        // Jhin in hand, the player makes winer's page Conqueror.
        read(&service, &client, fake.current_page());
        fake.with(|answers| answers.pages[0] = page_json(winers, "winer · 烬", &runes_with(8010)));
        read(&service, &client, fake.current_page());
        // Swapped for Ashe, whom winer sets up on its page; then Jhin again.
        sessions(&service, &client, &[bench(22, [4, 7])]);
        service.note_written(&client, |written| {
            written.page = Some((winers, runes_with(8021)));
        });
        fake.with(|answers| {
            answers.pages[0] = page_json(winers, "winer · 艾希", &runes_with(8021))
        });
        read(&service, &client, fake.current_page());
        sessions(&service, &client, &[bench(202, [4, 7])]);
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Aram, 9, None);
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: Some(loadout::LoadoutOrigin::Yours),
                spells: None,
                no_page: false,
                kept: Vec::new(),
            }
        );
        assert_eq!(
            fake.page(winers)["selectedPerkIds"],
            json!(runes_with(8010).perks),
            "Conqueror back on winer's page, not the setup's Fleet"
        );
        assert_eq!(fake.with(|answers| answers.current), Some(winers));
    }

    #[tokio::test]
    async fn a_champion_swapped_away_and_back_gets_the_players_own_page_made_current_again() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let (winers, theirs) = (10, 11);
        fake.with(|answers| {
            answers.pages = vec![
                page_json(winers, "winer · 烬", &runes_with(8005)),
                page_json(theirs, "我的征服者", &runes_with(8010)),
            ];
            answers.current = Some(winers);
        });
        let jhin = bench(202, [4, 7]);
        let (service, client) = in_champ_select_on_fake(&dir, &jhin, &fake);
        aram_rule(
            &service,
            Setup {
                runes: Some(runes_with(8021)),
                spells: None,
                items: None,
                saved_at: 1,
            },
        );
        sessions(&service, &client, std::slice::from_ref(&jhin));
        // Jhin in hand, the player makes a page of their own current.
        read(&service, &client, fake.current_page());
        fake.with(|answers| answers.current = Some(theirs));
        read(&service, &client, fake.current_page());
        // Swapped for Ashe, whom winer sets up on its page, made current; then Jhin again.
        sessions(&service, &client, &[bench(22, [4, 7])]);
        service.note_written(&client, |written| {
            written.page = Some((winers, runes_with(8021)));
        });
        fake.with(|answers| {
            answers.pages[0] = page_json(winers, "winer · 艾希", &runes_with(8021));
            answers.current = Some(winers);
        });
        read(&service, &client, fake.current_page());
        sessions(&service, &client, &[bench(202, [4, 7])]);
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Aram, 9, None);
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: Some(loadout::LoadoutOrigin::Yours),
                spells: None,
                no_page: false,
                kept: Vec::new(),
            }
        );
        assert_eq!(
            fake.with(|answers| answers.current),
            Some(theirs),
            "their page current again"
        );
        assert!(
            !fake.was_asked("PUT", &format!("{PAGES}/{winers}")),
            "winer's page left as it is"
        );
    }

    #[tokio::test]
    async fn a_champion_swapped_away_and_back_gets_the_players_spells_back_and_the_rest_planned() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let winers = 10;
        fake.with(|answers| {
            answers.pages = vec![page_json(winers, "winer · 烬", &runes_with(8005))];
            answers.current = Some(winers);
        });
        let jhin = bench(202, [4, 7]);
        let (service, client) = in_champ_select_on_fake(&dir, &jhin, &fake);
        aram_rule(
            &service,
            Setup {
                runes: Some(runes_with(8021)),
                spells: Some([4, 6]),
                items: None,
                saved_at: 1,
            },
        );
        // Jhin in hand, the player takes Barrier; swapped for Ashe, winer puts Ignite on; then
        // Jhin again.
        sessions(&service, &client, &[jhin, bench(202, [4, 21])]);
        read(&service, &client, fake.current_page());
        sessions(&service, &client, &[bench(22, [4, 21])]);
        service.note_written(&client, |written| written.spells = Some([4, 14]));
        sessions(
            &service,
            &client,
            &[bench(22, [4, 14]), bench(202, [4, 14])],
        );
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Aram, 9, None);
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: Some(loadout::LoadoutOrigin::Mine),
                spells: Some(loadout::LoadoutOrigin::Yours),
                no_page: false,
                kept: Vec::new(),
            },
            "their Barrier back; the setup's runes, as they made none for Jhin"
        );
        assert_eq!(
            fake.bodies("PATCH", MY_SELECTION).last(),
            Some(&json!({"spell1Id": 4, "spell2Id": 21}))
        );
        assert_eq!(
            fake.page(winers)["selectedPerkIds"],
            json!(runes_with(8021).perks)
        );
    }

    #[tokio::test]
    async fn a_champion_swapped_away_and_back_gets_what_the_player_made_back_with_nothing_planned()
    {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let jhin = bench(202, [4, 7]);
        let (service, client) = in_champ_select_on_fake(&dir, &jhin, &fake);
        // The rule on, no setup and no recommendation: nothing of the rule's own goes up.
        let mut settings = service.settings();
        settings.automation.loadout.apply_mine = true;
        settings.automation.loadout.recommended = false;
        settings.automation.scopes.loadout = vec![Mode::Aram];
        service.set_settings(settings).unwrap();
        sessions(
            &service,
            &client,
            &[jhin, bench(202, [4, 21]), bench(22, [4, 21])],
        );
        service.note_written(&client, |written| written.spells = Some([4, 14]));
        sessions(
            &service,
            &client,
            &[bench(22, [4, 14]), bench(202, [4, 14])],
        );
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Aram, 9, None);
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: Some(loadout::LoadoutOrigin::Yours),
                no_page: false,
                kept: Vec::new(),
            }
        );
        assert_eq!(
            fake.bodies("PATCH", MY_SELECTION).last(),
            Some(&json!({"spell1Id": 4, "spell2Id": 21}))
        );
    }

    #[tokio::test]
    async fn a_champion_swapped_away_and_back_gets_the_plan_where_a_request_came_after_the_players_change()
     {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let jhin = bench(202, [4, 7]);
        let (service, client) = in_champ_select_on_fake(&dir, &jhin, &fake);
        aram_rule(
            &service,
            Setup {
                runes: None,
                spells: Some([4, 6]),
                items: None,
                saved_at: 1,
            },
        );
        // Jhin in hand, the player takes Barrier by hand, then Ignite from the build panel.
        sessions(&service, &client, &[jhin, bench(202, [4, 21])]);
        service.apply_spells([4, 14]).await.unwrap();
        sessions(&service, &client, &[bench(202, [4, 14])]);
        // Swapped for Ashe, whom winer gives Snowball; then Jhin again.
        sessions(&service, &client, &[bench(22, [4, 14])]);
        service.note_written(&client, |written| written.spells = Some([4, 32]));
        sessions(
            &service,
            &client,
            &[bench(22, [4, 32]), bench(202, [4, 32])],
        );
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Aram, 9, None);
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: Some(loadout::LoadoutOrigin::Mine),
                no_page: false,
                kept: Vec::new(),
            },
            "the Barrier taken before the request is theirs no more"
        );
        assert_eq!(
            fake.bodies("PATCH", MY_SELECTION).last(),
            Some(&json!({"spell1Id": 4, "spell2Id": 6})),
            "the setup's Ghost"
        );
    }

    #[tokio::test]
    async fn a_champion_swapped_away_and_back_gets_back_what_the_player_changed_back_to() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let jhin = bench(202, [4, 7]);
        let (service, client) = in_champ_select_on_fake(&dir, &jhin, &fake);
        aram_rule(
            &service,
            Setup {
                runes: None,
                spells: Some([4, 6]),
                items: None,
                saved_at: 1,
            },
        );
        // Jhin in hand, winer puts the setup's Ghost on; the player takes Barrier, then Ghost
        // again.
        sessions(&service, &client, std::slice::from_ref(&jhin));
        service.note_written(&client, |written| written.spells = Some([4, 6]));
        sessions(
            &service,
            &client,
            &[bench(202, [4, 6]), bench(202, [4, 21]), bench(202, [4, 6])],
        );
        // Swapped for Ashe, whom winer gives Snowball; then Jhin again.
        sessions(&service, &client, &[bench(22, [4, 6])]);
        service.note_written(&client, |written| written.spells = Some([4, 32]));
        sessions(
            &service,
            &client,
            &[bench(22, [4, 32]), bench(202, [4, 32])],
        );
        let mut events = service.subscribe();
        service.set_up(&client, 202, Mode::Aram, 9, None);
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: None,
                spells: Some(loadout::LoadoutOrigin::Yours),
                no_page: false,
                kept: Vec::new(),
            }
        );
        assert_eq!(
            fake.bodies("PATCH", MY_SELECTION).last(),
            Some(&json!({"spell1Id": 4, "spell2Id": 6})),
            "Ghost, which they went back to, not the Barrier in between"
        );
    }

    #[tokio::test]
    async fn a_change_back_to_what_winer_wrote_is_the_players_and_a_request_ends_an_older_one() {
        let dir = tempfile::tempdir().unwrap();
        let jhin = pick(202, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &jhin);
        let made = || {
            lock(&service.inner.loadout.memory)
                .changes
                .made(9, 202)
                .cloned()
        };
        // winer's page and spells, the player's change of each, and back to winer's.
        sessions(&service, &client, std::slice::from_ref(&jhin));
        read(&service, &client, Some(own_page(10, 8005)));
        service.note_written(&client, |written| {
            written.page = Some((10, own_page(10, 8021).runes().unwrap()));
            written.spells = Some([4, 6]);
        });
        read(&service, &client, Some(own_page(10, 8021)));
        sessions(&service, &client, &[pick(202, [4, 6], false)]);
        assert_eq!(made(), None, "winer's own");
        read(&service, &client, Some(own_page(10, 8010)));
        sessions(&service, &client, &[pick(202, [4, 21], false)]);
        read(&service, &client, Some(own_page(10, 8021)));
        sessions(&service, &client, &[pick(202, [4, 6], false)]);
        assert_eq!(
            made(),
            Some(Made {
                page: Some((10, own_page(10, 8021).choices())),
                spells: Some([4, 6]),
            }),
            "what they went back to is theirs, not what they had in between"
        );

        // A request for the champion puts its halves up in place of what the player changed.
        service.note_asked(9, 202, None, Some([4, 14]));
        assert_eq!(
            made(),
            Some(Made {
                page: Some((10, own_page(10, 8021).choices())),
                spells: None,
            })
        );
        service.note_asked(9, 202, Some(&own_page(10, 8005).choices()), None);
        assert_eq!(made(), None);

        // Changed with no champion in hand, then put up from a panel for the first one in hand:
        // nothing is left for the champion that becomes theirs to take.
        let dir = tempfile::tempdir().unwrap();
        let nothing = pick(0, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &nothing);
        sessions(&service, &client, &[nothing, pick(0, [4, 21], false)]);
        sessions(&service, &client, &[pick(202, [4, 21], false)]);
        service.note_written(&client, |written| written.spells = Some([4, 14]));
        service.note_asked(9, 202, None, Some([4, 14]));
        sessions(&service, &client, &[pick(202, [4, 14], true)]);
        assert_eq!(
            lock(&service.inner.loadout.memory)
                .changes
                .made(9, 202)
                .cloned(),
            None,
            "the Barrier taken with nothing in hand is not Jhin's"
        );
    }

    // Reconnects and late starts.

    #[tokio::test]
    async fn a_connection_that_comes_back_in_the_same_champ_select_goes_on_where_the_last_one_was()
    {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let hovered = pick(202, [4, 7], false);
        let (service, client) = in_champ_select_on_fake(&dir, &hovered, &fake);
        // Hovering Jhin, the player takes Barrier; locked in, he is set up, his setup's items going
        // up too, and winer puts Ignite on.
        sessions(&service, &client, &[hovered, pick(202, [4, 21], false)]);
        let locked = pick(202, [4, 21], true);
        sessions(&service, &client, std::slice::from_ref(&locked));
        rule_on(&service, &client, &locked);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: None,
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        service.loadout_champ_select(&client, &locked);
        assert_eq!(still_due(&service, &locked), (false, false));
        // Both went through on this connection: the set-up read the page and left the Barrier,
        // and the setup's items went up. Each holds winer's turn to its end.
        until("the set-up and the item set have had their turns", || {
            fake.was_asked("GET", CURRENT_PAGE) && fake.was_asked("PUT", FAKE_ITEM_SETS)
        })
        .await;
        drop(service.inner.loadout.acting.lock().await);
        assert!(!fake.was_asked("PATCH", MY_SELECTION));
        assert_eq!(
            fake.item_sets()["itemSets"][0]["uid"],
            "winer-202-ranked",
            "the setup's items"
        );
        service.note_written(&client, |written| written.spells = Some([4, 14]));

        // The websocket drops, and the next connection finds the same champ select, Ignite on.
        let again = Client {
            live: Arc::default(),
            ..client.clone()
        };
        {
            let mut live = lock(&again.live);
            live.phase = Phase::ChampSelect;
            live.joined_champ_select = true;
        }
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(again.clone());
        let ignite = pick(202, [4, 14], true);
        service.on_champ_select(&again, Some(ignite.clone()));
        assert_eq!(
            still_due(&service, &ignite),
            (false, false),
            "Jhin was set up: not again"
        );
        assert_eq!(
            lock(&service.inner.loadout.memory).changes.made(9, 202),
            Some(&Made {
                page: None,
                spells: Some([4, 21]),
            }),
            "the Barrier they took still counts, and winer's Ignite is not theirs"
        );
    }

    #[tokio::test]
    async fn a_set_up_whose_connection_ended_before_its_turn_is_made_by_the_next_one() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (FakeLcu::start(), FakeLcu::start());
        let locked = pick(202, [4, 7], true);
        let (service, client) = in_champ_select_on_fake(&dir, &locked, &old);
        rule_on(&service, &client, &locked);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        sessions(&service, &client, std::slice::from_ref(&locked));
        // Jhin locked in: his set-up and item set go off, and wait for winer's turn.
        let turn = service.inner.loadout.acting.lock().await;
        service.loadout_champ_select(&client, &locked);
        assert_eq!(still_due(&service, &locked), (false, false));
        // Meanwhile the websocket drops, and the next connection finds the same champ select.
        let credentials = Credentials::new(new.port, "t");
        let again = Client {
            lcu: Lcu::plain(&credentials).unwrap(),
            credentials,
            live: Arc::default(),
            ..client.clone()
        };
        {
            let mut live = lock(&again.live);
            live.phase = Phase::ChampSelect;
            live.joined_champ_select = true;
        }
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(again.clone());
        rule_on(&service, &again, &locked);
        sessions(&service, &again, std::slice::from_ref(&locked));
        service.loadout_champ_select(&again, &locked);
        // The old connection's tasks find it ended in their turn: the next one sets Jhin up.
        drop(turn);
        until("the next connection sets Jhin up", || {
            new.was_asked("PATCH", MY_SELECTION) && new.was_asked("PUT", FAKE_ITEM_SETS)
        })
        .await;
        assert_eq!(
            new.bodies("PATCH", MY_SELECTION),
            [json!({"spell1Id": 4, "spell2Id": 6})]
        );
        assert!(
            old.asked().iter().all(|(method, _)| method == "GET"),
            "nothing written through the old one: {:?}",
            old.asked()
        );
        assert_eq!(still_due(&service, &locked), (false, false), "set up once");
    }

    #[tokio::test]
    async fn a_late_set_up_of_an_ended_connection_leaves_the_next_ones_alone() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (FakeLcu::start(), FakeLcu::start());
        let winers = 10;
        new.with(|answers| {
            answers.pages = vec![page_json(winers, "winer · 烬", &runes_with(8005))];
            answers.current = Some(winers);
        });
        let jhin = bench(202, [4, 7]);
        let (service, client) = in_champ_select_on_fake(&dir, &jhin, &old);
        // The rule on for ARAM with the recommendation, Jhin's setup holding runes only: his
        // set-up looks the recommendation up before its turn.
        let mut settings = service.settings();
        settings.automation.loadout.apply_mine = true;
        settings.automation.loadout.recommended = true;
        settings.automation.scopes.loadout = vec![Mode::Aram];
        service.set_settings(settings).unwrap();
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Aram, None),
                Setup {
                    runes: Some(runes_with(8021)),
                    spells: None,
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        sessions(&service, &client, std::slice::from_ref(&jhin));
        // Jhin's set-up on this connection waits on the client's recommended pages.
        let recommended = "/lol-perks/v1/recommended-pages/champion/202/position/none/map/12";
        old.hold("GET", recommended);
        let mark = lock(&service.inner.loadout.memory)
            .watch
            .loadout_due(&jhin)
            .unwrap();
        assert_eq!(mark.champion, 202);
        service.set_up(&client, 202, Mode::Aram, 9, Some(mark.seq));
        until("the set-up looks the recommendation up", || {
            old.was_asked("GET", recommended)
        })
        .await;
        // The websocket drops; on the next connection the player swaps Jhin for Ashe and back,
        // and Jhin is set up there.
        let credentials = Credentials::new(new.port, "t");
        let again = Client {
            lcu: Lcu::plain(&credentials).unwrap(),
            credentials,
            live: Arc::default(),
            ..client.clone()
        };
        {
            let mut live = lock(&again.live);
            live.phase = Phase::ChampSelect;
            live.joined_champ_select = true;
            // No page poll on it: only its set-ups hold the connection.
            live.loadout.polling = Some(9);
        }
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(again.clone());
        let mut events = service.subscribe();
        for session in [jhin.clone(), bench(22, [4, 7]), jhin.clone()] {
            sessions(&service, &again, std::slice::from_ref(&session));
            service.loadout_champ_select(&again, &session);
        }
        assert_eq!(
            loadout_notice(&mut events).await,
            NoticeKind::LoadoutApplied {
                champion_id: 202,
                runes: Some(loadout::LoadoutOrigin::Mine),
                spells: None,
                no_page: false,
                kept: Vec::new(),
            }
        );
        let settled = || Arc::strong_count(&again.live) == 2;
        until("the next connection's set-ups are done", settled).await;
        // The old set-up gets its turn: Jhin's mark is the next connection's now.
        old.release();
        tasks_done(&client).await;
        until("the next connection's set-ups are done", settled).await;
        assert_eq!(
            new.bodies("PUT", &format!("{PAGES}/{winers}")).len(),
            1,
            "Jhin's page written once"
        );
        while let Ok(event) = events.try_recv() {
            if let Event::Notice(notice) = event {
                assert!(
                    !matches!(notice.kind, NoticeKind::LoadoutApplied { .. }),
                    "set up again: {:?}",
                    notice.kind
                );
            }
        }
    }

    #[tokio::test]
    async fn a_connection_that_starts_in_champ_select_leaves_the_champion_already_locked_in() {
        let dir = tempfile::tempdir().unwrap();
        let locked = pick(202, [4, 21], true);
        let (service, client) = in_champ_select(&dir, &locked);
        // A connection as `serve` starts one: the first phase it reads is champ select, whose
        // session it then asks for (which this client does not answer), and the session comes.
        let started = Client {
            live: Arc::new(Mutex::new(crate::service::Live::connected("me".into()))),
            ..client.clone()
        };
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(started.clone());
        service.on_phase(&started, Phase::ChampSelect).await;
        service.on_champ_select(&started, Some(locked.clone()));
        assert_eq!(
            still_due(&service, &locked),
            (false, false),
            "found locked in: no runes, spells nor item set go over it"
        );
    }

    #[tokio::test]
    async fn a_champion_locked_in_before_winer_came_is_left_as_the_client_holds_it() {
        let dir = tempfile::tempdir().unwrap();
        let locked = pick(202, [4, 21], true);
        let (service, client) = in_champ_select(&dir, &locked);
        // A process just started, restarted or updated: its connection finds champ select under
        // way, Jhin already locked in.
        lock(&client.live).joined_champ_select = true;
        service.on_champ_select(&client, Some(locked.clone()));
        assert_eq!(
            still_due(&service, &locked),
            (false, false),
            "nothing tells whether what the client holds is the player's: no runes, spells nor \
             item set go over it"
        );

        // Found with Jhin only hovered: once locked in, he is set up as ever.
        let dir = tempfile::tempdir().unwrap();
        let hovered = pick(202, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &hovered);
        lock(&client.live).joined_champ_select = true;
        service.on_champ_select(&client, Some(hovered));
        service.on_champ_select(&client, Some(locked.clone()));
        assert_eq!(still_due(&service, &locked), (true, true));

        // The next champ select is seen from its start: its champion is set up.
        service.on_phase(&client, Phase::Lobby).await;
        assert!(!lock(&client.live).joined_champ_select);
        service.on_phase(&client, Phase::ChampSelect).await;
        let mut next = locked;
        next.game_id = 10;
        service.on_champ_select(&client, Some(next.clone()));
        assert_eq!(still_due(&service, &next), (true, true));
    }

    #[tokio::test]
    async fn a_save_takes_back_only_the_set_winer_wrote_for_its_mode_and_lane_in_this_champ_select()
    {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        let (top, bottom) = (Some(Position::Top), Some(Position::Bottom));
        let set = |mode| loadout::item_set_of(202, mode, "烬", &saved_items());
        // From the build panel, winer wrote Jhin's ranked set for the top lane: the client holds
        // it under the ranked uid, which names no lane, and a save for the bottom lane makes its
        // own.
        service.note_item_set(&client, 202, Mode::Ranked, top);
        assert!(service.wrote_item_set(9, 202, Mode::Ranked, top));
        assert!(!service.wrote_item_set(9, 202, Mode::Ranked, bottom));
        // Then his set for normal games, which takes the ranked one's place in the Rift's shop:
        // the client holds only that one, which a ranked setup does not take.
        service.note_item_set(&client, 202, Mode::Normal, bottom);
        let sets = ItemSets {
            account_id: Value::Null,
            item_sets: Vec::new(),
            timestamp: 0,
        }
        .with(202, Mode::Ranked, set(Mode::Ranked), 1)
        .with(202, Mode::Normal, set(Mode::Normal), 2);
        assert_eq!(sets.item_sets.len(), 1);
        assert_eq!(sets.ours_for(202, Mode::Ranked), None);
        assert!(!service.wrote_item_set(9, 202, Mode::Ranked, bottom));
        // Written for the bottom lane at last: that one is read back, the top lane's not any more.
        service.note_item_set(&client, 202, Mode::Ranked, bottom);
        assert!(service.wrote_item_set(9, 202, Mode::Ranked, bottom));
        assert!(!service.wrote_item_set(9, 202, Mode::Ranked, top));
        // A lane counts on the Rift only; another champ select's sets never count.
        service.note_item_set(&client, 202, Mode::Aram, top);
        assert!(service.wrote_item_set(9, 202, Mode::Aram, None));
        assert!(!service.wrote_item_set(10, 202, Mode::Ranked, bottom));
        service.loadout_phase(Phase::GameStart);
        assert!(!service.wrote_item_set(9, 202, Mode::Ranked, bottom));
    }

    #[tokio::test(start_paused = true)]
    async fn the_page_poll_ends_with_its_connection() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        rule_on(&service, &client, &session);
        service.poll_pages(&client, 9);
        assert_eq!(lock(&client.live).loadout.polling, Some(9));
        // The connection ends: the client goes, its phase stays as it was, and the snapshot says
        // there is no champ select.
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        lock(&service.inner.state).champ_select = None;
        tokio::time::timeout(Duration::from_secs(10), async {
            while lock(&client.live).loadout.polling.is_some() {
                sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("the poll ended");
        assert_eq!(
            lock(&service.inner.state).champ_select,
            None,
            "the champ select that ended is not drawn back"
        );
    }

    #[test]
    fn the_panel_wants_the_recommendation_only_while_a_plugin_is_connected() {
        let mut settings = Settings::default();
        // The rule off: only the panel wants it.
        settings.automation.loadout.apply_mine = false;
        settings.plugin.loadout_panel = true;
        assert!(!wants_loadout(&settings, Mode::Ranked, 0));
        assert!(wants_loadout(&settings, Mode::Ranked, 2));
        assert!(
            !wants_loadout(&settings, Mode::Arena, 2),
            "no runes to choose"
        );
        settings.plugin.loadout_panel = false;
        assert!(!wants_loadout(&settings, Mode::Ranked, 2));
        settings.automation.loadout.apply_mine = true;
        settings.automation.scopes.loadout = vec![Mode::Ranked];
        assert!(wants_loadout(&settings, Mode::Ranked, 0), "the rule's own");
    }

    #[tokio::test]
    async fn plugin_contexts_are_counted_as_they_come_and_go() {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        service.plugin_attached();
        service.plugin_attached();
        assert_eq!(service.plugins(), 2);
        for _ in 0..3 {
            service.plugin_detached();
        }
        assert_eq!(service.plugins(), 0, "never below none");
    }

    #[test]
    fn a_change_the_player_made_is_told_from_winers_own() {
        // The captured page is the client's temporary one for Caitlyn (51), in hand both times.
        let page: PerkPage = fixture("loadout/perks-currentpage.json");
        let mut theirs = page.clone();
        theirs.selected_perk_ids[0] = 8010;
        let none = Written::default();
        let caitlyn = Some(51);
        let change = |before: &PerkPage, now: &PerkPage, written: &Written, game_id: i64| {
            page_change((caitlyn, before), (caitlyn, now), written, game_id)
        };
        assert_eq!(change(&page, &page.clone(), &none, 9), PageChange::None);
        assert_eq!(change(&page, &theirs, &none, 9), PageChange::Players);
        let mut first = Changes::default();
        first.page_read(9, caitlyn, Some(&theirs), &none);
        assert_eq!(first.made(9, 51), None, "not read before");
        let ours = Written {
            game_id: 9,
            page: Some((theirs.id, theirs.runes().unwrap())),
            spells: Some([4, 6]),
        };
        assert_eq!(
            change(&page, &theirs, &ours, 9),
            PageChange::Winers,
            "winer wrote it"
        );
        assert_eq!(
            change(&page, &theirs, &ours, 10),
            PageChange::Players,
            "in another champ select"
        );
        assert!(!changed_spells([4, 7], [7, 4], &none, 9), "the same two");
        assert!(changed_spells([4, 7], [4, 21], &none, 9));
        assert!(!changed_spells([4, 7], [6, 4], &ours, 9), "winer set them");
    }

    /// A page of the player's own, `id`, with `perks`' first rune changed to `keystone`.
    fn own_page(id: i64, keystone: i64) -> PerkPage {
        let mut page: PerkPage = fixture("loadout/perks-currentpage.json");
        page.id = id;
        page.name = "我的强攻".into();
        page.is_temporary = false;
        page.recommendation_champion_id = 0;
        page.selected_perk_ids[0] = keystone;
        page
    }

    /// The client's temporary page made for `champion`, with `keystone` first.
    fn temporary_page(champion: i64, keystone: i64) -> PerkPage {
        let mut page: PerkPage = fixture("loadout/perks-currentpage.json");
        page.recommendation_champion_id = champion;
        page.selected_perk_ids[0] = keystone;
        page
    }

    #[test]
    fn the_clients_temporary_page_following_the_champion_in_hand_is_not_the_players() {
        let none = Written::default();
        let (jhin, ashe) = (Some(202), Some(22));
        // Made over for the next champion hovered, whichever read saw the champion change first.
        assert_eq!(
            page_change(
                (jhin, &temporary_page(202, 8005)),
                (ashe, &temporary_page(22, 8021)),
                &none,
                9
            ),
            PageChange::Clients
        );
        assert_eq!(
            page_change(
                (jhin, &temporary_page(202, 8005)),
                (jhin, &temporary_page(22, 8021)),
                &none,
                9
            ),
            PageChange::Clients,
            "the page came before the session that hands Ashe over"
        );
        assert_eq!(
            page_change(
                (ashe, &temporary_page(202, 8005)),
                (ashe, &temporary_page(22, 8021)),
                &none,
                9
            ),
            PageChange::Clients,
            "the session came first, the page was still Jhin's"
        );
        // The client's temporary page taking over from the player's own as a champion comes.
        assert_eq!(
            page_change(
                (None, &own_page(5, 8005)),
                (jhin, &temporary_page(202, 8021)),
                &none,
                9
            ),
            PageChange::Clients
        );
        // The player editing the temporary page while the champion stays.
        assert_eq!(
            page_change(
                (jhin, &temporary_page(202, 8005)),
                (jhin, &temporary_page(202, 8010)),
                &none,
                9
            ),
            PageChange::Players
        );
        // Even one the client made for another champion and did not make over: what cannot be
        // told apart is the player's, so it is left rather than written over.
        assert_eq!(
            page_change(
                (ashe, &temporary_page(202, 8005)),
                (ashe, &temporary_page(202, 8010)),
                &none,
                9
            ),
            PageChange::Players
        );
        // Pages of the player's own: theirs, whatever came with them.
        assert_eq!(
            page_change(
                (jhin, &temporary_page(202, 8005)),
                (ashe, &own_page(5, 8005)),
                &none,
                9
            ),
            PageChange::Players
        );
        assert_eq!(
            page_change(
                (jhin, &own_page(5, 8005)),
                (jhin, &own_page(6, 8005)),
                &none,
                9
            ),
            PageChange::Players,
            "another page of theirs made current"
        );
        // winer's page not named yet (a new one): any page with its runes.
        let new = Written {
            game_id: 9,
            page: Some((0, own_page(7, 8021).runes().unwrap())),
            spells: None,
        };
        assert_eq!(
            page_change(
                (jhin, &own_page(5, 8005)),
                (jhin, &own_page(7, 8021)),
                &new,
                9
            ),
            PageChange::Winers
        );
    }

    /// ARAM's champ select 9 (queue 450), the player in cell 0 handed `champion` (none for 0),
    /// with `spells`: the champion held is theirs, a swap from the bench another one.
    fn bench(champion: i64, spells: [i64; 2]) -> ChampSelectSession {
        serde_json::from_value(json!({
            "gameId": 9,
            "queueId": 450,
            "localPlayerCellId": 0,
            "benchEnabled": true,
            "myTeam": [{
                "cellId": 0,
                "championId": champion,
                "spell1Id": spells[0],
                "spell2Id": spells[1]
            }],
            "actions": []
        }))
        .unwrap()
    }

    /// Champ select 9 on the Rift with `champion` hovered (`completed` false) or locked in.
    fn pick(champion: i64, spells: [i64; 2], completed: bool) -> ChampSelectSession {
        let mut session = rift(champion, spells);
        session.actions[0][0].completed = completed;
        session.actions[0][0].is_in_progress = !completed;
        session
    }

    #[test]
    fn what_the_player_changes_counts_for_the_champion_in_hand_then() {
        let none = Written::default();
        let mut changes = Changes::default();
        // The first read of each is where things stand, not a change.
        changes.spells_read(&pick(202, [4, 7], false), &none);
        changes.page_read(9, Some(202), Some(&own_page(5, 8005)), &none);
        assert_eq!(changes.made(9, 202), None);
        // Hovering Jhin, the player takes Barrier and edits their page; locked, they keep it.
        changes.spells_read(&pick(202, [4, 21], false), &none);
        changes.page_read(9, Some(202), Some(&own_page(5, 8010)), &none);
        changes.spells_read(&pick(202, [4, 21], true), &none);
        assert_eq!(
            changes.made(9, 202),
            Some(&Made {
                page: Some((5, own_page(5, 8010).choices())),
                spells: Some([4, 21]),
            })
        );
        assert_eq!(changes.made(10, 202), None, "another champ select's");
        assert_eq!(changes.made(9, 22), None, "another champion's");

        // winer's own writes, and the client's page for the champion hovered next, are not theirs.
        let ours = Written {
            game_id: 9,
            page: Some((5, own_page(5, 8021).runes().unwrap())),
            spells: Some([4, 14]),
        };
        let mut winers = Changes::default();
        winers.spells_read(&pick(202, [4, 7], false), &ours);
        winers.spells_read(&pick(202, [4, 14], true), &ours);
        winers.page_read(9, Some(202), Some(&own_page(5, 8005)), &ours);
        winers.page_read(9, Some(202), Some(&own_page(5, 8021)), &ours);
        winers.page_read(9, Some(22), Some(&temporary_page(22, 8021)), &ours);
        assert_eq!(winers.made(9, 202), None);
        assert_eq!(winers.made(9, 22), None);

        // A spell still unset, or a page that could not be read, says nothing.
        let mut filling = Changes::default();
        filling.spells_read(&pick(202, [0, 0], false), &none);
        filling.spells_read(&pick(202, [4, 7], false), &none);
        filling.page_read(9, Some(202), Some(&own_page(5, 8005)), &none);
        filling.page_read(9, Some(202), None, &none);
        filling.page_read(9, Some(202), Some(&own_page(5, 8005)), &none);
        assert_eq!(filling.made(9, 202), None);
        // Nothing counts while no champion is in hand.
        let mut early = Changes::default();
        early.spells_read(&pick(0, [4, 7], false), &none);
        early.spells_read(&pick(0, [4, 21], false), &none);
        assert!(early.made.is_empty());
        // A new champ select starts over.
        changes.spells_read(
            &{
                let mut next = pick(202, [4, 21], false);
                next.game_id = 10;
                next
            },
            &none,
        );
        assert_eq!(changes.made(9, 202), None);
    }

    #[test]
    fn what_the_player_changes_with_no_champion_in_hand_counts_for_the_first_one_that_becomes_theirs()
     {
        let none = Written::default();
        // Blind pick, before a champion is clicked: Barrier, and another page made current.
        let mut blind = Changes::default();
        blind.spells_read(&pick(0, [4, 7], false), &none);
        blind.page_read(9, None, Some(&own_page(5, 8005)), &none);
        blind.spells_read(&pick(0, [4, 21], false), &none);
        blind.page_read(9, None, Some(&own_page(6, 8010)), &none);
        // Jhin clicked, not locked in: not theirs, so not his yet.
        blind.spells_read(&pick(202, [4, 21], false), &none);
        assert_eq!(blind.made(9, 202), None);
        blind.spells_read(&pick(202, [4, 21], true), &none);
        assert_eq!(
            blind.made(9, 202),
            Some(&Made {
                page: Some((6, own_page(6, 8010).choices())),
                spells: Some([4, 21]),
            }),
            "locked in: his"
        );

        // In ARAM only the first champion handed out takes them, not the next one from the bench,
        // and what was changed with Ashe in hand stays hers.
        let mut aram = Changes::default();
        aram.spells_read(&bench(0, [4, 7]), &none);
        aram.spells_read(&bench(0, [4, 21]), &none);
        aram.spells_read(&bench(22, [4, 21]), &none);
        aram.page_read(9, Some(22), Some(&own_page(5, 8005)), &none);
        aram.page_read(9, Some(22), Some(&own_page(5, 8010)), &none);
        aram.spells_read(&bench(202, [4, 21]), &none);
        assert_eq!(
            aram.made(9, 22),
            Some(&Made {
                page: Some((5, own_page(5, 8010).choices())),
                spells: Some([4, 21]),
            })
        );
        assert_eq!(aram.made(9, 202), None);

        // Where they changed a half with the champion in hand too, the later change stands,
        // whichever came first.
        let mut later = Changes::default();
        later.spells_read(&pick(0, [4, 7], false), &none);
        later.spells_read(&pick(0, [4, 21], false), &none);
        later.spells_read(&pick(202, [4, 14], false), &none);
        later.spells_read(&pick(202, [4, 14], true), &none);
        assert_eq!(
            later.made(9, 202).and_then(|made| made.spells),
            Some([4, 14]),
            "Ignite, taken with Jhin in hand after Barrier"
        );
        let mut earlier = Changes::default();
        earlier.spells_read(&pick(202, [4, 7], false), &none);
        earlier.spells_read(&pick(202, [4, 14], false), &none);
        earlier.spells_read(&pick(0, [4, 14], false), &none);
        earlier.spells_read(&pick(0, [4, 21], false), &none);
        earlier.spells_read(&pick(202, [4, 21], true), &none);
        assert_eq!(
            earlier.made(9, 202).and_then(|made| made.spells),
            Some([4, 21]),
            "Barrier, taken with nothing in hand after Ignite"
        );

        // What winer wrote with no champion in hand is not theirs either.
        let ours = Written {
            game_id: 9,
            page: None,
            spells: Some([4, 14]),
        };
        let mut written = Changes::default();
        written.spells_read(&pick(0, [4, 7], false), &ours);
        written.spells_read(&pick(0, [4, 14], false), &ours);
        written.spells_read(&pick(202, [4, 14], true), &ours);
        assert_eq!(written.made(9, 202), None);
    }

    #[test]
    fn what_the_player_made_stays_while_the_client_holds_it_and_goes_back_up_once_it_does_not() {
        use loadout::LoadoutOrigin::{Mine, Recommended, Yours};
        let recommended = || Plan {
            runes: Some((own_page(5, 8021).runes().unwrap(), Recommended)),
            spells: Some(([4, 14], Mine)),
        };
        let made = Made {
            page: Some((5, own_page(5, 8010).choices())),
            spells: Some([4, 21]),
        };
        let mut plan = recommended();
        let settled = settle_made(
            &mut plan,
            &made,
            Some(&own_page(5, 8010)),
            [21, 4],
            true,
            true,
        );
        assert_eq!(
            settled,
            Settled {
                kept: vec![LoadoutPart::Runes, LoadoutPart::Spells],
                page: None,
            }
        );
        assert!(plan.is_empty(), "nothing of theirs is written over");
        // A page that could not be read counts as theirs still.
        let mut plan = recommended();
        settle_made(&mut plan, &made, None, [4, 21], true, true);
        assert!(plan.runes.is_none());
        // What the rule would put up is what they made: left, and no news.
        let mut same = Plan {
            runes: Some((own_page(5, 8010).choices(), Mine)),
            spells: Some(([21, 4], Mine)),
        };
        let settled = settle_made(
            &mut same,
            &made,
            Some(&own_page(5, 8010)),
            [4, 21],
            true,
            true,
        );
        assert_eq!(settled, Settled::default());
        assert!(same.is_empty());
        // Swapped away and back (ARAM): the page and spells hold another champion's now, so what
        // they made for this one goes back up in place of the plan: their page, made current again
        // where it still holds those runes, and their two spells.
        let mut plan = recommended();
        let settled = settle_made(
            &mut plan,
            &made,
            Some(&own_page(5, 8021)),
            [4, 32],
            true,
            true,
        );
        assert_eq!(
            plan,
            Plan {
                runes: Some((own_page(5, 8010).choices(), Yours)),
                spells: Some(([4, 21], Yours)),
            }
        );
        assert_eq!(
            settled,
            Settled {
                kept: Vec::new(),
                page: Some(5),
            }
        );
        let mut moved = recommended();
        let settled = settle_made(
            &mut moved,
            &made,
            Some(&own_page(6, 8010)),
            [4, 21],
            true,
            true,
        );
        assert_eq!(
            moved.runes,
            Some((own_page(5, 8010).choices(), Yours)),
            "another page is current"
        );
        assert_eq!(settled.page, Some(5));
        // Nothing planned for a half: what they made goes back up all the same.
        let mut nothing = Plan {
            runes: None,
            spells: None,
        };
        settle_made(
            &mut nothing,
            &made,
            Some(&own_page(6, 8021)),
            [4, 32],
            true,
            true,
        );
        assert_eq!(nothing.spells, Some(([4, 21], Yours)));
        assert_eq!(nothing.runes, Some((own_page(5, 8010).choices(), Yours)));
        // A page they were still making cannot go back up: the plan's runes do, as for a half they
        // made nothing for.
        let making = Made {
            page: Some((
                5,
                RunePage {
                    perks: vec![8010],
                    ..own_page(5, 8010).choices()
                },
            )),
            spells: None,
        };
        let mut plan = recommended();
        let settled = settle_made(
            &mut plan,
            &making,
            Some(&own_page(5, 8021)),
            [4, 32],
            true,
            true,
        );
        assert_eq!(plan, recommended());
        assert_eq!(settled, Settled::default());
        // Only the halves still open: no runes where the game takes none, nor a half left as the
        // player put it up from a panel.
        let mut plan = Plan {
            runes: None,
            spells: Some(([4, 14], Mine)),
        };
        settle_made(
            &mut plan,
            &made,
            Some(&own_page(6, 8021)),
            [4, 32],
            false,
            false,
        );
        assert_eq!(
            plan,
            Plan {
                runes: None,
                spells: Some(([4, 14], Mine)),
            }
        );
    }

    // Storage.

    /// A lookup answered at `at`, or never answered (`None`).
    fn slot(at: Option<Instant>) -> BuildSlot {
        let build = Arc::new(Build::new(BuildSource::OpGg, 1, Mode::Ranked));
        Arc::new(tokio::sync::Mutex::new(at.map(|at| (at, build))))
    }

    fn key(champion: i64) -> BuildKey {
        (
            BuildSource::OpGg,
            champion,
            Mode::Ranked,
            None,
            String::new(),
        )
    }

    #[test]
    fn lookups_stay_within_their_cap_the_stale_going_first_then_the_oldest() {
        let start = Instant::now() + BUILD_TTL;
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut cache = HashMap::new();
        for champion in 0..BUILD_ENTRIES as i64 - 1 {
            cache.insert(key(champion), slot(Some(at(champion as u64))));
        }
        // Being fetched, and older than any: it stays whatever happens.
        let fetching = slot(Some(start - BUILD_TTL));
        let _held = fetching.try_lock().unwrap();
        cache.insert(key(-1), fetching.clone());

        make_room(&mut cache, at(300));
        assert_eq!(cache.len(), BUILD_ENTRIES - 1);
        assert!(!cache.contains_key(&key(0)), "the oldest answer went");
        assert!(cache.contains_key(&key(-1)) && cache.contains_key(&key(1)));

        // A stale answer and one that never came go before any fresh one.
        cache.insert(key(5), slot(Some(start - BUILD_TTL)));
        cache.insert(key(6), slot(None));
        cache.insert(key(1000), slot(Some(at(300))));
        make_room(&mut cache, at(300));
        assert_eq!(cache.len(), BUILD_ENTRIES - 2);
        assert!(!cache.contains_key(&key(5)) && !cache.contains_key(&key(6)));
        assert!(cache.contains_key(&key(1)), "no fresh answer had to go");

        assert_eq!(
            sweep_builds(&mut cache, at(300) + BUILD_TTL),
            BUILD_ENTRIES - 3,
            "every answer is past its time but the one being fetched"
        );
        assert!(cache.contains_key(&key(-1)));
    }

    #[test]
    fn a_cleanup_lets_go_of_every_answer_but_one_being_fetched() {
        let dir = tempfile::tempdir().unwrap();
        let state = LoadoutState::new(
            dir.path().join("loadout-presets.json"),
            dir.path().join("loadouts.json"),
        );
        let now = Instant::now();
        let fetching = slot(None);
        let _held = fetching.try_lock().unwrap();
        {
            let mut builds = lock(&state.builds);
            builds.insert(key(1), slot(Some(now)));
            builds.insert(key(2), slot(Some(now)));
            builds.insert(key(3), fetching.clone());
        }
        *state.patches.try_lock().unwrap() = Some((now, Arc::new(vec!["16.19".into()])));
        assert_eq!(state.entries(), 4);
        assert_eq!(state.sweep(now), 0, "nothing is past its time");
        assert_eq!(state.clear(), 3, "two answers and the patch list");
        assert_eq!(state.entries(), 1);
        assert!(lock(&state.builds).contains_key(&key(3)));
    }

    #[test]
    fn a_list_of_item_sets_the_client_will_not_take_is_full_and_says_so() {
        let refused = |status| lcu::Error::Status {
            method: Method::PUT,
            path: "/lol-item-sets/v1/item-sets/1/sets".into(),
            status,
            message: "Content length is too large".into(),
        };
        let full = item_sets_refused(refused(413));
        assert!(matches!(full, CoreError::Full(_)), "{full:?}");
        assert_eq!(
            crate::view::IpcError::from(full).code,
            crate::view::ErrorCode::Full
        );
        assert!(matches!(
            item_sets_refused(refused(500)),
            CoreError::Lcu(error) if error.status() == Some(500)
        ));
    }

    // The user's setups: items, and the 我的方案 dialog.

    fn saved_items() -> ItemBuild {
        ItemBuild {
            blocks: vec![loadout::ItemBlock {
                name: "核心装备".into(),
                items: vec![loadout::ItemCount { id: 6697, count: 1 }],
            }],
        }
    }

    /// Whether a notice that an item set failed comes within a few seconds.
    async fn item_set_failed(events: &mut tokio::sync::broadcast::Receiver<Event>) -> bool {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if let Ok(Event::Notice(notice)) = events.recv().await
                    && let NoticeKind::Failed { action, .. } = notice.kind
                    && action == "itemSet"
                {
                    break true;
                }
            }
        })
        .await
        .unwrap_or(false)
    }

    #[tokio::test]
    async fn the_items_of_the_users_setup_go_up_at_lock_in_without_the_item_set_switch() {
        let dir = tempfile::tempdir().unwrap();
        let (service, client) = (service(&dir), client(&[3120]));
        let session = locked();
        lock(&client.live).champ_select = Some(session.clone());
        // The connection the service is on: only that one writes.
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client.clone());
        let mut settings = service.settings();
        settings.automation.loadout.apply_mine = true;
        settings.automation.scopes.loadout = vec![Mode::Aram];
        settings.automation.item_sets = false;
        settings.builds.enabled = false;
        service.set_settings(settings).unwrap();
        let setup = |items| Setup {
            runes: None,
            spells: Some([4, 32]),
            items,
            saved_at: 1,
        };
        // A setup without items: nothing to write, the switch being off.
        let presets = &service.inner.loadout.presets;
        presets.put("236:aram".into(), setup(None)).unwrap();
        service.loadout_champ_select(&client, &session);
        assert_eq!(still_due(&service, &session), (false, true));

        // With items: they go up, which this client refuses.
        *lock(&service.inner.loadout.memory) = Memory::default();
        presets
            .put("236:aram".into(), setup(Some(saved_items())))
            .unwrap();
        let mut events = service.subscribe();
        service.loadout_champ_select(&client, &session);
        assert_eq!(still_due(&service, &session), (false, false));
        assert!(
            item_set_failed(&mut events).await,
            "winer tried to write them"
        );

        // The rule off for the mode: the setup's items stay where they are.
        *lock(&service.inner.loadout.memory) = Memory::default();
        let mut settings = service.settings();
        settings.automation.scopes.loadout = vec![Mode::Ranked];
        service.set_settings(settings).unwrap();
        service.loadout_champ_select(&client, &session);
        assert_eq!(still_due(&service, &session), (true, true));
    }

    #[tokio::test]
    async fn a_save_without_a_source_of_items_keeps_the_runes_and_spells_alone() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        let view = drawn(&service);
        service
            .loadout_action(target(&view), LoadoutAction::SaveMine)
            .await
            .unwrap();
        let saved = service.loadout_presets();
        assert_eq!(saved.len(), 1);
        assert_eq!(
            saved[0].key,
            PresetKey::new(202, Mode::Ranked, Some(Position::Bottom))
        );
        assert_eq!(saved[0].setup.spells, Some([4, 7]));
        assert_eq!(
            saved[0].setup.items, None,
            "no item set in the client and no numbers to make one"
        );

        // Saved again over a setup that had items: they stay, for want of new ones.
        let key = saved[0].key.key();
        service
            .inner
            .loadout
            .presets
            .update(&key, |setup| setup.items = Some(saved_items()))
            .unwrap();
        service.render(&client);
        service
            .loadout_action(target(&drawn(&service)), LoadoutAction::SaveMine)
            .await
            .unwrap();
        assert_eq!(
            service.loadout_presets()[0].setup.items,
            Some(saved_items())
        );
    }

    #[tokio::test]
    async fn a_save_in_a_lane_keeps_the_items_of_the_setup_every_lane_falls_back_to() {
        let dir = tempfile::tempdir().unwrap();
        let hovered = pick(202, [4, 7], false);
        let (service, client) = in_champ_select(&dir, &hovered);
        // Only the setup saved with no lane, with items: the panel shows it for the bottom lane.
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, None),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        service.render(&client);
        let view = drawn(&service);
        assert_eq!(
            view.mine.as_ref().and_then(|mine| mine.items.clone()),
            Some(saved_items())
        );
        // Saved for the bottom lane before winer wrote any item set: those items go along.
        service
            .loadout_action(target(&view), LoadoutAction::SaveMine)
            .await
            .unwrap();
        assert_eq!(jhins_items(&service), Some(saved_items()));

        // The same where nothing was looked up before winer's turn.
        let bottom = loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom));
        service.inner.loadout.presets.remove(&[bottom]).unwrap();
        service.render(&client);
        let view = drawn(&service);
        service
            .act_on(
                &client,
                &target(&view),
                &view,
                LoadoutAction::SaveMine,
                Looked::default(),
            )
            .await
            .unwrap();
        assert_eq!(jhins_items(&service), Some(saved_items()));
    }

    #[tokio::test]
    async fn applying_my_setup_writes_its_items_too() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: None,
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        service.render(&client);
        let view = drawn(&service);
        let done = service
            .loadout_action(target(&view), LoadoutAction::ApplyMine)
            .await;
        assert!(
            matches!(done, Err(CoreError::Lcu(_))),
            "the item sets asked for, which this client refuses: {done:?}"
        );
    }

    /// The items of Jhin's setup for the bottom lane in ranked games, as saved now.
    fn jhins_items(service: &Service) -> Option<ItemBuild> {
        let jhin = PresetKey::new(202, Mode::Ranked, Some(Position::Bottom));
        service
            .loadout_presets()
            .into_iter()
            .find(|saved| saved.key == jhin)
            .and_then(|saved| saved.setup.items)
    }

    #[tokio::test]
    async fn a_save_reads_back_the_set_winer_wrote_here_as_the_client_holds_it() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let (service, client) = in_champ_select_on_fake(&dir, &rift(202, [4, 7]), &fake);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: None,
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        service.render(&client);
        // Applied: its items go up as winer's set for Jhin, which the player edits in the client.
        let done = service
            .loadout_action(target(&drawn(&service)), LoadoutAction::ApplyMine)
            .await
            .unwrap();
        assert!(done.item_set);
        let mut sets = fake.item_sets();
        assert_eq!(sets["itemSets"][0]["uid"], "winer-202-ranked");
        sets["itemSets"][0]["blocks"] =
            json!([{"type": "改过的", "items": [{"id": "3031", "count": 1}]}]);
        fake.set_item_sets(&sets);
        service
            .loadout_action(target(&drawn(&service)), LoadoutAction::SaveMine)
            .await
            .unwrap();
        assert_eq!(
            jhins_items(&service),
            Some(ItemBuild {
                blocks: vec![loadout::ItemBlock {
                    name: "改过的".into(),
                    items: vec![loadout::ItemCount { id: 3031, count: 1 }],
                }],
            }),
            "the set as edited in the client"
        );
    }

    #[tokio::test]
    async fn a_save_takes_the_recommended_items_where_winer_wrote_only_another_lanes_set() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let (service, client) = in_champ_select_on_fake(&dir, &rift(202, [4, 7]), &fake);
        builds_from_opgg(&service);
        let top = seed_build(&service, Position::Top, &[3071]);
        let bottom = seed_build(&service, Position::Bottom, &[3031, 3094]);
        // From the build panel, winer writes Jhin's ranked set for the top lane; he plays bottom.
        service
            .write_item_set(202, Mode::Ranked, Some(Position::Top))
            .await
            .unwrap();
        assert!(fake.was_asked("PUT", FAKE_ITEM_SETS));
        service.render(&client);
        service
            .loadout_action(target(&drawn(&service)), LoadoutAction::SaveMine)
            .await
            .unwrap();
        let language = service.settings().general.language;
        assert_eq!(
            jhins_items(&service),
            Some(loadout::item_build(&bottom, language)),
            "the bottom lane's numbers, not the top lane's set in the client ({:?})",
            loadout::item_build(&top, language)
        );
    }

    #[tokio::test]
    async fn saving_again_keeps_the_items_saved_unless_winer_wrote_the_set_here() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let (service, client) = in_champ_select_on_fake(&dir, &rift(202, [4, 7]), &fake);
        builds_from_opgg(&service);
        let bottom = seed_build(&service, Position::Bottom, &[3031, 3094]);
        let jhin = PresetKey::new(202, Mode::Ranked, Some(Position::Bottom));
        let presets = &service.inner.loadout.presets;
        presets
            .put(
                jhin.key(),
                Setup {
                    runes: None,
                    spells: Some([4, 21]),
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        service.render(&client);
        // Nothing written for Jhin in this champ select: a save keeps what the setup holds, though
        // the build panel has numbers.
        service
            .loadout_action(target(&drawn(&service)), LoadoutAction::SaveMine)
            .await
            .unwrap();
        assert_eq!(jhins_items(&service), Some(saved_items()));
        service.update_loadout_preset(jhin).await.unwrap();
        assert_eq!(
            jhins_items(&service),
            Some(saved_items()),
            "taken from the client"
        );
        // A setup with no items yet takes the recommended ones.
        presets
            .update(&jhin.key(), |setup| setup.items = None)
            .unwrap();
        service.update_loadout_preset(jhin).await.unwrap();
        let language = service.settings().general.language;
        assert_eq!(
            jhins_items(&service),
            Some(loadout::item_build(&bottom, language))
        );
    }

    #[tokio::test]
    async fn a_full_list_of_item_sets_keeps_back_only_the_items_of_my_setup() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        fake.with(|answers| answers.refuse_item_sets = Some(413));
        let (service, client) = in_champ_select_on_fake(&dir, &rift(202, [4, 7]), &fake);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        service.render(&client);
        let done = service
            .loadout_action(target(&drawn(&service)), LoadoutAction::ApplyMine)
            .await;
        assert_eq!(
            done.unwrap(),
            LoadoutDone {
                runes: None,
                spells: true,
                item_set: false,
                item_sets_full: true,
                items_left: None,
            }
        );
        assert!(fake.was_asked("PATCH", MY_SELECTION), "the spells went up");
        assert!(
            fake.was_asked("PUT", FAKE_ITEM_SETS),
            "the items were tried"
        );
    }

    #[tokio::test]
    async fn back_to_recommended_writes_winers_recommended_item_set_too() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        let (service, client) = in_champ_select_on_fake(&dir, &rift(202, [4, 7]), &fake);
        builds_from_opgg(&service);
        let bottom = seed_build(&service, Position::Bottom, &[3031, 3094]);
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        service.render(&client);
        let done = service
            .loadout_action(target(&drawn(&service)), LoadoutAction::RestoreRecommended)
            .await
            .unwrap();
        assert_eq!(
            done,
            LoadoutDone {
                item_set: true,
                ..LoadoutDone::default()
            }
        );
        assert!(service.loadout_presets().is_empty(), "the setup shown went");
        let sets = fake.item_sets();
        let ours = sets["itemSets"]
            .as_array()
            .and_then(|sets| sets.iter().find(|set| set["uid"] == "winer-202-ranked"))
            .expect("winer's set for Jhin");
        let language = service.settings().general.language;
        assert_eq!(
            ItemBuild::from_set(&serde_json::value::to_raw_value(ours).unwrap()),
            Some(loadout::item_build(&bottom, language)),
            "the bottom lane's numbers, not the setup's items"
        );

        // The list of item sets full: the rest stays done, and it says so.
        fake.with(|answers| answers.refuse_item_sets = Some(413));
        service
            .inner
            .loadout
            .presets
            .put(
                loadout::preset_key(202, Mode::Ranked, Some(Position::Bottom)),
                Setup {
                    runes: None,
                    spells: Some([4, 6]),
                    items: None,
                    saved_at: 2,
                },
            )
            .unwrap();
        service.render(&client);
        let done = service
            .loadout_action(target(&drawn(&service)), LoadoutAction::RestoreRecommended)
            .await;
        assert_eq!(
            done.unwrap(),
            LoadoutDone {
                item_sets_full: true,
                ..LoadoutDone::default()
            }
        );
        assert!(service.loadout_presets().is_empty());
    }

    #[tokio::test]
    async fn back_to_recommended_says_why_it_leaves_the_item_sets_as_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let (service, _client) = in_champ_select(&dir, &rift(202, [4, 7]));
        let why = |result: Result<Arc<Build>, loadout::ItemsLeft>| result.err();
        assert_eq!(
            why(service.recommended_build(202, Mode::Ranked, None).await),
            Some(loadout::ItemsLeft::BuildsOff)
        );
        builds_from_opgg(&service);
        assert_eq!(
            why(service.recommended_build(202, Mode::Other, None).await),
            Some(loadout::ItemsLeft::NoItemSets),
            "no map an item set shows on"
        );
        assert_eq!(
            why(service
                .recommended_build(202, Mode::Ranked, Some(Position::Bottom))
                .await),
            Some(loadout::ItemsLeft::NoBuild),
            "the numbers did not answer: this client answers nothing"
        );
    }

    #[test]
    fn a_full_list_of_item_sets_fails_only_the_items_of_a_request() {
        let runes_up = LoadoutDone {
            runes: Some(PageOutcome::Written),
            spells: true,
            ..LoadoutDone::default()
        };
        let mut done = runes_up;
        took_items(&mut done, Err(CoreError::Full("HTTP 413".into()))).unwrap();
        assert_eq!(
            done,
            LoadoutDone {
                item_sets_full: true,
                ..runes_up
            },
            "the runes and spells stay up"
        );
        let mut done = runes_up;
        took_items(&mut done, Ok(())).unwrap();
        assert_eq!(
            done,
            LoadoutDone {
                item_set: true,
                ..runes_up
            }
        );
        let mut done = runes_up;
        assert!(matches!(
            took_items(&mut done, Err(CoreError::Invalid("gone".into()))),
            Err(CoreError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn a_kind_of_game_with_no_map_for_item_sets_never_takes_items() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        // The queue is of a mode winer does not know: no shop it names shows an item set.
        {
            let mut data = lock(&client.data);
            let mut catalog = data.as_deref().cloned().unwrap();
            catalog.queues[0].game_mode = "URF".into();
            *data = Some(Arc::new(catalog));
        }
        assert_eq!(queue_mode(&client, 420), Some(Mode::Other));
        let mut settings = service.settings();
        settings.automation.loadout.apply_mine = true;
        settings.automation.scopes.loadout = vec![Mode::Other];
        service.set_settings(settings).unwrap();
        // An empty recommendation in hand, as `rule_on` has one, so the views look nothing up.
        lock(&client.live).loadout.recommendation = Some((
            RecommendationKey {
                game_id: 9,
                champion: 202,
                mode: Mode::Other,
                lane: None,
                builds: service.settings().builds,
            },
            RecommendationState::Ready {
                recommendation: LoadoutRecommendation::default(),
            },
        ));
        let other = PresetKey::new(202, Mode::Other, None);
        let presets = &service.inner.loadout.presets;
        let items_only = Setup {
            runes: None,
            spells: None,
            items: Some(saved_items()),
            saved_at: 1,
        };
        presets.put(other.key(), items_only.clone()).unwrap();
        assert_eq!(service.saved_items(202, Mode::Other, None), None);

        // Locked in: no item set goes up.
        service.loadout_champ_select(&client, &session);
        assert_eq!(still_due(&service, &session), (false, true));

        // Applied from the panel: nothing asked of the client, which would have failed.
        service.render(&client);
        let view = drawn(&service);
        assert_eq!(view.mode, Mode::Other);
        let done = service
            .loadout_action(target(&view), LoadoutAction::ApplyMine)
            .await;
        assert_eq!(done.unwrap(), LoadoutDone::default());

        // Saved again: the two spells, and the items it had go.
        service
            .loadout_action(target(&drawn(&service)), LoadoutAction::SaveMine)
            .await
            .unwrap();
        let saved = |list: &[SavedSetup]| {
            list.iter()
                .find(|saved| saved.key == other)
                .map(|saved| (saved.setup.spells, saved.setup.items.clone()))
        };
        assert_eq!(
            saved(&service.loadout_presets()),
            Some((Some([4, 7]), None))
        );

        // Taken from the client again, with items put back meanwhile: they go again.
        presets
            .update(&other.key(), |setup| setup.items = Some(saved_items()))
            .unwrap();
        let list = service.update_loadout_preset(other).await.unwrap().setups;
        assert_eq!(saved(&list), Some((Some([4, 7]), None)));

        // Copied there, by what a catalog read in this run says each kind of game offers: without
        // the items, and nothing to copy where it had only those.
        service.keep_offered_spells(&offering());
        let jhin = PresetKey::new(202, Mode::Ranked, Some(Position::Bottom));
        presets
            .put(
                jhin.key(),
                Setup {
                    spells: Some([4, 14]),
                    ..items_only.clone()
                },
            )
            .unwrap();
        let list = service.copy_loadout_preset(jhin, other).unwrap();
        assert_eq!(saved(&list), Some((Some([4, 14]), None)));
        presets.put(jhin.key(), items_only).unwrap();
        assert!(matches!(
            service.copy_loadout_preset(jhin, other),
            Err(CoreError::Invalid(_))
        ));
    }

    fn precision() -> RunePage {
        RunePage {
            primary_style: 8000,
            sub_style: 8100,
            perks: vec![8005, 8009, 9103, 8014, 8139, 8135, 5005, 5008, 5001],
        }
    }

    /// A catalog's spells for each kind of game the rule sets up: Smite (11) and Teleport (12) on
    /// the Rift, Snowball (32) in the two ARAMs.
    fn offering() -> GameData {
        let rift = [1, 3, 4, 6, 7, 11, 12, 14, 21];
        let aram = [1, 3, 4, 6, 7, 13, 14, 21, 32];
        GameData {
            mode_spells: [
                (Mode::Ranked, &rift),
                (Mode::Normal, &rift),
                (Mode::Other, &rift),
                (Mode::Aram, &aram),
                (Mode::Hextech, &aram),
            ]
            .into_iter()
            .map(|(mode, spells)| ModeSpells {
                mode,
                spells: spells.to_vec(),
            })
            .collect(),
            ..GameData::default()
        }
    }

    #[tokio::test]
    async fn the_users_setups_are_deleted_copied_and_given_other_spells_one_by_one() {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        let presets = &service.inner.loadout.presets;
        let jhin = PresetKey::new(202, Mode::Ranked, Some(Position::Bottom));
        let setup = Setup {
            runes: Some(precision()),
            spells: Some([4, 11]),
            items: Some(saved_items()),
            saved_at: 1,
        };
        presets.put(jhin.key(), setup.clone()).unwrap();
        presets
            .put(
                "22:aram".into(),
                Setup {
                    items: None,
                    ..setup.clone()
                },
            )
            .unwrap();

        // Spells go to another kind of game, or are changed, only once winer knows what it
        // offers: no client has been connected in this run yet.
        let aram = PresetKey::new(202, Mode::Aram, None);
        assert!(matches!(
            service.copy_loadout_preset(jhin, aram),
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service.set_loadout_preset_spells(jhin, [12, 4]),
            Err(CoreError::NotConnected)
        ));
        // A client was connected earlier in this run: what its catalog said still counts, and a
        // catalog read later while a client was still starting up, its lists empty, leaves it.
        service.keep_offered_spells(&offering());
        service.keep_offered_spells(&GameData::default());
        // Copied: to ARAM without Smite, which it does not offer; to Hextech ARAM without runes.
        let list = service.copy_loadout_preset(jhin, aram).unwrap();
        let copied = list.iter().find(|saved| saved.key == aram).unwrap();
        assert_eq!(copied.setup.runes, setup.runes);
        assert_eq!(copied.setup.spells, None, "Smite stays behind");
        assert!(copied.setup.saved_at > 1, "saved now");
        let hextech = PresetKey::new(202, Mode::Hextech, None);
        let list = service.copy_loadout_preset(jhin, hextech).unwrap();
        let hextech_runes = list
            .iter()
            .find(|saved| saved.key == hextech)
            .map(|saved| saved.setup.runes.clone());
        assert_eq!(hextech_runes, Some(None));
        // Another lane of the same kind of game, then onto that one again: it is replaced.
        let top = PresetKey::new(202, Mode::Ranked, Some(Position::Top));
        assert_eq!(service.copy_loadout_preset(jhin, top).unwrap().len(), 5);
        assert_eq!(service.copy_loadout_preset(aram, top).unwrap().len(), 5);
        for wrong in [jhin, PresetKey::new(202, Mode::Arena, None)] {
            assert!(matches!(
                service.copy_loadout_preset(jhin, wrong),
                Err(CoreError::Invalid(_))
            ));
        }
        assert!(matches!(
            service.copy_loadout_preset(PresetKey::new(1, Mode::Ranked, None), top),
            Err(CoreError::Stale(_))
        ));

        // Other spells: two different ones.
        for wrong in [[4, 4], [0, 4], [-1, 7]] {
            assert!(matches!(
                service.set_loadout_preset_spells(jhin, wrong),
                Err(CoreError::Invalid(_))
            ));
        }
        let list = service.set_loadout_preset_spells(jhin, [12, 4]).unwrap();
        let spells = list
            .iter()
            .find(|saved| saved.key == jhin)
            .and_then(|saved| saved.setup.spells);
        assert_eq!(spells, Some([12, 4]));
        assert!(matches!(
            service.set_loadout_preset_spells(PresetKey::new(1, Mode::Ranked, None), [4, 7]),
            Err(CoreError::Stale(_))
        ));

        // Deleted: only that one.
        let list = service.delete_loadout_preset(top).unwrap();
        assert_eq!(list.len(), 4);
        assert!(list.iter().all(|saved| saved.key != top));
        assert!(matches!(
            service.delete_loadout_preset(top),
            Err(CoreError::Stale(_))
        ));
        assert_eq!(service.loadout_summary().presets, 4);
    }

    #[tokio::test]
    async fn the_spells_a_kind_of_game_does_not_offer_are_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 7]);
        let (service, client) = in_champ_select(&dir, &session);
        {
            let mut data = lock(&client.data);
            let mut catalog = data.as_deref().cloned().unwrap();
            catalog.mode_spells = vec![
                crate::view::ModeSpells {
                    mode: Mode::Ranked,
                    spells: vec![1, 3, 4, 6, 7, 11, 12, 14, 21],
                },
                crate::view::ModeSpells {
                    mode: Mode::Aram,
                    spells: vec![1, 3, 4, 6, 7, 13, 14, 21, 32],
                },
            ];
            *data = Some(Arc::new(catalog));
        }
        let jungle = PresetKey::new(202, Mode::Ranked, Some(Position::Jungle));
        service
            .inner
            .loadout
            .presets
            .put(
                jungle.key(),
                Setup {
                    runes: None,
                    spells: Some([11, 4]),
                    items: Some(saved_items()),
                    saved_at: 1,
                },
            )
            .unwrap();
        let aram = PresetKey::new(202, Mode::Aram, None);
        let list = service.copy_loadout_preset(jungle, aram).unwrap();
        let copied = &list.iter().find(|saved| saved.key == aram).unwrap().setup;
        assert_eq!(copied.spells, None, "Smite stays behind");
        assert_eq!(copied.items, Some(saved_items()));
        assert!(matches!(
            service.set_loadout_preset_spells(aram, [11, 4]),
            Err(CoreError::Invalid(_))
        ));
        assert!(service.set_loadout_preset_spells(aram, [4, 32]).is_ok());
    }

    #[tokio::test]
    async fn an_update_says_whether_it_took_the_runes() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLcu::start();
        fake.with(|answers| {
            answers.pages = vec![page_json(10, "我的征服者", &runes_with(8010))];
            answers.current = Some(10);
        });
        let (service, _client) = in_champ_select_on_fake(&dir, &rift(202, [4, 21]), &fake);
        let jhin = PresetKey::new(202, Mode::Ranked, Some(Position::Bottom));
        service
            .inner
            .loadout
            .presets
            .put(
                jhin.key(),
                Setup {
                    runes: Some(precision()),
                    spells: Some([4, 7]),
                    items: None,
                    saved_at: 1,
                },
            )
            .unwrap();
        // A full page: its runes go in, with the spells.
        let updated = service.update_loadout_preset(jhin).await.unwrap();
        assert!(updated.runes && updated.spells);
        assert_eq!(updated.setups[0].setup.runes, Some(runes_with(8010)));
        assert_eq!(updated.setups[0].setup.spells, Some([4, 21]));
        // A page still being made: the runes saved stay, and the answer says so.
        fake.with(|answers| answers.pages[0]["selectedPerkIds"] = json!([8005]));
        let updated = service.update_loadout_preset(jhin).await.unwrap();
        assert!(!updated.runes && updated.spells);
        assert_eq!(updated.setups[0].setup.runes, Some(runes_with(8010)));
    }

    #[tokio::test]
    async fn a_setup_is_taken_from_the_client_only_with_its_champion_in_hand_in_its_kind_of_game() {
        let dir = tempfile::tempdir().unwrap();
        let jhin = PresetKey::new(202, Mode::Ranked, Some(Position::Bottom));
        assert!(matches!(
            service(&dir).update_loadout_preset(jhin).await,
            Err(CoreError::NotConnected)
        ));

        let dir = tempfile::tempdir().unwrap();
        let session = rift(202, [4, 21]);
        let (service, _client) = in_champ_select(&dir, &session);
        let saved = Setup {
            runes: Some(precision()),
            spells: Some([4, 7]),
            items: Some(saved_items()),
            saved_at: 1,
        };
        service
            .inner
            .loadout
            .presets
            .put(jhin.key(), saved)
            .unwrap();
        assert!(
            matches!(
                service
                    .update_loadout_preset(PresetKey::new(202, Mode::Ranked, None))
                    .await,
                Err(CoreError::Stale(_))
            ),
            "no setup there"
        );
        let answer = service.update_loadout_preset(jhin).await.unwrap();
        assert!(
            !answer.runes && answer.spells,
            "the page did not read: the spells only"
        );
        let list = answer.setups;
        let updated = &list[0].setup;
        assert_eq!(updated.spells, Some([4, 21]), "the spells held now");
        assert_eq!(
            updated.runes,
            Some(precision()),
            "the page did not read: the saved runes stay"
        );
        assert_eq!(
            updated.items,
            Some(saved_items()),
            "no item set nor numbers: the saved items stay"
        );
        assert!(updated.saved_at > 1);

        for other in [
            PresetKey::new(22, Mode::Ranked, Some(Position::Bottom)),
            PresetKey::new(202, Mode::Normal, Some(Position::Bottom)),
        ] {
            service
                .inner
                .loadout
                .presets
                .put(other.key(), list[0].setup.clone())
                .unwrap();
            assert!(matches!(
                service.update_loadout_preset(other).await,
                Err(CoreError::Stale(_))
            ));
        }
        lock(&service.inner.state).phase = Phase::InProgress;
        assert!(matches!(
            service.update_loadout_preset(jhin).await,
            Err(CoreError::Busy(_))
        ));
    }
}
