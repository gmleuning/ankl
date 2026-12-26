// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use anki_proto::korean::KoreanField;
use anki_proto::notetypes::stock_notetype::OriginalStockKind;

use super::pronunciation::Pronunciation;
use crate::notetype::stock::empty_stock;
use crate::notetype::NotetypeKind;
use crate::prelude::*;
use crate::text::normalize_to_nfc;
use crate::text::strip_html;

/// Only the word and its meaning need to be filled in. The listening and recall
/// cards are opt-in, so that adding a word doesn't add more reviews than asked
/// for.
pub(crate) fn korean_vocabulary_notetype(tr: &I18n) -> Notetype {
    let mut nt = empty_stock(
        NotetypeKind::Normal,
        OriginalStockKind::KoreanVocabulary,
        tr.korean_notetype_name(),
    );
    nt.config.css = include_str!("notetype.css").to_string();

    let word = tr.korean_word_field();
    let meaning = tr.korean_meaning_field();
    let example = tr.korean_example_field();
    let audio = tr.korean_audio_field();
    let pronunciation = tr.korean_pronunciation_field();
    let note = tr.korean_note_field();
    let add_listening = tr.korean_add_listening_field();
    let add_recall = tr.korean_add_recall_field();
    for (name, description, tag) in [
        (
            &word,
            tr.korean_word_field_description(),
            Some(KoreanField::Word),
        ),
        (&meaning, "".into(), None),
        (&example, tr.korean_example_field_description(), None),
        (&audio, tr.korean_audio_field_description(), None),
        (
            &pronunciation,
            tr.korean_pronunciation_field_description(),
            Some(KoreanField::Pronunciation),
        ),
        (&note, tr.korean_note_field_description(), None),
        (&add_listening, tr.korean_add_card_field_description(), None),
        (&add_recall, tr.korean_add_card_field_description(), None),
    ] {
        let config = nt.add_field(name.as_ref());
        config.description = description.into();
        config.tag = tag.map(|tag| tag as u32);
        config.prevent_deletion = tag.is_some();
    }

    let spoken_word = format!(
        "{{{{#{audio}}}}}{{{{{audio}}}}}{{{{/{audio}}}}}\
         {{{{^{audio}}}}}{{{{tts ko_KR:{word}}}}}{{{{/{audio}}}}}"
    );
    let written_word = format!(r#"<div class="word" lang="ko">{{{{{word}}}}}</div>"#);
    let answer = format!(
        r#"{written_word}
{{{{#{pronunciation}}}}}<div class="pronunciation" lang="ko">[{{{{{pronunciation}}}}}]</div>{{{{/{pronunciation}}}}}

<hr id=answer>

<div class="meaning">{{{{{meaning}}}}}</div>
{{{{#{example}}}}}<div class="example" lang="ko">{{{{{example}}}}}</div>{{{{/{example}}}}}
{{{{#{note}}}}}<div class="note">{{{{{note}}}}}</div>{{{{/{note}}}}}

{spoken_word}"#
    );
    let listen = tr.korean_listen();
    nt.add_template(tr.korean_reading_card_name(), written_word, answer.as_str());
    nt.add_template(
        tr.korean_listening_card_name(),
        format!(
            r#"{{{{#{add_listening}}}}}
<div class="prompt">{listen}</div>
{spoken_word}
{{{{/{add_listening}}}}}"#
        ),
        answer.as_str(),
    );
    nt.add_template(
        tr.korean_recall_card_name(),
        format!(
            r#"{{{{#{add_recall}}}}}
<div class="meaning">{{{{{meaning}}}}}</div>
{{{{/{add_recall}}}}}"#
        ),
        answer,
    );
    nt
}

/// Adds the pronunciation to a note of the Korean notetype, if the field is
/// empty and the spelling doesn't already show how the word is pronounced.
/// Returns true if the note was changed.
pub(crate) fn fill_missing_pronunciation(notetype: &Notetype, note: &mut Note) -> bool {
    if notetype.config.original_stock_kind() != OriginalStockKind::KoreanVocabulary {
        return false;
    }
    let field_with_tag = |tag: KoreanField| {
        notetype
            .fields
            .iter()
            .position(|field| field.config.tag == Some(tag as u32))
    };
    let (Some(word_idx), Some(pronunciation_idx)) = (
        field_with_tag(KoreanField::Word),
        field_with_tag(KoreanField::Pronunciation),
    ) else {
        return false;
    };
    let (Some(word), Some(existing)) = (
        note.fields().get(word_idx),
        note.fields().get(pronunciation_idx),
    ) else {
        return false;
    };
    if !existing.trim().is_empty() {
        return false;
    }
    let Some(pronunciation) = pronunciation_to_show(word) else {
        return false;
    };
    note.set_field(pronunciation_idx, pronunciation).is_ok()
}

/// `None` if the word is pronounced as it is spelled. A question mark is added
/// if the pronunciation is not certain.
fn pronunciation_to_show(word: &str) -> Option<String> {
    let word = strip_html(word);
    let word = normalize_to_nfc(&word);
    let pronunciation = Pronunciation::of(&word)?;
    if !pronunciation.is_certain {
        Some(pronunciation.hangul + "?")
    } else if pronunciation.matches_spelling {
        None
    } else {
        Some(pronunciation.hangul)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    const WORD: usize = 0;
    const PRONUNCIATION: usize = 4;

    fn add_note(col: &mut Collection, fields: [&str; 8]) -> Note {
        let mut nt = korean_vocabulary_notetype(&col.tr);
        col.add_notetype(&mut nt, false).unwrap();
        NoteAdder::new(&nt).fields(&fields).add(col)
    }

    fn pronunciation_after_adding(word: &str, pronunciation: &str) -> String {
        let mut col = Collection::new();
        let note = add_note(
            &mut col,
            [word, "meaning", "", "", pronunciation, "", "", ""],
        );
        col.storage.get_note(note.id).unwrap().unwrap().fields()[PRONUNCIATION].clone()
    }

    #[test]
    fn adding_a_note_fills_pronunciation_when_it_differs_from_spelling() {
        assert_eq!(pronunciation_after_adding("학교", ""), "학꾜");
        assert_eq!(pronunciation_after_adding("<b>학교</b>&nbsp;", ""), "학꾜");
        assert_eq!(pronunciation_after_adding("나무", ""), "");
    }

    #[test]
    fn adding_a_note_marks_pronunciation_when_it_is_uncertain() {
        assert_eq!(pronunciation_after_adding("잠자리", ""), "잠짜리?");
    }

    #[test]
    fn adding_a_note_keeps_pronunciation_when_already_provided() {
        assert_eq!(pronunciation_after_adding("학교", "mine"), "mine");
    }

    #[test]
    fn pronunciation_is_not_filled_when_notetype_is_not_korean() {
        let mut col = Collection::new();
        let note = NoteAdder::basic(&mut col)
            .fields(&["학교", ""])
            .add(&mut col);
        assert_eq!(note.fields(), &["학교", ""]);
    }

    #[test]
    fn pronunciation_is_filled_when_fields_were_reordered() {
        let tr = I18n::template_only();
        let mut nt = korean_vocabulary_notetype(&tr);
        nt.fields.swap(WORD, PRONUNCIATION);
        let mut note = NoteAdder::new(&nt)
            .fields(&["", "", "", "", "학교", "", "", ""])
            .note();
        assert!(fill_missing_pronunciation(&nt, &mut note));
        assert_eq!(note.fields()[0], "학꾜");
    }

    #[test]
    fn note_generates_optional_cards_only_when_requested() {
        let mut col = Collection::new();
        add_note(&mut col, ["학교", "school", "", "", "", "", "", ""]);
        assert_eq!(col.storage.get_all_cards().len(), 1);

        let mut col = Collection::new();
        add_note(&mut col, ["학교", "school", "", "", "", "", "y", "y"]);
        assert_eq!(col.storage.get_all_cards().len(), 3);
    }
}
