//! Contrast enhancement for sampling vectors
//!
//! This module implements two-stage contrast enhancement:
//! 1. Global contrast - crunches darker values while preserving the brightest
//! 2. Directional contrast - uses external circles to enhance boundaries

use crate::sampling::{
    ExternalSamples, SamplingVector, EXTERNAL_INFLUENCE, NUM_EXTERNAL_CIRCLES,
    NUM_INTERNAL_CIRCLES,
};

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
/// When a neighboring cell (sampled via external circles) is significantly
/// lighter than the current cell, this pushes down the corresponding
/// internal sampling value. This eliminates "staircasing" artifacts at
/// diagonal boundaries.
///
/// # Arguments
/// * `sample` - The internal sampling vector to modify in place
/// * `external` - The external sampling values from neighboring cells
/// * `strength` - How strongly to apply the directional effect (0.0-1.0)
pub fn enhance_directional(
    sample: &mut SamplingVector,
    external: &ExternalSamples,
    strength: f32,
) {
    // For each internal circle, check its influencing external circles
    for (i, influences) in EXTERNAL_INFLUENCE.iter().enumerate() {
        // Average the influencing external samples
        let external_avg: f32 = influences.iter().map(|&idx| external[idx]).sum::<f32>()
            / influences.len() as f32;

        // If external is significantly lighter, push down internal
        let diff = external_avg - sample[i];
        if diff > 0.0 {
            // The stronger the contrast (bigger diff), the more we push down
            let adjustment = diff * strength;
            sample[i] = (sample[i] - adjustment).max(0.0);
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
/// * `directional_strength` - Strength of directional contrast (0.0-1.0)
pub fn enhance_full(
    sample: &mut SamplingVector,
    external: &ExternalSamples,
    global_exponent: f32,
    directional_strength: f32,
) {
    enhance_global(sample, global_exponent);
    enhance_directional(sample, external, directional_strength);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_global_contrast_preserves_max() {
        let mut sample = [0.2, 0.5, 0.8, 0.3, 0.6, 0.4];
        let max_before = sample.iter().cloned().fold(0.0f32, f32::max);

        enhance_global(&mut sample, 2.0);

        let max_after = sample.iter().cloned().fold(0.0f32, f32::max);

        // Maximum should be preserved
        assert!((max_before - max_after).abs() < 0.001);
    }

    #[test]
    fn test_global_contrast_crunches_darks() {
        let mut sample = [0.2, 0.5, 1.0, 0.3, 0.6, 0.4];
        let original = sample;

        enhance_global(&mut sample, 2.0);

        // Lower values should be crunched more (become even lower)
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

        // With exponent 1.0, values should be unchanged
        for i in 0..NUM_INTERNAL_CIRCLES {
            assert!((sample[i] - original[i]).abs() < 0.001);
        }
    }

    #[test]
    fn test_global_contrast_handles_zeros() {
        let mut sample = [0.0; NUM_INTERNAL_CIRCLES];

        enhance_global(&mut sample, 2.0);

        // Should remain zeros without panicking
        for &v in &sample {
            assert_eq!(v, 0.0);
        }
    }

    #[test]
    fn test_directional_contrast() {
        // Internal sample with moderate values
        let mut sample = [0.5, 0.5, 0.5, 0.5, 0.5, 0.5];

        // External samples that are lighter on one side
        let mut external = [0.5; NUM_EXTERNAL_CIRCLES];
        // Make top-left external circles very bright
        external[0] = 1.0;
        external[1] = 1.0;
        external[4] = 1.0;

        enhance_directional(&mut sample, &external, 0.5);

        // Internal[0] should be pushed down (influenced by 0, 1, 4)
        assert!(sample[0] < 0.5, "Internal[0] should be pushed down");

        // Other internals may or may not be affected depending on mapping
    }

    #[test]
    fn test_directional_no_effect_when_external_darker() {
        let mut sample = [0.8; NUM_INTERNAL_CIRCLES];
        let external = [0.3; NUM_EXTERNAL_CIRCLES]; // All darker than internal

        let original = sample;
        enhance_directional(&mut sample, &external, 0.5);

        // No change when external is darker
        for i in 0..NUM_INTERNAL_CIRCLES {
            assert!((sample[i] - original[i]).abs() < 0.001);
        }
    }

    #[test]
    fn test_directional_strength_zero() {
        let mut sample = [0.5; NUM_INTERNAL_CIRCLES];
        let external = [1.0; NUM_EXTERNAL_CIRCLES]; // All bright

        let original = sample;
        enhance_directional(&mut sample, &external, 0.0);

        // With zero strength, no change
        for i in 0..NUM_INTERNAL_CIRCLES {
            assert!((sample[i] - original[i]).abs() < 0.001);
        }
    }

    #[test]
    fn test_full_enhancement_pipeline() {
        let mut sample = [0.2, 0.5, 0.8, 0.3, 0.6, 0.4];
        let external = [0.6; NUM_EXTERNAL_CIRCLES];

        // Should not panic and produce valid results
        enhance_full(&mut sample, &external, 2.0, 0.5);

        for &v in &sample {
            assert!(v >= 0.0 && v <= 1.0);
        }
    }
}
