//! Which crumbs fit the strip. Space yields first, then the crumbs after
//! the place and before the folder shown fold, from the place's side, into
//! one "…"; last the folder's own name is cut in its middle. The place and
//! the folder shown never fold, so every ancestor stays one tap away.

use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub struct Fold {
    /// The crumbs that "…" stands for; empty when every crumb shows.
    pub folded: Range<usize>,
    /// The room the folder shown has for its name, when it must be cut.
    pub cut: Option<f32>,
}

/// `widths` are the crumbs' widths, each with its padding; `separator` the
/// width of the "›" between two; `ellipsis` the "…" crumb's; `room` the
/// strip's room for them.
pub fn fold(widths: &[f32], separator: f32, ellipsis: f32, room: f32) -> Fold {
    let count = widths.len();
    let total = |shown: &[f32]| -> f32 {
        shown.iter().sum::<f32>() + separator * shown.len().saturating_sub(1) as f32
    };
    let whole = Fold {
        folded: 0..0,
        cut: None,
    };
    if count == 0 || total(widths) <= room {
        return whole;
    }
    if count > 2 {
        // Fold 1..k, k from 2 up to the folder shown.
        for k in 2..count {
            let mut shown = vec![widths[0], ellipsis];
            shown.extend_from_slice(&widths[k..]);
            if total(&shown) <= room {
                return Fold {
                    folded: 1..k,
                    cut: None,
                };
            }
        }
    }
    // Even folded it does not fit: the folder's name is cut.
    let (folded, before) = if count > 2 {
        (1..count - 1, widths[0] + ellipsis + 2.0 * separator)
    } else if count == 2 {
        (0..0, widths[0] + separator)
    } else {
        (0..0, 0.0)
    };
    Fold {
        folded,
        cut: Some((room - before).max(0.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEP: f32 = 10.0;
    const DOTS: f32 = 30.0;

    #[test]
    fn crumbs_that_fit_all_show() {
        assert_eq!(
            fold(&[50.0, 60.0], SEP, DOTS, 120.0),
            Fold {
                folded: 0..0,
                cut: None
            }
        );
        assert_eq!(
            fold(&[], SEP, DOTS, 0.0),
            Fold {
                folded: 0..0,
                cut: None
            }
        );
    }

    /// The mock's long path: Home › spikes › … › location_indicator, eight
    /// levels, at the phone's 608 lp strip and the desk's narrow 420 lp.
    #[test]
    fn the_middle_folds_from_the_place_side() {
        let widths = [70.0, 80.0, 90.0, 100.0, 60.0, 70.0, 80.0, 190.0];
        let phone = fold(&widths, SEP, DOTS, 560.0);
        assert_eq!(phone.folded, 1..4);
        assert_eq!(phone.cut, None);
        let narrow = fold(&widths, SEP, DOTS, 400.0);
        assert_eq!(narrow.folded, 1..6);
        assert_eq!(narrow.cut, None);
    }

    #[test]
    fn last_the_folder_name_is_cut() {
        let widths = [70.0, 80.0, 400.0];
        let folded = fold(&widths, SEP, DOTS, 300.0);
        assert_eq!(folded.folded, 1..2);
        assert_eq!(folded.cut, Some(300.0 - 70.0 - 30.0 - 20.0));
        let two = fold(&[70.0, 400.0], SEP, DOTS, 300.0);
        assert_eq!(
            two,
            Fold {
                folded: 0..0,
                cut: Some(220.0)
            }
        );
        let one = fold(&[400.0], SEP, DOTS, 300.0);
        assert_eq!(one.cut, Some(300.0));
    }
}
