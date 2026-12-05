//! What a player was in one game: the one place that decides a line's role. The history's chips,
//! the ability radar's role filter and the game score's role weights all ask here.
//!
//! For now a line's role is its champion's first role in the client's champion list, as the score
//! has always read it. The role classifier (the champion's client roles as the prior, this game's
//! items, damage mix and, on the Rift, its position as the evidence) replaces the body of
//! [`game_role`]; everything that shows or weighs a role follows it.

use crate::{
    model::{Game, Participant},
    rating::{Role, Roles},
};

/// The role `participant` played `game` in: its champion's first client role, `None` where the
/// catalog does not name one (no client connected yet, a champion newer than the catalog). `game`
/// is the whole game, for the classifier: its mode, and every line's items and damage.
pub fn game_role(_game: &Game, participant: &Participant, roles: &Roles) -> Option<Role> {
    roles.get(&participant.champion_id).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_plays_its_champions_first_client_role_until_the_classifier_reads_the_game() {
        let roles = Roles::from([(98, Role::Tank), (16, Role::Support)]);
        let game = Game::default();
        let shen = Participant {
            champion_id: 98,
            ..Participant::default()
        };
        let unknown = Participant {
            champion_id: 950,
            ..Participant::default()
        };
        assert_eq!(game_role(&game, &shen, &roles), Some(Role::Tank));
        assert_eq!(game_role(&game, &unknown, &roles), None);
        assert_eq!(
            game_role(&game, &shen, &Roles::new()),
            None,
            "no catalog yet"
        );
    }
}
