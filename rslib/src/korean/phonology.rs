// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! The regular sound changes of standard Korean.
//!
//! Article numbers refer to the Standard Pronunciation (표준 발음법) published
//! by the National Institute of Korean Language. Only changes that follow from
//! the spelling alone are applied here. Changes that depend on what a word is
//! made of (articles 26-29) are handled in [super::pronunciation].

use super::hangul::Syllable;

/// How `spelled` sounds when it is read as one word.
pub(super) fn surface_form(spelled: &[Syllable]) -> Vec<Syllable> {
    let mut sounds = spelled.to_vec();
    for (idx, &syllable) in spelled.iter().enumerate() {
        match spelled.get(idx + 1) {
            Some(&next) => {
                let is_dictionary_ending = idx + 2 == spelled.len() && next.join() == '다';
                let (coda, onset) = resolve_junction(syllable, next, is_dictionary_ending);
                sounds[idx].coda = coda;
                sounds[idx + 1].onset = onset;
            }
            None => sounds[idx].coda = syllable.coda.map(|coda| neutralize(coda, syllable)),
        }
    }
    for (sound, spelled) in sounds.iter_mut().zip(spelled) {
        sound.vowel = simplify_vowel(sound.onset, spelled);
    }
    sounds
}

/// The coda of `syllable` and the onset of `next` as they are pronounced.
fn resolve_junction(
    syllable: Syllable,
    next: Syllable,
    is_dictionary_ending: bool,
) -> (Option<char>, char) {
    let Some(coda) = syllable.coda else {
        return (None, next.onset);
    };
    match next.onset {
        'ㅇ' => link_coda(coda, next),
        'ㅎ' => aspirate_coda(coda, next).unwrap_or((Some(neutralize(coda, syllable)), 'ㅎ')),
        onset => aspirate_onset(coda, onset).unwrap_or_else(|| {
            let onset = if triggers_tensing(coda, syllable, next, is_dictionary_ending) {
                tense(onset)
            } else {
                onset
            };
            assimilate(simplify_cluster(coda, syllable, onset), onset)
        }),
    }
}

/// Articles 12.4, 13, 14 and 17: a coda moves over to a following vowel.
fn link_coda(coda: char, next: Syllable) -> (Option<char>, char) {
    let is_palatalizing = next.may_be_palatalizing_suffix();
    match coda {
        'ㅇ' => (Some('ㅇ'), 'ㅇ'),
        'ㅎ' => (None, 'ㅇ'),
        'ㄶ' => (None, 'ㄴ'),
        'ㅀ' => (None, 'ㄹ'),
        'ㄷ' if is_palatalizing => (None, 'ㅈ'),
        'ㅌ' if is_palatalizing => (None, 'ㅊ'),
        'ㄾ' if is_palatalizing => (Some('ㄹ'), 'ㅊ'),
        'ㄳ' => (Some('ㄱ'), 'ㅆ'),
        'ㄵ' => (Some('ㄴ'), 'ㅈ'),
        'ㄺ' => (Some('ㄹ'), 'ㄱ'),
        'ㄻ' => (Some('ㄹ'), 'ㅁ'),
        'ㄼ' => (Some('ㄹ'), 'ㅂ'),
        'ㄽ' => (Some('ㄹ'), 'ㅆ'),
        'ㄾ' => (Some('ㄹ'), 'ㅌ'),
        'ㄿ' => (Some('ㄹ'), 'ㅍ'),
        'ㅄ' => (Some('ㅂ'), 'ㅆ'),
        single => (None, single),
    }
}

/// Articles 12.1 and 17: a stop merges with a following ㅎ. `None` if the coda
/// is not a stop.
fn aspirate_coda(coda: char, next: Syllable) -> Option<(Option<char>, char)> {
    let is_palatalizing = next.may_be_palatalizing_suffix();
    Some(match coda {
        'ㄱ' | 'ㄲ' | 'ㅋ' | 'ㄳ' => (None, 'ㅋ'),
        'ㄺ' => (Some('ㄹ'), 'ㅋ'),
        'ㅂ' | 'ㅍ' | 'ㅄ' => (None, 'ㅍ'),
        'ㄼ' | 'ㄿ' => (Some('ㄹ'), 'ㅍ'),
        'ㄵ' => (Some('ㄴ'), 'ㅊ'),
        'ㄷ' | 'ㅌ' | 'ㅈ' | 'ㅊ' if is_palatalizing => (None, 'ㅊ'),
        'ㄷ' | 'ㅌ' | 'ㅈ' | 'ㅊ' | 'ㅅ' | 'ㅆ' => (None, 'ㅌ'),
        _ => return None,
    })
}

/// Articles 12.1 and 12.2: ㅎ merges with a following ㄱ, ㄷ, ㅈ or ㅅ.
fn aspirate_onset(coda: char, onset: char) -> Option<(Option<char>, char)> {
    let remainder = match coda {
        'ㅎ' => None,
        'ㄶ' => Some('ㄴ'),
        'ㅀ' => Some('ㄹ'),
        _ => return None,
    };
    let onset = match onset {
        'ㄱ' => 'ㅋ',
        'ㄷ' => 'ㅌ',
        'ㅈ' => 'ㅊ',
        'ㅅ' => 'ㅆ',
        _ => return None,
    };
    Some((remainder, onset))
}

/// Articles 23-25: a lax consonant becomes tense after a stop, and after the
/// final consonants of some verb stems.
fn triggers_tensing(
    coda: char,
    syllable: Syllable,
    next: Syllable,
    is_dictionary_ending: bool,
) -> bool {
    match coda {
        'ㅁ' => is_dictionary_ending,
        // The noun 삶 looks like the stem of 삶다, and the suffix in 굶기다 and
        // 옮기다 stays lax.
        'ㄻ' if syllable.join() == '삶' => is_dictionary_ending,
        'ㄻ' => next.onset != 'ㄱ' || !matches!(next.vowel, 'ㅣ' | 'ㅕ'),
        'ㄼ' | 'ㄾ' | 'ㄵ' => syllable.join() != '덟',
        _ => matches!(neutralize(coda, syllable), 'ㄱ' | 'ㄷ' | 'ㅂ'),
    }
}

/// Article 11: ㄺ keeps its ㄹ before ㄱ in verb stems, such as 맑게.
fn simplify_cluster(coda: char, syllable: Syllable, onset: char) -> char {
    if coda == 'ㄺ' && onset == 'ㄲ' && !syllable.is_noun_with_cluster() {
        'ㄹ'
    } else {
        neutralize(coda, syllable)
    }
}

/// Articles 18-20: nasalization and lateralization.
fn assimilate(coda: char, onset: char) -> (Option<char>, char) {
    let (coda, onset) = match (coda, onset) {
        ('ㄹ', 'ㄴ') | ('ㄴ', 'ㄹ') => ('ㄹ', 'ㄹ'),
        ('ㄱ', 'ㄴ' | 'ㄹ') => ('ㅇ', 'ㄴ'),
        ('ㄷ', 'ㄴ' | 'ㄹ') => ('ㄴ', 'ㄴ'),
        ('ㅂ', 'ㄴ' | 'ㄹ') => ('ㅁ', 'ㄴ'),
        ('ㅁ' | 'ㅇ', 'ㄹ') => (coda, 'ㄴ'),
        ('ㄱ', 'ㅁ') => ('ㅇ', 'ㅁ'),
        ('ㄷ', 'ㅁ') => ('ㄴ', 'ㅁ'),
        ('ㅂ', 'ㅁ') => ('ㅁ', 'ㅁ'),
        unchanged => unchanged,
    };
    (Some(coda), onset)
}

/// Articles 9-11: only seven consonants are possible at the end of a syllable.
pub(super) fn neutralize(coda: char, syllable: Syllable) -> char {
    match coda {
        'ㄱ' | 'ㄲ' | 'ㅋ' | 'ㄳ' | 'ㄺ' => 'ㄱ',
        'ㄷ' | 'ㅌ' | 'ㅅ' | 'ㅆ' | 'ㅈ' | 'ㅊ' | 'ㅎ' => 'ㄷ',
        'ㅂ' | 'ㅍ' | 'ㅄ' | 'ㄿ' => 'ㅂ',
        // 밟다 is the only verb that keeps the ㅂ.
        'ㄼ' if syllable.onset == 'ㅂ' => 'ㅂ',
        'ㄹ' | 'ㄼ' | 'ㄽ' | 'ㄾ' | 'ㅀ' => 'ㄹ',
        'ㅁ' | 'ㄻ' => 'ㅁ',
        'ㄴ' | 'ㄵ' | 'ㄶ' => 'ㄴ',
        other => other,
    }
}

/// Article 5: ㅕ loses its glide after a palatal, and ㅢ is read ㅣ after a
/// written consonant.
fn simplify_vowel(onset: char, spelled: &Syllable) -> char {
    match spelled.vowel {
        'ㅕ' if matches!(onset, 'ㅈ' | 'ㅉ' | 'ㅊ') => 'ㅓ',
        'ㅢ' if spelled.onset != 'ㅇ' => 'ㅣ',
        vowel => vowel,
    }
}

pub(super) fn tense(onset: char) -> char {
    match onset {
        'ㄱ' => 'ㄲ',
        'ㄷ' => 'ㄸ',
        'ㅂ' => 'ㅃ',
        'ㅅ' => 'ㅆ',
        'ㅈ' => 'ㅉ',
        other => other,
    }
}

impl Syllable {
    /// Suffixes such as 이 and 히, and their contracted forms 여 and 혀. This
    /// excludes nouns as in 맏형 [마텽].
    fn may_be_palatalizing_suffix(self) -> bool {
        match self.vowel {
            'ㅣ' => true,
            'ㅕ' => matches!(self.coda, None | Some('ㅆ')),
            _ => false,
        }
    }

    /// Nouns simplify a final cluster before a particle, where verb stems
    /// treat the next consonant differently: 닭과 [닥꽈], but 맑게 [말께].
    fn is_noun_with_cluster(self) -> bool {
        matches!(self.join(), '닭' | '흙' | '칡' | '삵' | '슭')
    }
}
