//! The TypeScript declarations of every type the window and the plugin receive, as one file:
//! `packages/shared/src/bindings.ts`. `cargo test -p winer-core` fails when it is stale;
//! `UPDATE_BINDINGS=1 cargo test -p winer-core bindings` rewrites it.

use ts_rs::{Config, TS};

use crate::{
    ability, backup, bridge, builds, export, loadout, notes, onboarding, plugin, profile, rating,
    rewards, settings, view,
};

pub fn typescript() -> String {
    let config = Config::new().with_large_int("number");
    let mut out = String::from(
        "// Generated from crates/core by `UPDATE_BINDINGS=1 cargo test -p winer-core bindings`. Do not edit.\n",
    );
    macro_rules! declare {
        ($($ty:ty),+ $(,)?) => {$(
            out.push_str("\nexport ");
            out.push_str(&<$ty as TS>::decl(&config));
            out.push('\n');
        )+};
    }
    declare!(
        view::Snapshot,
        view::Update,
        view::Patch,
        view::Event,
        view::Connection,
        view::Phase,
        view::RiotId,
        view::Me,
        view::Tier,
        view::Rank,
        view::Ranked,
        view::Position,
        view::ChampSelectView,
        view::TimerView,
        view::GameView,
        view::Seat,
        view::MarkedPlayer,
        view::PickStats,
        view::Mastery,
        view::RankedQueue,
        view::RankedRecord,
        view::SeatRating,
        view::PlayerStats,
        view::PlayerSummary,
        view::RecentForm,
        view::RecentMatch,
        view::FormSource,
        view::ModeFamily,
        view::ChampionForm,
        view::MatchPage,
        view::HistorySource,
        view::Side,
        view::MatchSummary,
        view::MatchDetail,
        view::PostGameView,
        view::TeamDetail,
        view::PlayerLine,
        view::Award,
        view::Feat,
        view::GameData,
        view::ChampionInfo,
        view::AssetInfo,
        view::AugmentInfo,
        view::Rarity,
        view::AugmentDetail,
        view::QueueInfo,
        view::Notice,
        view::NoticeKind,
        view::PlayerProfile,
        view::Presence,
        view::AppInfo,
        view::UpdateStatus,
        export::ExportFormat,
        notes::NoteTag,
        notes::PlayerNote,
        notes::NoteEntry,
        notes::NoteImport,
        notes::NoteExport,
        notes::NotesStatus,
        onboarding::StarMoment,
        onboarding::ManifestEntry,
        onboarding::WhatsNewDue,
        onboarding::OnboardingView,
        view::Recommendation,
        view::RecommendReason,
        view::DiagnosticsReport,
        view::Check,
        view::CheckId,
        view::CheckStatus,
        view::CheckReason,
        view::CheckFailure,
        view::IpcError,
        view::ErrorCode,
        // Social.
        view::FriendsView,
        view::FriendView,
        view::FriendStatus,
        view::LobbyView,
        view::LobbyMember,
        view::LanePreference,
        view::HotkeyStatus,
        settings::Settings,
        settings::Appearance,
        settings::Theme,
        settings::Accent,
        settings::Density,
        settings::General,
        settings::DetailsMode,
        settings::PostGameSettings,
        settings::Language,
        settings::Automation,
        settings::AcceptRule,
        settings::PickRule,
        settings::BanRule,
        settings::CalloutRule,
        settings::Audience,
        settings::CalloutDelivery,
        settings::TierSet,
        settings::BenchRule,
        settings::Scopes,
        settings::Mode,
        settings::ChampionPool,
        settings::PluginSettings,
        settings::MarkSettings,
        settings::MarkTags,
        // The profile tools: background, challenges, rank disguise, remembered status, backups.
        settings::ProfileSettings,
        settings::RankDisguise,
        settings::DisguiseQueue,
        settings::Division,
        settings::PresenceRule,
        profile::SkinChoice,
        profile::ChallengeProfile,
        profile::ChallengeToken,
        profile::TitleChoice,
        profile::BannerChoice,
        profile::BannerKind,
        profile::Crest,
        profile::IconChange,
        profile::CrestChange,
        // Rewards the client holds for the player.
        rewards::RewardsView,
        rewards::PendingGrant,
        rewards::GrantReward,
        rewards::GrantChoice,
        rewards::ClaimReport,
        rewards::ClaimFailure,
        rewards::ClaimFailed,
        backup::BackupInfo,
        backup::BackupChannel,
        plugin::PluginStatus,
        bridge::BridgeMessage,
        bridge::PluginMessage,
        bridge::LogLevel,
    );
    // Runes, spells, builds and item sets.
    declare!(
        settings::LoadoutRule,
        settings::BuildSettings,
        settings::RiftSource,
        settings::ModeSource,
        loadout::LoadoutSummary,
        loadout::PageOutcome,
        // Champ select's runes and spells: the view, the user's own setups, the requests.
        loadout::LoadoutView,
        loadout::LoadoutCurrent,
        loadout::LoadoutAuto,
        loadout::AugmentPick,
        loadout::Setup,
        loadout::ItemBuild,
        loadout::ItemBlock,
        loadout::ItemCount,
        // The 我的方案 dialog: each setup with what it is for, what an update took from the client,
        // and the spells each mode offers.
        loadout::PresetKey,
        loadout::SavedSetup,
        loadout::SetupUpdate,
        view::ModeSpells,
        loadout::RecommendationState,
        loadout::LoadoutRecommendation,
        loadout::RecommendedBy,
        loadout::LoadoutOrigin,
        loadout::AppliedLoadout,
        loadout::LoadoutPart,
        loadout::LoadoutTarget,
        loadout::LoadoutAction,
        loadout::LoadoutDone,
        loadout::ItemsLeft,
        builds::BuildSource,
        builds::Build,
        builds::Rates,
        builds::SpellOption,
        builds::RunePage,
        builds::RuneOption,
        builds::ItemOption,
        builds::Ability,
        builds::SkillOrder,
        builds::Matchup,
        builds::Matchups,
        builds::AugmentTier,
        builds::AugmentOption,
    );
    // Storage: what winer keeps on disk and in memory, and the cleanup.
    declare!(
        view::DiskUse,
        view::MemoryUse,
        view::StorageLimits,
        view::StorageReport,
        view::CleanupReport,
        view::StoredKind,
        view::StoredShare,
        view::HistoryStoreProblem,
        view::HistoryStoreReport,
        view::HistoryTrim,
        view::StoredPlayer,
        view::OfflineHistory,
    );
    // The history panel in the client.
    declare!(bridge::PanelHistory, bridge::PanelGame);
    // The callout's shortcut, the game's chat and whose lines are typed there.
    declare!(
        view::CalloutHotkeyStatus,
        view::CalloutSkip,
        settings::GameTeams
    );
    // The callout's two ways of writing a player.
    declare!(settings::CalloutStyle);
    // History: what the numbers count, custom games, a player rated alone.
    declare!(
        view::GameKind,
        view::FormScope,
        view::PlayerStanding,
        settings::HistorySettings,
        settings::HistoryStoreSettings,
        // Where the share dialog starts.
        settings::ShareDefaults,
        settings::ShareGameCard,
    );
    // The Quick chat and Phrases pages (`comeback`).
    declare!(
        settings::ComebackSettings,
        settings::QuickMessage,
        settings::PostGameRule,
        settings::LibraryRule,
        settings::LibraryLevel,
        view::ComebackPlace,
        view::ComebackLibrary,
        view::ComebackLibraryLines,
        view::ComebackLibrarySaved,
        view::PhraseSkip,
        view::PhraseTrigger,
        settings::TradeRule,
        settings::CustomSpacing,
    );
    // The ability card (能力评价) and each game's role.
    declare!(
        rating::Role,
        ability::AbilityMode,
        ability::AbilityView,
        ability::RoleGames,
        ability::AbilityAxis,
        ability::AbilityKey,
        ability::DamageMix,
        ability::SampleLabel,
    );
    // 设置 › 关于 › 使用统计 (the shell's `telemetry.rs`).
    declare!(
        view::TelemetryEvent,
        view::TelemetryOutcome,
        view::TelemetrySend,
        view::TelemetryStatus,
    );
    // 对局 › WeGame 生涯数据, and the experimental WeGame source's figures on each seat (`wegame`).
    declare!(
        settings::ExperimentalSettings,
        view::WegameStatus,
        view::CareerLookup,
    );
    out
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    #[test]
    fn bindings_are_current() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/shared/src/bindings.ts");
        let expected = super::typescript();
        if std::env::var_os("UPDATE_BINDINGS").is_some() {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, &expected).unwrap();
        }
        let actual = fs::read_to_string(&path).unwrap_or_default();
        assert!(
            actual == expected,
            "{} is stale; run `UPDATE_BINDINGS=1 cargo test -p winer-core bindings`",
            path.display()
        );
    }
}
