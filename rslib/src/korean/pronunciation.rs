// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! Turning Korean spelling into its standard pronunciation, written in Hangul
//! the way dictionaries do: 학교 is pronounced [학꾜].
//!
//! Hangul is spelled by morpheme and pronounced by rule, so most words can be
//! converted reliably. Two changes can't be predicted, because they depend on
//! what a word is made of: tensing inside compounds (물고기 [물꼬기], but
//! 불고기 [불고기]) and an inserted ㄴ (꽃잎 [꼰닙]). Common words of this kind
//! are listed in [super::lexicon]. For the others we make a guess, and say so.

use super::hangul::is_syllable;
use super::hangul::Syllable;
use super::lexicon;
use super::lexicon::Entry;
use super::phonology::neutralize;
use super::phonology::surface_form;
use super::phonology::tense;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pronunciation {
    pub hangul: String,
    /// False if the word follows a pattern that has many exceptions, so that
    /// the pronunciation should be checked in a dictionary.
    pub is_certain: bool,
    /// True if the text is pronounced the way it is spelled.
    pub matches_spelling: bool,
}

impl Pronunciation {
    /// The pronunciation of a word or phrase, where each word is read by
    /// itself. A gloss in brackets is ignored, as in "학교 (school)".
    ///
    /// Returns `None` if the text is not purely Korean, or contains notation
    /// that we'd have to guess the meaning of, such as "공부(를) 하다" or
    /// "-습니다".
    pub fn of(text: &str) -> Option<Self> {
        let text = without_gloss(text)?;
        let text = text.trim();
        let mut hangul = String::new();
        let mut is_certain = true;
        let mut rest = text;
        let mut previous_coda = None;
        while let Some(first) = rest.chars().next() {
            if is_syllable(first) {
                let end = rest.find(|c| !is_syllable(c)).unwrap_or(rest.len());
                let (word, is_word_certain) = pronounce_word(&rest[..end]);
                // A stop affects the next word unless the speaker pauses: 못 하다 can be
                // [몯 하다] or [모타다].
                is_certain &= is_word_certain && !matches!(previous_coda, Some('ㄱ' | 'ㄷ' | 'ㅂ'));
                previous_coda = word.chars().last().and_then(coda);
                hangul += &word;
                rest = &rest[end..];
            } else {
                if !first.is_whitespace() {
                    if !matches!(first, '.' | ',' | '?' | '!' | '/' | '·') {
                        return None;
                    }
                    previous_coda = None;
                }
                hangul.push(first);
                rest = &rest[first.len_utf8()..];
            }
        }
        hangul.contains(is_syllable).then(|| Pronunciation {
            matches_spelling: hangul == text,
            hangul,
            is_certain,
        })
    }
}

/// `None` if there is Hangul inside the brackets.
pub(super) fn without_gloss(text: &str) -> Option<String> {
    let mut outside = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '(' | '[' | '（' => depth += 1,
            ')' | ']' | '）' => depth -= 1,
            c if depth <= 0 => outside.push(c),
            c if is_syllable(c) => return None,
            _ => (),
        }
    }
    Some(outside)
}

fn coda(c: char) -> Option<char> {
    Syllable::split(c)?.coda
}

fn split_word(word: &str) -> Vec<Syllable> {
    word.chars().filter_map(Syllable::split).collect()
}

/// The pronunciation, and whether it is certain.
fn pronounce_word(word: &str) -> (String, bool) {
    let mut syllables = split_word(word);
    let mut is_certain = true;
    let mut listed_syllables = 0;
    if let Some((prefix, entry)) = lexicon::longest_prefix(word) {
        listed_syllables = prefix.chars().count();
        if let Entry::Respelled(respelling) | Entry::Homograph(respelling) = entry {
            syllables.splice(..listed_syllables, split_word(respelling));
        }
        is_certain = !matches!(entry, Entry::Homograph(_));
    }
    for at in listed_syllables.max(1)..syllables.len() {
        if let Some(hidden) = HiddenChange::between(&syllables, at) {
            hidden.kind.apply(&mut syllables, at);
            is_certain &= hidden.is_certain;
        }
    }
    let sounds = surface_form(&syllables).into_iter().map(Syllable::join);
    (sounds.collect(), is_certain)
}

/// A change that the spelling does not show.
struct HiddenChange {
    kind: ChangeKind,
    is_certain: bool,
}

#[derive(Clone, Copy)]
enum ChangeKind {
    Nothing,
    /// Articles 26 and 28: the second syllable gets a tense onset.
    Tensing,
    /// Article 29: the second syllable starts with ㄴ.
    InsertedN,
    /// Article 15: the first syllable is read as if it stood alone.
    Separation,
}

impl ChangeKind {
    fn apply(self, syllables: &mut [Syllable], at: usize) {
        match self {
            ChangeKind::Nothing => (),
            ChangeKind::Tensing => syllables[at].onset = tense(syllables[at].onset),
            ChangeKind::InsertedN => syllables[at].onset = 'ㄴ',
            ChangeKind::Separation => {
                let first = &mut syllables[at - 1];
                first.coda = first.coda.map(|coda| neutralize(coda, *first));
            }
        }
    }
}

impl HiddenChange {
    fn certain(kind: ChangeKind) -> Option<Self> {
        Some(HiddenChange {
            kind,
            is_certain: true,
        })
    }

    fn likely(kind: ChangeKind) -> Option<Self> {
        Some(HiddenChange {
            kind,
            is_certain: false,
        })
    }

    /// The change to expect between the syllables before and after `at`. `None`
    /// if the regular rules can be relied on.
    fn between(word: &[Syllable], at: usize) -> Option<Self> {
        let first = word[at - 1];
        let second = word[at];
        let is_last = at + 1 == word.len();
        match (first.coda, second.onset) {
            (Some('ㄹ'), 'ㄷ' | 'ㅅ' | 'ㅈ') => {
                Self::after_rieul(first, second.join(), is_last)
            }
            (Some('ㄴ'), 'ㄹ') if at > 1 && is_last => {
                Self::before_suffix_with_rieul(first, second)
            }
            (Some(coda), 'ㅇ') if coda != 'ㅇ' || at > 1 => {
                Self::before_vowel(coda, second, at > 1)
            }
            (None | Some('ㄴ' | 'ㄹ' | 'ㅁ' | 'ㅇ'), _) if is_last => {
                Self::before_final_noun(second.join(), at > 1)
            }
            _ => None,
        }
    }

    /// Article 26. The rule is limited to words of Chinese origin, which we
    /// recognize by the first syllable.
    fn after_rieul(first: Syllable, second: char, is_last: bool) -> Option<Self> {
        const SINO_KOREAN: &str =
            "갈걸결골괄굴멸몰물밀발별불살설술실열일절졸질찰철촬출칠탈팔필혈활";
        match second {
            '다' if is_last => None,
            // 되다, and the last syllables of loanwords.
            '되' | '스' | '드' | '즈' | '츠' => None,
            '적' if is_last => Self::certain(ChangeKind::Tensing),
            _ if SINO_KOREAN.contains(first.join()) => Self::likely(ChangeKind::Tensing),
            // Verb endings and particles, as in 알지만 and 물도.
            '지' | '던' | '든' | '더' | '도' | '시' => None,
            _ => Self::likely(ChangeKind::Nothing),
        }
    }

    /// Article 20: ㄹ becomes ㄴ in suffixes, as in 생산량 [생산냥], but not in
    /// compounds of two words, as in 핵연료 [행열료].
    fn before_suffix_with_rieul(first: Syllable, second: Syllable) -> Option<Self> {
        const COMMON_WORDS: [&str; 16] = [
            "권력", "근력", "난로", "난류", "분류", "언론", "연료", "완료", "원료", "인력", "인류",
            "전력", "전류", "진료", "한류", "훈련",
        ];
        let last_two = String::from_iter([first.join(), second.join()]);
        if COMMON_WORDS.contains(&last_two.as_str()) {
            return None;
        }
        match second.join() {
            '란' | '량' | '력' | '론' | '료' | '례' | '류' => {
                Self::certain(ChangeKind::InsertedN)
            }
            '로' | '령' | '루' => Self::likely(ChangeKind::InsertedN),
            _ => None,
        }
    }

    /// Articles 15 and 29.
    fn before_vowel(coda: char, second: Syllable, may_start_word: bool) -> Option<Self> {
        let is_obstruent = !matches!(coda, 'ㄴ' | 'ㄹ' | 'ㅁ' | 'ㅇ');
        match second.join() {
            '잎' => Self::certain(ChangeKind::InsertedN),
            '없' if is_obstruent => Self::certain(ChangeKind::Separation),
            '옷' | '안' | '위' | '월' | '알' | '얼' | '울' | '웃' | '앞' if is_obstruent => {
                Self::likely(ChangeKind::Separation)
            }
            '여' | '연' | '역' | '열' | '염' | '유' | '율' | '욕' | '약' | '양'
                if may_start_word =>
            {
                Self::likely(ChangeKind::InsertedN)
            }
            _ if may_start_word && matches!(second.vowel, 'ㅑ' | 'ㅕ' | 'ㅛ' | 'ㅠ') => {
                Self::likely(ChangeKind::Nothing)
            }
            _ => None,
        }
    }

    /// Article 28, and article 23 as applied to suffixes such as 증 and 권.
    /// Only includes nouns that are tense more often than not.
    fn before_final_noun(second: char, is_suffix: bool) -> Option<Self> {
        match second {
            '법' | '권' | '점' | '빛' | '길' | '밤' => Self::likely(ChangeKind::Tensing),
            '병' | '성' | '증' if is_suffix => Self::likely(ChangeKind::Tensing),
            '격' | '건' if !is_suffix => Self::likely(ChangeKind::Tensing),
            '과' => Self::likely(ChangeKind::Tensing),
            _ => None,
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    /// Most examples are taken from the Standard Pronunciation.
    fn assert_pronounced(pairs: &[(&str, &str)]) {
        for (spelling, expected) in pairs {
            let pronunciation = Pronunciation::of(spelling).unwrap();
            assert_eq!(pronunciation.hangul, *expected, "{spelling}");
            assert!(pronunciation.is_certain, "{spelling}");
        }
    }

    #[test]
    fn pronunciation_simplifies_final_consonants() {
        assert_pronounced(&[
            ("부엌", "부억"),
            ("옷", "옫"),
            ("앞", "압"),
            ("여덟", "여덜"),
            ("값", "갑"),
            ("닭", "닥"),
            ("삶", "삼"),
            ("읊다", "읍따"),
            ("밟다", "밥따"),
            ("넓다", "널따"),
            ("넓죽하다", "넙쭈카다"),
        ]);
    }

    #[test]
    fn pronunciation_merges_h_with_neighbouring_consonants() {
        assert_pronounced(&[
            ("입학", "이팍"),
            ("놓고", "노코"),
            ("많고", "만코"),
            ("닳지", "달치"),
            ("맏형", "마텽"),
            ("앉히다", "안치다"),
            ("꽂히다", "꼬치다"),
            ("숱하다", "수타다"),
            ("많소", "만쏘"),
            ("놓는", "논는"),
            ("않는", "안는"),
            ("뚫는", "뚤른"),
            ("낳은", "나은"),
            ("많아", "마나"),
            ("싫어도", "시러도"),
        ]);
    }

    #[test]
    fn pronunciation_links_final_consonants_to_vowels() {
        assert_pronounced(&[
            ("옷이", "오시"),
            ("있어", "이써"),
            ("꽃을", "꼬츨"),
            ("밭에", "바테"),
            ("앉아", "안자"),
            ("닭을", "달글"),
            ("값을", "갑쓸"),
            ("영어", "영어"),
        ]);
    }

    #[test]
    fn pronunciation_palatalizes_d_and_t_before_i() {
        assert_pronounced(&[
            ("굳이", "구지"),
            ("같이", "가치"),
            ("벼훑이", "벼훌치"),
            ("굳히다", "구치다"),
            ("묻혀", "무처"),
        ]);
    }

    #[test]
    fn pronunciation_assimilates_nasals_and_liquids() {
        assert_pronounced(&[
            ("국물", "궁물"),
            ("닫는", "단는"),
            ("밥물", "밤물"),
            ("담력", "담녁"),
            ("대통령", "대통녕"),
            ("막론", "망논"),
            ("협력", "혐녁"),
            ("난로", "날로"),
            ("칼날", "칼랄"),
            ("줄넘기", "줄럼끼"),
            ("생산량", "생산냥"),
            ("만유인력", "마뉴일력"),
        ]);
    }

    #[test]
    fn pronunciation_tenses_consonants_after_stops_and_verb_stems() {
        assert_pronounced(&[
            ("학교", "학꾜"),
            ("닭장", "닥짱"),
            ("옆집", "엽찝"),
            ("앉다", "안따"),
            ("삼다", "삼따"),
            ("닮고", "담꼬"),
            ("넓게", "널께"),
            ("맑게", "말께"),
        ]);
    }

    #[test]
    fn pronunciation_keeps_consonant_lax_in_causative_verbs() {
        assert_pronounced(&[("굶기다", "굼기다"), ("옮기다", "옴기다")]);
    }

    #[test]
    fn pronunciation_treats_cluster_as_noun_before_particle() {
        assert_pronounced(&[("닭과", "닥꽈"), ("삶과", "삼과"), ("삶다", "삼따")]);
    }

    #[test]
    fn pronunciation_simplifies_vowels() {
        assert_pronounced(&[("가져", "가저"), ("희망", "히망"), ("의사", "의사")]);
    }

    #[test]
    fn pronunciation_of_listed_words_is_irregular() {
        assert_pronounced(&[
            ("갈등", "갈뜽"),
            ("물고기", "물꼬기"),
            ("불고기", "불고기"),
            ("꽃잎", "꼰닙"),
            ("담요", "담뇨"),
            ("서울역", "서울력"),
            ("색연필", "생년필"),
            ("맛없다", "마덥따"),
        ]);
    }

    #[test]
    fn listed_word_follows_regular_rules_before_a_particle() {
        assert_pronounced(&[("꽃잎이", "꼰니피"), ("성격이", "성껴기")]);
    }

    #[test]
    fn pronunciation_is_uncertain_when_pattern_has_exceptions() {
        for (spelling, guess) in [
            // tensing after ㄹ
            ("별실", "별씰"),
            // tensing of a final noun
            ("수기점", "수기쩜"),
            // inserted ㄴ
            ("무인역", "무인녁"),
            // two words with the same spelling
            ("잠자리", "잠짜리"),
        ] {
            let pronunciation = Pronunciation::of(spelling).unwrap();
            assert_eq!(pronunciation.hangul, guess);
            assert!(!pronunciation.is_certain, "{spelling}");
        }
    }

    #[test]
    fn phrase_is_pronounced_word_by_word() {
        assert_pronounced(&[("학교에 가요.", "학꾜에 가요.")]);
    }

    #[test]
    fn phrase_is_uncertain_when_a_stop_may_affect_the_next_word() {
        let pronunciation = Pronunciation::of("못 하다").unwrap();
        assert_eq!(pronunciation.hangul, "몯 하다");
        assert!(!pronunciation.is_certain);
    }

    #[test]
    fn pronunciation_ignores_gloss_in_brackets() {
        assert_pronounced(&[("학교 (學校)", "학꾜"), ("학교 [school]", "학꾜")]);
    }

    #[test]
    fn pronunciation_is_none_when_text_is_ambiguous_or_not_korean() {
        for text in [
            "",
            "school",
            "1층",
            "-습니다",
            "공부(를) 하다",
            "ㅋㅋ",
            "...",
        ] {
            assert_eq!(Pronunciation::of(text), None, "{text}");
        }
    }

    #[test]
    fn matches_spelling_is_true_only_when_nothing_changes() {
        let matches_spelling = |text| Pronunciation::of(text).unwrap().matches_spelling;
        assert!(matches_spelling("나무 (tree)"));
        assert!(!matches_spelling("학교"));
    }
}
