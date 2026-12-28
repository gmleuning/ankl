// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use std::collections::HashMap;

use anki_i18n::without_unicode_isolation;
use anki_proto::deck_config::deck_config::config::QuestionAction;
use anki_proto::deck_config::DailyLimit;

use super::LeechAction;
use crate::prelude::*;

const DESIRED_RETENTION: f32 = 0.85;
const SECONDS_UNTIL_REMINDER: f32 = 20.0;

impl Collection {
    /// Limits the cards a day in each of the decks and its subdecks, or removes
    /// these limits.
    ///
    /// The limits are set on the decks, so they can differ between decks with
    /// the same options. What else keeps the workload low is an option, and
    /// other decks may use the same ones, so each of them is copied instead of
    /// changed.
    pub(crate) fn set_daily_limit(
        &mut self,
        deck_ids: &[DeckId],
        limit: Option<DailyLimit>,
    ) -> Result<OpOutput<()>> {
        let op = Op::Custom(self.tr.deck_config_daily_limit().into());
        self.transact(op, |col| {
            let usn = col.usn()?;
            let mut new_config_ids = HashMap::new();
            for deck_id in deck_ids {
                let deck = col.storage.get_deck(*deck_id)?.or_not_found(*deck_id)?;
                require!(!deck.is_filtered(), "filtered decks have no limits");
                let mut decks = col.storage.child_decks(&deck)?;
                decks.push(deck);
                for original in decks {
                    let Some(config_id) = original.config_id() else {
                        continue;
                    };
                    let new_config_id = match new_config_ids.get(&config_id) {
                        Some(id) => *id,
                        None => {
                            let id = if limit.is_some() {
                                col.get_or_add_light_config(config_id, usn)?
                            } else {
                                col.config_before_limit(config_id)?
                            };
                            new_config_ids.insert(config_id, id);
                            id
                        }
                    };
                    let mut deck = original.clone();
                    let normal = deck.normal_mut()?;
                    normal.config_id = new_config_id.0;
                    normal.new_limit = limit.map(|limit| limit.new_per_day);
                    normal.review_limit = limit.map(|limit| limit.reviews_per_day);
                    // these take precedence
                    normal.new_limit_today = None;
                    normal.review_limit_today = None;
                    normal.desired_retention = None;
                    col.update_deck_inner(&mut deck, original, usn)?;
                }
            }
            Ok(())
        })
    }

    fn get_or_add_light_config(&mut self, source: DeckConfigId, usn: Usn) -> Result<DeckConfigId> {
        let mut config = self.get_deck_config(source, true)?.or_not_found(source)?;
        if config.is_light() {
            return Ok(config.id);
        }
        let name = self.light_config_name(&config);
        if let Some(id) = self.storage.get_deck_config_id_by_name(&name)? {
            return Ok(id);
        }
        config.id = DeckConfigId(0);
        config.name = name;
        config.make_light();
        self.add_deck_config_inner(&mut config, Some(usn))?;
        Ok(config.id)
    }

    /// The same id if the options are not a copy, or the original is gone.
    fn config_before_limit(&self, current: DeckConfigId) -> Result<DeckConfigId> {
        let configs = self.storage.all_deck_config()?;
        let Some(current_config) = configs.iter().find(|config| config.id == current) else {
            return Ok(current);
        };
        Ok(configs
            .iter()
            .find(|config| self.light_config_name(config) == current_config.name)
            .map_or(current, |config| config.id))
    }

    fn light_config_name(&self, source: &DeckConfig) -> String {
        without_unicode_isolation(
            &self
                .tr
                .deck_config_daily_limit_preset_name(source.name.as_str()),
        )
    }
}

impl DeckConfig {
    fn is_light(&self) -> bool {
        self.inner.desired_retention <= DESIRED_RETENTION
            && self.inner.bury_new
            && self.inner.bury_reviews
            && self.inner.leech_action() == LeechAction::Suspend
    }

    fn make_light(&mut self) {
        let inner = &mut self.inner;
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

    const LIMIT: Option<DailyLimit> = Some(DailyLimit {
        new_per_day: 3,
        reviews_per_day: 40,
    });

    fn limits_of(col: &mut Collection, deck_id: DeckId) -> (Option<u32>, Option<u32>) {
        let deck = col.storage.get_deck(deck_id).unwrap().unwrap();
        let normal = deck.normal().unwrap();
        (normal.new_limit, normal.review_limit)
    }

    fn config_of(col: &mut Collection, deck_id: DeckId) -> DeckConfig {
        let deck = col.storage.get_deck(deck_id).unwrap().unwrap();
        let config_id = deck.config_id().unwrap();
        col.get_deck_config(config_id, false).unwrap().unwrap()
    }

    #[test]
    fn limits_deck_and_subdecks_but_not_others() -> Result<()> {
        let mut col = Collection::new();
        let parent = DeckAdder::new("Spanish").add(&mut col);
        let child = DeckAdder::new("Spanish::Verbs").add(&mut col);
        let other = DeckAdder::new("Anatomy").add(&mut col);

        col.set_daily_limit(&[parent.id], LIMIT)?;

        for id in [parent.id, child.id] {
            assert_eq!(limits_of(&mut col, id), (Some(3), Some(40)));
            assert_eq!(config_of(&mut col, id).inner.desired_retention, 0.85);
        }
        assert_eq!(limits_of(&mut col, other.id), (None, None));
        assert_eq!(config_of(&mut col, other.id).inner.desired_retention, 0.9);
        Ok(())
    }

    #[test]
    fn decks_can_have_different_limits() -> Result<()> {
        let mut col = Collection::new();
        let spanish = DeckAdder::new("Spanish").add(&mut col);
        let anatomy = DeckAdder::new("Anatomy").add(&mut col);
        let higher_limit = DailyLimit {
            new_per_day: 8,
            reviews_per_day: 100,
        };

        col.set_daily_limit(&[spanish.id, anatomy.id], LIMIT)?;
        col.set_daily_limit(&[anatomy.id], Some(higher_limit))?;

        assert_eq!(limits_of(&mut col, spanish.id), (Some(3), Some(40)));
        assert_eq!(limits_of(&mut col, anatomy.id), (Some(8), Some(100)));
        Ok(())
    }

    #[test]
    fn each_of_the_options_is_copied_once_and_keeps_what_is_unrelated() -> Result<()> {
        let mut col = Collection::new();
        let spanish = DeckAdder::new("Spanish")
            .with_config(|config| {
                config.name = "Languages".into();
                config.inner.learn_steps = vec![5.0];
                config.inner.fsrs_params_6 = vec![1.0; 21];
            })
            .add(&mut col);
        let anatomy = DeckAdder::new("Anatomy").add(&mut col);

        col.set_daily_limit(&[spanish.id, anatomy.id], LIMIT)?;
        col.set_daily_limit(&[spanish.id, anatomy.id], LIMIT)?;

        let config = config_of(&mut col, spanish.id);
        assert_eq!(config.name, "Languages (small load)");
        assert_eq!(config.inner.learn_steps, vec![5.0]);
        assert_eq!(config.inner.fsrs_params_6, vec![1.0; 21]);
        assert_eq!(config_of(&mut col, anatomy.id).name, "Default (small load)");
        assert_eq!(col.storage.all_deck_config()?.len(), 4);
        Ok(())
    }

    #[test]
    fn removing_the_limit_brings_back_the_former_options() -> Result<()> {
        let mut col = Collection::new();
        let deck = DeckAdder::new("Spanish").add(&mut col);
        let former_config = config_of(&mut col, deck.id);

        col.set_daily_limit(&[deck.id], LIMIT)?;
        col.set_daily_limit(&[deck.id], None)?;

        assert_eq!(limits_of(&mut col, deck.id), (None, None));
        assert_eq!(config_of(&mut col, deck.id).id, former_config.id);
        Ok(())
    }

    #[test]
    fn limit_for_today_does_not_override_the_daily_limit() -> Result<()> {
        let mut col = Collection::new();
        let deck = DeckAdder::new("Spanish").add(&mut col);
        let today = col.timing_today()?.days_elapsed;
        let mut changed = deck.clone();
        changed.normal_mut()?.review_limit_today =
            Some(anki_proto::decks::deck::normal::DayLimit { limit: 500, today });
        col.update_deck(&mut changed)?;

        col.set_daily_limit(&[deck.id], LIMIT)?;

        let deck = col.storage.get_deck(deck.id)?.unwrap();
        assert_eq!(deck.normal()?.review_limit_today, None);
        Ok(())
    }

    #[test]
    fn can_be_undone() -> Result<()> {
        let mut col = Collection::new();
        let deck = DeckAdder::new("Spanish").add(&mut col);

        col.set_daily_limit(&[deck.id], LIMIT)?;
        col.undo()?;

        assert_eq!(limits_of(&mut col, deck.id), (None, None));
        assert_eq!(config_of(&mut col, deck.id).name, "Default");
        Ok(())
    }
}
