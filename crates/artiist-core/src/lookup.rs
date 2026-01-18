//! k-d tree based character lookup
//!
//! This module provides fast nearest-neighbor search for finding the best
//! matching ASCII character given a sampling vector.

use crate::sampling::{SamplingVector, NUM_INTERNAL_CIRCLES};
use crate::shape::{ShapeTable, ShapeVector};
use kiddo::float::kdtree::KdTree;
use kiddo::SquaredEuclidean;

/// Bucket size for the k-d tree (must be larger than max items with same coordinate)
const BUCKET_SIZE: usize = 128;

/// Type alias for our k-d tree with appropriate bucket size
type CharKdTree = KdTree<f32, u64, NUM_INTERNAL_CIRCLES, BUCKET_SIZE, u32>;

/// A lookup table for finding the nearest character to a sampling vector
pub struct CharacterLookup {
    /// The k-d tree for nearest neighbor search
    tree: CharKdTree,
    /// Characters indexed by their position in the tree
    chars: Vec<char>,
}

impl CharacterLookup {
    /// Build a lookup table from a shape table
    pub fn from_shape_table(table: &ShapeTable) -> Self {
        let mut tree: CharKdTree = CharKdTree::new();

        for (idx, vector) in table.vectors.iter().enumerate() {
            tree.add(vector, idx as u64);
        }

        Self {
            tree,
            chars: table.chars.clone(),
        }
    }

    /// Find the nearest character to a sampling vector
    pub fn find_nearest(&self, sample: &SamplingVector) -> char {
        let nearest = self.tree.nearest_one::<SquaredEuclidean>(sample);
        let idx = nearest.item as usize;
        self.chars[idx]
    }

    /// Find the nearest character and return its shape vector distance
    pub fn find_nearest_with_distance(&self, sample: &SamplingVector) -> (char, f32) {
        let nearest = self.tree.nearest_one::<SquaredEuclidean>(sample);
        let idx = nearest.item as usize;
        let distance = nearest.distance.sqrt(); // Convert from squared distance
        (self.chars[idx], distance)
    }

    /// Find the k nearest characters to a sampling vector
    pub fn find_k_nearest(&self, sample: &SamplingVector, k: usize) -> Vec<(char, f32)> {
        let results = self.tree.nearest_n::<SquaredEuclidean>(sample, k);
        results
            .into_iter()
            .map(|n| {
                let idx = n.item as usize;
                (self.chars[idx], n.distance.sqrt())
            })
            .collect()
    }
}

/// A cached lookup that quantizes input vectors for faster repeated lookups
pub struct CachedLookup {
    lookup: CharacterLookup,
    cache: std::collections::HashMap<QuantizedVector, char>,
}

/// A quantized version of a sampling vector for cache keys
/// Each dimension is quantized to 6 bits (64 levels)
#[derive(Debug, Hash, Eq, PartialEq, Clone, Copy)]
struct QuantizedVector([u8; NUM_INTERNAL_CIRCLES]);

impl QuantizedVector {
    fn from_sample(sample: &SamplingVector) -> Self {
        let mut quantized = [0u8; NUM_INTERNAL_CIRCLES];
        for (i, &v) in sample.iter().enumerate() {
            // Quantize to 6 bits (0-63)
            quantized[i] = (v.clamp(0.0, 1.0) * 63.0) as u8;
        }
        Self(quantized)
    }
}

impl CachedLookup {
    /// Create a new cached lookup from a shape table
    pub fn new(table: &ShapeTable) -> Self {
        Self {
            lookup: CharacterLookup::from_shape_table(table),
            cache: std::collections::HashMap::new(),
        }
    }

    /// Find the nearest character, using cache when possible
    pub fn find_nearest(&mut self, sample: &SamplingVector) -> char {
        let key = QuantizedVector::from_sample(sample);

        if let Some(&ch) = self.cache.get(&key) {
            return ch;
        }

        let ch = self.lookup.find_nearest(sample);
        self.cache.insert(key, ch);
        ch
    }

    /// Clear the cache
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Get cache statistics
    pub fn cache_size(&self) -> usize {
        self.cache.len()
    }
}

/// Compute Euclidean distance between two shape vectors
pub fn vector_distance(a: &ShapeVector, b: &ShapeVector) -> f32 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Font;

    fn make_test_table() -> ShapeTable {
        ShapeTable::generate(Font::Inconsolata, 8, 16)
    }

    #[test]
    fn test_lookup_creation() {
        let table = make_test_table();
        let lookup = CharacterLookup::from_shape_table(&table);

        // Should have the same number of characters
        assert_eq!(lookup.chars.len(), table.chars.len());
    }

    #[test]
    fn test_find_nearest_returns_valid_char() {
        let table = make_test_table();
        let lookup = CharacterLookup::from_shape_table(&table);

        // A sampling vector of all zeros should find something
        let sample = [0.0; NUM_INTERNAL_CIRCLES];
        let ch = lookup.find_nearest(&sample);

        // Result should be in our character set
        assert!(table.chars.contains(&ch));
    }

    #[test]
    fn test_find_exact_match() {
        let table = make_test_table();
        let lookup = CharacterLookup::from_shape_table(&table);

        // Looking up a character's own vector should return that character
        // (or a very similar one)
        if let Some(at_vec) = table.get_vector('@') {
            let (ch, distance) = lookup.find_nearest_with_distance(at_vec);
            assert_eq!(ch, '@', "Exact lookup should return same character");
            assert!(distance < 0.001, "Distance should be near zero");
        }
    }

    #[test]
    fn test_k_nearest() {
        let table = make_test_table();
        let lookup = CharacterLookup::from_shape_table(&table);

        let sample = [0.5; NUM_INTERNAL_CIRCLES];
        let results = lookup.find_k_nearest(&sample, 5);

        assert_eq!(results.len(), 5);

        // Results should be sorted by distance (ascending)
        for i in 1..results.len() {
            assert!(results[i].1 >= results[i - 1].1);
        }
    }

    #[test]
    fn test_cached_lookup() {
        let table = make_test_table();
        let mut cached = CachedLookup::new(&table);

        let sample = [0.5; NUM_INTERNAL_CIRCLES];

        // First lookup should populate cache
        let ch1 = cached.find_nearest(&sample);
        assert_eq!(cached.cache_size(), 1);

        // Same lookup should use cache
        let ch2 = cached.find_nearest(&sample);
        assert_eq!(ch1, ch2);
        assert_eq!(cached.cache_size(), 1);

        // Different sample should add to cache
        let sample2 = [0.3; NUM_INTERNAL_CIRCLES];
        let _ = cached.find_nearest(&sample2);
        assert_eq!(cached.cache_size(), 2);
    }

    #[test]
    fn test_quantized_vector() {
        // Same vectors should produce same quantized result
        let v1 = [0.5; NUM_INTERNAL_CIRCLES];
        let v2 = [0.5; NUM_INTERNAL_CIRCLES];

        let q1 = QuantizedVector::from_sample(&v1);
        let q2 = QuantizedVector::from_sample(&v2);

        assert_eq!(q1, q2);

        // Very similar vectors should also match (within quantization)
        let v3 = [0.501; NUM_INTERNAL_CIRCLES];
        let q3 = QuantizedVector::from_sample(&v3);
        assert_eq!(q1, q3);
    }

    #[test]
    fn test_vector_distance() {
        let a = [0.0; NUM_INTERNAL_CIRCLES];
        let b = [1.0; NUM_INTERNAL_CIRCLES];

        let d = vector_distance(&a, &b);
        // Distance should be sqrt(6) ≈ 2.449
        assert!((d - (NUM_INTERNAL_CIRCLES as f32).sqrt()).abs() < 0.001);

        // Distance to self should be 0
        assert_eq!(vector_distance(&a, &a), 0.0);
    }
}
