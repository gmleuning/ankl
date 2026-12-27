// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! Adding many words at once.

use anki_proto::notes::note_fields_check_response::State as NoteFieldsState;

use super::hangul::is_syllable;
use super::notetype::Word;
use crate::prelude::*;
use crate::text::normalize_to_nfc;

/// Common words of everyday conversations. The examples reuse words that came
/// before them. Words with a related meaning don't follow each other, as they
/// are easily confused when learned together.
const STARTER_WORDS: &str = include_str!("starter_words.tsv");

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct AddedWords {
    pub added: u32,
    pub duplicates: Vec<String>,
    pub unrecognized_lines: Vec<String>,
}

impl Collection {
    pub(crate) fn add_korean_words(&mut self, text: &str) -> Result<OpOutput<AddedWords>> {
        let op = Op::Custom(self.tr.korean_add_words().into());
        self.transact(op, |col| {
            let notetype_id = col
                .korean_vocabulary_notetype_id()?
                .or_invalid("missing Korean notetype")?;
            let deck_id = match col.default_deck_for_notetype(notetype_id)? {
                Some(deck_id) => deck_id,
                None => col.get_or_add_korean_deck()?,
            };
            col.add_korean_words_inner(text, notetype_id, deck_id)
        })
    }

    pub(super) fn add_starter_words(
        &mut self,
        notetype_id: NotetypeId,
        deck_id: DeckId,
    ) -> Result<()> {
        self.add_korean_words_inner(STARTER_WORDS, notetype_id, deck_id)?;
        Ok(())
    }

    fn add_korean_words_inner(
        &mut self,
        text: &str,
        notetype_id: NotetypeId,
        deck_id: DeckId,
    ) -> Result<AddedWords> {
        let notetype = self.get_notetype(notetype_id)?.or_not_found(notetype_id)?;
        let mut out = AddedWords::default();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            // some systems split syllables into letters when copying file names
            let normalized = normalize_to_nfc(line);
            let Some(word) = parse_line(&normalized) else {
                out.unrecognized_lines.push(line.trim().into());
                continue;
            };
            let mut note = word.to_note(&notetype)?;
            if self.note_fields_check(&note)? == NoteFieldsState::Duplicate {
                out.duplicates.push(word.word.into());
            } else {
                self.add_note_inner(&mut note, deck_id)?;
                out.added += 1;
            }
        }
        Ok(out)
    }
}

/// A line of a spreadsheet, with a word, its meaning, and optionally an example
/// and its meaning; or a word that is followed by its meaning, such as
/// "먹다 to eat", "맛이 있다 - to be tasty" or "눈: eye; snow".
///
/// Returns `None` if there is no word or no meaning.
fn parse_line(line: &str) -> Option<Word<'_>> {
    let mut columns = line.split('\t').map(str::trim);
    let first = columns.next()?;
    let word = if line.contains('\t') {
        Word {
            word: first,
            meaning: columns.next()?,
            example: columns.next().unwrap_or_default(),
            example_meaning: columns.next().unwrap_or_default(),
        }
    } else {
        let (word, meaning) = split_word_from_meaning(first)?;
        Word {
            word,
            meaning,
            ..Default::default()
        }
    };
    (word.word.contains(is_syllable) && !word.meaning.is_empty()).then_some(word)
}

fn split_word_from_meaning(line: &str) -> Option<(&str, &str)> {
    let separator = [" - ", " – ", " — ", ":", "=", ","]
        .iter()
        .filter_map(|separator| Some((line.find(separator)?, separator.len())))
        .min();
    let (word_end, meaning_start) = match separator {
        // "먹다 to eat, to have" has no separator between word and meaning
        Some((idx, len)) if !line[..idx].contains(is_letter_of_other_script) => (idx, idx + len),
        _ => {
            let idx = line.find(is_letter_of_other_script)?;
            // an opening bracket belongs to the meaning: 배 (fruit) pear
            let idx = line[..idx].find(['(', '[']).unwrap_or(idx);
            (idx, idx)
        }
    };
    Some((line[..word_end].trim(), line[meaning_start..].trim()))
}

fn is_letter_of_other_script(c: char) -> bool {
    c.is_alphanumeric() && !is_syllable(c)
}

#[cfg(test)]
mod test {
    use std::collections::HashSet;

    use anki_proto::korean::KoreanField;

    use super::*;

    fn collection_with_korean_notetype() -> Collection {
        let mut col = Collection::new();
        col.set_up_korean_study(false).unwrap();
        col
    }

    #[test]
    fn line_is_split_where_the_meaning_starts() {
        for (line, word, meaning) in [
            ("먹다 to eat", "먹다", "to eat"),
            ("  먹다\tto eat ", "먹다", "to eat"),
            ("먹다 to eat, to have", "먹다", "to eat, to have"),
            ("맛이 있다 - to be tasty", "맛이 있다", "to be tasty"),
            ("눈: eye; snow", "눈", "eye; snow"),
            ("일 = 1", "일", "1"),
            ("일 1", "일", "1"),
            ("배 (fruit) pear", "배", "(fruit) pear"),
            ("물, water", "물", "water"),
        ] {
            let expected = Word {
                word,
                meaning,
                ..Default::default()
            };
            assert_eq!(parse_line(line), Some(expected), "{line}");
        }
    }

    #[test]
    fn line_with_tabs_can_have_an_example() {
        assert_eq!(
            parse_line("물\twater\t물 주세요.\tWater, please."),
            Some(Word {
                word: "물",
                meaning: "water",
                example: "물 주세요.",
                example_meaning: "Water, please.",
            })
        );
    }

    #[test]
    fn line_without_word_or_meaning_is_not_recognized() {
        for line in [
            "먹다",
            "먹다 -",
            "to eat",
            "to eat 먹다",
            "먹다\t",
            "\tto eat",
        ] {
            assert_eq!(parse_line(line), None, "{line}");
        }
    }

    #[test]
    fn adding_words_reports_what_was_not_added() -> Result<()> {
        let mut col = collection_with_korean_notetype();
        col.add_korean_words("학교 school")?;

        let out = col.add_korean_words("먹다 to eat\n\n학교 school\n먹다 to have\nhuh?\n")?;

        assert_eq!(
            out.output,
            AddedWords {
                added: 1,
                duplicates: vec!["학교".into(), "먹다".into()],
                unrecognized_lines: vec!["huh?".into()],
            }
        );
        Ok(())
    }

    #[test]
    fn added_words_are_plain_text_with_forms_in_the_korean_deck() -> Result<()> {
        let mut col = collection_with_korean_notetype();

        col.add_korean_words("듣다 to listen <3")?;

        let note = col.storage.get_all_notes().remove(0);
        assert_eq!(&note.fields()[..2], ["듣다", "to listen &lt;3"]);
        assert!(note.fields().contains(&"들어요".to_string()));
        let card = col.storage.get_all_cards().remove(0);
        assert_eq!(card.deck_id, col.get_current_deck_id());
        Ok(())
    }

    #[test]
    fn starter_words_are_complete_and_unique() {
        let words: Vec<_> = STARTER_WORDS
            .lines()
            .map(|line| parse_line(line).unwrap())
            .collect();
        for word in &words {
            assert!(!word.example.is_empty(), "{}", word.word);
            assert!(!word.example_meaning.is_empty(), "{}", word.word);
        }
        let unique: HashSet<_> = words.iter().map(|word| word.word).collect();
        // the number is shown to the user during setup
        assert_eq!(unique.len(), 150);
    }

    #[test]
    fn starter_words_fill_all_fields_with_text() -> Result<()> {
        let mut col = Collection::new();
        col.set_up_korean_study(true)?;
        let notetype_id = col.korean_vocabulary_notetype_id()?.unwrap();
        let notetype = col.get_notetype(notetype_id)?.unwrap();

        let note = col.storage.get_all_notes().remove(0);

        for (field, text) in [
            (KoreanField::Word, "물"),
            (KoreanField::Meaning, "water"),
            (KoreanField::Example, "물 주세요."),
            (KoreanField::ExampleMeaning, "Water, please."),
        ] {
            let idx = notetype
                .fields
                .iter()
                .position(|f| f.config.tag == Some(field as u32))
                .unwrap();
            assert_eq!(note.fields()[idx], text);
        }
        Ok(())
    }
}
