pub type Vec<T> = std::vec::Vec<T>;
pub type HashMap<K, V> = std::collections::HashMap<K, V>;
pub type HashSet<T> = std::collections::HashSet<T>;
pub type Map<K, V> = HashMap<K, V>;
pub type Set<T> = HashSet<T>;
pub type OrderedMap<K, V> = std::collections::BTreeMap<K, V>;

pub fn sorted_entries<K, V>(map: &Map<K, V>) -> Vec<(K, V)>
where
    K: Clone + Ord,
    V: Clone,
{
    let mut entries = map
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    entries
}

pub fn sorted_values<T>(set: &Set<T>) -> Vec<T>
where
    T: Clone + Ord,
{
    let mut values = set.iter().cloned().collect::<Vec<_>>();
    values.sort();
    values
}

#[cfg(test)]
mod tests {
    use super::{sorted_entries, sorted_values, Map, Set, Vec};

    #[test]
    fn collection_aliases_and_deterministic_views_work() {
        let mut values: Vec<i32> = Vec::new();
        values.extend([3, 1, 2]);
        assert_eq!(values, [3, 1, 2]);

        let mut map: Map<&str, i32> = Map::new();
        map.insert("z", 1);
        map.insert("a", 2);
        assert_eq!(sorted_entries(&map), [("a", 2), ("z", 1)]);

        let set: Set<i32> = [4, 1, 3].into_iter().collect();
        assert_eq!(sorted_values(&set), [1, 3, 4]);
    }
}