// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use anki_proto::korean::KoreanField;
use anki_proto::notetypes::stock_notetype::OriginalStockKind;
use anki_proto::notetypes::ClozeField;

use super::polite_form::PoliteForm;
use super::pronunciation::Pronunciation;
use crate::notetype::stock::empty_stock;
use crate::notetype::NoteField;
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
    let example_meaning = tr.korean_example_meaning_field();
    let note = tr.korean_note_field();
    let audio = tr.korean_audio_field();
    let pronunciation = tr.korean_pronunciation_field();
    let polite_form = tr.korean_polite_form_field();
    let add_listening = tr.korean_add_listening_field();
    let add_recall = tr.korean_add_recall_field();
    for (name, description, tag) in [
        (
            &word,
            tr.korean_word_field_description(),
            Some(KoreanField::Word),
        ),
        (&meaning, "".into(), Some(KoreanField::Meaning)),
        (
            &example,
            tr.korean_example_field_description(),
            Some(KoreanField::Example),
        ),
        (
            &example_meaning,
            "".into(),
            Some(KoreanField::ExampleMeaning),
        ),
        (&note, tr.korean_note_field_description(), None),
        (
            &audio,
            tr.korean_audio_field_description(),
            Some(KoreanField::Audio),
        ),
        (
            &pronunciation,
            tr.korean_pronunciation_field_description(),
            Some(KoreanField::Pronunciation),
        ),
        (
            &polite_form,
            tr.korean_polite_form_field_description(),
            Some(KoreanField::PoliteForm),
        ),
        (&add_listening, tr.korean_add_card_field_description(), None),
        (&add_recall, tr.korean_add_card_field_description(), None),
    ] {
        let config = nt.add_field(name.as_ref());
        config.description = description.into();
        config.tag = tag.map(|tag| tag as u32);
        config.prevent_deletion = tag == Some(KoreanField::Word);
    }

    let spoken_word = spoken_word(&word, &audio);
    let written_word = format!(r#"<div class="word" lang="ko">{{{{{word}}}}}</div>"#);
    let answer = format!(
        r#"{written_word}
{pronunciation}
{polite_form}

<hr id=answer>

<div class="meaning">{{{{{meaning}}}}}</div>
{written_example}
{example_meaning}
{note}

{spoken_word}
{spoken_example}"#,
        pronunciation = written_pronunciation(&pronunciation),
        polite_form = written_polite_form(&polite_form),
        written_example = written_example(&example),
        example_meaning = written_example_meaning(&example_meaning),
        note = unless_empty(&note, &format!(r#"<div class="note">{{{{{note}}}}}</div>"#)),
        spoken_example = spoken_example(&example),
    );
    nt.add_template(tr.korean_reading_card_name(), written_word, answer.as_str());
    nt.add_template(
        tr.korean_listening_card_name(),
        unless_empty(
            &add_listening,
            &format!(
                "\n<div class=\"prompt\">{}</div>\n{spoken_word}\n",
                tr.korean_listen()
            ),
        ),
        answer.as_str(),
    );
    nt.add_template(
        tr.korean_recall_card_name(),
        unless_empty(
            &add_recall,
            &format!("\n<div class=\"meaning\">{{{{{meaning}}}}}</div>\n"),
        ),
        answer,
    );
    nt
}

/// For grammar: a sentence with a gap, such as a missing particle. The
/// translation is on the question side, because without it many gaps have more
/// than one good answer.
pub(crate) fn korean_sentence_notetype(tr: &I18n) -> Notetype {
    let mut nt = empty_stock(
        NotetypeKind::Cloze,
        OriginalStockKind::KoreanSentence,
        tr.korean_sentence_notetype_name(),
    );
    nt.config.css += include_str!("notetype.css");

    let sentence = tr.korean_sentence_field();
    let translation = tr.korean_translation_field();
    let note = tr.korean_note_field();
    let audio = tr.korean_audio_field();
    let config = nt.add_field(sentence.as_ref());
    config.description = tr.korean_sentence_field_description().into();
    config.tag = Some(ClozeField::Text as u32);
    config.prevent_deletion = true;
    nt.add_field(translation.as_ref());
    nt.add_field(note.as_ref()).description = tr.korean_grammar_note_field_description().into();
    nt.add_field(audio.as_ref()).description = tr.korean_audio_field_description().into();

    let question = format!(
        r#"<div class="sentence" lang="ko">{{{{cloze:{sentence}}}}}</div>
<div class="meaning">{{{{{translation}}}}}</div>"#
    );
    let answer = format!(
        r#"{question}
{note}

{audio}"#,
        note = unless_empty(&note, &format!(r#"<div class="note">{{{{{note}}}}}</div>"#)),
        audio = audio_or_speech(&audio, &format!("cloze:{sentence}")),
    );
    nt.add_template(nt.name.clone(), question, answer);
    nt
}

fn unless_empty(field: &str, html: &str) -> String {
    format!("{{{{#{field}}}}}{html}{{{{/{field}}}}}")
}

fn written_pronunciation(field: &str) -> String {
    let html = format!(r#"<div class="pronunciation" lang="ko">[{{{{{field}}}}}]</div>"#);
    unless_empty(field, &html)
}

fn written_polite_form(field: &str) -> String {
    let html = format!(r#"<div class="polite-form" lang="ko">{{{{{field}}}}}</div>"#);
    unless_empty(field, &html)
}

fn written_example(field: &str) -> String {
    let html = format!(r#"<div class="example" lang="ko">{{{{{field}}}}}</div>"#);
    unless_empty(field, &html)
}

fn written_example_meaning(field: &str) -> String {
    let html = format!(r#"<div class="example-meaning">{{{{{field}}}}}</div>"#);
    unless_empty(field, &html)
}

fn spoken_word(word: &str, audio: &str) -> String {
    audio_or_speech(audio, word)
}

fn spoken_example(field: &str) -> String {
    unless_empty(field, &format!("{{{{tts ko_KR:{field}}}}}"))
}

fn audio_or_speech(audio: &str, text: &str) -> String {
    format!(
        "{}{{{{^{audio}}}}}{{{{tts ko_KR:{text}}}}}{{{{/{audio}}}}}",
        unless_empty(audio, &format!("{{{{{audio}}}}}"))
    )
}

fn field_index(notetype: &Notetype, field: KoreanField) -> Option<usize> {
    let tag = Some(field as u32);
    notetype.fields.iter().position(|f| f.config.tag == tag)
}

/// The index of the field that corresponds to a field of the stock notetype.
pub(crate) fn matching_field_index(notetype: &Notetype, stock: &NoteField) -> Option<usize> {
    let fields = &notetype.fields;
    let same_tag = |f: &NoteField| stock.config.tag.is_some() && f.config.tag == stock.config.tag;
    fields
        .iter()
        .position(same_tag)
        .or_else(|| fields.iter().position(|f| f.name == stock.name))
}

/// Updates a vocabulary notetype from before there were polite forms and
/// translated examples. They are added to the answer of card templates that
/// still contain the preceding part, so customized ones are kept as they are.
/// Returns true if the notetype was changed.
pub(super) fn add_missing_fields(notetype: &mut Notetype, tr: &I18n) -> bool {
    let mut is_changed = false;
    for (idx, stock) in korean_vocabulary_notetype(tr)
        .fields
        .into_iter()
        .enumerate()
    {
        match matching_field_index(notetype, &stock) {
            Some(existing) => {
                let tag = &mut notetype.fields[existing].config.tag;
                is_changed |= *tag != stock.config.tag;
                *tag = stock.config.tag;
            }
            // only fields with a tag can be told apart from ones the user removed
            None if stock.config.tag.is_some() => {
                let idx = idx.min(notetype.fields.len());
                notetype
                    .fields
                    .insert(idx, NoteField { ord: None, ..stock });
                is_changed = true;
            }
            None => (),
        }
    }
    if is_changed {
        let name = |field| {
            field_index(notetype, field).map_or("", |idx| notetype.fields[idx].name.as_str())
        };
        let example = name(KoreanField::Example);
        let additions = [
            (
                written_pronunciation(name(KoreanField::Pronunciation)),
                written_polite_form(name(KoreanField::PoliteForm)),
            ),
            (
                written_example(example),
                written_example_meaning(name(KoreanField::ExampleMeaning)),
            ),
            (
                spoken_word(name(KoreanField::Word), name(KoreanField::Audio)),
                spoken_example(example),
            ),
        ];
        for template in &mut notetype.templates {
            let answer = &mut template.config.a_format;
            for (preceding, addition) in &additions {
                if !answer.contains(addition) {
                    *answer = answer.replacen(preceding, &format!("{preceding}\n{addition}"), 1);
                }
            }
        }
    }
    is_changed
}

/// Returns the text that belongs in a field for a word, or `None` if there is
/// nothing to show.
type DeriveFromWord = fn(&str) -> Option<String>;

/// Fields that are filled in automatically.
const DERIVED_FIELDS: [(KoreanField, DeriveFromWord); 2] = [
    (KoreanField::Pronunciation, pronunciation_to_show),
    (KoreanField::PoliteForm, polite_form_to_show),
];

/// Adds the pronunciation and the polite form to a note of the vocabulary
/// notetype, where they are empty but have something to show. Returns true if
/// the note was changed.
pub(crate) fn fill_missing_forms(notetype: &Notetype, note: &mut Note) -> bool {
    update_forms(notetype, note, |existing, _| existing.trim().is_empty())
}

/// To be called after the word of a note was edited. Replaces the pronunciation
/// and the polite form, unless they were written by the user. Returns true if
/// the note was changed.
pub(super) fn update_forms_after_edit(
    notetype: &Notetype,
    note: &mut Note,
    previous_word: &str,
) -> bool {
    if word_of_note(notetype, note) == Some(previous_word) {
        return false;
    }
    update_forms(notetype, note, |existing, derive| {
        existing.trim() == derive(previous_word).unwrap_or_default()
    })
}

fn word_of_note<'a>(notetype: &Notetype, note: &'a Note) -> Option<&'a str> {
    if notetype.config.original_stock_kind() != OriginalStockKind::KoreanVocabulary {
        return None;
    }
    let idx = field_index(notetype, KoreanField::Word)?;
    note.fields().get(idx).map(String::as_str)
}

fn update_forms(
    notetype: &Notetype,
    note: &mut Note,
    may_replace: impl Fn(&str, DeriveFromWord) -> bool,
) -> bool {
    let Some(word) = word_of_note(notetype, note).map(ToString::to_string) else {
        return false;
    };
    let mut is_changed = false;
    for (field, derive) in DERIVED_FIELDS {
        let Some(idx) = field_index(notetype, field) else {
            continue;
        };
        let Some(existing) = note.fields().get(idx) else {
            continue;
        };
        let derived = derive(&word).unwrap_or_default();
        if *existing != derived && may_replace(existing, derive) {
            is_changed |= note.set_field(idx, derived).is_ok();
        }
    }
    is_changed
}

/// A word in a form that can be added to a note.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Word<'a> {
    pub word: &'a str,
    pub meaning: &'a str,
    pub example: &'a str,
    pub example_meaning: &'a str,
}

impl Word<'_> {
    pub fn to_note(&self, notetype: &Notetype) -> Result<Note> {
        let mut note = notetype.new_note();
        for (field, text) in [
            (KoreanField::Word, self.word),
            (KoreanField::Meaning, self.meaning),
            (KoreanField::Example, self.example),
            (KoreanField::ExampleMeaning, self.example_meaning),
        ] {
            if let Some(idx) = field_index(notetype, field) {
                note.set_field(idx, htmlescape::encode_minimal(text))?;
            }
        }
        Ok(note)
    }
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

/// `None` if the word is not a verb or adjective. A question mark is added if
/// there are other words with the same dictionary form.
fn polite_form_to_show(word: &str) -> Option<String> {
    let word = strip_html(word);
    let form = PoliteForm::of(&normalize_to_nfc(&word))?;
    Some(if form.is_certain {
        form.hangul
    } else {
        form.hangul + "?"
    })
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::card_rendering::strip_av_tags;

    /// The provided fields of a note after it was added.
    fn add_note(col: &mut Collection, fields: &[(KoreanField, &str)]) -> (Notetype, Note) {
        let mut nt = korean_vocabulary_notetype(&col.tr);
        col.add_notetype(&mut nt, false).unwrap();
        let mut note = nt.new_note();
        for (field, text) in fields {
            note.set_field(field_index(&nt, *field).unwrap(), *text)
                .unwrap();
        }
        col.add_note(&mut note, DeckId(1)).unwrap();
        let note = col.storage.get_note(note.id).unwrap().unwrap();
        (nt, note)
    }

    fn text(nt: &Notetype, note: &Note, field: KoreanField) -> String {
        note.fields()[field_index(nt, field).unwrap()].clone()
    }

    fn after_adding(field: KoreanField, word: &str) -> String {
        let mut col = Collection::new();
        let (nt, note) = add_note(&mut col, &[(KoreanField::Word, word)]);
        text(&nt, &note, field)
    }

    #[test]
    fn adding_a_note_fills_pronunciation_when_it_differs_from_spelling() {
        let pronunciation = |word| after_adding(KoreanField::Pronunciation, word);
        assert_eq!(pronunciation("학교"), "학꾜");
        assert_eq!(pronunciation("<b>학교</b>&nbsp;"), "학꾜");
        assert_eq!(pronunciation("나무"), "");
    }

    #[test]
    fn adding_a_note_fills_polite_form_of_verbs() {
        let polite_form = |word| after_adding(KoreanField::PoliteForm, word);
        assert_eq!(polite_form("듣다"), "들어요");
        assert_eq!(polite_form("학교"), "");
    }

    #[test]
    fn adding_a_note_marks_forms_when_they_are_uncertain() {
        assert_eq!(
            after_adding(KoreanField::Pronunciation, "잠자리"),
            "잠짜리?"
        );
        assert_eq!(after_adding(KoreanField::PoliteForm, "걷다"), "걸어요?");
    }

    #[test]
    fn adding_a_note_keeps_forms_when_already_provided() {
        let mut col = Collection::new();
        let (nt, note) = add_note(
            &mut col,
            &[
                (KoreanField::Word, "걷다"),
                (KoreanField::PoliteForm, "걷어요"),
            ],
        );
        assert_eq!(text(&nt, &note, KoreanField::PoliteForm), "걷어요");
    }

    #[test]
    fn forms_are_not_filled_when_notetype_is_not_korean() {
        let mut col = Collection::new();
        let note = NoteAdder::basic(&mut col)
            .fields(&["학교", ""])
            .add(&mut col);
        assert_eq!(note.fields(), &["학교", ""]);
    }

    #[test]
    fn forms_are_filled_when_fields_were_reordered() {
        let mut nt = korean_vocabulary_notetype(&I18n::template_only());
        nt.fields.reverse();
        let mut note = nt.new_note();
        note.set_field(field_index(&nt, KoreanField::Word).unwrap(), "학교")
            .unwrap();
        assert!(fill_missing_forms(&nt, &mut note));
        assert_eq!(text(&nt, &note, KoreanField::Pronunciation), "학꾜");
    }

    #[test]
    fn editing_the_word_updates_only_forms_that_were_filled_in() {
        let mut col = Collection::new();
        let (nt, mut note) = add_note(
            &mut col,
            &[
                (KoreanField::Word, "듣다"),
                (KoreanField::PoliteForm, "my own"),
            ],
        );
        note.set_field(field_index(&nt, KoreanField::Word).unwrap(), "읽다")
            .unwrap();

        assert!(update_forms_after_edit(&nt, &mut note, "듣다"));

        assert_eq!(text(&nt, &note, KoreanField::Pronunciation), "익따");
        assert_eq!(text(&nt, &note, KoreanField::PoliteForm), "my own");
    }

    #[test]
    fn editing_the_word_clears_forms_that_no_longer_apply() {
        let mut col = Collection::new();
        let (nt, mut note) = add_note(&mut col, &[(KoreanField::Word, "듣다")]);
        note.set_field(field_index(&nt, KoreanField::Word).unwrap(), "나무")
            .unwrap();

        assert!(update_forms_after_edit(&nt, &mut note, "듣다"));

        assert_eq!(text(&nt, &note, KoreanField::Pronunciation), "");
        assert_eq!(text(&nt, &note, KoreanField::PoliteForm), "");
    }

    #[test]
    fn removed_form_stays_removed_when_the_word_is_unchanged() {
        let mut col = Collection::new();
        let (nt, mut note) = add_note(&mut col, &[(KoreanField::Word, "듣다")]);
        note.set_field(field_index(&nt, KoreanField::PoliteForm).unwrap(), "")
            .unwrap();

        assert!(!update_forms_after_edit(&nt, &mut note, "듣다"));
    }

    #[test]
    fn note_generates_optional_cards_only_when_requested() {
        let mut col = Collection::new();
        let (nt, mut note) = add_note(
            &mut col,
            &[
                (KoreanField::Word, "학교"),
                (KoreanField::Meaning, "school"),
            ],
        );
        assert_eq!(col.storage.get_all_cards().len(), 1);

        for field in [
            col.tr.korean_add_listening_field(),
            col.tr.korean_add_recall_field(),
        ] {
            note.set_field(nt.get_field_ord(&field).unwrap(), "y")
                .unwrap();
        }
        col.update_note(&mut note).unwrap();
        assert_eq!(col.storage.get_all_cards().len(), 3);
    }

    #[test]
    fn sentence_card_shows_gap_and_translation_and_reads_the_whole_sentence() {
        let mut col = Collection::new();
        let mut nt = korean_sentence_notetype(&col.tr);
        col.add_notetype(&mut nt, false).unwrap();
        NoteAdder::new(&nt)
            .fields(&["집{{c1::에}} 가요.", "I'm going home.", "", ""])
            .add(&mut col);
        let card = col.storage.get_all_cards().remove(0);

        let out = col.render_existing_card(card.id, false, false).unwrap();

        let question = strip_html(&out.question()).into_owned();
        assert!(question.contains("집[...] 가요."), "{question}");
        assert!(question.contains("I'm going home."), "{question}");
        let answer = out.answer();
        assert!(
            answer.contains("[anki:tts lang=ko_KR"),
            "no speech in {answer}"
        );
        assert!(!strip_av_tags(answer.to_string()).contains("[...]"));
    }
}
