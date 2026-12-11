//! Local B2-V01 correction: CSS owns logical bounds; DPR owns the render scale.
//!
//! Kept independent of browser and GPUI types so the actual production
//! calculation can be tested offline with `rustc --test resize_geometry.rs`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ResizeGeometry {
    pub(crate) physical_width: u32,
    pub(crate) physical_height: u32,
    pub(crate) logical_width: f32,
    pub(crate) logical_height: f32,
    pub(crate) scale_factor: f32,
}

/// Resolve one ResizeObserver sample without deriving CSS size from the device
/// box. Some browser emulation/zoom transitions report a device box measured
/// at a different scale from window.devicePixelRatio. A one-device-pixel
/// tolerance retains normal edge rounding; a larger mismatch falls back to
/// the CSS content size times the current DPR for both axes.
pub(crate) fn resize_geometry(
    css_width: f64,
    css_height: f64,
    dpr: f64,
    device_box: Option<(f64, f64)>,
    max_texture_dimension: u32,
) -> ResizeGeometry {
    let css_width = css_dimension(css_width);
    let css_height = css_dimension(css_height);
    let dpr = if dpr.is_finite() && dpr > 0. && (dpr as f32).is_finite() && (dpr as f32) > 0. {
        dpr
    } else {
        1.
    };
    let expected_width = css_width * dpr;
    let expected_height = css_height * dpr;
    let device_box = device_box.filter(|(width, height)| {
        consistent_axis(*width, expected_width, css_width)
            && consistent_axis(*height, expected_height, css_height)
    });
    let (physical_width, physical_height) = device_box.unwrap_or((expected_width, expected_height));
    let physical_width = physical_width.round() as u32;
    let physical_height = physical_height.round() as u32;

    // Preserve upstream's zero-size behavior: a hidden canvas has no logical
    // viewport and must not request a drawable/renderer resize to zero.
    if physical_width == 0 || physical_height == 0 {
        return ResizeGeometry {
            physical_width,
            physical_height,
            logical_width: 0.,
            logical_height: 0.,
            scale_factor: dpr as f32,
        };
    }

    let clamped_width = physical_width.min(max_texture_dimension);
    let clamped_height = physical_height.min(max_texture_dimension);
    // Keep the existing GPU-limit policy. Once either backing dimension is
    // capped, both logical bounds map exactly to the capped surface at DPR;
    // this patch does not introduce a new downsampling/scale policy.
    let (logical_width, logical_height) =
        if (clamped_width, clamped_height) != (physical_width, physical_height) {
            (
                (clamped_width as f64 / dpr) as f32,
                (clamped_height as f64 / dpr) as f32,
            )
        } else {
            (css_width as f32, css_height as f32)
        };
    ResizeGeometry {
        physical_width: clamped_width,
        physical_height: clamped_height,
        logical_width,
        logical_height,
        scale_factor: dpr as f32,
    }
}

fn css_dimension(value: f64) -> f64 {
    if value.is_finite() && value > 0. {
        value.min(f32::MAX as f64)
    } else {
        0.
    }
}

fn consistent_axis(reported: f64, expected: f64, css: f64) -> bool {
    reported.is_finite()
        && reported >= 0.
        && (css != 0. || reported == 0.)
        && (reported - expected).abs() <= 1. + 1e-6
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }

    #[test]
    fn emulated_dpr_rejects_stale_device_box_without_enlarging_logical_viewport() {
        for device_box in [(1920., 1350.), (3840., 2700.)] {
            let actual = resize_geometry(1280., 900., 1., Some(device_box), 8192);
            assert_eq!((actual.physical_width, actual.physical_height), (1280, 900));
            assert_eq!((actual.logical_width, actual.logical_height), (1280., 900.));
            assert_eq!(actual.scale_factor, 1.);
        }
    }

    #[test]
    fn normal_integer_and_fractional_dpr_preserve_css_bounds() {
        for dpr in [1., 1.25, 1.5, 2., 3.] {
            let device_box = (1280. * dpr, 900. * dpr);
            let actual = resize_geometry(1280., 900., dpr, Some(device_box), 8192);
            assert_eq!(
                (actual.physical_width, actual.physical_height),
                (device_box.0 as u32, device_box.1 as u32)
            );
            assert_eq!((actual.logical_width, actual.logical_height), (1280., 900.));
            assert_eq!(actual.scale_factor, dpr as f32);
        }
    }

    #[test]
    fn observed_default_and_restore_sizes_keep_their_current_dpr() {
        for (dpr, pixels) in [(3., (7542., 3846.)), (1.5, (3771., 1923.))] {
            let actual = resize_geometry(2514., 1282., dpr, Some(pixels), 8192);
            assert_eq!(
                (actual.logical_width, actual.logical_height),
                (2514., 1282.)
            );
            assert_eq!(
                (actual.physical_width, actual.physical_height),
                (pixels.0 as u32, pixels.1 as u32)
            );
            assert_eq!(actual.scale_factor, dpr as f32);
        }
    }

    #[test]
    fn missing_device_box_uses_css_times_dpr() {
        let actual = resize_geometry(333.3, 222.7, 1.25, None, 8192);
        assert_eq!((actual.physical_width, actual.physical_height), (417, 278));
        near(actual.logical_width, 333.3);
        near(actual.logical_height, 222.7);
    }

    #[test]
    fn subpixel_edge_rounding_uses_device_box_without_redefining_css_size() {
        // Each edge may round separately. This differs from rounding the
        // width but is still within one physical pixel of CSS times DPR.
        let actual = resize_geometry(333.3, 222.7, 1.25, Some((416., 279.)), 8192);
        assert_eq!((actual.physical_width, actual.physical_height), (416, 279));
        near(actual.logical_width, 333.3);
        near(actual.logical_height, 222.7);
        let exact_edge = resize_geometry(400., 300., 1.25, Some((501., 374.)), 8192);
        assert_eq!(
            (exact_edge.physical_width, exact_edge.physical_height),
            (501, 374)
        );
        assert_eq!(
            (exact_edge.logical_width, exact_edge.logical_height),
            (400., 300.)
        );
    }

    #[test]
    fn one_inconsistent_axis_falls_back_as_one_coherent_sample() {
        let actual = resize_geometry(400., 300., 1.25, Some((502., 374.)), 8192);
        assert_eq!((actual.physical_width, actual.physical_height), (500, 375));
        assert_eq!((actual.logical_width, actual.logical_height), (400., 300.));
    }

    #[test]
    fn zero_css_and_zero_rounded_surface_have_no_logical_viewport() {
        for (width, height) in [(0., 900.), (1280., 0.), (0., 0.), (0.1, 0.1)] {
            let actual = resize_geometry(width, height, 1., Some((1920., 1350.)), 8192);
            assert!(actual.physical_width == 0 || actual.physical_height == 0);
            assert_eq!((actual.logical_width, actual.logical_height), (0., 0.));
        }
    }

    #[test]
    fn gpu_limit_retains_upstream_physical_and_logical_clamping_policy() {
        let actual = resize_geometry(5000., 3000., 2., Some((10000., 6000.)), 4096);
        assert_eq!(
            (actual.physical_width, actual.physical_height),
            (4096, 4096)
        );
        assert_eq!(
            (actual.logical_width, actual.logical_height),
            (2048., 2048.)
        );
        assert_eq!(actual.scale_factor, 2.);
        let one_axis = resize_geometry(5000., 1000.3, 2., None, 4096);
        assert_eq!(
            (one_axis.physical_width, one_axis.physical_height),
            (4096, 2001)
        );
        assert_eq!(
            (one_axis.logical_width, one_axis.logical_height),
            (2048., 1000.5)
        );
    }

    #[test]
    fn invalid_measurements_cannot_produce_nan_or_infinite_geometry() {
        for dpr in [f64::NAN, f64::INFINITY, 0., -1.] {
            let actual = resize_geometry(400., 300., dpr, Some((f64::NAN, f64::INFINITY)), 8192);
            assert_eq!((actual.physical_width, actual.physical_height), (400, 300));
            assert_eq!((actual.logical_width, actual.logical_height), (400., 300.));
            assert_eq!(actual.scale_factor, 1.);
        }
        for css in [f64::NAN, f64::INFINITY, -1.] {
            let actual = resize_geometry(css, 300., 1., None, 8192);
            assert_eq!(actual.physical_width, 0);
            assert_eq!((actual.logical_width, actual.logical_height), (0., 0.));
        }
    }

    #[test]
    fn geometry_identity_includes_css_bounds_even_if_backing_pixels_are_unchanged() {
        let a = resize_geometry(100.1, 200.1, 1., Some((100., 200.)), 8192);
        let b = resize_geometry(100.2, 200.2, 1., Some((100., 200.)), 8192);
        assert_eq!(
            (a.physical_width, a.physical_height),
            (b.physical_width, b.physical_height)
        );
        assert_ne!(a, b);
        assert_eq!(
            a,
            resize_geometry(100.1, 200.1, 1., Some((100., 200.)), 8192)
        );
    }

    #[test]
    fn geometry_identity_includes_scale_when_css_and_dpr_change_together() {
        let a = resize_geometry(1280., 900., 1., Some((1280., 900.)), 8192);
        let b = resize_geometry(640., 450., 2., Some((1280., 900.)), 8192);
        assert_eq!(
            (a.physical_width, a.physical_height),
            (b.physical_width, b.physical_height)
        );
        assert_ne!(a, b);
        assert_eq!((b.logical_width, b.logical_height), (640., 450.));
        assert_eq!(b.scale_factor, 2.);
    }
}
