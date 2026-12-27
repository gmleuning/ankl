// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use anki_proto::deck_config::deck_config::config::LeechAction;
use anki_proto::deck_config::deck_config::config::QuestionAction;
use anki_proto::notetypes::stock_notetype::OriginalStockKind;

use super::notetype::add_missing_fields;
use super::notetype::fill_missing_forms;
use super::notetype::korean_sentence_notetype;
use super::notetype::korean_vocabulary_notetype;
use super::notetype::update_forms_after_edit;
use crate::config::BoolKey;
use crate::decks::NativeDeckName;
use crate::prelude::*;

const CARDS_PER_ROUND: u32 = 10;

impl Collection {
    /// Items that already exist are kept, so it's safe to do this again after
    /// customizing them. Returns the id of the Korean deck.
    pub(crate) fn set_up_korean_study(
        &mut self,
        add_starter_words: bool,
    ) -> Result<OpOutput<DeckId>> {
        let op = Op::Custom(self.tr.korean_set_up_study().into());
        self.transact(op, |col| {
            let previous_notetype = col.get_current_notetype_id();
            let notetype_id = col.get_or_add_korean_vocabulary_notetype()?;
            col.get_or_add_korean_sentence_notetype()?;
            let deck_id = col.get_or_add_korean_deck()?;
            if add_starter_words {
                let starter_deck_id = col.get_or_add_starter_deck(deck_id)?;
                col.add_starter_words(notetype_id, starter_deck_id)?;
            }
            // new notes go to the main deck, and the notetype is only preselected there
            if let Some(previous) = previous_notetype {
                col.set_current_notetype_id(previous)?;
            }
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

    pub(super) fn korean_vocabulary_notetype_id(&mut self) -> Result<Option<NotetypeId>> {
        self.notetype_id_of_kind(OriginalStockKind::KoreanVocabulary)
    }

    fn notetype_id_of_kind(&mut self, kind: OriginalStockKind) -> Result<Option<NotetypeId>> {
        Ok(self
            .get_all_notetypes()?
            .iter()
            .find(|nt| nt.config.original_stock_kind() == kind)
            .map(|nt| nt.id))
    }

    fn get_or_add_korean_vocabulary_notetype(&mut self) -> Result<NotetypeId> {
        let Some(id) = self.korean_vocabulary_notetype_id()? else {
            return self.add_korean_notetype(korean_vocabulary_notetype(&self.tr));
        };
        let original = self.storage.get_notetype(id)?.or_not_found(id)?;
        let mut nt = original.clone();
        if add_missing_fields(&mut nt, &self.tr) {
            let usn = self.usn()?;
            nt.set_modified(usn);
            self.add_or_update_notetype_with_existing_id_inner(
                &mut nt,
                Some(original),
                usn,
                false,
            )?;
            let note_ids = self.search_notes_unordered(id)?;
            self.fill_korean_forms_inner(&note_ids)?;
        }
        Ok(id)
    }

    fn get_or_add_korean_sentence_notetype(&mut self) -> Result<NotetypeId> {
        match self.notetype_id_of_kind(OriginalStockKind::KoreanSentence)? {
            Some(id) => Ok(id),
            None => self.add_korean_notetype(korean_sentence_notetype(&self.tr)),
        }
    }

    fn add_korean_notetype(&mut self, mut nt: Notetype) -> Result<NotetypeId> {
        let usn = self.usn()?;
        nt.set_modified(usn);
        self.add_notetype_inner(&mut nt, usn, false)?;
        Ok(nt.id)
    }

    /// The starter words have a deck of their own below the main one. As new
    /// cards are gathered in the order of decks by default, words added by the
    /// user are studied first, instead of after all of the starter words.
    fn get_or_add_starter_deck(&mut self, parent_id: DeckId) -> Result<DeckId> {
        let parent = self.get_deck(parent_id)?.or_not_found(parent_id)?;
        let name = format!(
            "{}::{}",
            parent.human_name(),
            self.tr.korean_starter_deck_name()
        );
        let config_id = parent.config_id().or_invalid("home deck is filtered")?;
        self.get_or_add_deck(&name, |_| Ok(config_id), "")
    }

    pub(super) fn get_or_add_korean_deck(&mut self) -> Result<DeckId> {
        let name = self.tr.korean_deck_name().into_owned();
        let description = self.tr.korean_deck_description().into_owned();
        self.get_or_add_deck(&name, Self::get_or_add_korean_deck_config, &description)
    }

    fn get_or_add_deck(
        &mut self,
        human_name: &str,
        config_id: impl FnOnce(&mut Self) -> Result<DeckConfigId>,
        description: &str,
    ) -> Result<DeckId> {
        let name = NativeDeckName::from_human_name(human_name);
        if let Some(existing) = self.storage.get_deck_id(name.as_native_str())? {
            return Ok(existing);
        }
        let config_id = config_id(self)?;
        let mut deck = Deck::new_normal();
        deck.name = name;
        let normal = deck.normal_mut()?;
        normal.config_id = config_id.0;
        normal.description = description.into();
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
    pub(crate) fn fill_korean_forms(&mut self, note_ids: &[NoteId]) -> Result<OpOutput<usize>> {
        let op = Op::Custom(self.tr.korean_fill_forms().into());
        self.transact(op, |col| col.fill_korean_forms_inner(note_ids))
    }

    fn fill_korean_forms_inner(&mut self, note_ids: &[NoteId]) -> Result<usize> {
        let mut count = 0;
        for &note_id in note_ids {
            let mut note = self.storage.get_note(note_id)?.or_not_found(note_id)?;
            let notetype = self
                .get_notetype(note.notetype_id)?
                .or_invalid("missing note type")?;
            if fill_missing_forms(&notetype, &mut note) {
                self.update_note_inner(&mut note)?;
                count += 1;
            }
        }
        Ok(count)
    }

    /// Only changes the provided note, and not the collection.
    pub(super) fn update_korean_forms_after_edit(
        &mut self,
        note: &mut Note,
        previous_word: &str,
    ) -> Result<()> {
        let notetype = self
            .get_notetype(note.notetype_id)?
            .or_invalid("missing note type")?;
        update_forms_after_edit(&notetype, note, previous_word);
        Ok(())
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
    use std::collections::HashSet;

    use super::*;
    use crate::tests::open_test_collection_with_learning_card;

    #[test]
    fn setup_selects_a_deck_that_adds_korean_notes_with_a_small_workload() -> Result<()> {
        let mut col = Collection::new();
        let deck_id = col.set_up_korean_study(false)?.output;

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
        let deck_id = col.set_up_korean_study(false)?.output;
        let config_id = col.get_deck(deck_id)?.unwrap().config_id().unwrap();
        let mut config = col.get_deck_config(config_id, false)?.unwrap();
        config.inner.new_per_day = 5;
        col.add_or_update_deck_config(&mut config)?;
        col.set_cards_per_round(20)?;
        let notetype_count = col.get_all_notetypes()?.len();
        let config_count = col.storage.all_deck_config()?.len();

        assert_eq!(col.set_up_korean_study(false)?.output, deck_id);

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

        let deck_id = col.set_up_korean_study(false)?.output;

        assert_eq!(deck_id, existing.id);
        let deck = col.get_deck(deck_id)?.unwrap();
        assert_eq!(deck.config_id(), existing.config_id());
        Ok(())
    }

    #[test]
    fn setup_does_not_turn_on_fsrs_when_there_are_reviews() -> Result<()> {
        let mut col = open_test_collection_with_learning_card();
        col.set_up_korean_study(false)?;
        assert!(!col.get_config_bool(BoolKey::Fsrs));
        Ok(())
    }

    #[test]
    fn setup_can_be_undone() -> Result<()> {
        let mut col = Collection::new();
        let deck_id = col.set_up_korean_study(false)?.output;

        col.undo()?;

        assert!(col.get_deck(deck_id)?.is_none());
        assert!(!col.get_config_bool(BoolKey::Fsrs));
        assert_eq!(col.get_cards_per_round(), 0);
        Ok(())
    }

    #[test]
    fn setup_updates_notetype_of_earlier_version() -> Result<()> {
        let mut col = Collection::new();
        let mut nt = notetype_of_first_version(&col.tr);
        col.add_notetype(&mut nt, false)?;
        let note = NoteAdder::new(&nt)
            .fields(&["듣다", "to listen", "", "audio", "", "my note", "", "y"])
            .add(&mut col);

        col.set_up_korean_study(false)?;

        let updated = col.get_notetype(nt.id)?.unwrap();
        let stock = korean_vocabulary_notetype(&col.tr);
        let fields = |nt: &Notetype| -> Vec<_> {
            nt.fields
                .iter()
                .map(|f| (f.name.clone(), f.config.tag))
                .collect()
        };
        assert_eq!(
            fields(&updated).into_iter().collect::<HashSet<_>>(),
            fields(&stock).into_iter().collect::<HashSet<_>>()
        );
        for (updated, stock) in updated.templates.iter().zip(&stock.templates) {
            assert_eq!(updated.config.q_format, stock.config.q_format);
            assert_eq!(updated.config.a_format, stock.config.a_format);
        }
        let note = col.storage.get_note(note.id)?.unwrap();
        for (field, text) in [
            ("Meaning", "to listen"),
            ("Polite Form", "들어요"),
            ("Audio", "audio"),
            ("Note", "my note"),
            ("Add Recall", "y"),
        ] {
            assert_eq!(note.fields()[updated.get_field_ord(field).unwrap()], text);
        }
        Ok(())
    }

    #[test]
    fn restoring_notetype_of_earlier_version_keeps_text_in_its_field() -> Result<()> {
        let mut col = Collection::new();
        let mut nt = notetype_of_first_version(&col.tr);
        col.add_notetype(&mut nt, false)?;
        let note = NoteAdder::new(&nt)
            .fields(&["나무", "tree", "", "audio", "", "my note", "", ""])
            .add(&mut col);

        col.restore_notetype_to_stock(nt.id, None)?;

        let nt = col.get_notetype(nt.id)?.unwrap();
        let note = col.storage.get_note(note.id)?.unwrap();
        for (field, text) in [("Audio", "audio"), ("Note", "my note")] {
            assert_eq!(note.fields()[nt.get_field_ord(field).unwrap()], text);
        }
        Ok(())
    }

    /// Without polite forms and translated examples.
    fn notetype_of_first_version(tr: &I18n) -> Notetype {
        let stock = korean_vocabulary_notetype(tr);
        let mut nt = Notetype {
            config: stock.config,
            name: stock.name,
            ..Default::default()
        };
        for (name, tag) in [
            ("Korean", Some(0)),
            ("Meaning", None),
            ("Example", None),
            ("Audio", None),
            ("Pronunciation", Some(1)),
            ("Note", None),
            ("Add Listening", None),
            ("Add Recall", None),
        ] {
            nt.add_field(name).tag = tag;
        }
        let answer = r#"<div class="word" lang="ko">{{Korean}}</div>
{{#Pronunciation}}<div class="pronunciation" lang="ko">[{{Pronunciation}}]</div>{{/Pronunciation}}

<hr id=answer>

<div class="meaning">{{Meaning}}</div>
{{#Example}}<div class="example" lang="ko">{{Example}}</div>{{/Example}}
{{#Note}}<div class="note">{{Note}}</div>{{/Note}}

{{#Audio}}{{Audio}}{{/Audio}}{{^Audio}}{{tts ko_KR:Korean}}{{/Audio}}"#;
        for template in stock.templates {
            nt.add_template(template.name, template.config.q_format, answer);
        }
        nt
    }

    #[test]
    fn own_words_are_studied_before_starter_words() -> Result<()> {
        let mut col = Collection::new();
        col.set_up_korean_study(true)?;
        col.add_korean_words("냄비 pot")?;

        let mut words = vec![];
        for _ in 0..3 {
            let card = col.get_next_card()?.unwrap().card;
            let note = col.storage.get_note(card.note_id)?.unwrap();
            words.push(note.fields()[0].clone());
            col.answer_easy();
        }

        assert_eq!(words, ["냄비", "물", "있다"]);
        assert!(col.get_next_card()?.is_none(), "starter deck shares limit");
        Ok(())
    }

    #[test]
    fn repeated_setup_does_not_add_starter_words_twice() -> Result<()> {
        let mut col = Collection::new();
        col.set_up_korean_study(true)?;
        let note_count = col.storage.get_all_notes().len();

        col.set_up_korean_study(true)?;

        assert_eq!(col.storage.get_all_notes().len(), note_count);
        Ok(())
    }

    #[test]
    fn filling_forms_counts_only_modified_notes() -> Result<()> {
        let mut col = Collection::new();
        col.set_up_korean_study(false)?;
        col.add_korean_words("학교 school\n나무 tree")?;
        let mut notes = col.storage.get_all_notes();
        for note in &mut notes {
            // notes added by other clients have no pronunciation
            for idx in 2..note.fields().len() {
                note.set_field(idx, "")?;
            }
            col.update_note(note)?;
        }
        let note_ids: Vec<_> = notes.iter().map(|note| note.id).collect();

        let out = col.fill_korean_forms(&note_ids)?;

        assert_eq!(out.output, 1);
        Ok(())
    }
}
