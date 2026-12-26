//! Adaptive local epsilon auto-tuning (PLEX curvature principles) for Pareto-optimal PGM indexes.

use crate::search::{find_local, lower_bound_local};
use std::ops::{Bound, RangeBounds};

#[derive(Debug, Clone, PartialEq)]
pub enum AdaptiveError {
    ZeroMinEpsilon,
    InvalidEpsilonRange { min: usize, max: usize },
    InvalidCurvatureThreshold,
}

impl std::fmt::Display for AdaptiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroMinEpsilon => write!(f, "min_epsilon must be >= 1"),
            Self::InvalidEpsilonRange { min, max } => {
                write!(f, "invalid epsilon range: min ({min}) > max ({max})")
            }
            Self::InvalidCurvatureThreshold => {
                write!(f, "curvature_threshold must be finite and >= 0.0")
            }
        }
    }
}

impl std::error::Error for AdaptiveError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveConfig {
    pub min_epsilon: usize,
    pub max_epsilon: usize,
    pub memory_budget_bytes: Option<usize>,
    pub curvature_threshold: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveSegment {
    pub key: u64,
    pub slope: f64,
    pub intercept: f64,
    pub epsilon: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParetoReport {
    pub num_keys: usize,
    pub num_segments: usize,
    pub metadata_bytes: usize,
    pub min_epsilon_used: usize,
    pub max_epsilon_used: usize,
    pub mean_epsilon: f64,
}

#[derive(Debug, Clone)]
pub struct AdaptivePgmIndex {
    pub segments: Vec<AdaptiveSegment>,
    pub data: Vec<u64>,
}

fn build_adaptive_segments(
    data: &[u64],
    floor_eps: usize,
    max_eps: usize,
    curvature_threshold: f64,
) -> Vec<AdaptiveSegment> {
    if data.is_empty() {
        return Vec::new();
    }

    debug_assert!(
        data.windows(2).all(|w| w[0] <= w[1]),
        "AdaptivePgmIndex requires pre-sorted data in non-decreasing order"
    );

    let max_eps_clamped = max_eps.min(u16::MAX as usize).max(1);
    let floor_clamped = floor_eps.min(max_eps_clamped).max(1);

    let mut segments = Vec::new();
    let mut current_eps = floor_clamped;
    let mut prev_slope: Option<f64> = None;

    let mut x0 = data[0];
    let mut y0 = 0.0f64;
    let mut seg_start_idx = 0usize;
    let mut s_min = 0.0f64;
    let mut s_max = f64::INFINITY;

    let compute_slope = |s_min: f64, s_max: f64| -> f64 {
        if s_max.is_finite() {
            (s_min + s_max) / 2.0
        } else {
            s_min
        }
    };

    for (i, &xi) in data.iter().enumerate().skip(1) {
        let eps = current_eps as f64;
        let yi = i as f64;
        let dx = (xi - x0) as f64;

        if dx == 0.0 {
            if (yi - y0).abs() > eps {
                let slope = compute_slope(s_min, s_max);
                segments.push(AdaptiveSegment {
                    key: x0,
                    slope,
                    intercept: y0,
                    epsilon: current_eps as u16,
                });
                current_eps = (current_eps.saturating_mul(2)).min(max_eps_clamped);
                prev_slope = Some(slope);
                x0 = xi;
                y0 = yi;
                seg_start_idx = i;
                s_min = 0.0;
                s_max = f64::INFINITY;
            }
            continue;
        }

        let low_slope = ((yi - eps) - y0) / dx;
        let high_slope = ((yi + eps) - y0) / dx;
        let next_s_min = s_min.max(low_slope);
        let next_s_max = s_max.min(high_slope);

        if next_s_min <= next_s_max {
            s_min = next_s_min;
            s_max = next_s_max;
        } else {
            let slope = compute_slope(s_min, s_max);
            let span = i.saturating_sub(seg_start_idx);
            segments.push(AdaptiveSegment {
                key: x0,
                slope,
                intercept: y0,
                epsilon: current_eps as u16,
            });

            // Adapt local epsilon using normalized slope curvature and segment span.
            let curvature = match prev_slope {
                Some(prev) => {
                    let denom = slope.abs().max(prev.abs()).max(1e-12);
                    ((slope - prev) / denom).abs()
                }
                None => 0.0,
            };

            if curvature > curvature_threshold || span < current_eps.saturating_mul(4) {
                current_eps = (current_eps.saturating_mul(2)).min(max_eps_clamped);
            } else if span >= current_eps.saturating_mul(16)
                && curvature <= curvature_threshold * 0.25
            {
                current_eps = (current_eps / 2).max(floor_clamped);
            }

            prev_slope = Some(slope);
            x0 = xi;
            y0 = yi;
            seg_start_idx = i;
            s_min = 0.0;
            s_max = f64::INFINITY;
        }
    }

    let slope = compute_slope(s_min, s_max);
    segments.push(AdaptiveSegment {
        key: x0,
        slope,
        intercept: y0,
        epsilon: current_eps as u16,
    });

    segments
}

impl AdaptivePgmIndex {
    pub fn build(data: Vec<u64>, config: AdaptiveConfig) -> Result<Self, AdaptiveError> {
        if config.min_epsilon == 0 {
            return Err(AdaptiveError::ZeroMinEpsilon);
        }
        if config.min_epsilon > config.max_epsilon {
            return Err(AdaptiveError::InvalidEpsilonRange {
                min: config.min_epsilon,
                max: config.max_epsilon,
            });
        }
        if !config.curvature_threshold.is_finite() || config.curvature_threshold < 0.0 {
            return Err(AdaptiveError::InvalidCurvatureThreshold);
        }

        let max_eps = config.max_epsilon.min(u16::MAX as usize);
        let mut floor_eps = config.min_epsilon.min(max_eps);

        let mut segments =
            build_adaptive_segments(&data, floor_eps, max_eps, config.curvature_threshold);

        if let Some(budget) = config.memory_budget_bytes {
            while Self::segments_metadata_bytes(&segments) > budget && floor_eps < max_eps {
                let next_floor = floor_eps.saturating_mul(2).min(max_eps);
                if next_floor == floor_eps {
                    break;
                }
                floor_eps = next_floor;
                segments =
                    build_adaptive_segments(&data, floor_eps, max_eps, config.curvature_threshold);
            }
        }

        Ok(Self { segments, data })
    }

    #[inline]
    fn segments_metadata_bytes(segments: &[AdaptiveSegment]) -> usize {
        std::mem::size_of_val(segments) + std::mem::size_of::<AdaptivePgmIndex>()
    }

    #[inline]
    pub fn find(&self, target: u64) -> Option<usize> {
        let n = self.data.len();
        if n == 0 || target < self.data[0] || target > self.data[n - 1] {
            return None;
        }

        let seg_idx = match self.segments.binary_search_by_key(&target, |s| s.key) {
            Ok(idx) => idx,
            Err(0) => 0,
            Err(idx) => idx - 1,
        };

        let seg = &self.segments[seg_idx];
        let dx = target.saturating_sub(seg.key) as f64;
        let approx = (seg.intercept + seg.slope * dx).round() as isize;

        let eps = seg.epsilon as isize;
        let max_idx = (n - 1) as isize;
        let low = approx.saturating_sub(eps).clamp(0, max_idx) as usize;
        let high = approx.saturating_add(eps).clamp(0, max_idx) as usize;

        if low > high {
            return None;
        }

        find_local(&self.data[low..=high], target).map(|offset| low + offset)
    }

    #[inline]
    pub fn lower_bound(&self, target: u64) -> usize {
        let n = self.data.len();
        if n == 0 || target <= self.data[0] {
            return 0;
        }
        if target > self.data[n - 1] {
            return n;
        }

        let seg_idx = match self.segments.binary_search_by_key(&target, |s| s.key) {
            Ok(idx) => idx,
            Err(0) => 0,
            Err(idx) => idx - 1,
        };

        let seg = &self.segments[seg_idx];
        let dx = target.saturating_sub(seg.key) as f64;
        let approx = (seg.intercept + seg.slope * dx).round() as isize;

        let eps = seg.epsilon as isize;
        let max_idx = (n - 1) as isize;
        let low = approx.saturating_sub(eps).clamp(0, max_idx) as usize;
        let high = approx.saturating_add(eps).clamp(0, max_idx) as usize;

        if low <= high {
            let slice = &self.data[low..=high];
            let offset = lower_bound_local(slice, target);
            if offset > 0 && offset < slice.len() {
                return low + offset;
            }
            if offset == 0 && (low == 0 || self.data[low - 1] < target) {
                return low;
            }
            if offset == slice.len() {
                if high == n - 1 {
                    return n;
                }
                if self.data[high + 1] >= target {
                    return high + 1;
                }
            }
        }

        if target <= self.data[low] {
            self.data[..low].partition_point(|&x| x < target)
        } else {
            high + 1 + self.data[high + 1..].partition_point(|&x| x < target)
        }
    }

    pub fn range<R: RangeBounds<u64>>(&self, bounds: R) -> &[u64] {
        if self.data.is_empty() {
            return &[];
        }

        let start_idx = match bounds.start_bound() {
            Bound::Included(&start) => self.lower_bound(start),
            Bound::Excluded(&start) => {
                let mut idx = self.lower_bound(start);
                while idx < self.data.len() && self.data[idx] == start {
                    idx += 1;
                }
                idx
            }
            Bound::Unbounded => 0,
        };

        let end_idx = match bounds.end_bound() {
            Bound::Included(&end) => {
                let mut idx = self.lower_bound(end);
                while idx < self.data.len() && self.data[idx] == end {
                    idx += 1;
                }
                idx
            }
            Bound::Excluded(&end) => self.lower_bound(end),
            Bound::Unbounded => self.data.len(),
        };

        if start_idx >= end_idx || start_idx >= self.data.len() {
            &[]
        } else {
            &self.data[start_idx..end_idx.min(self.data.len())]
        }
    }

    /// Returns a borrowed slice of the adaptive linear segments.
    #[inline]
    pub fn segments(&self) -> &[AdaptiveSegment] {
        &self.segments
    }

    /// Returns a borrowed slice of the underlying sorted keys.
    #[inline]
    pub fn data(&self) -> &[u64] {
        &self.data
    }

    #[inline]
    pub fn metadata_bytes(&self) -> usize {
        Self::segments_metadata_bytes(&self.segments)
    }

    pub fn pareto_report(&self) -> ParetoReport {
        if self.segments.is_empty() {
            return ParetoReport {
                num_keys: self.data.len(),
                num_segments: 0,
                metadata_bytes: self.metadata_bytes(),
                min_epsilon_used: 0,
                max_epsilon_used: 0,
                mean_epsilon: 0.0,
            };
        }

        let mut min_e = usize::MAX;
        let mut max_e = 0usize;
        let mut sum_e = 0usize;
        for seg in &self.segments {
            let e = seg.epsilon as usize;
            min_e = min_e.min(e);
            max_e = max_e.max(e);
            sum_e += e;
        }

        ParetoReport {
            num_keys: self.data.len(),
            num_segments: self.segments.len(),
            metadata_bytes: self.metadata_bytes(),
            min_epsilon_used: min_e,
            max_epsilon_used: max_e,
            mean_epsilon: sum_e as f64 / self.segments.len() as f64,
        }
    }
}
