// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use std::collections::HashMap;

use anki_i18n::without_unicode_isolation;
use anki_proto::deck_config::deck_config::config::LeechAction;
use anki_proto::deck_config::deck_config::config::QuestionAction;

use crate::prelude::*;

const NEW_PER_DAY: u32 = 3;
const REVIEWS_PER_DAY: u32 = 40;
const DESIRED_RETENTION: f32 = 0.85;
const SECONDS_UNTIL_REMINDER: f32 = 20.0;

impl Collection {
    /// Limits the daily work in a deck and its subdecks to about 10 minutes.
    ///
    /// Other decks may use the same options, so each of them is copied instead
    /// of changed. Everything unrelated to the workload is kept, such as the
    /// learning steps and the FSRS parameters.
    pub(crate) fn use_small_daily_load(&mut self, deck_id: DeckId) -> Result<OpOutput<()>> {
        let op = Op::Custom(self.tr.deck_config_small_daily_load().into());
        self.transact(op, |col| {
            let deck = col.storage.get_deck(deck_id)?.or_not_found(deck_id)?;
            require!(!deck.is_filtered(), "filtered decks have no options");
            let mut decks = col.storage.child_decks(&deck)?;
            decks.push(deck);
            let usn = col.usn()?;
            let mut small_configs = HashMap::new();
            for original in decks {
                let Some(config_id) = original.config_id() else {
                    continue;
                };
                let small_id = match small_configs.get(&config_id) {
                    Some(id) => *id,
                    None => {
                        let id = col.get_or_add_small_config(config_id, usn)?;
                        small_configs.insert(config_id, id);
                        id
                    }
                };
                let mut deck = original.clone();
                let normal = deck.normal_mut()?;
                normal.config_id = small_id.0;
                // these take precedence over the options
                normal.new_limit = None;
                normal.review_limit = None;
                normal.new_limit_today = None;
                normal.review_limit_today = None;
                normal.desired_retention = None;
                col.update_deck_inner(&mut deck, original, usn)?;
            }
            Ok(())
        })
    }

    fn get_or_add_small_config(&mut self, source: DeckConfigId, usn: Usn) -> Result<DeckConfigId> {
        let mut config = self.get_deck_config(source, true)?.or_not_found(source)?;
        if config.has_small_daily_load() {
            return Ok(config.id);
        }
        let name = without_unicode_isolation(
            &self
                .tr
                .deck_config_small_daily_load_name(config.name.as_str()),
        );
        if let Some(id) = self.storage.get_deck_config_id_by_name(&name)? {
            return Ok(id);
        }
        config.id = DeckConfigId(0);
        config.name = name;
        config.reduce_daily_load();
        self.add_deck_config_inner(&mut config, Some(usn))?;
        Ok(config.id)
    }
}

impl DeckConfig {
    fn has_small_daily_load(&self) -> bool {
        self.inner.new_per_day <= NEW_PER_DAY && self.inner.reviews_per_day <= REVIEWS_PER_DAY
    }

    /// In simulations with the default FSRS parameters, 3 new cards a day at
    /// 85% retention lead to 28 daily reviews on average, and 33 on busy days.
    /// The limit has to be higher than that: only then does a backlog get
    /// smaller on its own after a break. It must not be much higher, or the
    /// first day back is overwhelming.
    fn reduce_daily_load(&mut self) {
        let inner = &mut self.inner;
        inner.new_per_day = inner.new_per_day.min(NEW_PER_DAY);
        inner.reviews_per_day = inner.reviews_per_day.min(REVIEWS_PER_DAY);
        inner.desired_retention = inner.desired_retention.min(DESIRED_RETENTION);
        // Seeing a note on one card gives away the answer to its other cards.
        inner.bury_new = true;
        inner.bury_reviews = true;
        inner.bury_interday_learning = true;
        // Cards that are forgotten again and again take up most of the time.
        inner.leech_action = LeechAction::Suspend as i32;
        if inner.seconds_to_show_question == 0.0 {
            // Only has an effect if auto advance is turned on. A reminder brings
            // back attention without recording a wrong answer, which would
            // distort scheduling.
            inner.seconds_to_show_question = SECONDS_UNTIL_REMINDER;
            inner.question_action = QuestionAction::ShowReminder as i32;
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::tests::DeckAdder;

    fn config_of(col: &mut Collection, deck_id: DeckId) -> DeckConfig {
        let deck = col.storage.get_deck(deck_id).unwrap().unwrap();
        let config_id = deck.config_id().unwrap();
        col.get_deck_config(config_id, false).unwrap().unwrap()
    }

    #[test]
    fn reduces_load_of_deck_and_subdecks_but_not_of_others() -> Result<()> {
        let mut col = Collection::new();
        let parent = DeckAdder::new("Spanish").add(&mut col);
        let child = DeckAdder::new("Spanish::Verbs").add(&mut col);
        let other = DeckAdder::new("Anatomy").add(&mut col);

        col.use_small_daily_load(parent.id)?;

        for id in [parent.id, child.id] {
            let config = config_of(&mut col, id).inner;
            assert_eq!((config.new_per_day, config.reviews_per_day), (3, 40));
        }
        let config = config_of(&mut col, other.id).inner;
        assert_eq!((config.new_per_day, config.reviews_per_day), (20, 200));
        Ok(())
    }

    #[test]
    fn keeps_unrelated_options_and_lower_limits() -> Result<()> {
        let mut col = Collection::new();
        let deck = DeckAdder::new("Spanish")
            .with_config(|config| {
                config.inner.learn_steps = vec![5.0];
                config.inner.fsrs_params_6 = vec![1.0; 21];
                config.inner.new_per_day = 1;
            })
            .add(&mut col);

        col.use_small_daily_load(deck.id)?;

        let config = config_of(&mut col, deck.id).inner;
        assert_eq!(config.learn_steps, vec![5.0]);
        assert_eq!(config.fsrs_params_6, vec![1.0; 21]);
        assert_eq!((config.new_per_day, config.reviews_per_day), (1, 40));
        Ok(())
    }

    #[test]
    fn limits_set_for_the_deck_itself_do_not_override_the_small_load() -> Result<()> {
        let mut col = Collection::new();
        let deck = DeckAdder::new("Spanish").add(&mut col);
        let mut changed = deck.clone();
        changed.normal_mut()?.review_limit = Some(500);
        col.update_deck(&mut changed)?;

        col.use_small_daily_load(deck.id)?;

        let deck = col.storage.get_deck(deck.id)?.unwrap();
        assert_eq!(deck.normal()?.review_limit, None);
        Ok(())
    }

    #[test]
    fn doing_it_again_adds_no_further_options() -> Result<()> {
        let mut col = Collection::new();
        let deck = DeckAdder::new("Spanish").add(&mut col);

        col.use_small_daily_load(deck.id)?;
        let config = config_of(&mut col, deck.id);
        col.use_small_daily_load(deck.id)?;

        assert_eq!(config.name, "Default (small load)");
        assert_eq!(config_of(&mut col, deck.id).id, config.id);
        assert_eq!(col.storage.all_deck_config()?.len(), 2);
        Ok(())
    }

    #[test]
    fn can_be_undone() -> Result<()> {
        let mut col = Collection::new();
        let deck = DeckAdder::new("Spanish").add(&mut col);

        col.use_small_daily_load(deck.id)?;
        col.undo()?;

        assert_eq!(config_of(&mut col, deck.id).inner.reviews_per_day, 200);
        Ok(())
    }
}
