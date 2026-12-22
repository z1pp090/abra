#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const HANDOFF: f32 = 0.7;
// Share of the timeline spent bending the sides into an S before the window starts to slide.
const CURVE: f32 = 0.4;
// The slide starts a little before the bend is finished, so the two phases hand over without a pause.
const SLIDE_FROM: f32 = 0.3;
// When the window already reaches into the Deck row, the squeeze into the icon eases in over this
// part of the slide instead of snapping in on the first frame.
const SQUEEZE_IN: f32 = 0.35;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn smoother(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The genie needs the icon below the top of the window: the sides bend down into it.
pub fn fits(win: Rect, icon: Rect) -> bool {
    win.w >= 1.0 && win.h >= 1.0 && icon.w >= 1.0 && icon.h >= 1.0 && icon.y > win.y + 1.0
}

/// Bend (0..1) and slide (0..1) for a point of the minimize timeline.
pub fn phases(tau: f32) -> (f32, f32) {
    let tau = tau.clamp(0.0, 1.0);
    (smoother(tau / CURVE), smooth((tau - SLIDE_FROM) / (1.0 - SLIDE_FROM)))
}

/// One side of the tube: an S from the window side at the window top to the icon side at the icon top.
pub fn side(y: f32, top: f32, bottom: f32, from: f32, to: f32) -> f32 {
    let u = (y - top) / (bottom - top).max(1.0);
    lerp(from, to, smoother(u))
}

/// Rows that have gone past the icon top pile up inside the icon instead of leaving it.
/// Same slope as the identity at `start`, so the content does not kink where it enters.
pub fn squeeze(y: f32, start: f32, depth: f32) -> f32 {
    if y <= start {
        y
    } else {
        let d = depth.max(1.0);
        start + d * (1.0 - (-(y - start) / d).exp())
    }
}

/// Left, right and screen y of the boundary `j` (0..=n) between content rows at `tau`.
pub fn edge(j: usize, n: usize, tau: f32, win: Rect, icon: Rect) -> (f32, f32, f32) {
    let n = n.max(1);
    let v = j.min(n) as f32 / n as f32;
    let (bend, slide) = phases(tau);
    let drop = (icon.y - win.y).max(0.0);
    let rigid = win.y + v * win.h + slide * drop;
    let k = if win.y + win.h > icon.y { smooth(slide / SQUEEZE_IN) } else { 1.0 };
    let y = lerp(rigid, squeeze(rigid, icon.y, icon.h), k);
    let l = side(y, win.y, icon.y, win.x, icon.x);
    let r = side(y, win.y, icon.y, win.x + win.w, icon.x + icon.w);
    (lerp(win.x, l, bend), lerp(win.x + win.w, r, bend), y)
}

pub fn strip_matrix(top: (f32, f32, f32), bottom: (f32, f32, f32), w: f32, sh: f32) -> [f32; 16] {
    let (w, sh) = (w.max(1.0), sh.max(0.001));
    let w0 = (top.1 - top.0).max(0.5);
    let r = w0 / (bottom.1 - bottom.0).max(0.5);
    [
        w0 / w, 0.0, 0.0, 0.0,
        (r * bottom.0 - top.0) / sh, (r * bottom.2 - top.2) / sh, 0.0, (r - 1.0) / sh,
        0.0, 0.0, 1.0, 0.0,
        top.0, top.2, 0.0, 1.0,
    ]
}

pub fn tau_at(t: f32, restore: bool) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if restore {
        let r = 1.0 - (1.0 - t).powi(3);
        1.0 - smoother(r)
    } else {
        smooth(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: Rect = Rect { x: 200.0, y: 100.0, w: 800.0, h: 600.0 };
    const ICON: Rect = Rect { x: 900.0, y: 1000.0, w: 48.0, h: 48.0 };
    // A tall window whose bottom already sits below the top of the Deck icons.
    const TALL: Rect = Rect { x: 100.0, y: 20.0, w: 900.0, h: 1010.0 };

    fn width(e: (f32, f32, f32)) -> f32 {
        e.1 - e.0
    }

    #[test]
    fn edges_start_as_the_window_and_end_in_the_icon() {
        let n = 60;
        for j in [0, 30, 60] {
            let (l, r, y) = edge(j, n, 0.0, WIN, ICON);
            assert!((l - WIN.x).abs() < 0.01 && (r - WIN.x - WIN.w).abs() < 0.01 && (y - WIN.y - j as f32 * 10.0).abs() < 0.01);
            let (l, r, y) = edge(j, n, 1.0, WIN, ICON);
            assert!((l - ICON.x).abs() < 0.01 && (r - ICON.x - ICON.w).abs() < 0.01, "boundary {j}: l={l} r={r}");
            assert!(y >= ICON.y - 0.01 && y <= ICON.y + ICON.h + 0.01, "boundary {j}: y={y}");
        }
    }

    #[test]
    fn first_phase_bends_the_bottom_and_leaves_the_top_in_place() {
        let n = 60;
        let tau = SLIDE_FROM;
        let top = edge(0, n, tau, WIN, ICON);
        let mid = edge(30, n, tau, WIN, ICON);
        let bot = edge(n, n, tau, WIN, ICON);
        assert!((top.2 - WIN.y).abs() < 0.01 && (bot.2 - WIN.y - WIN.h).abs() < 0.01, "the window must not move yet");
        assert!((width(top) - WIN.w).abs() < 0.5, "the top keeps its width: {}", width(top));
        assert!(width(top) > width(mid) && width(mid) > width(bot), "funnel: {} > {} > {}", width(top), width(mid), width(bot));
        let target = |y: f32| side(y, WIN.y, ICON.y, WIN.x + WIN.w / 2.0, ICON.x + ICON.w / 2.0);
        let centre = (bot.0 + bot.1) / 2.0;
        assert!(centre > WIN.x + WIN.w / 2.0 && centre < target(bot.2) + 0.01, "the bottom leans towards the icon: {centre}");
    }

    #[test]
    fn sides_are_an_s_curve_flat_at_both_ends() {
        let (top, bottom, from, to) = (100.0, 1000.0, 200.0, 900.0);
        let at = |y: f32| side(y, top, bottom, from, to);
        assert!((at(top) - from).abs() < 1e-3 && (at(bottom) - to).abs() < 1e-3);
        assert!((at(top - 50.0) - from).abs() < 1e-3 && (at(bottom + 50.0) - to).abs() < 1e-3, "clamped outside the tube");
        let slope = |y: f32| (at(y + 1.0) - at(y - 1.0)) / 2.0;
        let full = (to - from) / (bottom - top);
        assert!(slope(top + 2.0) < 0.01 * full && slope(bottom - 2.0) < 0.01 * full, "flat where it leaves the window and enters the icon");
        assert!(slope(550.0) > full, "steepest in the middle");
        let bend = |y: f32| at(y + 10.0) - 2.0 * at(y) + at(y - 10.0);
        assert!(bend(300.0) > 0.0 && bend(800.0) < 0.0, "curvature changes sign: an S, not a C");
        let mut last = at(top);
        for k in 1..=90 {
            let x = at(top + k as f32 * 10.0);
            assert!(x >= last - 1e-4, "monotonic");
            last = x;
        }
    }

    #[test]
    fn squeeze_is_smooth_and_stays_inside_the_icon() {
        let (start, depth) = (1000.0, 48.0);
        assert_eq!(squeeze(900.0, start, depth), 900.0);
        let d = (squeeze(start + 0.01, start, depth) - start) / 0.01;
        assert!((d - 1.0).abs() < 0.01, "no kink at the icon top: slope {d}");
        let mut last = start;
        // Past ~400 px the curve is flat to within an f32 ulp, so only the visible range is checked.
        for k in 1..40 {
            let y = squeeze(start + k as f32 * 10.0, start, depth);
            assert!(y > last && y < start + depth, "monotonic and inside: {y}");
            last = y;
        }
    }

    #[test]
    fn rows_never_fold_and_sides_stay_between_window_and_icon() {
        let n = 120;
        for (win, icon) in [(WIN, ICON), (TALL, ICON)] {
            for k in 0..=60 {
                let tau = k as f32 / 60.0;
                let mut last = f32::MIN;
                for j in 0..=n {
                    let e = edge(j, n, tau, win, icon);
                    assert!(e.2 >= last - 1e-3, "rows fold at tau={tau} boundary {j}");
                    last = e.2;
                    assert!(width(e) >= icon.w - 0.5 && width(e) <= win.w + 0.5, "width {} at tau={tau} boundary {j}", width(e));
                    assert!(e.0 >= win.x.min(icon.x) - 0.5 && e.1 <= (win.x + win.w).max(icon.x + icon.w) + 0.5);
                }
            }
        }
    }

    #[test]
    fn nothing_jumps_between_frames() {
        let n = 120;
        for (win, icon) in [(WIN, ICON), (TALL, ICON)] {
            for restore in [false, true] {
                let frames = 2000;
                for f in 1..=frames {
                    let (t0, t1) = ((f - 1) as f32 / frames as f32, f as f32 / frames as f32);
                    let (a, b) = (tau_at(t0, restore), tau_at(t1, restore));
                    for j in (0..=n).step_by(6) {
                        let (p, q) = (edge(j, n, a, win, icon), edge(j, n, b, win, icon));
                        let jump = (p.0 - q.0).abs().max((p.1 - q.1).abs()).max((p.2 - q.2).abs());
                        assert!(jump < 8.0, "jump of {jump}px at t={t1} boundary {j} restore={restore}");
                    }
                }
            }
        }
    }

    #[test]
    fn tall_window_overlapping_the_deck_starts_as_itself() {
        let n = 120;
        for j in 0..=n {
            let (l, r, y) = edge(j, n, 0.0, TALL, ICON);
            let y0 = TALL.y + j as f32 * TALL.h / n as f32;
            assert!((l - TALL.x).abs() < 0.01 && (r - TALL.x - TALL.w).abs() < 0.01 && (y - y0).abs() < 0.01, "boundary {j}");
        }
        for j in [0, 60, 120] {
            let (l, r, y) = edge(j, n, 1.0, TALL, ICON);
            assert!((l - ICON.x).abs() < 0.01 && (r - ICON.x - ICON.w).abs() < 0.01 && y >= ICON.y - 0.01 && y <= ICON.y + ICON.h + 0.01);
        }
    }

    #[test]
    fn genie_only_when_the_icon_is_below_the_window_top() {
        assert!(fits(WIN, ICON) && fits(TALL, ICON));
        assert!(!fits(WIN, Rect { y: 50.0, ..ICON }));
        assert!(!fits(Rect { h: 0.0, ..WIN }, ICON));
    }

    #[test]
    fn restore_is_already_the_full_window_at_handoff() {
        let n = 120;
        let tau = tau_at(HANDOFF, true);
        for j in 0..=n {
            let (l, r, y) = edge(j, n, tau, WIN, ICON);
            let y0 = WIN.y + j as f32 * WIN.h / n as f32;
            assert!((l - WIN.x).abs() < 0.5 && (r - WIN.x - WIN.w).abs() < 0.5 && (y - y0).abs() < 0.5, "boundary {j} not in place: l={l} r={r} y={y}");
        }
    }

    #[test]
    fn timing_curves_cover_the_full_range() {
        assert_eq!(tau_at(0.0, false), 0.0);
        assert!((tau_at(1.0, false) - 1.0).abs() < 1e-6);
        assert!((tau_at(0.0, true) - 1.0).abs() < 1e-6);
        assert!(tau_at(1.0, true).abs() < 1e-6);
        assert!(tau_at(0.35, true) < 0.5);
        assert_eq!(phases(0.0), (0.0, 0.0));
        assert_eq!(phases(1.0), (1.0, 1.0));
        let (bend, slide) = phases(CURVE);
        assert!((bend - 1.0).abs() < 1e-6 && slide > 0.0 && slide < 0.1, "the slide has just started when the bend ends");
    }

    fn apply(m: &[f32; 16], u: f32, v: f32) -> (f32, f32) {
        let x = u * m[0] + v * m[4] + m[12];
        let y = u * m[1] + v * m[5] + m[13];
        let w = u * m[3] + v * m[7] + m[15];
        (x / w, y / w)
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5
    }

    #[test]
    fn strips_are_trapezoids_that_meet_edge_to_edge() {
        let n = 120;
        for (win, icon) in [(WIN, ICON), (TALL, ICON)] {
            let sh = win.h / n as f32;
            for restore in [false, true] {
                for k in 0..=40 {
                    let tau = tau_at(k as f32 / 40.0, restore);
                    for i in 0..n {
                        let (a, b) = (edge(i, n, tau, win, icon), edge(i + 1, n, tau, win, icon));
                        let m = strip_matrix(a, b, win.w, sh);
                        assert!(close(apply(&m, 0.0, 0.0), (a.0, a.2)) && close(apply(&m, win.w, 0.0), (a.1, a.2)), "top of strip {i} tau={tau}");
                        assert!(close(apply(&m, 0.0, sh), (b.0, b.2)) && close(apply(&m, win.w, sh), (b.1, b.2)), "bottom of strip {i} tau={tau}");
                        if i + 1 < n {
                            let next = strip_matrix(b, edge(i + 2, n, tau, win, icon), win.w, sh);
                            assert!(close(apply(&m, 0.0, sh), apply(&next, 0.0, 0.0)) && close(apply(&m, win.w, sh), apply(&next, win.w, 0.0)), "step at strip {i} tau={tau}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn neighbouring_strips_bend_gently() {
        let n = ((WIN.h / 5.0) as usize).clamp(48, 120);
        for k in 0..=40 {
            let tau = k as f32 / 40.0;
            for j in 1..n {
                let (a, b, c) = (edge(j - 1, n, tau, WIN, ICON), edge(j, n, tau, WIN, ICON), edge(j + 1, n, tau, WIN, ICON));
                let kink = (a.0 - 2.0 * b.0 + c.0).abs();
                assert!(kink < 3.0, "corner of {kink}px on the left side at tau={tau} boundary {j}");
            }
        }
    }
}
