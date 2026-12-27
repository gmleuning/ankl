// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! Turning the dictionary form of verbs and adjectives into the form that
//! learners hear and need first: 듣다 becomes 들어요.
//!
//! The other everyday forms are built from the same stem (들었어요, 들어서),
//! so this is also the form that shows whether a word is irregular.

use super::hangul::is_syllable;
use super::hangul::Syllable;
use super::pronunciation::without_gloss;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PoliteForm {
    pub hangul: String,
    /// False if there are two words with the same dictionary form, but
    /// different polite forms.
    pub is_certain: bool,
}

/// Words that end in 다, but are neither verbs nor adjectives.
const OTHER_WORDS: &[&str] = &[
    "과다",
    "노가다",
    "다",
    "레이다",
    "르완다",
    "베란다",
    "사이다",
    "소다",
    "수다",
    "우간다",
    "최다",
    "캐나다",
    "판다",
];
const ENDINGS_OF_OTHER_WORDS: &[&str] = &["마다", "바다"];

/// Stems with a polite form that doesn't follow any of the rules below. They
/// also apply to longer words: 돌아가시다 ends in 가시다, 뒤바르다 in 바르다.
const IRREGULAR_STEMS: &[(&str, &str)] = &[
    // the honorific -(으)시- is -(으)세- before 요
    ("계시", "계세"),
    ("드시", "드세"),
    ("주무시", "주무세"),
    ("잡수시", "잡수세"),
    ("돌아가시", "돌아가세"),
    ("편찮으시", "편찮으세"),
    ("아니", "아니에"),
    ("그러", "그래"),
    ("이러", "이래"),
    ("저러", "저래"),
    ("어쩌", "어째"),
    ("뵙", "봬"),
    ("푸르", "푸르러"),
];

/// Stems that belong to two words, with the form of the more common one.
const HOMOGRAPHS: &[(&str, &str)] = &[
    // to walk, but 걷어 of rolling up
    ("걷", "걸어"),
    // to ask, but 묻어 of burying
    ("묻", "물어"),
    // to roast, but 굽어 of bending
    ("굽", "구워"),
    // to be early or tell, but 이르러 of arriving
    ("이르", "일러"),
];

impl PoliteForm {
    /// Returns `None` if the text doesn't end in a verb or adjective in its
    /// dictionary form. A gloss in brackets is ignored.
    pub fn of(text: &str) -> Option<Self> {
        let text = without_gloss(text)?;
        let text = text.trim();
        if !text.chars().all(|c| is_syllable(c) || c == ' ') {
            return None;
        }
        let word_start = text.rfind(' ').map_or(0, |idx| idx + 1);
        let (preceding, word) = text.split_at(word_start);
        if OTHER_WORDS.contains(&word) || ENDINGS_OF_OTHER_WORDS.iter().any(|e| word.ends_with(e)) {
            return None;
        }
        // the copula follows a noun, so there is nothing to attach it to
        if word == "이다" {
            return Some(PoliteForm {
                hangul: format!("{preceding}이에요"),
                is_certain: true,
            });
        }
        let stem = word.strip_suffix('다')?;
        let homograph = HOMOGRAPHS.iter().find(|(irregular, _)| *irregular == stem);
        let base = match homograph {
            Some((_, base)) => base.to_string(),
            None => base_before_yo(stem)?,
        };
        Some(PoliteForm {
            hangul: format!("{preceding}{base}요"),
            is_certain: homograph.is_none(),
        })
    }
}

/// The stem with 아 or 어 attached, which merges with it in many ways.
fn base_before_yo(stem: &str) -> Option<String> {
    for (irregular, base) in IRREGULAR_STEMS {
        if let Some(start) = stem.strip_suffix(irregular) {
            return Some(format!("{start}{base}"));
        }
    }
    let (last_idx, last) = stem.char_indices().last()?;
    let start = &stem[..last_idx];
    let last = Syllable::split(last)?;
    let previous = start.chars().last().and_then(Syllable::split);
    let changed = match last.coda {
        None => merge_vowels(stem, previous, last)?,
        Some(coda) => attach_to_consonant(stem, last, coda),
    };
    let keeps_previous = !changed.replaces_previous;
    let start = if keeps_previous {
        start
    } else {
        &start[..start.char_indices().last()?.0]
    };
    Some(format!("{start}{}", changed.hangul))
}

struct Changed {
    hangul: String,
    /// True if the last but one syllable is included, as in 모르- → 몰라.
    replaces_previous: bool,
}

impl Changed {
    fn last(syllables: &[Syllable]) -> Self {
        Changed {
            hangul: syllables.iter().map(|s| s.join()).collect(),
            replaces_previous: false,
        }
    }
}

fn is_bright(vowel: char) -> bool {
    matches!(vowel, 'ㅏ' | 'ㅑ' | 'ㅗ')
}

/// 아 after bright vowels, and 어 after others.
fn suffix(vowel: char) -> Syllable {
    Syllable {
        onset: 'ㅇ',
        vowel: if is_bright(vowel) { 'ㅏ' } else { 'ㅓ' },
        coda: None,
    }
}

fn merge_vowels(stem: &str, previous: Option<Syllable>, last: Syllable) -> Option<Changed> {
    let with_vowel = |vowel| Changed::last(&[Syllable { vowel, ..last }]);
    Some(match (last.onset, last.vowel) {
        ('ㅎ', 'ㅏ') => with_vowel('ㅐ'),
        (_, 'ㅏ' | 'ㅓ' | 'ㅐ' | 'ㅔ' | 'ㅕ' | 'ㅖ') => with_vowel(last.vowel),
        (_, 'ㅗ') => with_vowel('ㅘ'),
        // 푸다 is the only one of its kind
        ('ㅍ', 'ㅜ') if previous.is_none() => with_vowel('ㅓ'),
        (_, 'ㅜ') => with_vowel('ㅝ'),
        (_, 'ㅚ') => with_vowel('ㅙ'),
        // 피어요 is more common than 펴요, but 쳐요 is always merged
        (onset, 'ㅣ') if previous.is_some() || matches!(onset, 'ㅈ' | 'ㅉ' | 'ㅊ') => {
            with_vowel('ㅕ')
        }
        (_, 'ㅣ' | 'ㅟ' | 'ㅢ' | 'ㅞ') => Changed::last(&[last, suffix(last.vowel)]),
        ('ㄹ', 'ㅡ') if !loses_only_vowel(stem) => {
            let previous = previous?;
            let mut doubled = suffix(previous.vowel);
            doubled.onset = 'ㄹ';
            Changed {
                replaces_previous: true,
                ..Changed::last(&[
                    Syllable {
                        coda: Some('ㄹ'),
                        ..previous
                    },
                    doubled,
                ])
            }
        }
        (_, 'ㅡ') => {
            // the vowel of a compound's first part has no influence: 받아쓰다 → 받아써요
            let is_compound = ["쓰", "크", "뜨", "트", "끄"]
                .iter()
                .any(|verb| stem.ends_with(verb));
            match previous {
                Some(previous) if !is_compound => with_vowel(suffix(previous.vowel).vowel),
                _ => with_vowel('ㅓ'),
            }
        }
        _ => return None,
    })
}

/// Verbs such as 따르다 → 따라요, while most in 르 are like 모르다 → 몰라요.
fn loses_only_vowel(stem: &str) -> bool {
    ["따르", "치르", "들르", "다다르", "우러르"]
        .iter()
        .any(|verb| stem.ends_with(verb))
}

fn is_demonstrative(stem: &str) -> bool {
    matches!(
        stem,
        "그렇" | "이렇" | "저렇" | "고렇" | "요렇" | "조렇" | "아무렇" | "어떻"
    )
}

fn attach_to_consonant(stem: &str, last: Syllable, coda: char) -> Changed {
    let ends_with_any = |stems: &[&str]| stems.iter().any(|s| stem.ends_with(s));
    let open = Syllable { coda: None, ..last };
    let is_single = stem.chars().count() == 1;
    match coda {
        // 듣다 → 들어요, but 받다 → 받아요
        'ㄷ' if ends_with_any(&[
            "듣",
            "깨닫",
            "싣",
            "긷",
            "붇",
            "눋",
            "일컫",
            "치닫",
            "내닫",
            "캐묻",
            "캐어묻",
            "되묻",
        ]) =>
        {
            let coda = Some('ㄹ');
            Changed::last(&[Syllable { coda, ..last }, suffix(last.vowel)])
        }
        // 짓다 → 지어요, but 웃다 → 웃어요
        'ㅅ' if ends_with_any(&["짓", "붓", "잇", "낫", "긋", "젓", "잣"]) => {
            Changed::last(&[open, suffix(last.vowel)])
        }
        // 춥다 → 추워요, but 입다 → 입어요
        'ㅂ' if stem.ends_with("아니꼽")
            || !ends_with_any(&[
                "입", "잡", "씹", "뽑", "접", "업", "집", "좁", "꼽", "수줍", "어줍",
            ]) =>
        {
            let is_bright = stem == "돕" || stem.ends_with("곱");
            let ending = Syllable {
                onset: 'ㅇ',
                vowel: if is_bright { 'ㅘ' } else { 'ㅝ' },
                coda: None,
            };
            Changed::last(&[open, ending])
        }
        // 빨갛다 → 빨개요, but 좋다 → 좋아요
        'ㅎ' if !is_single && !ends_with_any(&["좋", "넣", "놓", "낳", "쌓", "닿"]) => {
            let vowel = match last.vowel {
                'ㅏ' => 'ㅐ',
                'ㅑ' => 'ㅒ',
                // 그렇다 → 그래요, but 퍼렇다 → 퍼레요
                'ㅓ' if is_demonstrative(stem) => 'ㅐ',
                'ㅓ' => 'ㅔ',
                'ㅕ' => 'ㅖ',
                _ => return Changed::last(&[last, suffix(last.vowel)]),
            };
            Changed::last(&[Syllable { vowel, ..open }])
        }
        _ => Changed::last(&[last, suffix(last.vowel)]),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn assert_polite(pairs: &[(&str, &str)]) {
        for (word, expected) in pairs {
            let form = PoliteForm::of(word).unwrap();
            assert_eq!(form.hangul, *expected, "{word}");
            assert!(form.is_certain, "{word}");
        }
    }

    #[test]
    fn suffix_follows_vowel_of_stem() {
        assert_polite(&[
            ("앉다", "앉아요"),
            ("좁다", "좁아요"),
            ("얇다", "얇아요"),
            ("먹다", "먹어요"),
            ("있다", "있어요"),
            ("만들다", "만들어요"),
        ]);
    }

    #[test]
    fn suffix_merges_with_final_vowel() {
        assert_polite(&[
            ("가다", "가요"),
            ("서다", "서요"),
            ("보내다", "보내요"),
            ("켜다", "켜요"),
            ("오다", "와요"),
            ("배우다", "배워요"),
            ("마시다", "마셔요"),
            ("치다", "쳐요"),
            ("되다", "돼요"),
            ("쉬다", "쉬어요"),
            ("비다", "비어요"),
            ("공부하다", "공부해요"),
        ]);
    }

    #[test]
    fn stems_in_eu_lose_their_vowel() {
        assert_polite(&[
            ("쓰다", "써요"),
            ("바쁘다", "바빠요"),
            ("예쁘다", "예뻐요"),
            ("모으다", "모아요"),
            ("받아쓰다", "받아써요"),
            ("따르다", "따라요"),
            ("치르다", "치러요"),
        ]);
    }

    #[test]
    fn irregular_verbs_change_their_stem() {
        assert_polite(&[
            ("모르다", "몰라요"),
            ("부르다", "불러요"),
            ("푸르다", "푸르러요"),
            ("푸다", "퍼요"),
            ("듣다", "들어요"),
            ("깨닫다", "깨달아요"),
            ("짓다", "지어요"),
            ("낫다", "나아요"),
            ("춥다", "추워요"),
            ("가깝다", "가까워요"),
            ("돕다", "도와요"),
            ("그렇다", "그래요"),
            ("어떻다", "어때요"),
            ("빨갛다", "빨개요"),
            ("하얗다", "하얘요"),
            ("퍼렇다", "퍼레요"),
        ]);
    }

    #[test]
    fn regular_verbs_with_the_same_final_consonant_keep_it() {
        assert_polite(&[
            ("받다", "받아요"),
            ("파묻다", "파묻어요"),
            ("웃다", "웃어요"),
            ("입다", "입어요"),
            ("뒤집다", "뒤집어요"),
            ("좋다", "좋아요"),
            ("넣다", "넣어요"),
        ]);
    }

    #[test]
    fn honorific_and_copula_have_their_own_forms() {
        assert_polite(&[
            ("계시다", "계세요"),
            ("주무시다", "주무세요"),
            ("모시다", "모셔요"),
            ("이다", "이에요"),
            ("아니다", "아니에요"),
        ]);
    }

    #[test]
    fn only_the_last_word_of_a_phrase_changes() {
        assert_polite(&[("맛이 있다", "맛이 있어요"), ("듣다 (to listen)", "들어요")]);
    }

    #[test]
    fn polite_form_is_uncertain_when_two_words_share_the_dictionary_form() {
        let form = PoliteForm::of("걷다").unwrap();
        assert_eq!(form.hangul, "걸어요");
        assert!(!form.is_certain);
    }

    #[test]
    fn polite_form_is_none_when_text_is_not_a_verb() {
        for text in [
            "",
            "다",
            "학교",
            "바다",
            "사이다",
            "해마다",
            "to eat",
            "-하다",
        ] {
            assert_eq!(PoliteForm::of(text), None, "{text}");
        }
    }
}
