//! The Comebacks and Phrases pages' side of the service (`crate::comeback`): what a press of their
//! shortcuts does now, a line or a quick phrase posted in champ select's chat, and the library
//! downloaded on the user's request, kept in a file of its own beside the settings.

use std::{
    collections::VecDeque,
    future::Future,
    io,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use lcu::Lcu;
use tracing::{info, warn};

use super::{CHAMP_SELECT, Client, CoreError, Service, champ_select_chat, lock, say};
use crate::{
    callout,
    comeback::{self, ComebackPress, Library, Memory, PhrasePress, TradeEvent},
    model::{ChampSelectSession, Conversation},
    settings::{Audience, CalloutDelivery, write_atomic},
    view::{
        ComebackLibrary, ComebackLibraryLines, ComebackLibrarySaved, NoticeKind, Phase,
        PhraseTrigger, PostGameSkip,
    },
};

/// What the service keeps for the Comebacks and Phrases pages: what went out last, the library,
/// and champ select's posts in their order.
pub(super) struct ComebackState {
    memory: Mutex<Memory>,
    library: LibraryStore,
    /// Downloading, editing and removing the library, one at a time.
    library_work: tokio::sync::Mutex<()>,
    /// Champ select's posts, one at a time (`Service::post_spaced`): a spaced one checks the
    /// spacing again once it holds this, so two cannot both pass it while one is in flight.
    chat: tokio::sync::Mutex<()>,
    /// The messages trades send (`TradeRule`), in the order their events were seen, and whether a
    /// task is posting them.
    trade_queue: Mutex<(VecDeque<TradeMessage>, bool)>,
}

impl ComebackState {
    /// The library lives in `path` (`comeback-library.json` beside the settings).
    pub(super) fn new(path: PathBuf) -> Self {
        Self {
            memory: Mutex::new(Memory::default()),
            library: LibraryStore {
                path,
                loaded: Mutex::new(None),
            },
            library_work: tokio::sync::Mutex::new(()),
            chat: tokio::sync::Mutex::new(()),
            trade_queue: Mutex::new((VecDeque::new(), false)),
        }
    }
}

/// A message a trade sends, its text written when its event was seen: the champ select may have
/// moved on by the time it goes out.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TradeMessage {
    game_id: i64,
    text: String,
    trigger: PhraseTrigger,
}

/// What came of a spaced post in champ select's chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spaced {
    Sent,
    /// Within the spacing (`comeback::spacing`) of the last line that went out: nothing was
    /// posted, and this much of the spacing is left.
    TooSoon(Duration),
}

/// How a post in champ select's chat counts against the spacing.
#[derive(Clone, Copy, Debug)]
enum Spacing<'a> {
    /// The board's menu: one at a time with the others, but it neither waits nor counts.
    Apart,
    /// A shortcut's or a trade's: nothing within the spacing; once it went out it starts the
    /// spacing, and a comeback's line (`Some`) is the one the next press does not repeat.
    Kept(Option<&'a str>),
}

/// Why the library's lines cannot be listed or edited.
fn no_library() -> CoreError {
    CoreError::Invalid("no library is downloaded".into())
}

/// The downloaded library's file, read on first use and kept in memory.
struct LibraryStore {
    path: PathBuf,
    /// `None` until the file was read; then the library, or `None` inside where there is none.
    loaded: Mutex<Option<Option<Arc<Library>>>>,
}

impl LibraryStore {
    fn get(&self) -> Option<Arc<Library>> {
        let mut loaded = lock(&self.loaded);
        if let Some(library) = &*loaded {
            return library.clone();
        }
        let library = match std::fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice::<Library>(&bytes) {
                Ok(library) => Some(Arc::new(library)),
                Err(error) => {
                    warn!(%error, "the downloaded library is unreadable; it counts as none");
                    None
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                warn!(%error, "the downloaded library could not be read");
                None
            }
        };
        *loaded = Some(library.clone());
        library
    }

    fn put(&self, library: Library) -> Result<Arc<Library>, CoreError> {
        let bytes =
            serde_json::to_vec(&library).map_err(|error| CoreError::Io(io::Error::other(error)))?;
        let mut loaded = lock(&self.loaded);
        write_atomic(&self.path, &bytes)?;
        let library = Arc::new(library);
        *loaded = Some(Some(library.clone()));
        Ok(library)
    }

    fn remove(&self) -> Result<(), CoreError> {
        let mut loaded = lock(&self.loaded);
        match std::fs::remove_file(&self.path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        *loaded = Some(None);
        Ok(())
    }
}

/// The client's side of posting in champ select's chat; the tests use one of their own.
pub(super) trait ChampSelectChat {
    /// The game id of the champ select the client holds now; `None` outside one.
    fn game_id(&self) -> impl Future<Output = Result<Option<i64>, CoreError>> + Send;
    /// Champ select's chat room, once it is open.
    fn room(&self) -> impl Future<Output = Result<Option<String>, CoreError>> + Send;
    /// Posts `body` in `room` as one message to the team.
    fn post(&self, room: &str, body: &str) -> impl Future<Output = Result<(), CoreError>> + Send;
}

pub(super) struct LcuChat<'a>(pub &'a Lcu);

impl ChampSelectChat for LcuChat<'_> {
    async fn game_id(&self) -> Result<Option<i64>, CoreError> {
        match self.0.get::<ChampSelectSession>(CHAMP_SELECT).await {
            Ok(session) => Ok(Some(session.game_id)),
            Err(error) if error.is_not_found() => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    async fn room(&self) -> Result<Option<String>, CoreError> {
        champ_select_chat(self.0).await
    }

    async fn post(&self, room: &str, body: &str) -> Result<(), CoreError> {
        say(
            self.0,
            room,
            &[body.to_owned()],
            Audience::Team,
            CalloutDelivery::Block,
        )
        .await
    }
}

/// The end-of-game screen's chat (赛后喊话).
pub(super) trait PostGameChat {
    /// The chat rooms the client has open now (`/lol-chat/v1/conversations`).
    fn rooms(&self) -> impl Future<Output = Result<Vec<Conversation>, CoreError>> + Send;
    /// Posts `body` in `room` as one message.
    fn post(&self, room: &str, body: &str) -> impl Future<Output = Result<(), CoreError>> + Send;
}

pub(super) struct LcuPostGame<'a>(pub &'a Lcu);

impl PostGameChat for LcuPostGame<'_> {
    async fn rooms(&self) -> Result<Vec<Conversation>, CoreError> {
        Ok(self.0.get("/lol-chat/v1/conversations").await?)
    }

    async fn post(&self, room: &str, body: &str) -> Result<(), CoreError> {
        say(
            self.0,
            room,
            &[body.to_owned()],
            Audience::Team,
            CalloutDelivery::Block,
        )
        .await
    }
}

/// The type of the end-of-game screen's chat room among `/lol-chat/v1/conversations` (the client's
/// own name for it; not yet seen on the Chinese servers, so a press that finds none logs the types
/// it found).
const POST_GAME_ROOM: &str = "postGame";

/// Posts `body` in the chat of champ select `game_id` and nowhere else. The client is asked which
/// champ select it holds before the room is looked up and again after, so a champ select that ended
/// while the room was looked up, and one that began meanwhile, get nothing (`Invalid`).
pub(super) async fn post_to(
    chat: &impl ChampSelectChat,
    game_id: i64,
    body: &str,
) -> Result<(), CoreError> {
    let over = || CoreError::Invalid("that champ select is over".into());
    if chat.game_id().await? != Some(game_id) {
        return Err(over());
    }
    let room = chat
        .room()
        .await?
        .ok_or_else(|| CoreError::Invalid("champ select chat is not open".into()))?;
    if chat.game_id().await? != Some(game_id) {
        return Err(over());
    }
    chat.post(&room, body).await
}

/// Now, by the runtime's clock: the system's, except in a test that pauses it.
fn now() -> Instant {
    tokio::time::Instant::now().into_std()
}

/// A random number for [`comeback::pick`]; the clock stands in should the system have none.
fn random() -> u64 {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_ok() {
        u64::from_le_bytes(bytes)
    } else {
        u64::try_from(super::now_ms()).unwrap_or_default()
    }
}

impl Service {
    /// What a press of the Comebacks page's team shortcut (`all` false) or all-chat shortcut does
    /// now (`comeback::press`), from the phase, champ select's game id and the settings as saved,
    /// against the last line that went out. The shell acts on it: champ select's line goes out
    /// through [`Self::send_comeback`], the game's is typed by the shell, which then tells
    /// [`Self::comeback_went_out`]. A press itself remembers nothing: one that sends nothing neither
    /// starts the spacing nor changes the line not to repeat.
    pub fn comeback_press(&self, all: bool) -> ComebackPress {
        let rule = self.settings().comeback;
        let (phase, champ_select) = {
            let state = lock(&self.inner.state);
            (
                state.phase,
                state.champ_select.as_ref().map(|view| view.game_id),
            )
        };
        let library = if rule.library.enabled {
            self.inner.comeback.library.get()
        } else {
            None
        };
        let pool = comeback::pool(&rule, library.as_deref());
        let memory = lock(&self.inner.comeback.memory).clone();
        comeback::press(
            phase,
            champ_select,
            &rule,
            all,
            &pool,
            &memory,
            Instant::now(),
            random(),
        )
    }

    /// `line` reached the chat, whole or in part, just now: the next press does not repeat it, nor
    /// follow within the spacing ([`Self::comeback_spacing`]).
    pub fn comeback_went_out(&self, line: &str) {
        let mut memory = lock(&self.inner.comeback.memory);
        memory.last = Some(line.to_owned());
        memory.sent_at = Some(Instant::now());
    }

    /// Posts `line` in the chat of champ select `game_id` as one message, as the callout's 发送到队伍
    /// does, and nowhere else (`post_to`), unless the spacing has started again meanwhile (another
    /// post went out since the press was decided); a line that went out is remembered.
    pub async fn send_comeback(&self, line: String, game_id: i64) -> Result<Spaced, CoreError> {
        let client = self.client()?;
        self.post_spaced(
            &LcuChat(&client.lcu),
            game_id,
            &line,
            Spacing::Kept(Some(&line)),
        )
        .await
    }

    /// What a press of the quick message whose combination is `shortcut` does now
    /// (`comeback::message_press`), from the phase, champ select's game id and the settings as
    /// saved, against the last line that went out, with the message's number (from 1). The message
    /// is found by its combination, which no two share, never by its place: a press that crosses
    /// an edit sends the message it was for, or nothing once that one is gone. The shell acts on it
    /// as on a comeback's: champ select's message goes out through [`Self::send_message`], the
    /// game's is typed by the shell, which then tells [`Self::message_went_out`].
    pub fn message_press(&self, shortcut: &str) -> (Option<u8>, ComebackPress) {
        let rule = self.settings().comeback;
        let index = rule
            .messages
            .iter()
            .position(|message| message.hotkey.as_deref() == Some(shortcut));
        let (phase, champ_select) = {
            let state = lock(&self.inner.state);
            (
                state.phase,
                state.champ_select.as_ref().map(|view| view.game_id),
            )
        };
        let memory = lock(&self.inner.comeback.memory).clone();
        let press = comeback::message_press(
            phase,
            champ_select,
            &rule,
            index.unwrap_or(usize::MAX),
            &memory,
            Instant::now(),
        );
        (index.and_then(|index| u8::try_from(index + 1).ok()), press)
    }

    /// A quick message reached the game's chat, whole or in part, just now: nothing follows within
    /// the spacing. It is no random line, so the one not to repeat stays as it was.
    pub fn message_went_out(&self) {
        lock(&self.inner.comeback.memory).sent_at = Some(Instant::now());
    }

    /// Posts quick message `line` in the chat of champ select `game_id` as one message, and nowhere
    /// else (`post_to`), unless the spacing has started again meanwhile; one that went out starts
    /// it.
    pub async fn send_message(&self, line: String, game_id: i64) -> Result<Spaced, CoreError> {
        let client = self.client()?;
        self.send_message_through(&LcuChat(&client.lcu), &line, game_id)
            .await
    }

    async fn send_message_through(
        &self,
        chat: &impl ChampSelectChat,
        line: &str,
        game_id: i64,
    ) -> Result<Spaced, CoreError> {
        let spaced = self
            .post_spaced(chat, game_id, line, Spacing::Kept(None))
            .await?;
        if spaced == Spaced::Sent {
            info!("sent a quick message by its shortcut");
        }
        Ok(spaced)
    }

    /// A press of the post-game shortcut (赛后喊话): the user's sentences, in order, each its own
    /// message in the end-of-game screen's chat, as one burst. Nothing goes without a sentence,
    /// off that screen (its honour vote included, `PreEndOfGame`), or before its chat opens; what
    /// came of it is the returned notice, for the activity feed.
    pub async fn send_post_game(&self) -> NoticeKind {
        let skipped = |reason| NoticeKind::PostGameSkipped { reason };
        let rule = self.settings().comeback.post_game;
        let (lines, gap) = (
            rule.lines,
            Duration::from_millis(u64::from(rule.interval_ms)),
        );
        if lines.is_empty() {
            return skipped(PostGameSkip::NoLines);
        }
        if !matches!(self.phase(), Phase::PreEndOfGame | Phase::EndOfGame) {
            return skipped(PostGameSkip::NotNow);
        }
        let Ok(client) = self.client() else {
            return skipped(PostGameSkip::NotNow);
        };
        self.post_game_through(&LcuPostGame(&client.lcu), &lines, gap)
            .await
    }

    /// Posts `lines` in `chat`'s end-of-game room, one at a time behind any other chat post
    /// (`ComebackState::chat`), `gap` apart; a refusal stops the rest.
    pub(super) async fn post_game_through(
        &self,
        chat: &impl PostGameChat,
        lines: &[String],
        gap: Duration,
    ) -> NoticeKind {
        let total = u32::try_from(lines.len()).unwrap_or(u32::MAX);
        let _turn = self.inner.comeback.chat.lock().await;
        let rooms = match chat.rooms().await {
            Ok(rooms) => rooms,
            Err(error) => {
                warn!(%error, "post-game sentences: the chat rooms are unavailable");
                return NoticeKind::PostGameStopped { sent: 0, total };
            }
        };
        let Some(room) = rooms
            .iter()
            .find(|room| room.kind.eq_ignore_ascii_case(POST_GAME_ROOM))
        else {
            let kinds: Vec<&str> = rooms.iter().map(|room| room.kind.as_str()).collect();
            info!(
                ?kinds,
                "post-game sentences: no end-of-game chat room among these"
            );
            return NoticeKind::PostGameSkipped {
                reason: PostGameSkip::NoChat,
            };
        };
        for (sent, line) in lines.iter().enumerate() {
            if sent > 0 {
                tokio::time::sleep(gap).await;
            }
            if let Err(error) = chat.post(&room.id, line).await {
                warn!(%error, sent, total, "post-game sentences: the client refused one");
                return NoticeKind::PostGameStopped {
                    sent: u32::try_from(sent).unwrap_or(u32::MAX),
                    total,
                };
            }
        }
        info!(lines = total, "sent the post-game sentences");
        NoticeKind::PostGameSent { lines: total }
    }

    /// What a press of the quick phrase's shortcut does now (`comeback::phrase_press`), from the
    /// phase and champ select's session as the client last sent it, its trades among it. The shell
    /// sends the phrase through [`Self::send_phrase_by_shortcut`].
    pub fn phrase_press(&self) -> PhrasePress {
        let phase = lock(&self.inner.state).phase;
        let session = self
            .client()
            .ok()
            .and_then(|client| lock(&client.live).champ_select.clone());
        let memory = lock(&self.inner.comeback.memory).clone();
        comeback::phrase_press(
            phase,
            session.as_ref(),
            &memory,
            Instant::now(),
            self.comeback_spacing(),
        )
    }

    /// The least time between two lines of the Quick chat page's shortcuts and a trade's messages
    /// now (`comeback::spacing`): 3 s, or the custom spacing's interval while it is on. A too-soon
    /// skip names it.
    pub fn comeback_spacing(&self) -> Duration {
        comeback::spacing(&self.settings().comeback)
    }

    /// Posts the first quick phrase for the teammate in cell `cell_id` of champ select `game_id`,
    /// as its shortcut does: behind the spacing, which a phrase that went out starts again.
    pub async fn send_phrase_by_shortcut(
        &self,
        game_id: i64,
        cell_id: i64,
    ) -> Result<Spaced, CoreError> {
        let client = self.client()?;
        let text = self.render_phrase(0, game_id, cell_id)?;
        let spaced = self
            .post_spaced(&LcuChat(&client.lcu), game_id, &text, Spacing::Kept(None))
            .await?;
        if spaced == Spaced::Sent {
            info!("sent a quick phrase by its shortcut");
        }
        Ok(spaced)
    }

    /// Sends quick phrase `index` (`comeback::phrases`) to champ select's chat for the teammate in
    /// cell `cell_id` of champ select `game_id`: their seat and champion filled in. Refused outside
    /// champ select (`Busy`), and for another champ select, the user's own cell or a cell not of
    /// the user's team (`Invalid`): a menu left open from an earlier champ select sends nothing.
    /// It waits for any other post to go first, and is not spaced. Returns the message sent.
    pub async fn send_phrase(
        &self,
        index: usize,
        game_id: i64,
        cell_id: i64,
    ) -> Result<String, CoreError> {
        let client = self.client()?;
        let text = self.render_phrase(index, game_id, cell_id)?;
        self.post_spaced(&LcuChat(&client.lcu), game_id, &text, Spacing::Apart)
            .await?;
        info!(index, "sent a quick phrase");
        Ok(text)
    }

    /// Posts `text` in the chat of champ select `game_id` (`post_to`), one post at a time
    /// (`ComebackState::chat`). A `Kept` post checks the spacing once it holds its turn, and only
    /// one that went out starts the spacing again (and, for a comeback, becomes the line not to
    /// repeat).
    async fn post_spaced(
        &self,
        chat: &impl ChampSelectChat,
        game_id: i64,
        text: &str,
        spacing: Spacing<'_>,
    ) -> Result<Spaced, CoreError> {
        let _turn = self.inner.comeback.chat.lock().await;
        let Spacing::Kept(line) = spacing else {
            post_to(chat, game_id, text).await?;
            return Ok(Spaced::Sent);
        };
        if let Some(left) = self.spacing_left(now()) {
            return Ok(Spaced::TooSoon(left));
        }
        post_to(chat, game_id, text).await?;
        let mut memory = lock(&self.inner.comeback.memory);
        memory.sent_at = Some(now());
        if let Some(line) = line {
            memory.last = Some(line.to_owned());
        }
        Ok(Spaced::Sent)
    }

    /// How much of the spacing ([`Self::comeback_spacing`]) is left at `now` since the last line
    /// that went out.
    fn spacing_left(&self, now: Instant) -> Option<Duration> {
        let spacing = self.comeback_spacing();
        let sent_at = lock(&self.inner.comeback.memory).sent_at?;
        spacing
            .checked_sub(now.saturating_duration_since(sent_at))
            .filter(|left| !left.is_zero())
    }

    /// What the trades of `session` did (`comeback::trade_events`), and the messages the rule
    /// sends for it, queued in the order seen ([`Self::trade_messages`]).
    pub(super) fn trade_phrases(&self, client: &Client, session: &ChampSelectSession) {
        for message in self.trade_messages(client, session) {
            if self.enqueue_trade_message(message) {
                let service = self.clone();
                self.spawn(async move { service.post_trade_messages().await });
            }
        }
    }

    /// The messages the trades of `session` send under the rule (`TradeRule`): each written now,
    /// from this session's view, `{champion}` the champion asked for. The events are followed
    /// whatever the switches say, so a switch turned on later sends nothing for an earlier ask.
    fn trade_messages(&self, client: &Client, session: &ChampSelectSession) -> Vec<TradeMessage> {
        let events = comeback::trade_events(&mut lock(&client.live).trade_watch, session);
        if events.is_empty() {
            return Vec::new();
        }
        let settings = self.settings();
        let (rule, language) = (&settings.comeback, settings.general.language);
        let mut messages = Vec::new();
        for event in events {
            let (trigger, template, cell_id, theirs) = match event {
                TradeEvent::Asked { cell_id, theirs } if rule.trade.on_ask => {
                    let Some(first) = comeback::phrases(rule, language).into_iter().next() else {
                        continue;
                    };
                    (PhraseTrigger::Asked, first, cell_id, theirs)
                }
                TradeEvent::Done { cell_id, theirs } if rule.trade.on_done => (
                    PhraseTrigger::Done,
                    comeback::thanks(rule, language),
                    cell_id,
                    theirs,
                ),
                _ => continue,
            };
            match self.render_for(&template, session.game_id, cell_id, Some(theirs)) {
                Ok(text) => messages.push(TradeMessage {
                    game_id: session.game_id,
                    text,
                    trigger,
                }),
                Err(error) => warn!(%error, ?trigger, "a trade's message was not written"),
            }
        }
        messages
    }

    /// Puts `message` behind the others; whether no task posts them yet, so one must start.
    fn enqueue_trade_message(&self, message: TradeMessage) -> bool {
        let mut queue = lock(&self.inner.comeback.trade_queue);
        queue.0.push_back(message);
        !std::mem::replace(&mut queue.1, true)
    }

    /// The next queued trade message; `None` once the queue is empty, which also marks that no task
    /// posts them any more.
    fn next_trade_message(&self) -> Option<TradeMessage> {
        let mut queue = lock(&self.inner.comeback.trade_queue);
        let next = queue.0.pop_front();
        if next.is_none() {
            queue.1 = false;
        }
        next
    }

    /// Posts the queued trade messages one after another, in their order, each waiting out the
    /// spacing rather than being dropped: it is the only one for that teammate. A champ select
    /// that ended meanwhile gets nothing (`post_to` checks its game id).
    async fn post_trade_messages(&self) {
        while let Some(message) = self.next_trade_message() {
            let notice = match self.client() {
                Ok(client) => {
                    self.post_trade_message(&LcuChat(&client.lcu), &message)
                        .await
                }
                Err(error) => NoticeKind::Failed {
                    action: "phrase".into(),
                    message: error.to_string(),
                },
            };
            self.report(notice);
        }
    }

    /// Posts one trade message through `chat`, waiting out the spacing; what came of it.
    async fn post_trade_message(
        &self,
        chat: &impl ChampSelectChat,
        message: &TradeMessage,
    ) -> NoticeKind {
        loop {
            match self
                .post_spaced(chat, message.game_id, &message.text, Spacing::Kept(None))
                .await
            {
                Ok(Spaced::Sent) => {
                    info!(trigger = ?message.trigger, "sent a trade's message");
                    return NoticeKind::PhraseSent {
                        trigger: message.trigger,
                    };
                }
                Ok(Spaced::TooSoon(left)) => tokio::time::sleep(left).await,
                Err(error) => {
                    return NoticeKind::Failed {
                        action: "phrase".into(),
                        message: error.to_string(),
                    };
                }
            }
        }
    }

    /// The text quick phrase `index` reads for cell `cell_id` of champ select `game_id`.
    fn render_phrase(&self, index: usize, game_id: i64, cell_id: i64) -> Result<String, CoreError> {
        let settings = self.settings();
        let phrases = comeback::phrases(&settings.comeback, settings.general.language);
        let template = phrases
            .get(index)
            .ok_or_else(|| CoreError::Invalid("no such quick phrase".into()))?;
        self.render_for(template, game_id, cell_id, None)
    }

    /// `template` filled in for the teammate in cell `cell_id` of champ select `game_id`, from the
    /// view held now: their seat and name, and `champion`'s name, or the one they hold for `None`.
    /// Refused outside champ select (`Busy`), and for another champ select, the user's own cell or
    /// a cell not of the user's team (`Invalid`).
    fn render_for(
        &self,
        template: &str,
        game_id: i64,
        cell_id: i64,
        champion: Option<i64>,
    ) -> Result<String, CoreError> {
        let (phase, view) = {
            let state = lock(&self.inner.state);
            (state.phase, state.champ_select.clone())
        };
        let view = view
            .filter(|_| phase == Phase::ChampSelect)
            .ok_or_else(|| CoreError::Busy("not in champ select".into()))?;
        if view.game_id != game_id {
            return Err(CoreError::Invalid("that champ select is over".into()));
        }
        let (number, seat) = view
            .my_team
            .iter()
            .enumerate()
            .find(|(_, seat)| seat.cell_id == Some(cell_id))
            .ok_or_else(|| CoreError::Invalid("no teammate sits in that cell".into()))?;
        if seat.is_self {
            return Err(CoreError::Invalid("that seat is the user's own".into()));
        }
        let language = self.settings().general.language;
        let champion_id = champion.unwrap_or(seat.champion_id);
        let champion = self
            .game_data()
            .and_then(|data| {
                data.champions
                    .iter()
                    .find(|champion| champion.id == champion_id)
                    .map(|champion| champion.short_name.clone())
            })
            .unwrap_or_default();
        let name = seat
            .name
            .as_ref()
            .map(|name| name.game_name.clone())
            .unwrap_or_default();
        Ok(comeback::phrase(
            template,
            &callout::seat_label(number + 1, language),
            &champion,
            &name,
        ))
    }

    /// The connected client's process id, for the shell's check of the rights a game it starts
    /// will have.
    pub fn client_pid(&self) -> Option<u32> {
        self.client().ok()?.credentials.pid
    }

    /// The downloaded library as the Comebacks page shows it; answers without a client.
    pub fn comeback_library(&self) -> ComebackLibrary {
        self.inner
            .comeback
            .library
            .get()
            .map(|library| library.status())
            .unwrap_or_default()
    }

    /// Downloads the library (`comeback::library_urls`), checks it is the pinned file and keeps its
    /// lines; only ever on the user's request, after the Comebacks page's confirmation. The switch
    /// that uses it goes off first: every download is opted into again. A failed download changes
    /// nothing: a file that cannot be written puts the switch back as it was.
    pub async fn download_comeback_library(&self) -> Result<ComebackLibrary, CoreError> {
        self.download_library(
            crate::net::web_client().map_err(CoreError::Remote)?,
            &comeback::library_urls(),
            comeback::LIBRARY_SIZE,
            comeback::LIBRARY_SHA256,
        )
        .await
    }

    /// [`Self::download_comeback_library`] from `urls`, for a file of `size` bytes and `sha256`.
    async fn download_library(
        &self,
        client: &reqwest::Client,
        urls: &[String],
        size: usize,
        sha256: &str,
    ) -> Result<ComebackLibrary, CoreError> {
        let _work = self.inner.comeback.library_work.lock().await;
        let library = comeback::download(client, urls, size, sha256, super::now_ms())
            .await
            .map_err(CoreError::Remote)?;
        let was_on = self.switch_library_off()?;
        let library = match self.inner.comeback.library.put(library) {
            Ok(library) => library,
            Err(error) => {
                warn!(%error, "the downloaded library could not be written");
                if was_on {
                    self.switch_library(true)?;
                }
                return Err(error);
            }
        };
        info!(
            mild = library.mild.len(),
            strong = library.strong.len(),
            "downloaded the library"
        );
        Ok(library.status())
    }

    /// The downloaded library's lines by set, for the Comebacks page to list and edit; refused
    /// (`invalid`) while none is downloaded.
    pub fn comeback_library_lines(&self) -> Result<ComebackLibraryLines, CoreError> {
        let library = self.inner.comeback.library.get().ok_or_else(no_library)?;
        Ok(library.sets())
    }

    /// Saves `lines` as the library's two sets, cleaned (`comeback::edited_lines`), and marks it
    /// edited where they differ from what it held; its source, download time and switch stay.
    /// Refused (`invalid`) while none is downloaded. Answers the new status and the lines as kept.
    pub async fn edit_comeback_library(
        &self,
        lines: ComebackLibraryLines,
    ) -> Result<ComebackLibrarySaved, CoreError> {
        let _work = self.inner.comeback.library_work.lock().await;
        let library = self.inner.comeback.library.get().ok_or_else(no_library)?;
        let mild = comeback::edited_lines(&lines.mild);
        let strong = comeback::edited_lines(&lines.strong);
        let changed = mild != library.mild || strong != library.strong;
        let library = self.inner.comeback.library.put(Library {
            edited: library.edited || changed,
            mild,
            strong,
            ..(*library).clone()
        })?;
        info!(
            mild = library.mild.len(),
            strong = library.strong.len(),
            changed,
            "saved the edited library"
        );
        Ok(ComebackLibrarySaved {
            status: library.status(),
            lines: library.sets(),
        })
    }

    /// Deletes the downloaded library, its switch turned off first; a press after it finds none.
    pub async fn remove_comeback_library(&self) -> Result<ComebackLibrary, CoreError> {
        let _work = self.inner.comeback.library_work.lock().await;
        self.switch_library_off()?;
        self.inner.comeback.library.remove()?;
        info!("removed the downloaded library");
        Ok(ComebackLibrary::default())
    }

    /// Saves the library's switch off, where it is on; whether it was.
    fn switch_library_off(&self) -> Result<bool, CoreError> {
        let was_on = self.settings().comeback.library.enabled;
        if was_on {
            self.switch_library(false)?;
        }
        Ok(was_on)
    }

    fn switch_library(&self, on: bool) -> Result<(), CoreError> {
        let mut settings = self.settings();
        settings.comeback.library.enabled = on;
        self.set_settings(settings).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read as _, Write as _},
        net::TcpListener,
        sync::atomic::{AtomicBool, AtomicI64, Ordering},
        thread,
    };

    use lcu::{Credentials, Lcu};
    use tokio::runtime::Handle;

    use super::*;
    use crate::{
        service::Patch,
        service::{Client, Live},
        settings::TradeRule,
        view::{
            ChampSelectView, ChampionInfo, GameData, PhraseSkip, PlayerStats, RiotId, Seat,
            TimerView,
        },
    };

    /// The fixture `sqlite.rs` reads: harmless words shaped as the library is.
    const FIXTURE: &[u8] = include_bytes!("../testdata/comeback-library.db");

    fn seat(cell_id: i64, is_self: bool, champion_id: i64, name: Option<&str>) -> Seat {
        Seat {
            puuid: Some(format!("p{cell_id}")),
            name: name.and_then(|name| RiotId::new(name, "1")),
            champion_id,
            intent: false,
            position: None,
            spells: [0, 0],
            is_self,
            premade: None,
            premade_inferred: false,
            autofilled: false,
            note: None,
            stats: PlayerStats::Loading,
            rating: None,
            cell_id: Some(cell_id),
            pick: None,
            ranked_record: None,
            career: None,
        }
    }

    /// A service in champ select `game_id`: the user in cell 0, a teammate on 龙王 in cell 1, the
    /// other team in cells 5 and 6; a client that never answers (port 1).
    fn in_champ_select(dir: &tempfile::TempDir, game_id: i64) -> Service {
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let credentials = Credentials::new(1, "t");
        let data = GameData {
            champions: vec![ChampionInfo {
                id: 136,
                name: "铸星龙王".into(),
                short_name: "龙王".into(),
                alias: "AurelionSol".into(),
                icon: String::new(),
            }],
            ..GameData::default()
        };
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Client {
            lcu: Lcu::new(&credentials).unwrap(),
            credentials,
            platform_id: String::new(),
            data: Arc::new(Mutex::new(Some(Arc::new(data)))),
            live: Arc::new(Mutex::new(Live::default())),
        });
        seat_champ_select(&service, game_id);
        service
    }

    /// Puts champ select `game_id` in the service's snapshot. Saving settings draws the views again
    /// from the client's own state, which these tests leave empty: they seat it again after.
    fn seat_champ_select(service: &Service, game_id: i64) {
        let mut state = lock(&service.inner.state);
        state.phase = Phase::ChampSelect;
        state.champ_select = Some(ChampSelectView {
            game_id,
            queue_id: 420,
            timer: TimerView::default(),
            my_team: vec![seat(0, true, 1, Some("Me")), seat(1, false, 136, None)],
            their_team: vec![seat(5, false, 2, None), seat(6, false, 3, None)],
            my_bans: Vec::new(),
            their_bans: Vec::new(),
            bench_enabled: false,
            bench: Vec::new(),
            rerolls_remaining: 0,
            callout: Vec::new(),
            side: None,
            recommendations: Vec::new(),
            loadout: None,
        });
    }

    #[tokio::test]
    async fn a_phrase_goes_only_to_a_teammate_of_this_champ_select() {
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        assert_eq!(
            service.render_phrase(0, 7, 1).unwrap(),
            "2L大佬，小弟想玩下龙王，给您磕一个了",
            "the teammate's seat in the list and their champion"
        );
        let refused = |result: Result<String, CoreError>| match result {
            Err(CoreError::Invalid(_)) => true,
            other => panic!("not refused as invalid: {other:?}"),
        };
        assert!(
            refused(service.render_phrase(0, 8, 1)),
            "another champ select"
        );
        assert!(
            refused(service.render_phrase(0, 7, 0)),
            "the user's own cell"
        );
        assert!(
            refused(service.render_phrase(0, 7, 5)),
            "the other team's cell"
        );
        assert!(
            refused(service.render_phrase(0, 7, 9)),
            "a cell nobody sits in"
        );
        assert!(refused(service.render_phrase(1, 7, 1)), "no second phrase");
        let mut settings = service.settings();
        settings.comeback.phrases = vec!["{seat}【{name}】，{champion}给我吗".into()];
        service.set_settings(settings).unwrap();
        seat_champ_select(&service, 7);
        assert_eq!(
            service.render_phrase(0, 7, 1).unwrap(),
            "2L，龙王给我吗",
            "a hidden name takes its brackets along"
        );
        // Past the checks, the phrase goes to the client, which here never answers.
        assert!(matches!(
            service.send_phrase(0, 7, 1).await,
            Err(CoreError::Lcu(_))
        ));
        lock(&service.inner.state).phase = Phase::InProgress;
        assert!(matches!(
            service.send_phrase(0, 7, 1).await,
            Err(CoreError::Busy(_))
        ));
    }

    #[tokio::test]
    async fn the_quick_phrases_shortcut_reads_the_trade_asked_from_the_clients_session() {
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        let held = |trades: serde_json::Value| {
            let session: ChampSelectSession =
                serde_json::from_value(serde_json::json!({ "gameId": 7, "trades": trades }))
                    .unwrap();
            let client = service.client().unwrap();
            lock(&client.live).champ_select = Some(session);
        };
        assert_eq!(
            service.phrase_press(),
            PhrasePress::Skip(PhraseSkip::NotChampSelect),
            "no session from the client yet"
        );
        held(serde_json::json!([{ "id": 3, "cellId": 1, "state": "AVAILABLE" }]));
        assert_eq!(
            service.phrase_press(),
            PhrasePress::Skip(PhraseSkip::NoTrade)
        );
        held(serde_json::json!([{ "id": 4, "cellId": 1, "state": "SENT" }]));
        assert_eq!(
            service.phrase_press(),
            PhrasePress::Send {
                game_id: 7,
                cell_id: 1
            }
        );
        service.comeback_went_out("a line");
        assert_eq!(
            service.phrase_press(),
            PhrasePress::Skip(PhraseSkip::TooSoon),
            "a comeback just went out"
        );
        lock(&service.inner.comeback.memory).sent_at = None;
        let chat = FakeChat::new(&[Some(7), Some(7)], Some("room"));
        assert_eq!(
            service
                .post_spaced(&chat, 7, "2L换吗", Spacing::Kept(None))
                .await
                .unwrap(),
            Spaced::Sent
        );
        let memory = lock(&service.inner.comeback.memory).clone();
        assert!(memory.sent_at.is_some(), "a phrase starts the spacing");
        assert_eq!(
            memory.last.as_deref(),
            Some("a line"),
            "and is no line to avoid"
        );
        lock(&service.inner.state).phase = Phase::InProgress;
        assert_eq!(
            service.phrase_press(),
            PhrasePress::Skip(PhraseSkip::NotChampSelect)
        );
    }

    /// A client whose champ select is each of `game_ids` in turn as it is asked, with chat room
    /// `room`; it keeps what is posted.
    /// The client's chat rooms as `rooms` says, posts recorded with when they went; `refuse_from`
    /// refuses that post and every one after it.
    struct FakePostGame {
        rooms: Vec<Conversation>,
        refuse_from: Option<usize>,
        posts: Mutex<Vec<(String, String, tokio::time::Instant)>>,
    }

    impl FakePostGame {
        fn new(kinds: &[(&str, &str)], refuse_from: Option<usize>) -> Self {
            Self {
                rooms: kinds
                    .iter()
                    .map(|(id, kind)| Conversation {
                        id: (*id).to_owned(),
                        kind: (*kind).to_owned(),
                    })
                    .collect(),
                refuse_from,
                posts: Mutex::new(Vec::new()),
            }
        }
    }

    impl PostGameChat for FakePostGame {
        async fn rooms(&self) -> Result<Vec<Conversation>, CoreError> {
            Ok(self.rooms.clone())
        }

        async fn post(&self, room: &str, body: &str) -> Result<(), CoreError> {
            let mut posts = lock(&self.posts);
            if self.refuse_from.is_some_and(|from| posts.len() >= from) {
                return Err(CoreError::Invalid("refused".into()));
            }
            posts.push((
                room.to_owned(),
                body.to_owned(),
                tokio::time::Instant::now(),
            ));
            Ok(())
        }
    }

    fn post_game_lines() -> Vec<String> {
        ["gg", "大家辛苦了", "下把继续"].map(str::to_owned).to_vec()
    }

    #[tokio::test(start_paused = true)]
    async fn the_post_game_sentences_go_in_order_to_the_end_of_game_chat_each_its_own_message() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let chat = FakePostGame::new(
            &[("friend@pvp.net", "chat"), ("eog-room", "postGame")],
            None,
        );
        let gap = Duration::from_millis(100);
        let notice = service
            .post_game_through(&chat, &post_game_lines(), gap)
            .await;
        assert_eq!(notice, NoticeKind::PostGameSent { lines: 3 });
        let posts = lock(&chat.posts);
        let sent: Vec<(&str, &str)> = posts
            .iter()
            .map(|(room, body, _)| (room.as_str(), body.as_str()))
            .collect();
        assert_eq!(
            sent,
            [
                ("eog-room", "gg"),
                ("eog-room", "大家辛苦了"),
                ("eog-room", "下把继续")
            ]
        );
        for pair in posts.windows(2) {
            assert_eq!(pair[1].2 - pair[0].2, gap, "the gap set, no more");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_post_game_sentences_wait_for_the_room_and_tell_a_refusal_halfway() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let closed = FakePostGame::new(&[("friend@pvp.net", "chat")], None);
        assert_eq!(
            service
                .post_game_through(&closed, &post_game_lines(), Duration::ZERO)
                .await,
            NoticeKind::PostGameSkipped {
                reason: PostGameSkip::NoChat
            }
        );
        assert!(lock(&closed.posts).is_empty());

        let refusing = FakePostGame::new(&[("eog-room", "POSTGAME")], Some(1));
        assert_eq!(
            service
                .post_game_through(&refusing, &post_game_lines(), Duration::ZERO)
                .await,
            NoticeKind::PostGameStopped { sent: 1, total: 3 }
        );
    }

    #[tokio::test]
    async fn the_post_game_shortcut_sends_nothing_without_sentences_or_off_the_end_of_game_screen()
    {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert_eq!(
            service.send_post_game().await,
            NoticeKind::PostGameSkipped {
                reason: PostGameSkip::NoLines
            }
        );
        let mut settings = service.settings();
        settings.comeback.post_game.lines = post_game_lines();
        service.set_settings(settings).unwrap();
        for phase in [Phase::Lobby, Phase::InProgress, Phase::None] {
            service.patch(Patch::Phase(phase));
            assert_eq!(
                service.send_post_game().await,
                NoticeKind::PostGameSkipped {
                    reason: PostGameSkip::NotNow
                },
                "{phase:?}"
            );
        }
    }

    struct FakeChat {
        game_ids: Mutex<std::collections::VecDeque<Option<i64>>>,
        room: Option<String>,
        posts: Mutex<Vec<(String, String)>>,
    }

    impl FakeChat {
        fn new(game_ids: &[Option<i64>], room: Option<&str>) -> Self {
            Self {
                game_ids: Mutex::new(game_ids.iter().copied().collect()),
                room: room.map(str::to_owned),
                posts: Mutex::default(),
            }
        }
    }

    impl ChampSelectChat for FakeChat {
        async fn game_id(&self) -> Result<Option<i64>, CoreError> {
            Ok(lock(&self.game_ids)
                .pop_front()
                .expect("asked no more often than set up"))
        }

        async fn room(&self) -> Result<Option<String>, CoreError> {
            Ok(self.room.clone())
        }

        async fn post(&self, room: &str, body: &str) -> Result<(), CoreError> {
            lock(&self.posts).push((room.to_owned(), body.to_owned()));
            Ok(())
        }
    }

    /// Champ select `game_id` as the client sends it: the user in cell 0, the team's champions by
    /// cell, and the trades by cell and state.
    fn trade_session(
        game_id: i64,
        team: &[(i64, i64)],
        trades: &[(i64, &str)],
    ) -> ChampSelectSession {
        serde_json::from_value(serde_json::json!({
            "gameId": game_id,
            "localPlayerCellId": 0,
            "myTeam": team
                .iter()
                .map(|(cell, champion)| serde_json::json!({ "cellId": cell, "championId": champion }))
                .collect::<Vec<_>>(),
            "trades": trades
                .iter()
                .map(|(cell, state)| serde_json::json!({ "id": 1, "cellId": cell, "state": state }))
                .collect::<Vec<_>>(),
        }))
        .unwrap()
    }

    fn trade_rule(service: &Service, game_id: i64, change: impl FnOnce(&mut TradeRule)) {
        let mut settings = service.settings();
        change(&mut settings.comeback.trade);
        service.set_settings(settings).unwrap();
        seat_champ_select(service, game_id);
    }

    #[tokio::test]
    async fn a_trade_writes_its_messages_when_seen_and_only_with_their_switches_on() {
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        let client = service.client().unwrap();
        let asked = trade_session(7, &[(0, 1), (1, 136)], &[(1, "SENT")]);
        let swapped = trade_session(7, &[(0, 136), (1, 1)], &[]);
        assert_eq!(service.trade_messages(&client, &asked), [], "both off");
        trade_rule(&service, 7, |rule| {
            rule.on_ask = true;
            rule.on_done = true;
        });
        assert_eq!(
            service.trade_messages(&client, &asked),
            [],
            "that ask was seen while off"
        );
        assert_eq!(
            service.trade_messages(&client, &swapped),
            [TradeMessage {
                game_id: 7,
                text: "谢谢2L大佬！".into(),
                trigger: PhraseTrigger::Done
            }],
            "but followed: its swap is thanked"
        );
        // Another champ select: the ask names the champion asked for, the thank-you the one got.
        seat_champ_select(&service, 8);
        assert_eq!(
            service.trade_messages(
                &client,
                &trade_session(8, &[(0, 1), (1, 136)], &[(1, "SENT")])
            ),
            [TradeMessage {
                game_id: 8,
                text: "2L大佬，小弟想玩下龙王，给您磕一个了".into(),
                trigger: PhraseTrigger::Asked
            }]
        );
        trade_rule(&service, 8, |rule| {
            rule.thanks = "{seat}【{name}】，{champion}我拿走了".into();
        });
        assert_eq!(
            service.trade_messages(&client, &trade_session(8, &[(0, 136), (1, 1)], &[])),
            [TradeMessage {
                game_id: 8,
                text: "2L，龙王我拿走了".into(),
                trigger: PhraseTrigger::Done
            }]
        );
        trade_rule(&service, 9, |rule| rule.on_ask = false);
        assert_eq!(
            service.trade_messages(
                &client,
                &trade_session(9, &[(0, 1), (1, 136)], &[(1, "SENT")])
            ),
            [],
            "the ask's switch off"
        );
    }

    #[tokio::test]
    async fn a_trades_message_goes_to_the_client_and_what_came_of_it_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        trade_rule(&service, 7, |rule| rule.on_ask = true);
        let mut events = service.subscribe();
        let client = service.client().unwrap();
        service.trade_phrases(
            &client,
            &trade_session(7, &[(0, 1), (1, 136)], &[(1, "SENT")]),
        );
        // The test client never answers: the post was tried, and the feed says it failed.
        let notice = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if let Ok(crate::view::Event::Notice(notice)) = events.recv().await {
                    return notice.kind;
                }
            }
        })
        .await
        .unwrap();
        assert!(
            matches!(&notice, NoticeKind::Failed { action, .. } if action == "phrase"),
            "{notice:?}"
        );
    }

    /// A client in champ select `game_id` whose posts each wait for a permit of `gate`, or are
    /// refused; it keeps what is posted, and when.
    struct HeldChat {
        game_id: AtomicI64,
        gate: tokio::sync::Semaphore,
        refuse: AtomicBool,
        posts: Mutex<Vec<(String, tokio::time::Instant)>>,
    }

    impl HeldChat {
        fn new(game_id: i64) -> Arc<Self> {
            Arc::new(Self {
                game_id: AtomicI64::new(game_id),
                gate: tokio::sync::Semaphore::new(0),
                refuse: AtomicBool::new(false),
                posts: Mutex::default(),
            })
        }

        fn bodies(&self) -> Vec<String> {
            lock(&self.posts)
                .iter()
                .map(|(body, _)| body.clone())
                .collect()
        }
    }

    impl ChampSelectChat for HeldChat {
        async fn game_id(&self) -> Result<Option<i64>, CoreError> {
            Ok(Some(self.game_id.load(Ordering::SeqCst)))
        }

        async fn room(&self) -> Result<Option<String>, CoreError> {
            Ok(Some("room".into()))
        }

        async fn post(&self, _room: &str, body: &str) -> Result<(), CoreError> {
            self.gate.acquire().await.unwrap().forget();
            if self.refuse.load(Ordering::SeqCst) {
                return Err(CoreError::Invalid("refused".into()));
            }
            lock(&self.posts).push((body.to_owned(), tokio::time::Instant::now()));
            Ok(())
        }
    }

    /// Lets every task spawned so far run until it waits.
    async fn settle() {
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn champ_selects_posts_go_one_at_a_time_and_only_one_that_went_out_counts() {
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        let chat = HeldChat::new(7);
        chat.refuse.store(true, Ordering::SeqCst);
        chat.gate.add_permits(1);
        assert!(
            service
                .post_spaced(&*chat, 7, "a", Spacing::Kept(None))
                .await
                .is_err()
        );
        assert_eq!(
            lock(&service.inner.comeback.memory).sent_at,
            None,
            "a refused post starts no spacing"
        );
        chat.refuse.store(false, Ordering::SeqCst);
        let post = |text: &'static str| {
            let (service, chat) = (service.clone(), chat.clone());
            tokio::spawn(async move {
                service
                    .post_spaced(&*chat, 7, text, Spacing::Kept(None))
                    .await
            })
        };
        // The first holds its turn while the client takes it; the second, decided meanwhile, finds
        // the spacing started once its turn comes.
        let first = post("first");
        settle().await;
        let second = post("second");
        settle().await;
        chat.gate.add_permits(1);
        assert_eq!(first.await.unwrap().unwrap(), Spaced::Sent);
        assert!(matches!(
            second.await.unwrap().unwrap(),
            Spaced::TooSoon(left) if left <= comeback::SPACING
        ));
        assert_eq!(chat.bodies(), ["first"]);
        // The board's menu: in turn with the others, neither held back nor counted.
        let before = lock(&service.inner.comeback.memory).sent_at;
        tokio::time::advance(Duration::from_secs(1)).await;
        chat.gate.add_permits(1);
        assert_eq!(
            service
                .post_spaced(&*chat, 7, "menu", Spacing::Apart)
                .await
                .unwrap(),
            Spaced::Sent
        );
        assert_eq!(lock(&service.inner.comeback.memory).sent_at, before);
        assert_eq!(chat.bodies(), ["first", "menu"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_custom_spacing_spaces_champ_selects_posts_at_its_interval() {
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        assert_eq!(service.comeback_spacing(), comeback::SPACING, "off");
        let mut settings = service.settings();
        settings.comeback.spacing = crate::settings::CustomSpacing {
            on: true,
            interval_ms: 500,
        };
        service.set_settings(settings).unwrap();
        seat_champ_select(&service, 7);
        let half = Duration::from_millis(500);
        assert_eq!(service.comeback_spacing(), half);
        let chat = HeldChat::new(7);
        chat.gate.add_permits(3);
        let post = |text: &'static str| service.post_spaced(&*chat, 7, text, Spacing::Kept(None));
        assert_eq!(post("first").await.unwrap(), Spaced::Sent);
        tokio::time::advance(Duration::from_millis(200)).await;
        assert!(
            matches!(post("early").await.unwrap(), Spaced::TooSoon(left) if left <= half - Duration::from_millis(200) && !left.is_zero()),
            "within half a second of the last one"
        );
        tokio::time::advance(Duration::from_millis(300)).await;
        assert_eq!(
            post("second").await.unwrap(),
            Spaced::Sent,
            "half a second after the first went out"
        );
        assert_eq!(chat.bodies(), ["first", "second"]);
        let posts = lock(&chat.posts).clone();
        assert_eq!(posts[1].1 - posts[0].1, half);
    }

    #[tokio::test(start_paused = true)]
    async fn a_trades_messages_go_out_in_order_each_after_the_spacing_as_they_were_written() {
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        trade_rule(&service, 7, |rule| {
            rule.on_ask = true;
            rule.on_done = true;
        });
        let client = service.client().unwrap();
        let mut messages = service.trade_messages(
            &client,
            &trade_session(7, &[(0, 1), (1, 136)], &[(1, "SENT")]),
        );
        messages
            .extend(service.trade_messages(&client, &trade_session(7, &[(0, 136), (1, 1)], &[])));
        let texts: Vec<String> = messages
            .iter()
            .map(|message| message.text.clone())
            .collect();
        assert_eq!(
            texts,
            ["2L大佬，小弟想玩下龙王，给您磕一个了", "谢谢2L大佬！"]
        );
        // The view moves on before they go out: the teammate holds another champion now.
        lock(&service.inner.state)
            .champ_select
            .as_mut()
            .unwrap()
            .my_team[1]
            .champion_id = 2;
        // Another post holds its turn while both are queued.
        let chat = HeldChat::new(7);
        let held = {
            let (service, chat) = (service.clone(), chat.clone());
            tokio::spawn(async move {
                service
                    .post_spaced(&*chat, 7, "a comeback", Spacing::Kept(Some("a comeback")))
                    .await
            })
        };
        settle().await;
        let mut queued = messages.into_iter();
        assert!(
            service.enqueue_trade_message(queued.next().unwrap()),
            "the first starts the task"
        );
        assert!(
            !service.enqueue_trade_message(queued.next().unwrap()),
            "the second waits behind it"
        );
        let drained = {
            let (service, chat) = (service.clone(), chat.clone());
            tokio::spawn(async move {
                let mut notices = Vec::new();
                while let Some(message) = service.next_trade_message() {
                    notices.push(service.post_trade_message(&*chat, &message).await);
                }
                notices
            })
        };
        settle().await;
        chat.gate.add_permits(3);
        assert_eq!(held.await.unwrap().unwrap(), Spaced::Sent);
        let notices = drained.await.unwrap();
        assert!(matches!(
            notices.as_slice(),
            [
                NoticeKind::PhraseSent {
                    trigger: PhraseTrigger::Asked
                },
                NoticeKind::PhraseSent {
                    trigger: PhraseTrigger::Done
                }
            ]
        ));
        let posts = lock(&chat.posts).clone();
        let bodies: Vec<&str> = posts.iter().map(|(body, _)| body.as_str()).collect();
        assert_eq!(
            bodies,
            ["a comeback", texts[0].as_str(), texts[1].as_str()],
            "in order, as written when seen"
        );
        assert!(
            posts[1].1 - posts[0].1 >= comeback::SPACING,
            "the ask waited out the spacing"
        );
        assert!(
            posts[2].1 - posts[1].1 >= comeback::SPACING,
            "and the thank-you after it"
        );
        assert!(
            service.enqueue_trade_message(TradeMessage {
                game_id: 7,
                text: "late".into(),
                trigger: PhraseTrigger::Done
            }),
            "drained, a new message starts a task again"
        );
        // A champ select that ended during the wait gets nothing.
        let message = service.next_trade_message().unwrap();
        chat.game_id.store(8, Ordering::SeqCst);
        assert!(matches!(
            service.post_trade_message(&*chat, &message).await,
            NoticeKind::Failed { .. }
        ));
        assert!(!chat.bodies().contains(&"late".to_owned()));
    }

    #[tokio::test]
    async fn a_line_goes_only_to_the_champ_select_it_was_meant_for() {
        let held = FakeChat::new(&[Some(7), Some(7)], Some("room"));
        post_to(&held, 7, "hi").await.unwrap();
        assert_eq!(*lock(&held.posts), [("room".to_owned(), "hi".to_owned())]);

        let over = FakeChat::new(&[Some(8)], Some("room"));
        assert!(matches!(
            post_to(&over, 7, "hi").await,
            Err(CoreError::Invalid(_))
        ));
        assert!(lock(&over.posts).is_empty(), "another champ select is on");

        // The champ select ended and the next began while the room was being looked up: the room
        // found is the new one's, and nothing goes to it.
        let switched = FakeChat::new(&[Some(7), Some(8)], Some("next room"));
        assert!(matches!(
            post_to(&switched, 7, "hi").await,
            Err(CoreError::Invalid(_))
        ));
        assert!(lock(&switched.posts).is_empty());

        let ended = FakeChat::new(&[Some(7), None], Some("room"));
        assert!(post_to(&ended, 7, "hi").await.is_err());
        assert!(lock(&ended.posts).is_empty(), "no champ select any more");

        let closed = FakeChat::new(&[Some(7)], None);
        assert!(matches!(
            post_to(&closed, 7, "hi").await,
            Err(CoreError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn only_a_line_that_went_out_starts_the_spacing_or_is_kept_from_repeating() {
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        let mut settings = service.settings();
        settings.comeback.lines = vec!["a".into(), "b".into()];
        service.set_settings(settings).unwrap();
        seat_champ_select(&service, 7);
        let line = |press: ComebackPress| match press {
            ComebackPress::ChampSelect { line, .. } => line,
            other => panic!("not sent: {other:?}"),
        };
        let first = line(service.comeback_press(false));
        let _ = line(service.comeback_press(false));
        // The client never answers: the line did not go out, so nothing is remembered.
        assert!(service.send_comeback(first.clone(), 7).await.is_err());
        assert!(lock(&service.inner.comeback.memory).last.is_none());
        let _ = line(service.comeback_press(false));
        service.comeback_went_out(&first);
        assert!(matches!(
            service.comeback_press(false),
            ComebackPress::Skip {
                reason: crate::view::CalloutSkip::TooSoon,
                ..
            }
        ));
        // Three seconds after it finished going out, any line but that one.
        lock(&service.inner.comeback.memory).sent_at = Some(Instant::now() - comeback::SPACING);
        for _ in 0..10 {
            assert_ne!(line(service.comeback_press(false)), first);
        }
    }

    #[tokio::test]
    async fn a_quick_message_goes_by_its_own_shortcut_and_spaces_every_line_after_it() {
        use crate::{settings::QuickMessage, view::CalloutSkip};
        let too_soon = |press: ComebackPress| {
            matches!(
                press,
                ComebackPress::Skip {
                    reason: CalloutSkip::TooSoon,
                    ..
                }
            )
        };
        let dir = tempfile::tempdir().unwrap();
        let service = in_champ_select(&dir, 7);
        let mut settings = service.settings();
        settings.comeback.lines = vec!["a".into()];
        settings.comeback.messages = vec![
            QuickMessage {
                text: "集合".into(),
                hotkey: Some("Alt+1".into()),
                all: false,
            },
            QuickMessage {
                text: "GG".into(),
                hotkey: Some("Alt+2".into()),
                all: true,
            },
        ];
        service.set_settings(settings).unwrap();
        seat_champ_select(&service, 7);
        assert_eq!(
            service.message_press("Alt+2"),
            (
                Some(2),
                ComebackPress::ChampSelect {
                    line: "GG".into(),
                    game_id: 7
                }
            )
        );
        assert!(
            matches!(
                service.message_press("Alt+5"),
                (
                    None,
                    ComebackPress::Skip {
                        reason: CalloutSkip::NoLines,
                        ..
                    }
                )
            ),
            "a combination no message has, such as one of a message removed meanwhile"
        );
        // The first removed: the second's combination still sends the second, now first.
        let mut fewer = service.settings();
        fewer.comeback.messages.remove(0);
        service.set_settings(fewer).unwrap();
        seat_champ_select(&service, 7);
        assert_eq!(
            service.message_press("Alt+2"),
            (
                Some(1),
                ComebackPress::ChampSelect {
                    line: "GG".into(),
                    game_id: 7
                }
            )
        );
        assert_eq!(
            service.message_press("Alt+1").0,
            None,
            "the removed one sends nothing"
        );
        let mut again = service.settings();
        again.comeback.messages.insert(
            0,
            QuickMessage {
                text: "集合".into(),
                hotkey: Some("Alt+1".into()),
                all: false,
            },
        );
        service.set_settings(again).unwrap();
        seat_champ_select(&service, 7);

        // Posted in this champ select's chat and nowhere else; once it went out, no line follows
        // within the spacing, and it is no random line to avoid.
        let other = FakeChat::new(&[Some(8)], Some("room"));
        assert!(service.send_message_through(&other, "GG", 7).await.is_err());
        assert!(lock(&other.posts).is_empty());
        assert!(
            !too_soon(service.message_press("Alt+2").1),
            "nothing went out"
        );
        let chat = FakeChat::new(&[Some(7), Some(7)], Some("room"));
        assert_eq!(
            service.send_message_through(&chat, "GG", 7).await.unwrap(),
            Spaced::Sent
        );
        assert_eq!(*lock(&chat.posts), [("room".to_owned(), "GG".to_owned())]);
        assert!(lock(&service.inner.comeback.memory).last.is_none());
        assert!(too_soon(service.message_press("Alt+1").1));
        assert!(too_soon(service.comeback_press(false)));
        let next = FakeChat::new(&[], Some("room"));
        assert!(
            matches!(
                service
                    .send_message_through(&next, "集合", 7)
                    .await
                    .unwrap(),
                Spaced::TooSoon(_)
            ),
            "within the spacing nothing is asked of the client, nor posted"
        );
        assert!(lock(&next.posts).is_empty());

        // Typed into the game, it counts once it reached the chat.
        lock(&service.inner.comeback.memory).sent_at = None;
        assert!(!too_soon(service.message_press("Alt+1").1));
        service.message_went_out();
        assert!(too_soon(service.message_press("Alt+1").1));
        assert!(lock(&service.inner.comeback.memory).last.is_none());
    }

    /// Answers `routes` (a path, a status and a body each), one connection at a time, `count`
    /// connections in all; returns the base URL.
    fn serve(routes: Vec<(&'static str, u16, Vec<u8>)>, count: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for _ in 0..count {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut request = Vec::new();
                let mut buffer = [0u8; 1024];
                while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                    match stream.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(read) => request.extend_from_slice(&buffer[..read]),
                    }
                }
                let request = String::from_utf8_lossy(&request);
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let (status, body) = routes
                    .iter()
                    .find(|(route, ..)| *route == path)
                    .map_or((404, &[][..]), |(_, status, body)| {
                        (*status, body.as_slice())
                    });
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/octet-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        base
    }

    async fn download(service: &Service, urls: &[String]) -> Result<ComebackLibrary, CoreError> {
        service
            .download_library(
                crate::net::client().unwrap(),
                urls,
                FIXTURE.len(),
                &comeback::digest(FIXTURE),
            )
            .await
    }

    fn switch_on(service: &Service) {
        let mut settings = service.settings();
        settings.comeback.library.enabled = true;
        service.set_settings(settings).unwrap();
    }

    #[tokio::test]
    async fn a_download_tries_the_next_mirror_turns_its_switch_off_and_outlives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let base = serve(
            vec![("/refuse", 503, Vec::new()), ("/ok", 200, FIXTURE.to_vec())],
            2,
        );
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert!(!service.comeback_library().downloaded, "none before");
        switch_on(&service);
        let status = download(&service, &[format!("{base}/refuse"), format!("{base}/ok")])
            .await
            .unwrap();
        assert!(status.downloaded);
        assert_eq!((status.mild, status.strong), (62, 73));
        assert!(status.fetched_at.is_some());
        assert!(
            !service.settings().comeback.library.enabled,
            "a download is opted into again"
        );
        assert!(dir.path().join("comeback-library.json").exists());
        let restarted = Service::new(dir.path().join("settings.json"), Handle::current());
        assert_eq!(
            restarted.comeback_library(),
            status,
            "read back after a restart"
        );
    }

    #[tokio::test]
    async fn the_library_is_used_only_switched_on_and_never_after_removal() {
        let dir = tempfile::tempdir().unwrap();
        let base = serve(vec![("/ok", 200, FIXTURE.to_vec())], 1);
        let service = in_champ_select(&dir, 7);
        download(&service, &[format!("{base}/ok")]).await.unwrap();
        let skipped = |press: ComebackPress| match press {
            ComebackPress::Skip { reason, .. } => reason,
            other => panic!("not skipped: {other:?}"),
        };
        assert_eq!(
            skipped(service.comeback_press(false)),
            crate::view::CalloutSkip::NoLines,
            "downloaded, not switched on"
        );
        switch_on(&service);
        seat_champ_select(&service, 7);
        let ComebackPress::ChampSelect { line, game_id } = service.comeback_press(false) else {
            panic!("a library line for champ select");
        };
        assert_eq!(game_id, 7, "bound to the champ select it was pressed in");
        let library = library_now(&service);
        assert!(library.mild.contains(&line), "from the chosen level");
        let removed = service.remove_comeback_library().await.unwrap();
        assert!(!removed.downloaded);
        assert!(
            !service.settings().comeback.library.enabled,
            "switched off first"
        );
        assert!(!dir.path().join("comeback-library.json").exists());
        switch_on(&service);
        seat_champ_select(&service, 7);
        assert_eq!(
            skipped(service.comeback_press(false)),
            crate::view::CalloutSkip::NoLines,
            "switched on again, nothing left to pick"
        );
    }

    #[tokio::test]
    async fn the_library_is_listed_and_edited_and_its_edits_kept_until_removal() {
        let dir = tempfile::tempdir().unwrap();
        let base = serve(vec![("/ok", 200, FIXTURE.to_vec())], 1);
        let service = in_champ_select(&dir, 7);
        assert!(
            matches!(service.comeback_library_lines(), Err(CoreError::Invalid(_))),
            "nothing to list before a download"
        );
        assert!(matches!(
            service
                .edit_comeback_library(ComebackLibraryLines::default())
                .await,
            Err(CoreError::Invalid(_))
        ));
        let downloaded = download(&service, &[format!("{base}/ok")]).await.unwrap();
        assert!(!downloaded.edited);
        let lines = service.comeback_library_lines().unwrap();
        assert_eq!(lines.mild.len() as u32, downloaded.mild);
        assert_eq!(lines.strong.len() as u32, downloaded.strong);

        // The same sets back: nothing changed, nothing marked.
        let same = service.edit_comeback_library(lines.clone()).await.unwrap();
        assert!(!same.status.edited);
        assert_eq!(same.lines, lines);

        switch_on(&service);
        let edited = service
            .edit_comeback_library(ComebackLibraryLines {
                mild: vec!["  泉水见 ".into(), "泉水见".into(), String::new()],
                strong: Vec::new(),
            })
            .await
            .unwrap();
        assert!(edited.status.edited);
        assert_eq!(edited.status.mild, 1);
        assert_eq!(edited.status.strong, 0);
        assert_eq!(
            edited.status.fetched_at, downloaded.fetched_at,
            "still that download"
        );
        assert_eq!(
            edited.lines.mild,
            ["泉水见"],
            "cleaned, the repeat and the blank gone"
        );
        assert!(
            service.settings().comeback.library.enabled,
            "an edit leaves the switch as it was"
        );
        seat_champ_select(&service, 7);
        let ComebackPress::ChampSelect { line, .. } = service.comeback_press(false) else {
            panic!("a line from the edited library");
        };
        assert_eq!(line, "泉水见");

        let restarted = Service::new(dir.path().join("settings.json"), Handle::current());
        assert_eq!(
            restarted.comeback_library(),
            edited.status,
            "kept across a restart"
        );
        assert_eq!(restarted.comeback_library_lines().unwrap(), edited.lines);

        service.remove_comeback_library().await.unwrap();
        assert!(matches!(
            service.comeback_library_lines(),
            Err(CoreError::Invalid(_))
        ));
    }

    fn library_now(service: &Service) -> Arc<Library> {
        service.inner.comeback.library.get().expect("a library")
    }

    #[tokio::test]
    async fn other_bytes_or_more_of_them_are_refused_and_change_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut other = FIXTURE.to_vec();
        other[2000] ^= 0xFF;
        let mut more = FIXTURE.to_vec();
        more.push(0);
        let base = serve(vec![("/other", 200, other), ("/more", 200, more)], 2);
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        switch_on(&service);
        let Err(CoreError::Remote(error)) =
            download(&service, &[format!("{base}/other"), format!("{base}/more")]).await
        else {
            panic!("refused");
        };
        assert!(error.contains("not the file winer knows"), "{error}");
        assert!(error.contains("more bytes"), "{error}");
        assert!(!dir.path().join("comeback-library.json").exists());
        assert!(!service.comeback_library().downloaded);
        assert!(
            service.settings().comeback.library.enabled,
            "a failed download leaves the switch as it was"
        );
    }

    #[tokio::test]
    async fn a_library_that_cannot_be_written_leaves_the_old_one_and_its_switch() {
        let dir = tempfile::tempdir().unwrap();
        let base = serve(vec![("/ok", 200, FIXTURE.to_vec())], 2);
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let status = download(&service, &[format!("{base}/ok")]).await.unwrap();
        switch_on(&service);
        // The file's place is taken by a directory, so the next write fails.
        let file = dir.path().join("comeback-library.json");
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(matches!(
            download(&service, &[format!("{base}/ok")]).await,
            Err(CoreError::Io(_))
        ));
        assert!(
            service.settings().comeback.library.enabled,
            "the switch is put back as it was"
        );
        assert_eq!(
            service.comeback_library(),
            status,
            "the library held is kept"
        );
    }

    /// The real file through the real mirrors: needs the internet, so it runs only when asked
    /// (`cargo test -p winer-core pinned_library -- --ignored`), before a pull request.
    #[tokio::test]
    #[ignore = "downloads from the internet"]
    async fn the_pinned_library_downloads_and_reads() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let status = service.download_comeback_library().await.unwrap();
        let library = library_now(&service);
        println!(
            "mild {} strong {} sha256 {} source {}",
            status.mild, status.strong, library.sha256, library.source
        );
        assert_eq!(library.sha256, comeback::LIBRARY_SHA256);
        assert!(status.mild > 600 && status.strong > 900, "{status:?}");
        assert!(
            library
                .mild
                .iter()
                .chain(&library.strong)
                .all(|line| !line.is_empty() && line.chars().count() <= 200)
        );
    }
}
