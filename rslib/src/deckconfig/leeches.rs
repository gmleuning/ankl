// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use anki_proto::scheduler::bury_or_suspend_cards_request::Mode as BuryOrSuspendMode;

use super::LeechAction;
use crate::config::BoolKey;
use crate::config::SchedulerVersion;
use crate::prelude::*;

/// Cards with at least this interval are doing well, even if they used to be
/// forgotten often.
const MATURE_INTERVAL: u32 = 21;

impl Collection {
    /// Leeches used to be only tagged by default. This changes all options to
    /// suspend them, and suspends the ones that are still being forgotten.
    ///
    /// Only done once per collection, so that options can be changed back.
    /// Returns the number of cards that have been suspended.
    pub(crate) fn suspend_leeches_by_default(&mut self) -> Result<usize> {
        if self.get_config_bool(BoolKey::LeechesSuspendedByDefault)
            || self.scheduler_version() == SchedulerVersion::V1
        {
            return Ok(0);
        }
        self.transact_no_undo(|col| {
            let usn = col.usn()?;
            for original in col.storage.all_deck_config()? {
                let mut config = original.clone();
                config.inner.leech_action = LeechAction::Suspend as i32;
                col.update_deck_config_inner(&mut config, original, Some(usn))?;
            }
            let leeches = col.struggling_leeches()?;
            let count = col.bury_or_suspend_cards_inner(leeches, BuryOrSuspendMode::Suspend)?;
            col.set_config_bool_inner(BoolKey::LeechesSuspendedByDefault, true)?;
            Ok(count)
        })
    }

    fn struggling_leeches(&mut self) -> Result<Vec<Card>> {
        let decks = self.storage.get_decks_map()?;
        let configs = self.storage.get_deck_config_map()?;
        let mut cards = self.all_cards_for_search("tag:leech -is:suspended")?;
        // The tag is on the note, but its other cards may be easy.
        cards.retain(|card| {
            let threshold = decks
                .get(&card.original_or_current_deck_id())
                .and_then(|deck| deck.config_id())
                .and_then(|id| configs.get(&id))
                .map_or(0, |config| config.inner.leech_threshold);
            threshold > 0 && card.lapses >= threshold && card.interval < MATURE_INTERVAL
        });
        Ok(cards)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::card::CardQueue;
    use crate::tests::CardAdder;

    fn set_leech_action(col: &mut Collection, action: LeechAction) {
        let mut config = default_config(col);
        config.inner.leech_action = action as i32;
        col.add_or_update_deck_config(&mut config).unwrap();
    }

    fn default_config(col: &mut Collection) -> DeckConfig {
        col.get_deck_config(DeckConfigId(1), false)
            .unwrap()
            .unwrap()
    }

    fn add_card(col: &mut Collection, tag: &str, lapses: u32, interval: u32) -> CardId {
        let mut card = CardAdder::new().due_dates(["0"]).add(col).remove(0);
        card.lapses = lapses;
        card.interval = interval;
        col.storage.update_card(&card).unwrap();
        if !tag.is_empty() {
            col.add_tags_to_notes(&[card.note_id], tag).unwrap();
        }
        card.id
    }

    fn is_suspended(col: &Collection, card_id: CardId) -> bool {
        col.storage.get_card(card_id).unwrap().unwrap().queue == CardQueue::Suspended
    }

    #[test]
    fn existing_options_are_changed_to_suspend_leeches() -> Result<()> {
        let mut col = Collection::new();
        set_leech_action(&mut col, LeechAction::TagOnly);

        col.suspend_leeches_by_default()?;

        let action = default_config(&mut col).inner.leech_action();
        assert_eq!(action, LeechAction::Suspend);
        Ok(())
    }

    #[test]
    fn only_leeches_that_are_still_being_forgotten_are_suspended() -> Result<()> {
        let mut col = Collection::new();
        let struggling = add_card(&mut col, "leech", 9, 3);
        let recovered = add_card(&mut col, "leech", 9, 60);
        let easy_sibling = add_card(&mut col, "leech", 0, 3);
        let untagged = add_card(&mut col, "", 9, 3);

        let count = col.suspend_leeches_by_default()?;

        assert_eq!(count, 1);
        assert!(is_suspended(&col, struggling));
        for card_id in [recovered, easy_sibling, untagged] {
            assert!(!is_suspended(&col, card_id));
        }
        Ok(())
    }

    #[test]
    fn later_changes_by_the_user_are_kept() -> Result<()> {
        let mut col = Collection::new();
        col.suspend_leeches_by_default()?;
        set_leech_action(&mut col, LeechAction::TagOnly);
        let unsuspended = add_card(&mut col, "leech", 9, 3);

        let count = col.suspend_leeches_by_default()?;

        assert_eq!(count, 0);
        assert!(!is_suspended(&col, unsuspended));
        let action = default_config(&mut col).inner.leech_action();
        assert_eq!(action, LeechAction::TagOnly);
        Ok(())
    }
}
