//! The service's side of `crate::onboarding`: the games it watched from champ select to their end
//! and the days it was connected, counted for the Star invitation and the WeChat card, and the
//! window's reads and answers, which the shell passes on with the app's version.

use super::{Client, Service, lock, now_ms};
use crate::{
    onboarding::{ManifestEntry, OnboardingView, StarMoment},
    view::Phase,
};

impl Service {
    /// Follows the game of the champ select seen, as the phase moves to `phase`: its end is
    /// counted once; a dodge, a new queue or a lobby lets it go uncounted.
    pub(super) fn follow_watched_game(&self, client: &Client, phase: Phase) {
        let ended = {
            let mut live = lock(&client.live);
            match phase {
                Phase::EndOfGame => live.watched_game.take().map(|game_id| {
                    // A custom game can leave champ select's id at 0; the game's own then names it.
                    if game_id != 0 {
                        game_id
                    } else {
                        live.gameflow
                            .as_ref()
                            .map_or(0, |session| session.game_data.game_id)
                    }
                }),
                Phase::None
                | Phase::Lobby
                | Phase::Matchmaking
                | Phase::ReadyCheck
                | Phase::CheckedIntoTournament => {
                    live.watched_game = None;
                    None
                }
                _ => None,
            }
        };
        if let Some(game_id) = ended
            && self.inner.onboarding.record_game(game_id, now_ms())
        {
            tracing::debug!(game_id, "a game watched from champ select to its end");
        }
    }

    /// The window's view of the onboarding record for app version `running`, the window bundling
    /// `manifests`.
    pub fn onboarding(&self, running: &str, manifests: &[ManifestEntry]) -> OnboardingView {
        self.inner.onboarding.view(running, manifests, now_ms())
    }

    /// The automatic introduction of `running` opened.
    pub fn mark_whats_new_seen(&self, running: &str) {
        self.inner.onboarding.mark_seen(running);
    }

    /// This build sends usage statistics and shows notice number `notice` (the shell's
    /// `telemetry::NOTICE`); a build that sends nothing never calls it and shows no notice.
    pub fn set_telemetry_notice(&self, notice: u32) {
        self.inner.onboarding.set_telemetry_notice(notice);
    }

    /// The usage statistics' notice showed.
    pub fn mark_telemetry_notice_seen(&self) {
        self.inner.onboarding.mark_telemetry_notice_seen();
    }

    /// The 开始使用 card's ✕.
    pub fn dismiss_welcome(&self) {
        self.inner.onboarding.dismiss_welcome();
    }

    /// A Star prompt for `moment` is about to show in app version `running`: whether the caps
    /// allow it, recorded as shown when they do.
    pub fn ask_star(&self, running: &str, moment: StarMoment) -> bool {
        self.inner.onboarding.ask_star(moment, now_ms(), running)
    }

    /// The browser opened the repository's page.
    pub fn star_opened(&self) {
        self.inner.onboarding.star_opened();
    }

    /// The WeChat card is about to show in app version `running`: whether the caps allow it,
    /// recorded as shown when they do.
    pub fn ask_wechat(&self, running: &str) -> bool {
        self.inner.onboarding.ask_wechat(running, now_ms())
    }

    /// 已关注, as the user says it: the WeChat card never comes again.
    pub fn wechat_followed(&self) {
        self.inner.onboarding.wechat_followed();
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tokio::runtime::Handle;

    use super::*;
    use crate::{model::ChampSelectSession, service::tests::quiet_client};

    fn session(game_id: i64) -> ChampSelectSession {
        serde_json::from_value(serde_json::json!({
            "gameId": game_id, "queueId": 450, "localPlayerCellId": 0,
            "myTeam": [{"cellId": 0, "championId": 0}]
        }))
        .unwrap()
    }

    fn manifests() -> Vec<ManifestEntry> {
        vec![ManifestEntry {
            version: "0.0.28".into(),
            highlights: true,
        }]
    }

    #[tokio::test]
    async fn a_game_counts_once_it_ends_after_its_champ_select_was_seen() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::ChampSelect);
        service.on_champ_select(&client, Some(session(41)));
        for phase in [
            Phase::GameStart,
            Phase::InProgress,
            Phase::WaitingForStats,
            Phase::PreEndOfGame,
            Phase::EndOfGame,
            Phase::EndOfGame,
        ] {
            service.follow_watched_game(&client, phase);
        }
        assert_eq!(service.onboarding("0.0.28", &manifests()).games, 1, "once");
        // A game winer did not see from champ select (connected mid-game) does not count.
        service.follow_watched_game(&client, Phase::InProgress);
        service.follow_watched_game(&client, Phase::EndOfGame);
        assert_eq!(service.onboarding("0.0.28", &manifests()).games, 1);
    }

    #[tokio::test]
    async fn a_dodged_champ_select_counts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::ChampSelect);
        service.on_champ_select(&client, Some(session(42)));
        service.follow_watched_game(&client, Phase::Lobby);
        service.follow_watched_game(&client, Phase::EndOfGame);
        assert_eq!(service.onboarding("0.0.28", &manifests()).games, 0);
    }

    #[tokio::test]
    async fn the_first_counted_game_of_a_new_install_allows_its_first_success() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert!(
            service.onboarding("0.0.28", &manifests()).welcome,
            "no settings and no client version seen: a new install"
        );
        service.inner.onboarding.record_day(now_ms());
        let client = quiet_client(Phase::ChampSelect);
        service.on_champ_select(&client, Some(session(43)));
        service.follow_watched_game(&client, Phase::EndOfGame);
        let view = service.onboarding("0.0.28", &manifests());
        assert!(!view.welcome, "the card goes after the first game");
        assert!(view.star_moments.contains(&StarMoment::FirstSuccess));
        assert!(service.ask_star("0.0.28", StarMoment::FirstSuccess));
        assert!(
            !service.ask_star("0.0.28", StarMoment::Shared),
            "the next prompt waits fourteen days"
        );
    }

    #[tokio::test]
    async fn settings_or_a_client_version_seen_before_make_an_upgrade() {
        for file in ["settings.json", "diagnostics.json"] {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join(file), b"{}").unwrap();
            let service = Service::new(dir.path().join("settings.json"), Handle::current());
            let view = service.onboarding("0.0.28", &manifests());
            assert!(!view.welcome, "{file}");
            assert_eq!(view.whats_new.versions, ["0.0.28"], "{file}");
            service.mark_whats_new_seen("0.0.28");
            assert!(
                service
                    .onboarding("0.0.28", &manifests())
                    .whats_new
                    .versions
                    .is_empty()
            );
            assert!(dir.path().join("onboarding.json").exists());
        }
    }
}
