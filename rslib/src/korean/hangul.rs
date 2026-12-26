// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! Splitting precomposed Hangul syllables into letters, and joining them again.

const FIRST_SYLLABLE: u32 = '가' as u32;
const LAST_SYLLABLE: u32 = '힣' as u32;

const ONSETS: [char; 19] = [
    'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ',
    'ㅌ', 'ㅍ', 'ㅎ',
];
const VOWELS: [char; 21] = [
    'ㅏ', 'ㅐ', 'ㅑ', 'ㅒ', 'ㅓ', 'ㅔ', 'ㅕ', 'ㅖ', 'ㅗ', 'ㅘ', 'ㅙ', 'ㅚ', 'ㅛ', 'ㅜ', 'ㅝ', 'ㅞ',
    'ㅟ', 'ㅠ', 'ㅡ', 'ㅢ', 'ㅣ',
];
const CODAS: [char; 27] = [
    'ㄱ', 'ㄲ', 'ㄳ', 'ㄴ', 'ㄵ', 'ㄶ', 'ㄷ', 'ㄹ', 'ㄺ', 'ㄻ', 'ㄼ', 'ㄽ', 'ㄾ', 'ㄿ', 'ㅀ', 'ㅁ',
    'ㅂ', 'ㅄ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Syllable {
    /// 'ㅇ' when the syllable starts with a vowel.
    pub onset: char,
    pub vowel: char,
    pub coda: Option<char>,
}

pub(super) fn is_syllable(c: char) -> bool {
    (FIRST_SYLLABLE..=LAST_SYLLABLE).contains(&(c as u32))
}

impl Syllable {
    pub fn split(c: char) -> Option<Self> {
        if !is_syllable(c) {
            return None;
        }
        let idx = (c as u32 - FIRST_SYLLABLE) as usize;
        let coda = idx % (CODAS.len() + 1);
        let vowel = idx / (CODAS.len() + 1) % VOWELS.len();
        let onset = idx / (CODAS.len() + 1) / VOWELS.len();
        Some(Syllable {
            onset: ONSETS[onset],
            vowel: VOWELS[vowel],
            coda: coda.checked_sub(1).map(|idx| CODAS[idx]),
        })
    }

    pub fn join(self) -> char {
        let position = |letters: &[char], letter| {
            letters
                .iter()
                .position(|&l| l == letter)
                .expect("letter not valid in this position")
        };
        let onset = position(&ONSETS, self.onset);
        let vowel = position(&VOWELS, self.vowel);
        let coda = self.coda.map_or(0, |c| position(&CODAS, c) + 1);
        let idx = (onset * VOWELS.len() + vowel) * (CODAS.len() + 1) + coda;
        char::from_u32(FIRST_SYLLABLE + idx as u32).expect("index within Hangul block")
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn every_syllable_survives_split_and_join() {
        for c in '가'..='힣' {
            assert_eq!(Syllable::split(c).unwrap().join(), c);
        }
    }

    #[test]
    fn split_rejects_text_that_is_not_a_full_syllable() {
        for c in ['a', '學', 'ㄱ', 'ㅏ', '1', ' '] {
            assert_eq!(Syllable::split(c), None);
        }
    }
}
