//! Electrical load of the power diagram (slice L4). A source (distro, UPS, generator) has a
//! capacity; the devices fed through Power patches below it draw watts. The load is a sum of
//! the figures the user or a datasheet gave: a downstream device without a draw makes the whole
//! load **unknown**, never zero. It is an estimate to be checked by a qualified person.

use cablepath_gear::Gear;
use std::collections::{BTreeMap, BTreeSet};

use crate::Family;
use crate::gear_link::wires;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Load {
    pub source: String,
    pub capacity_w: u32,
    /// Sum of the downstream draws, when every one is known.
    pub total_w: Option<u32>,
    /// Load in tenths of a percent (rounded up), when the total is known.
    pub permille: Option<u32>,
    /// Devices downstream that have no known draw (empty when the total is known).
    pub unknown: Vec<String>,
    /// Devices downstream, in order of discovery.
    pub fed: Vec<String>,
}

impl Load {
    pub fn over(&self) -> bool {
        self.permille.is_some_and(|p| p > 1000)
    }
}

/// One load per item that has a capacity, sorted by item id.
pub fn loads(gear: &Gear) -> Vec<Load> {
    let mut children: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for w in wires(gear).iter().filter(|w| w.family == Family::Power) {
        children
            .entry(w.from_device.clone())
            .or_default()
            .insert(w.to_device.clone());
    }
    let mut out = Vec::new();
    for it in &gear.items {
        let Some(cap) = it
            .power
            .as_ref()
            .and_then(|p| p.capacity_w)
            .filter(|c| *c > 0)
        else {
            continue;
        };
        let mut seen = BTreeSet::from([it.id.clone()]);
        let mut order = Vec::new();
        let mut stack: Vec<String> = children
            .get(&it.id)
            .map(|c| c.iter().rev().cloned().collect())
            .unwrap_or_default();
        while let Some(d) = stack.pop() {
            if !seen.insert(d.clone()) {
                continue;
            }
            order.push(d.clone());
            if let Some(c) = children.get(&d) {
                stack.extend(c.iter().rev().cloned());
            }
        }
        let mut total = 0u32;
        let mut unknown = Vec::new();
        for d in &order {
            let spec = gear.item(d).and_then(|i| i.power.as_ref());
            match spec.and_then(|p| p.draw_w) {
                Some(w) => total = total.saturating_add(w),
                // A pure pass-through (it feeds others and has its own capacity) draws nothing
                // of its own unless a figure was given.
                None if spec.is_some_and(|p| p.capacity_w.is_some()) => {}
                None => unknown.push(d.clone()),
            }
        }
        // The source's own draw adds when given.
        if let Some(w) = it.power.as_ref().and_then(|p| p.draw_w) {
            total = total.saturating_add(w);
        }
        let known = unknown.is_empty();
        out.push(Load {
            source: it.id.clone(),
            capacity_w: cap,
            total_w: known.then_some(total),
            permille: known.then(|| (u64::from(total) * 1000).div_ceil(u64::from(cap)) as u32),
            unknown,
            fed: order,
        });
    }
    out.sort_by(|a, b| a.source.cmp(&b.source));
    out
}
