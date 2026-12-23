//! Lists of words grouped by their first byte, so that a scan tries at each
//! offset only the words that can start there instead of every word.

/// A list of at most 32 words and, for each byte, which of them start with
/// it (bit `i` of entry `b` is set when word `i` starts with byte `b`).
pub(super) struct FirstByteIndex {
    words: &'static [&'static str],
    starts: [u32; 256],
}

impl FirstByteIndex {
    /// The index of `words`. Built in a `const`, where more than 32 words
    /// fail to compile.
    #[cfg_attr(mutants, mutants::skip)]
    pub(super) const fn of(words: &'static [&'static str]) -> Self {
        let mut starts = [0_u32; 256];
        let mut word = 0;
        while word < words.len() {
            if let [first, ..] = words[word].as_bytes() {
                starts[*first as usize] |= 1 << word;
            }
            word += 1;
        }
        Self { words, starts }
    }

    /// The words that start with `byte`, in list order.
    pub(super) fn starting_with(&self, byte: u8) -> impl Iterator<Item = &'static str> {
        let words = self.words;
        let mut pending = self.starts[usize::from(byte)];
        std::iter::from_fn(move || {
            if pending == 0 {
                return None;
            }
            let word = pending.trailing_zeros();
            pending &= pending - 1;
            words.get(usize::try_from(word).ok()?).copied()
        })
    }
}

/// For each byte, whether it is one of `bytes` or starts a word of `lists`.
/// Built in a `const`.
#[cfg_attr(mutants, mutants::skip)]
pub(super) const fn byte_set(bytes: &[u8], lists: &[&[&str]]) -> [bool; 256] {
    let mut set = [false; 256];
    let mut at = 0;
    while at < bytes.len() {
        set[bytes[at] as usize] = true;
        at += 1;
    }
    let mut list = 0;
    while list < lists.len() {
        let mut word = 0;
        while word < lists[list].len() {
            if let [first, ..] = lists[list][word].as_bytes() {
                set[*first as usize] = true;
            }
            word += 1;
        }
        list += 1;
    }
    set
}

#[cfg(test)]
mod tests {
    use super::{FirstByteIndex, byte_set};

    #[test]
    fn a_set_holds_the_bytes_and_the_first_ones_of_the_words() {
        const SET: [bool; 256] = byte_set(b"\0;", &[&["sh", "cat", ""], &["\u{e9}t"]]);
        let held: Vec<u8> = (0..=u8::MAX)
            .filter(|byte| SET[usize::from(*byte)])
            .collect();
        assert_eq!(held, [0, b';', b'c', b's', 0xc3]);
    }

    const WORDS: FirstByteIndex = FirstByteIndex::of(&["sh", "cat", "", "sleep(", "s", "curl"]);

    fn starting_with(byte: u8) -> Vec<&'static str> {
        WORDS.starting_with(byte).collect()
    }

    #[test]
    fn each_byte_yields_exactly_the_words_it_starts() {
        assert_eq!(starting_with(b's'), ["sh", "sleep(", "s"]);
        assert_eq!(starting_with(b'c'), ["cat", "curl"]);
        assert!(starting_with(b'x').is_empty());
        assert!(starting_with(0).is_empty());
        assert!(starting_with(0xff).is_empty());
    }

    #[test]
    fn thirty_two_words_fit() {
        const ALL: &[&str] = &[
            "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q",
            "r", "s", "t", "u", "v", "w", "x", "y", "z", "0", "1", "2", "3", "4", "zz",
        ];
        const INDEX: FirstByteIndex = FirstByteIndex::of(ALL);
        assert_eq!(INDEX.starting_with(b'z').collect::<Vec<_>>(), ["z", "zz"]);
        assert_eq!(INDEX.starting_with(b'a').collect::<Vec<_>>(), ["a"]);
    }
}
