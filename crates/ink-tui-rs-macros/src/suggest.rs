//! Finds what someone probably meant.

/// Edits needed to turn one string into the other, ignoring case.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let substitution = diagonal + usize::from(x != y);
            diagonal = row[j + 1];
            row[j + 1] = substitution.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// The candidate that is closest to `input`, if any is close enough.
pub fn closest<'a>(input: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let (candidate, distance) = candidates
        .into_iter()
        .map(|candidate| (candidate, distance(input, candidate)))
        .min_by_key(|(_, d)| *d)?;
    (distance <= input.len().max(candidate.len()) / 3 + 1).then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::closest;

    #[test]
    fn suggests_similar_names_only() {
        let names = ["flexDirection", "flexGrow", "padding", "color"];
        assert_eq!(closest("flexdirection", names), Some("flexDirection"));
        assert_eq!(closest("paddin", names), Some("padding"));
        assert_eq!(closest("colour", names), Some("color"));
        assert_eq!(closest("onClick", names), None);
    }
}
