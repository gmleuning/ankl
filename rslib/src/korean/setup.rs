// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use anki_proto::deck_config::deck_config::config::LeechAction;
use anki_proto::deck_config::deck_config::config::QuestionAction;
use anki_proto::notetypes::stock_notetype::OriginalStockKind;

use super::notetype::fill_missing_pronunciation;
use super::notetype::korean_vocabulary_notetype;
use crate::config::BoolKey;
use crate::decks::NativeDeckName;
use crate::prelude::*;

const CARDS_PER_ROUND: u32 = 10;

impl Collection {
    /// Items that already exist are left alone, so it's safe to do this again
    /// after customizing them. Returns the id of the Korean deck.
    pub(crate) fn set_up_korean_study(&mut self) -> Result<OpOutput<DeckId>> {
        let op = Op::Custom(self.tr.korean_set_up_study().into());
        self.transact(op, |col| {
            let notetype_id = col.get_or_add_korean_notetype()?;
            let deck_id = col.get_or_add_korean_deck()?;
            col.set_last_notetype_for_deck(deck_id, notetype_id)?;
            col.set_last_deck_for_notetype(notetype_id, deck_id)?;
            col.set_current_deck_inner(deck_id)?;
            if col.get_cards_per_round() == 0 {
                col.set_cards_per_round(CARDS_PER_ROUND)?;
            }
            // The desired retention has no effect without FSRS. If there are reviews
            // already, turning it on changes how other decks are scheduled, which
            // should be left to the user.
            if col.storage.revlog_is_empty()? {
                col.set_config_bool_inner(BoolKey::Fsrs, true)?;
            }
            Ok(deck_id)
        })
    }

    fn get_or_add_korean_notetype(&mut self) -> Result<NotetypeId> {
        for nt in self.get_all_notetypes()? {
            if nt.config.original_stock_kind() == OriginalStockKind::KoreanVocabulary {
                return Ok(nt.id);
            }
        }
        let usn = self.usn()?;
        let mut nt = korean_vocabulary_notetype(&self.tr);
        nt.set_modified(usn);
        let previous = self.get_current_notetype_id();
        self.add_notetype_inner(&mut nt, usn, false)?;
        if let Some(previous) = previous {
            self.set_current_notetype_id(previous)?;
        }
        Ok(nt.id)
    }

    fn get_or_add_korean_deck(&mut self) -> Result<DeckId> {
        let name = NativeDeckName::from_human_name(self.tr.korean_deck_name());
        if let Some(existing) = self.storage.get_deck_id(name.as_native_str())? {
            return Ok(existing);
        }
        let config_id = self.get_or_add_korean_deck_config()?;
        let mut deck = Deck::new_normal();
        deck.name = name;
        let normal = deck.normal_mut()?;
        normal.config_id = config_id.0;
        normal.description = self.tr.korean_deck_description().into();
        let usn = self.usn()?;
        self.add_deck_inner(&mut deck, usn)?;
        Ok(deck.id)
    }

    fn get_or_add_korean_deck_config(&mut self) -> Result<DeckConfigId> {
        let name = self.tr.korean_deck_options_name().into_owned();
        if let Some(existing) = self.storage.get_deck_config_id_by_name(&name)? {
            return Ok(existing);
        }
        let mut config = small_daily_dose(name);
        let usn = self.usn()?;
        self.add_deck_config_inner(&mut config, Some(usn))?;
        Ok(config.id)
    }

    /// Returns the number of modified notes.
    pub(crate) fn fill_korean_pronunciations(
        &mut self,
        note_ids: &[NoteId],
    ) -> Result<OpOutput<usize>> {
        let op = Op::Custom(self.tr.korean_fill_pronunciation().into());
        self.transact(op, |col| {
            let mut count = 0;
            for &note_id in note_ids {
                let mut note = col.storage.get_note(note_id)?.or_not_found(note_id)?;
                let notetype = col
                    .get_notetype(note.notetype_id)?
                    .or_invalid("missing note type")?;
                if fill_missing_pronunciation(&notetype, &mut note) {
                    col.update_note_inner(&mut note)?;
                    count += 1;
                }
            }
            Ok(count)
        })
    }
}

/// Settings for about 10 minutes a day.
///
/// In simulations with the default FSRS parameters, 3 new cards a day at 85%
/// retention lead to 28 daily reviews on average, and 33 on busy days. The
/// limit has to be higher than that: only then does a backlog get smaller on
/// its own after a break. It must not be much higher, or the first day back is
/// overwhelming.
fn small_daily_dose(name: String) -> DeckConfig {
    let mut config = DeckConfig {
        name,
        ..Default::default()
    };
    let inner = &mut config.inner;
    inner.new_per_day = 3;
    inner.reviews_per_day = 40;
    inner.desired_retention = 0.85;
    // Seeing a word on one card gives away the answer to its other cards.
    inner.bury_new = true;
    inner.bury_reviews = true;
    inner.bury_interday_learning = true;
    inner.leech_action = LeechAction::Suspend as i32;
    // Only has an effect if auto advance is turned on. A reminder brings back
    // attention without recording a wrong answer, which would distort scheduling.
    inner.seconds_to_show_question = 20.0;
    inner.question_action = QuestionAction::ShowReminder as i32;
    config
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::tests::open_test_collection_with_learning_card;

    #[test]
    fn setup_selects_a_deck_that_adds_korean_notes_with_a_small_workload() -> Result<()> {
        let mut col = Collection::new();
        let deck_id = col.set_up_korean_study()?.output;

        assert_eq!(col.get_current_deck_id(), deck_id);
        assert_eq!(col.get_cards_per_round(), CARDS_PER_ROUND);
        assert!(col.get_config_bool(BoolKey::Fsrs));

        let defaults = col.defaults_for_adding(DeckId(0))?;
        assert_eq!(defaults.deck_id, deck_id);
        let notetype = col.get_notetype(defaults.notetype_id)?.unwrap();
        assert_eq!(
            notetype.config.original_stock_kind(),
            OriginalStockKind::KoreanVocabulary
        );

        let deck = col.get_deck(deck_id)?.unwrap();
        let config = col.get_deck_config(deck.config_id().unwrap(), false)?;
        assert_eq!(config.unwrap().inner.new_per_day, 3);
        Ok(())
    }

    #[test]
    fn setup_keeps_existing_items_when_run_again() -> Result<()> {
        let mut col = Collection::new();
        let deck_id = col.set_up_korean_study()?.output;
        let config_id = col.get_deck(deck_id)?.unwrap().config_id().unwrap();
        let mut config = col.get_deck_config(config_id, false)?.unwrap();
        config.inner.new_per_day = 5;
        col.add_or_update_deck_config(&mut config)?;
        col.set_cards_per_round(20)?;
        let notetype_count = col.get_all_notetypes()?.len();
        let config_count = col.storage.all_deck_config()?.len();

        assert_eq!(col.set_up_korean_study()?.output, deck_id);

        assert_eq!(col.get_all_notetypes()?.len(), notetype_count);
        assert_eq!(col.storage.all_deck_config()?.len(), config_count);
        let config = col.get_deck_config(config_id, false)?.unwrap();
        assert_eq!(config.inner.new_per_day, 5);
        assert_eq!(col.get_cards_per_round(), 20);
        Ok(())
    }

    #[test]
    fn setup_does_not_change_options_of_existing_deck() -> Result<()> {
        let mut col = Collection::new();
        let existing = DeckAdder::new("Korean").add(&mut col);

        let deck_id = col.set_up_korean_study()?.output;

        assert_eq!(deck_id, existing.id);
        let deck = col.get_deck(deck_id)?.unwrap();
        assert_eq!(deck.config_id(), existing.config_id());
        Ok(())
    }

    #[test]
    fn setup_does_not_turn_on_fsrs_when_there_are_reviews() -> Result<()> {
        let mut col = open_test_collection_with_learning_card();
        col.set_up_korean_study()?;
        assert!(!col.get_config_bool(BoolKey::Fsrs));
        Ok(())
    }

    #[test]
    fn setup_can_be_undone() -> Result<()> {
        let mut col = Collection::new();
        let deck_id = col.set_up_korean_study()?.output;

        col.undo()?;

        assert!(col.get_deck(deck_id)?.is_none());
        assert!(!col.get_config_bool(BoolKey::Fsrs));
        assert_eq!(col.get_cards_per_round(), 0);
        Ok(())
    }

    #[test]
    fn filling_pronunciations_counts_only_modified_notes() -> Result<()> {
        let mut col = Collection::new();
        let deck_id = col.set_up_korean_study()?.output;
        let ntid = col.defaults_for_adding(DeckId(0))?.notetype_id;
        let nt = col.get_notetype(ntid)?.unwrap();
        let mut notes = ["학교", "나무"].map(|word| {
            NoteAdder::new(&nt)
                .fields(&[word, "", "", "", "", "", "", ""])
                .deck(deck_id)
                .add(&mut col)
        });
        for note in &mut notes {
            // notes added by other clients have no pronunciation
            note.set_field(4, "")?;
            col.update_note(note)?;
        }

        let out = col.fill_korean_pronunciations(&notes.map(|note| note.id))?;

        assert_eq!(out.output, 1);
        Ok(())
    }
}
