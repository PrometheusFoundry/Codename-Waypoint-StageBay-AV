//! Chain-hoist and truss load estimates for one hung group.
//!
//! A group is a span (a truss, a bar) with weighted items at positions along
//! it and hoists at positions along it. Reactions come from static
//! equilibrium, so only one or two hoists are determinate. With three or more
//! the model refuses (`NeedsEngineer`) unless the reviewer states an
//! equal-share assumption, which is then named in the result. Reactions are
//! rounded up to the gram. A missing weight or rating leaves the result
//! unresolved; nothing is filled in.
//!
//! NOT AN ENGINEERING CALCULATION. See [`crate::NOTICE_EN`].

use crate::{ENGINE_VERSION, NOTICE_EN, NOTICE_FR, Unresolved, div_ceil};
use cablepath_domain::Length;

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadItem {
    pub label: String,
    /// Weight of one unit in grams. `None` = not known yet.
    pub weight_g: Option<i64>,
    pub quantity: u32,
    /// Distance from the left end of the group to the item's centre of mass.
    pub position: Length,
    /// Datasheet or measurement the weight comes from.
    pub source: String,
}

impl LoadItem {
    /// A truss run: weight per metre times length, centred on the run.
    pub fn truss(
        label: &str,
        weight_per_m_g: Option<i64>,
        start: Length,
        length: Length,
        source: &str,
    ) -> LoadItem {
        let weight_g = weight_per_m_g
            .map(|w| div_ceil(i128::from(w) * i128::from(length.um()), 1_000_000) as i64);
        LoadItem {
            label: label.into(),
            weight_g,
            quantity: 1,
            position: Length::from_um(start.um() + length.um() / 2),
            source: source.into(),
        }
    }
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hoist {
    pub label: String,
    pub position: Length,
    /// Working load limit in grams from the hoist's plate or datasheet.
    pub wll_g: Option<i64>,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribution {
    /// Static equilibrium. Valid for one or two hoists.
    Statics,
    /// Reviewer-stated assumption that every hoist carries the same share.
    EqualShare,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub label: String,
    pub items: Vec<LoadItem>,
    pub hoists: Vec<Hoist>,
    /// Factor applied to each static reaction, thousandths (1000 = none).
    /// Supplied by the reviewer; there is no default.
    pub factor_milli: u32,
    pub distribution: Distribution,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    pub hoist: String,
    pub static_g: i64,
    pub factored_g: i64,
    pub wll_g: Option<i64>,
    /// factored / WLL in thousandths, rounded up. `None` without a rating.
    pub utilisation_milli: Option<u32>,
    pub over_wll: Option<bool>,
    /// The reaction pulls the hoist up instead of loading it (load outside the span).
    pub uplift: bool,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadEstimate {
    pub group: String,
    pub total_g: i64,
    pub reactions: Vec<Reaction>,
    /// Empty when every input was present and the model applies.
    pub unresolved: Vec<Unresolved>,
    pub method: &'static str,
    pub engine_version: &'static str,
    pub notice_en: &'static str,
    pub notice_fr: &'static str,
}

pub fn estimate(group: &Group) -> LoadEstimate {
    let mut unresolved = Vec::new();
    let mut total: i128 = 0;
    let mut moment: i128 = 0; // sum of weight x position, g x um
    for it in &group.items {
        match it.weight_g {
            Some(w) if w >= 0 => {
                let w = i128::from(w) * i128::from(it.quantity);
                total += w;
                moment += w * i128::from(it.position.um());
            }
            Some(_) => unresolved.push(Unresolved::Invalid(format!(
                "item {}: negative weight",
                it.label
            ))),
            None => unresolved.push(Unresolved::Missing(format!("item {}: weight", it.label))),
        }
    }
    if group.factor_milli < 1000 {
        unresolved.push(Unresolved::Invalid(
            "factor must be at least 1000 (1.000)".into(),
        ));
    }
    let n = group.hoists.len();
    let method;
    let mut shares: Vec<(i128, bool)> = Vec::new(); // (static grams, uplift)
    if n == 0 {
        method = "no hoist";
        unresolved.push(Unresolved::Missing("at least one hoist".into()));
    } else if group.distribution == Distribution::EqualShare {
        method = "equal share (assumption stated by reviewer)";
        let each = div_ceil(total, n as i128);
        shares = vec![(each, false); n];
    } else if n == 1 {
        method = "single hoist carries the total";
        shares.push((total, false));
    } else if n == 2 {
        method = "static equilibrium, two hoists (lever rule)";
        let (x1, x2) = (
            i128::from(group.hoists[0].position.um()),
            i128::from(group.hoists[1].position.um()),
        );
        if x1 == x2 {
            unresolved.push(Unresolved::Invalid(
                "two hoists at the same position".into(),
            ));
        } else {
            // R2 = (moment - total*x1) / (x2 - x1); R1 = total - R2 (exact, signed).
            let r2_num = moment - total * x1;
            let span = x2 - x1;
            let (num, d) = if span > 0 {
                (r2_num, span)
            } else {
                (-r2_num, -span)
            };
            // Round each reaction up on its own; |R| never underestimated.
            let r2 = div_ceil(num, d);
            let r1_num = total * d - num;
            let r1 = div_ceil(r1_num, d);
            shares.push((r1, r1 < 0));
            shares.push((r2, r2 < 0));
        }
    } else {
        method = "not determinate";
        unresolved.push(Unresolved::NeedsEngineer(format!(
            "{n} hoists are statically indeterminate; an engineer must set the distribution"
        )));
    }

    let mut reactions = Vec::new();
    if unresolved.is_empty() {
        for (h, (r, uplift)) in group.hoists.iter().zip(shares) {
            let factored = div_ceil(r.abs() * i128::from(group.factor_milli), 1000);
            let (util, over) = match h.wll_g {
                Some(w) if w > 0 => (
                    Some(div_ceil(factored * 1000, i128::from(w)) as u32),
                    Some(factored > i128::from(w)),
                ),
                _ => (None, None),
            };
            reactions.push(Reaction {
                hoist: h.label.clone(),
                static_g: r as i64,
                factored_g: factored as i64,
                wll_g: h.wll_g,
                utilisation_milli: util,
                over_wll: over,
                uplift,
            });
        }
    }
    LoadEstimate {
        group: group.label.clone(),
        total_g: total as i64,
        reactions,
        unresolved,
        method,
        engine_version: ENGINE_VERSION,
        notice_en: NOTICE_EN,
        notice_fr: NOTICE_FR,
    }
}
