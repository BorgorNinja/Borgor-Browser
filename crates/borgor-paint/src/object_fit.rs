//! Pure-Rust CSS `object-fit` / `object-position` and `background-size` /
//! `background-position` geometry solver for BorgorEngine.

use borgor_layout::LayoutRect;
use borgor_style::{BackgroundSizeMode, ObjectFitMode, PositionOffset};

/// Compute the destination rectangle for a replaced element (`<img>`, `<svg>`,
/// `<video>`, `<canvas>`) inside its `content_rect` according to CSS
/// `object-fit` and `object-position`.
pub fn compute_object_fit_rect(
    box_rect: LayoutRect,
    natural_w: f32,
    natural_h: f32,
    fit: ObjectFitMode,
    pos_x: PositionOffset,
    pos_y: PositionOffset,
) -> LayoutRect {
    if natural_w <= 0.0
        || natural_h <= 0.0
        || box_rect.width <= 0.0
        || box_rect.height <= 0.0
        || !natural_w.is_finite()
        || !natural_h.is_finite()
    {
        return box_rect;
    }

    let (dw, dh) = match fit {
        ObjectFitMode::Fill => return box_rect,
        ObjectFitMode::Contain => {
            let scale = (box_rect.width / natural_w).min(box_rect.height / natural_h);
            (natural_w * scale, natural_h * scale)
        }
        ObjectFitMode::Cover => {
            let scale = (box_rect.width / natural_w).max(box_rect.height / natural_h);
            (natural_w * scale, natural_h * scale)
        }
        ObjectFitMode::None => (natural_w, natural_h),
        ObjectFitMode::ScaleDown => {
            if natural_w <= box_rect.width && natural_h <= box_rect.height {
                (natural_w, natural_h)
            } else {
                let scale = (box_rect.width / natural_w).min(box_rect.height / natural_h);
                (natural_w * scale, natural_h * scale)
            }
        }
    };

    let dx = box_rect.x + pos_x.resolve(box_rect.width - dw);
    let dy = box_rect.y + pos_y.resolve(box_rect.height - dh);
    LayoutRect::new(dx, dy, dw, dh)
}

/// Compute the rendered tile rectangle for a CSS `background-image` inside
/// `box_rect` according to `background-size` and `background-position`.
pub fn compute_background_rect(
    box_rect: LayoutRect,
    natural_w: f32,
    natural_h: f32,
    size_mode: BackgroundSizeMode,
    pos_x: PositionOffset,
    pos_y: PositionOffset,
) -> LayoutRect {
    if natural_w <= 0.0
        || natural_h <= 0.0
        || box_rect.width <= 0.0
        || box_rect.height <= 0.0
        || !natural_w.is_finite()
        || !natural_h.is_finite()
    {
        return box_rect;
    }

    match size_mode {
        BackgroundSizeMode::Cover => {
            compute_object_fit_rect(box_rect, natural_w, natural_h, ObjectFitMode::Cover, pos_x, pos_y)
        }
        BackgroundSizeMode::Contain => {
            compute_object_fit_rect(box_rect, natural_w, natural_h, ObjectFitMode::Contain, pos_x, pos_y)
        }
        BackgroundSizeMode::Auto => {
            let dw = natural_w;
            let dh = natural_h;
            let dx = box_rect.x + pos_x.resolve(box_rect.width - dw);
            let dy = box_rect.y + pos_y.resolve(box_rect.height - dh);
            LayoutRect::new(dx, dy, dw, dh)
        }
        BackgroundSizeMode::Explicit { width, height } => {
            let (dw, dh) = match (width, height) {
                (Some(w), Some(h)) => (
                    w.resolve(box_rect.width).max(1.0),
                    h.resolve(box_rect.height).max(1.0),
                ),
                (Some(w), None) => {
                    let rw = w.resolve(box_rect.width).max(1.0);
                    (rw, (rw * natural_h / natural_w).max(1.0))
                }
                (None, Some(h)) => {
                    let rh = h.resolve(box_rect.height).max(1.0);
                    ((rh * natural_w / natural_h).max(1.0), rh)
                }
                (None, None) => (natural_w, natural_h),
            };
            let dx = box_rect.x + pos_x.resolve(box_rect.width - dw);
            let dy = box_rect.y + pos_y.resolve(box_rect.height - dh);
            LayoutRect::new(dx, dy, dw, dh)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_object_fit_modes_accurately() {
        let box_rect = LayoutRect::new(10.0, 20.0, 320.0, 180.0); // 16:9

        // 4:3 image (480x360) with object-fit: cover into 320x180 -> 320x240 centered vertically (-30px)
        let cover = compute_object_fit_rect(
            box_rect,
            480.0,
            360.0,
            ObjectFitMode::Cover,
            PositionOffset::CENTER,
            PositionOffset::CENTER,
        );
        assert!((cover.width - 320.0).abs() < 0.01);
        assert!((cover.height - 240.0).abs() < 0.01);
        assert!((cover.x - 10.0).abs() < 0.01);
        assert!((cover.y - (20.0 - 30.0)).abs() < 0.01);

        // 4:3 image with object-fit: contain into 320x180 -> 240x180 centered horizontally (+40px)
        let contain = compute_object_fit_rect(
            box_rect,
            480.0,
            360.0,
            ObjectFitMode::Contain,
            PositionOffset::CENTER,
            PositionOffset::CENTER,
        );
        assert!((contain.width - 240.0).abs() < 0.01);
        assert!((contain.height - 180.0).abs() < 0.01);
        assert!((contain.x - 50.0).abs() < 0.01);
        assert!((contain.y - 20.0).abs() < 0.01);

        // scale-down with small image (100x80) behaves like none
        let small = compute_object_fit_rect(
            box_rect,
            100.0,
            80.0,
            ObjectFitMode::ScaleDown,
            PositionOffset::CENTER,
            PositionOffset::CENTER,
        );
        assert!((small.width - 100.0).abs() < 0.01);
        assert!((small.height - 80.0).abs() < 0.01);
    }

    #[test]
    fn computes_background_size_explicit_and_cover() {
        let box_rect = LayoutRect::new(0.0, 0.0, 400.0, 200.0);
        let bg = compute_background_rect(
            box_rect,
            100.0,
            50.0,
            BackgroundSizeMode::Explicit {
                width: Some(PositionOffset { frac: 0.5, px: 0.0 }),
                height: None,
            },
            PositionOffset { frac: 1.0, px: 0.0 },
            PositionOffset::ZERO,
        );
        assert!((bg.width - 200.0).abs() < 0.01);
        assert!((bg.height - 100.0).abs() < 0.01);
        assert!((bg.x - 200.0).abs() < 0.01);
        assert!(bg.y.abs() < 0.01);
    }
}
