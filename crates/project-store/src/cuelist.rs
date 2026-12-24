//! Show control (migration 17): the cue list and the lighting patch (ADR-0009).
//! Plain records, no show-control types: the app core maps them. A project that
//! has no stored cues yet reads its run of show (migration 15) as memo cues, so
//! nothing saved earlier is lost.

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};

/// Separates attribute names in one column. Attribute names may not contain it.
const ATTR_SEP: char = '\n';

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CueRecord {
    pub id: i64,
    pub number: String,
    pub name: String,
    /// `memo`, `wait`, `light`, `osc`, `server`, `goto` or `countdown`.
    pub kind: String,
    pub duration_ms: i64,
    pub pre_wait_ms: i64,
    pub post_wait_ms: i64,
    /// `none`, `continue`, `follow` or `link`.
    pub cont: String,
    pub armed: bool,
    /// `sacn`, `artnet`, or empty for cues that are not lights.
    pub protocol: String,
    pub universe: i64,
    pub host: String,
    pub channels: String,
    pub fade_ms: i64,
    pub osc_address: String,
    /// One argument per line.
    pub osc_args: String,
    /// JSON for the kinds that need more than the columns above (`server`,
    /// `goto`, `countdown`); empty otherwise.
    pub payload: String,
    /// Free text for the operator.
    pub notes: String,
    /// `red`, `orange`, `yellow`, `green`, `blue`, `purple`, or empty for none.
    pub color: String,
    /// JSON list of triggers (hotkey, wall clock); empty for none.
    pub triggers: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixtureRecord {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub universe: i64,
    pub host: String,
    pub address: i64,
    pub attrs: Vec<String>,
    /// Free group name; empty = none.
    pub group: String,
    /// Place on the lighting plot, millimetres. Both or neither.
    pub plot_x_mm: Option<i64>,
    pub plot_y_mm: Option<i64>,
}

/// A media server of the show: where it is and what was typed in for it.
/// Whether it is switched on is never stored: every start is OFF.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerRecord {
    pub id: String,
    /// `smode`, `smode_osc`, `resolume`, `artnet`, `osc` or `simulation`.
    pub kind: String,
    pub name: String,
    pub host: String,
    /// HTTP port (Resolume, Smode) or the OSC port of an OSC server; 0 = the default.
    pub port: i64,
    /// Resolume's OSC backup port; 0 = none.
    pub osc_port: i64,
    /// Art-Net universe.
    pub universe: i64,
    /// JSON list of the elements typed in by hand.
    pub elements: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CueListRecord {
    pub cues: Vec<CueRecord>,
    pub fixtures: Vec<FixtureRecord>,
    pub servers: Vec<ServerRecord>,
    /// Planned start of the show, ms since midnight (migration 35); `None` = not set.
    pub start_ms: Option<i64>,
}

impl ProjectStore {
    /// Replace the cue list and the patch, all or nothing.
    pub fn save_cue_list(&mut self, r: &CueListRecord) -> Result<(), StoreError> {
        if r.fixtures
            .iter()
            .any(|f| f.attrs.iter().any(|a| a.contains(ATTR_SEP)))
        {
            return Err(StoreError::Corrupt(
                "attribute name contains a line break".into(),
            ));
        }
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM cues", [])?;
        tx.execute("DELETE FROM light_fixtures", [])?;
        tx.execute("DELETE FROM show_servers", [])?;
        tx.execute("DELETE FROM show_plan", [])?;
        if let Some(ms) = r.start_ms {
            tx.execute("INSERT INTO show_plan (id, start_ms) VALUES (1, ?1)", [ms])?;
        }
        for (i, c) in r.cues.iter().enumerate() {
            tx.execute(
                "INSERT INTO cues (id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload, notes, color, triggers) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
                params![
                    c.id, i as i64, c.number, c.name, c.kind, c.duration_ms, c.pre_wait_ms, c.post_wait_ms,
                    c.cont, c.armed as i64, c.protocol, c.universe, c.host, c.channels, c.fade_ms,
                    c.osc_address, c.osc_args, c.payload, c.notes, c.color, c.triggers
                ],
            )?;
        }
        for (i, f) in r.fixtures.iter().enumerate() {
            tx.execute(
                "INSERT INTO light_fixtures (id, position, name, protocol, universe, host, address, attrs, grp, plot_x_mm, plot_y_mm) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                params![f.id, i as i64, f.name, f.protocol, f.universe, f.host, f.address, f.attrs.join(&ATTR_SEP.to_string()), f.group, f.plot_x_mm, f.plot_y_mm],
            )?;
        }
        for (i, sv) in r.servers.iter().enumerate() {
            tx.execute(
                "INSERT INTO show_servers (id, position, kind, name, host, port, osc_port, universe, elements) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![sv.id, i as i64, sv.kind, sv.name, sv.host, sv.port, sv.osc_port, sv.universe, sv.elements],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The stored cue list and patch. With no stored cues, the run of show
    /// comes back as memo cues numbered from 1 (nothing is written).
    pub fn load_cue_list(&self) -> Result<CueListRecord, StoreError> {
        let mut cues: Vec<CueRecord> = self
            .conn
            .prepare(
                "SELECT id, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload, notes, color, triggers FROM cues ORDER BY position",
            )?
            .query_map([], |r| {
                Ok(CueRecord {
                    id: r.get(0)?,
                    number: r.get(1)?,
                    name: r.get(2)?,
                    kind: r.get(3)?,
                    duration_ms: r.get(4)?,
                    pre_wait_ms: r.get(5)?,
                    post_wait_ms: r.get(6)?,
                    cont: r.get(7)?,
                    armed: r.get::<_, i64>(8)? != 0,
                    protocol: r.get(9)?,
                    universe: r.get(10)?,
                    host: r.get(11)?,
                    channels: r.get(12)?,
                    fade_ms: r.get(13)?,
                    osc_address: r.get(14)?,
                    osc_args: r.get(15)?,
                    payload: r.get(16)?,
                    notes: r.get(17)?,
                    color: r.get(18)?,
                    triggers: r.get(19)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        if cues.is_empty() {
            cues = self
                .load_show()?
                .cues
                .into_iter()
                .enumerate()
                .map(|(i, (name, ms))| CueRecord {
                    id: i as i64 + 1,
                    number: (i + 1).to_string(),
                    name,
                    kind: "memo".into(),
                    duration_ms: ms,
                    cont: "none".into(),
                    armed: true,
                    ..CueRecord::default()
                })
                .collect();
        }
        let fixtures = self
            .conn
            .prepare("SELECT id, name, protocol, universe, host, address, attrs, grp, plot_x_mm, plot_y_mm FROM light_fixtures ORDER BY position")?
            .query_map([], |r| {
                let attrs: String = r.get(6)?;
                Ok(FixtureRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    protocol: r.get(2)?,
                    universe: r.get(3)?,
                    host: r.get(4)?,
                    address: r.get(5)?,
                    attrs: if attrs.is_empty() { Vec::new() } else { attrs.split(ATTR_SEP).map(String::from).collect() },
                    group: r.get(7)?,
                    plot_x_mm: r.get(8)?,
                    plot_y_mm: r.get(9)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let servers = self
            .conn
            .prepare("SELECT id, kind, name, host, port, osc_port, universe, elements FROM show_servers ORDER BY position")?
            .query_map([], |r| {
                Ok(ServerRecord {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    name: r.get(2)?,
                    host: r.get(3)?,
                    port: r.get(4)?,
                    osc_port: r.get(5)?,
                    universe: r.get(6)?,
                    elements: r.get(7)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let start_ms = self
            .conn
            .query_row("SELECT start_ms FROM show_plan WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(CueListRecord {
            cues,
            fixtures,
            servers,
            start_ms,
        })
    }
}
