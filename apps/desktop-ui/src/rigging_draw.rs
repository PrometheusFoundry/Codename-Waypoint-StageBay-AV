//! The drawings of the Rigging page, to scale, from the results of `cablepath-rigging`.
//! They show positions and computed sizes only; nothing is calculated here but the scale.

use crate::format::{UnitMode, format_length};
use crate::i18n::tr;
use cablepath_rigging::camera::Cone;
use cablepath_rigging::load::{Group, LoadEstimate};
use cablepath_rigging::project::{CameraSetup, ProjectorSetup};
use cablepath_rigging::projector::{Fit, throw_range_for_width};
use leptos::prelude::*;

/// Drawing width in its own units; the height depends on the drawing.
const W: f64 = 1000.0;

/// Grams as kilograms, one decimal, never shown lighter than they are.
pub fn kg_up(g: i64) -> String {
    let tenths = g.unsigned_abs().div_ceil(100);
    let sign = if g < 0 { "\u{2212}" } else { "" };
    crate::i18n::decimal(format!("{sign}{},{} kg", tenths / 10, tenths % 10))
}

/// Grams as typed: every digit kept, no trailing zero.
pub fn kg_exact(g: i64) -> String {
    let (kg, rest) = (g / 1000, g % 1000);
    if rest == 0 {
        return kg.to_string();
    }
    crate::i18n::decimal(format!("{kg},{rest:03}").trim_end_matches('0').to_string())
}

/// Text keeps its size while the drawing scales, so it lies over the SVG.
fn label(x: f64, y: f64, h: f64, class: &'static str, text: String) -> AnyView {
    view! {
        <span class=format!("rig-lab {class}") style:left=format!("{:.2}%", x / W * 100.0) style:top=format!("{:.2}%", y / h * 100.0)>{text}</span>
    }
    .into_any()
}

fn frame(h: f64, testid: &'static str, shapes: AnyView, labels: Vec<AnyView>) -> AnyView {
    view! {
        <div class="rig-draw" data-testid=testid style:aspect-ratio=format!("{W} / {h:.0}")>
            <svg viewBox=format!("0 0 {W} {h:.0}") aria-hidden="true">{shapes}</svg>
            {labels}
        </div>
    }
    .into_any()
}

fn tri(ax: f64, ay: f64, bx: f64, y1: f64, y2: f64) -> String {
    format!("{ax:.1},{ay:.1} {bx:.1},{y1:.1} {bx:.1},{y2:.1}")
}

/// Side view over plan view, one scale. The bar between them is where the lens can stand
/// for this image width.
pub fn projector(p: &ProjectorSetup, fit: &Fit, units: UnitMode) -> AnyView {
    let len = |um: i64| format_length(um, units);
    let f = |um: i64| um as f64;
    let range = throw_range_for_width(&p.lens, p.wanted_width).ok();
    let (h, w) = (f(fit.image_height.um()), f(p.wanted_width.um()));
    let (up, side) = (f(p.offset_up_um), f(p.offset_side_um));
    let far = range
        .as_ref()
        .map_or(0, |r| r.distance_max.um())
        .max(p.distance.um());
    // Room above and below the lens axis in each view.
    let (s_top, s_bot) = ((up + h / 2.0).max(0.0), (h / 2.0 - up).max(0.0));
    let (p_top, p_bot) = ((w / 2.0 - side).max(0.0), (w / 2.0 + side).max(0.0));
    let k = (820.0 / f(far)).min(330.0 / (s_top + s_bot + p_top + p_bot));
    let (xs, xp) = (890.0, 890.0 - f(p.distance.um()) * k);
    let y_side = 34.0 + s_top * k;
    let y_bar = y_side + s_bot * k + 34.0;
    let y_plan = y_bar + 44.0 + p_top * k;
    let total = y_plan + p_bot * k + 16.0;
    let beam = if fit.in_range { "beam" } else { "beam off" };
    let (sy1, sy2) = (y_side - (up + h / 2.0) * k, y_side + (h / 2.0 - up) * k);
    let (py1, py2) = (y_plan - (w / 2.0 - side) * k, y_plan + (w / 2.0 + side) * k);
    let bar = range.as_ref().map(|r| {
        let (a, b) = (xs - f(r.distance_max.um()) * k, xs - f(r.distance_min.um()) * k);
        view! { <rect class="zone" x=format!("{a:.1}") y=format!("{:.1}", y_bar - 3.0) width=format!("{:.1}", (b - a).max(3.0)) height="6" /> }
    });
    let view_of = |y: f64, y1: f64, y2: f64| {
        view! {
            <polygon class=beam points=tri(xp, y, xs, y1, y2) />
            <line class="axis" x1=format!("{xp:.1}") y1=format!("{y:.1}") x2=xs y2=format!("{y:.1}") />
            <line class="screen" x1=xs y1=format!("{y1:.1}") x2=xs y2=format!("{y2:.1}") />
            <rect class="gear" x=format!("{:.1}", xp - 20.0) y=format!("{:.1}", y - 7.0) width="20" height="14" />
        }
    };
    let shapes = view! {
        {view_of(y_side, sy1, sy2)}
        {view_of(y_plan, py1, py2)}
        <line class="rule" x1="40" y1=format!("{y_bar:.1}") x2=xs y2=format!("{y_bar:.1}") />
        {bar}
        <line class=if fit.in_range { "mark" } else { "mark off" } x1=format!("{xp:.1}") y1=format!("{:.1}", y_bar - 9.0) x2=format!("{xp:.1}") y2=format!("{:.1}", y_bar + 9.0) />
    }
    .into_any();
    let labels = vec![
        label(0.0, 8.0, total, "title", tr("De c\u{f4}t\u{e9}").into()),
        label(0.0, y_bar + 24.0, total, "title", tr("De dessus").into()),
        label(
            xs + 8.0,
            (sy1 + sy2) / 2.0,
            total,
            "right",
            len(fit.image_height.um()),
        ),
        label(
            xs + 8.0,
            (py1 + py2) / 2.0,
            total,
            "right",
            len(p.wanted_width.um()),
        ),
        label(
            (xp + xs) / 2.0,
            y_bar - 14.0,
            total,
            "mid",
            len(p.distance.um()),
        ),
    ];
    frame(total, "rig-draw-projector", shapes, labels)
}

/// Plan of what the lens frames at the subject: widest and tightest.
pub fn camera(c: &CameraSetup, cone: &Cone, units: UnitMode) -> AnyView {
    let len = |um: i64| format_length(um, units);
    let (wide, tight) = (cone.wide.width.um() as f64, cone.tight.width.um() as f64);
    let d = c.distance.um() as f64;
    let k = (800.0 / d).min(320.0 / wide);
    let total = wide * k + 70.0;
    let (x, y, xs) = (50.0, total / 2.0 - 8.0, 50.0 + d * k);
    let half = |w: f64| w * k / 2.0;
    let shapes = view! {
        <polygon class="beam" points=tri(x, y, xs, y - half(wide), y + half(wide)) />
        <polygon class="beam tight" points=tri(x, y, xs, y - half(tight), y + half(tight)) />
        <line class="screen" x1=format!("{xs:.1}") y1=format!("{:.1}", y - half(wide)) x2=format!("{xs:.1}") y2=format!("{:.1}", y + half(wide)) />
        <rect class="gear" x=x - 24.0 y=format!("{:.1}", y - 8.0) width="24" height="16" />
    }
    .into_any();
    let labels = vec![
        label(
            xs + 8.0,
            y - half(wide),
            total,
            "right",
            format!("{} {}", tr("Large"), len(cone.wide.width.um())),
        ),
        label(
            xs + 8.0,
            y,
            total,
            "right",
            format!("{} {}", tr("Serr\u{e9}"), len(cone.tight.width.um())),
        ),
        label(
            (x + xs) / 2.0,
            total - 12.0,
            total,
            "mid",
            len(c.distance.um()),
        ),
    ];
    frame(total, "rig-draw-camera", shapes, labels)
}

/// Rows for labels that would lie over each other: the first row with room at `x`.
fn lanes(xs: &[f64]) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|a, b| xs[*a].total_cmp(&xs[*b]));
    let (mut ends, mut out) = (Vec::<f64>::new(), vec![0; xs.len()]);
    for i in order {
        let lane = match ends.iter().position(|end| xs[i] - end >= 200.0) {
            Some(n) => n,
            None => {
                ends.push(0.0);
                ends.len() - 1
            }
        };
        ends[lane] = xs[i];
        out[i] = lane;
    }
    (out, ends.len())
}

/// The hung span: hoists above with what each one carries, loads below, at their positions.
pub fn group(g: &Group, est: &LoadEstimate, units: UnitMode) -> Option<AnyView> {
    let all = || {
        g.items
            .iter()
            .map(|i| i.position.um())
            .chain(g.hoists.iter().map(|h| h.position.um()))
    };
    let (min, max) = (all().min()?, all().max()?);
    let at = |um: i64| {
        if max == min {
            W / 2.0
        } else {
            110.0 + (um - min) as f64 / (max - min) as f64 * 780.0
        }
    };
    let hx: Vec<f64> = g.hoists.iter().map(|h| at(h.position.um())).collect();
    let ix: Vec<f64> = g.items.iter().map(|i| at(i.position.um())).collect();
    let ((hl, hn), (il, inn)) = (lanes(&hx), lanes(&ix));
    let row = 56.0;
    let y = 24.0 + hn as f64 * row;
    let total = y + 40.0 + inn as f64 * row;
    let mut labels = Vec::new();
    let mut shapes = Vec::new();
    for (i, h) in g.hoists.iter().enumerate() {
        let r = est.reactions.get(i);
        let (class, carries) = match r {
            Some(r) if r.over_wll == Some(true) || r.uplift => ("bad", kg_up(r.factored_g)),
            Some(r) => ("", kg_up(r.factored_g)),
            None => ("open", tr("NON R\u{c9}SOLU").to_string()),
        };
        let top = 30.0 + (hn - 1 - hl[i]) as f64 * row;
        let x = format!("{:.1}", hx[i]);
        shapes.push(view! {
            <line class=format!("chain {class}") x1=x.clone() y1=format!("{:.1}", top + 18.0) x2=x y2=format!("{y:.1}") />
            <circle class=format!("hook {class}") cx=format!("{:.1}", hx[i]) cy=format!("{y:.1}") r="5" />
        }.into_any());
        labels.push(label(
            hx[i],
            top,
            total,
            if class == "bad" {
                "mid two bad"
            } else if class == "open" {
                "mid two open"
            } else {
                "mid two"
            },
            format!("{}\n{carries}", h.label),
        ));
    }
    for (i, it) in g.items.iter().enumerate() {
        let weight = it.weight_g.map_or_else(
            || tr("poids inconnu").to_string(),
            |w| kg_up(w.saturating_mul(i64::from(it.quantity))),
        );
        let low = y + 44.0 + il[i] as f64 * row;
        let x = format!("{:.1}", ix[i]);
        shapes.push(view! {
            <line class="hang" x1=x.clone() y1=format!("{y:.1}") x2=x y2=format!("{:.1}", low - 20.0) />
        }.into_any());
        labels.push(label(
            ix[i],
            low,
            total,
            if it.weight_g.is_some() {
                "mid two"
            } else {
                "mid two open"
            },
            format!("{}\n{weight}", it.label),
        ));
    }
    let len = |um: i64| format_length(um, units);
    let (a, b) = (at(min), at(max));
    let span = view! {
        <rect class="truss" x=format!("{:.1}", a - 20.0) y=format!("{:.1}", y - 4.0) width=format!("{:.1}", b - a + 40.0) height="8" />
        {shapes}
    }
    .into_any();
    labels.push(label(4.0, y, total, "right", len(min)));
    if max > min {
        labels.push(label(W - 4.0, y, total, "left", len(max)));
    }
    Some(frame(total, "rig-draw-group", span, labels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_is_never_shown_lighter() {
        assert_eq!(kg_up(12_301), "12,4 kg");
        assert_eq!(kg_up(12_300), "12,3 kg");
        assert_eq!(kg_up(-50), "\u{2212}0,1 kg");
        assert_eq!(kg_exact(42_500), "42,5");
        assert_eq!(kg_exact(1_000_000), "1000");
        assert_eq!(kg_exact(5), "0,005");
    }

    #[test]
    fn close_labels_take_their_own_row() {
        assert_eq!(lanes(&[100.0, 120.0, 400.0]), (vec![0, 1, 0], 2));
        assert_eq!(lanes(&[]), (vec![], 0));
    }
}
