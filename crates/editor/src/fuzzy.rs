// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fuzzy matching for the file finder and command palette.
//!
//! Matching is a case-insensitive subsequence test scored by `fuzzy-matcher`'s
//! skim algorithm: consecutive matches, word boundaries, and shorter
//! candidates score higher, which is what makes `buf` rank `buffer.rs` above
//! `src/some/buffer.rs`.

use fuzzy_matcher::FuzzyMatcher as _;
use fuzzy_matcher::skim::SkimMatcherV2;

/// A successful fuzzy match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatch {
    /// Higher is better.
    pub score: i64,
    /// Character indices in the candidate that matched the pattern.
    pub indices: Vec<usize>,
}

/// Matches `pattern` against `candidate` as a case-insensitive subsequence.
///
/// Returns `None` when the pattern is not a subsequence of the candidate. An
/// empty pattern matches everything with score zero.
pub fn fuzzy_match(pattern: &str, candidate: &str) -> Option<FuzzyMatch> {
    if pattern.is_empty() {
        return Some(FuzzyMatch {
            score: 0,
            indices: Vec::new(),
        });
    }

    let matcher = SkimMatcherV2::default().ignore_case();
    let (score, indices) = matcher.fuzzy_indices(candidate, pattern)?;
    Some(FuzzyMatch { score, indices })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_subsequence_with_indices() {
        let matched = fuzzy_match("buf", "buffer.rs").expect("should match");
        assert_eq!(matched.indices, vec![0, 1, 2]);
        assert!(matched.score > 0);
    }

    #[test]
    fn is_case_insensitive() {
        let lower = fuzzy_match("main", "main.rs").expect("should match");
        let upper = fuzzy_match("MAIN", "main.rs").expect("should match");
        assert_eq!(lower.indices, upper.indices);
    }

    #[test]
    fn rejects_non_subsequence() {
        assert!(fuzzy_match("xyz", "buffer.rs").is_none());
        assert!(fuzzy_match("rb", "buffer.rs").is_none());
    }

    #[test]
    fn empty_pattern_matches_everything() {
        let matched = fuzzy_match("", "anything").expect("should match");
        assert_eq!(matched.score, 0);
        assert!(matched.indices.is_empty());
    }

    #[test]
    fn ranks_dense_short_matches_first() {
        let candidates = [
            "../../../deeply/nested/path/buffer.rs",
            "b_u_f_f_e_r.rs",
            "buffer.rs",
        ];
        let mut scored: Vec<(&str, i64)> = candidates
            .iter()
            .filter_map(|candidate| fuzzy_match("buffer", candidate).map(|m| (*candidate, m.score)))
            .collect();
        scored.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
        assert_eq!(scored.first().map(|(name, _)| *name), Some("buffer.rs"));
        assert_eq!(scored.len(), 3);
    }

    #[test]
    fn multi_byte_candidates_report_char_indices() {
        let matched = fuzzy_match("llo", "héllo").expect("should match");
        assert_eq!(matched.indices, vec![2, 3, 4]);
    }
}
