//! Contrast enhancement for sampling vectors
//!
//! This module implements two-stage contrast enhancement:
//! 1. Global contrast - crunches darker values while preserving the brightest
//! 2. Directional contrast - uses external circles to enhance boundaries

use crate::sampling::{ExternalSamples, SamplingVector, EXTERNAL_INFLUENCE};

/// Apply global contrast enhancement to a sampling vector
///
/// This normalizes the vector to [0,1] using the maximum component,
/// applies a power function (exponent), then denormalizes back.
/// The effect is to "crunch" darker values while preserving the lightest
/// component, making edges more prominent.
///
/// # Arguments
/// * `sample` - The sampling vector to modify in place
/// * `exponent` - The contrast exponent (typically 1.5-3.0)
///   Higher values produce more dramatic contrast
pub fn enhance_global(sample: &mut SamplingVector, exponent: f32) {
    // Find the maximum value
    let max_val = sample.iter().cloned().fold(0.0f32, f32::max);

    if max_val <= 0.0 {
        return; // All zeros, nothing to enhance
    }

    // Normalize, apply exponent, denormalize
    for v in sample.iter_mut() {
        let normalized = *v / max_val;
        *v = normalized.powf(exponent) * max_val;
    }
}

/// Apply directional contrast enhancement using external samples
///
/// For each internal circle, normalizes its value relative to the maximum
/// of itself and its influencing external circles, applies the exponent,
/// then denormalizes. This sharpens edges at cell boundaries by pushing
/// down internal values that are darker than their external neighbors.
///
/// # Arguments
/// * `sample` - The internal sampling vector to modify in place
/// * `external` - The external sampling values from neighboring cells
/// * `exponent` - The contrast exponent (typically 1.5-3.0)
pub fn enhance_directional(
    sample: &mut SamplingVector,
    external: &ExternalSamples,
    exponent: f32,
) {
    for (i, influences) in EXTERNAL_INFLUENCE.iter().enumerate() {
        // Find max of internal value and all influencing external values
        let mut max_val = sample[i];
        for &idx in influences {
            max_val = max_val.max(external[idx]);
        }

        if max_val > 0.0 {
            let normalized = sample[i] / max_val;
            sample[i] = normalized.powf(exponent) * max_val;
        }
    }
}

/// Combined contrast enhancement pipeline
///
/// Applies both global and directional contrast enhancement in sequence.
///
/// # Arguments
/// * `sample` - The internal sampling vector to modify in place
/// * `external` - The external sampling values
/// * `global_exponent` - Exponent for global contrast (typically 2.0)
/// * `directional_exponent` - Exponent for directional contrast (typically 2.0)
pub fn enhance_full(
    sample: &mut SamplingVector,
    external: &ExternalSamples,
    global_exponent: f32,
    directional_exponent: f32,
) {
    enhance_global(sample, global_exponent);
    enhance_directional(sample, external, directional_exponent);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampling::{NUM_EXTERNAL_CIRCLES, NUM_INTERNAL_CIRCLES};

    #[test]
    fn test_global_contrast_preserves_max() {
        let mut sample = [0.2, 0.5, 0.8, 0.3, 0.6, 0.4];
        let max_before = sample.iter().cloned().fold(0.0f32, f32::max);

        enhance_global(&mut sample, 2.0);

        let max_after = sample.iter().cloned().fold(0.0f32, f32::max);
        assert!((max_before - max_after).abs() < 0.001);
    }

    #[test]
    fn test_global_contrast_crunches_darks() {
        let mut sample = [0.2, 0.5, 1.0, 0.3, 0.6, 0.4];
        let original = sample;

        enhance_global(&mut sample, 2.0);

        for i in 0..NUM_INTERNAL_CIRCLES {
            if original[i] < 1.0 {
                assert!(
                    sample[i] <= original[i],
                    "Value at {} should be crunched: {} <= {}",
                    i,
                    sample[i],
                    original[i]
                );
            }
        }
    }

    #[test]
    fn test_global_contrast_exponent_1_no_change() {
        let mut sample = [0.2, 0.5, 0.8, 0.3, 0.6, 0.4];
        let original = sample;

        enhance_global(&mut sample, 1.0);

        for i in 0..NUM_INTERNAL_CIRCLES {
            assert!((sample[i] - original[i]).abs() < 0.001);
        }
    }

    #[test]
    fn test_global_contrast_handles_zeros() {
        let mut sample = [0.0; NUM_INTERNAL_CIRCLES];

        enhance_global(&mut sample, 2.0);

        for &v in &sample {
            assert_eq!(v, 0.0);
        }
    }

    #[test]
    fn test_directional_contrast_pushes_down() {
        // Internal=0.5, external=1.0 on influencing circles
        // max = 1.0, normalized = 0.5/1.0 = 0.5, result = 0.5^2 * 1.0 = 0.25
        let mut sample = [0.5, 0.5, 0.5, 0.5, 0.5, 0.5];
        let mut external = [0.5; NUM_EXTERNAL_CIRCLES];
        external[0] = 1.0;
        external[1] = 1.0;
        external[4] = 1.0;

        enhance_directional(&mut sample, &external, 2.0);

        // Internal[0] influenced by externals [0,1,4,4] - max is 1.0
        // normalized = 0.5/1.0 = 0.5, result = 0.5^2 * 1.0 = 0.25
        assert!((sample[0] - 0.25).abs() < 0.01, "Expected ~0.25, got {}", sample[0]);
    }

    #[test]
    fn test_directional_formula_matches_blog() {
        // internal=0.4, external=0.8, exp=2.0
        // max = 0.8, normalized = 0.4/0.8 = 0.5, result = 0.5^2 * 0.8 = 0.2
        let mut sample = [0.4, 0.5, 0.5, 0.5, 0.5, 0.5];
        let mut external = [0.0; NUM_EXTERNAL_CIRCLES];
        // Set all influencing externals for internal[0] to 0.8
        // Internal[0] is influenced by externals [0, 1, 4, 4]
        external[0] = 0.8;
        external[1] = 0.8;
        external[4] = 0.8;

        enhance_directional(&mut sample, &external, 2.0);

        assert!((sample[0] - 0.2).abs() < 0.01, "Expected ~0.2, got {}", sample[0]);
    }

    #[test]
    fn test_directional_no_effect_when_external_darker() {
        let mut sample = [0.8; NUM_INTERNAL_CIRCLES];
        let external = [0.3; NUM_EXTERNAL_CIRCLES];

        let original = sample;
        enhance_directional(&mut sample, &external, 2.0);

        // When internal is the max, normalized = 1.0, result = 1.0^exp * max = max (unchanged)
        for i in 0..NUM_INTERNAL_CIRCLES {
            assert!((sample[i] - original[i]).abs() < 0.001);
        }
    }

    #[test]
    fn test_directional_exponent_1_no_change() {
        // With exponent 1.0, normalized^1 * max = (v/max)*max = v (identity)
        let mut sample = [0.3, 0.5, 0.7, 0.2, 0.9, 0.4];
        let external = [1.0; NUM_EXTERNAL_CIRCLES];

        let original = sample;
        enhance_directional(&mut sample, &external, 1.0);

        for i in 0..NUM_INTERNAL_CIRCLES {
            assert!((sample[i] - original[i]).abs() < 0.001);
        }
    }

    #[test]
    fn test_directional_uniform_region_no_change() {
        // When internal == all externals, normalized = v/v = 1.0, result = 1^exp * v = v
        let mut sample = [0.6; NUM_INTERNAL_CIRCLES];
        let external = [0.6; NUM_EXTERNAL_CIRCLES];

        let original = sample;
        enhance_directional(&mut sample, &external, 2.0);

        for i in 0..NUM_INTERNAL_CIRCLES {
            assert!((sample[i] - original[i]).abs() < 0.001);
        }
    }

    #[test]
    fn test_full_enhancement_pipeline() {
        let mut sample = [0.2, 0.5, 0.8, 0.3, 0.6, 0.4];
        let external = [0.6; NUM_EXTERNAL_CIRCLES];

        enhance_full(&mut sample, &external, 2.0, 2.0);

        for &v in &sample {
            assert!(v >= 0.0 && v <= 1.0);
        }
    }
}
