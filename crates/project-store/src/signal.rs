//! Signal flow (migration 14): devices, links and per-signal length limits.
//! One call saves or loads the whole set in one transaction. Limits are
//! values the user entered; the store has none of its own.

use crate::{ProjectStore, StoreError};
use rusqlite::params;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignalFlowRecord {
    /// (id, name), in list order.
    pub devices: Vec<(String, String)>,
    /// (cable id, from device id, to device id, signal), in list order.
    pub links: Vec<(String, String, String, String)>,
    /// (signal, maximum length in µm), sorted by signal.
    pub limits_um: Vec<(String, i64)>,
}

impl ProjectStore {
    /// Replace the whole signal flow, all or nothing.
    pub fn save_signal_flow(&mut self, r: &SignalFlowRecord) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM signal_devices; DELETE FROM signal_links; DELETE FROM signal_limits;",
        )?;
        for (i, (id, name)) in r.devices.iter().enumerate() {
            tx.execute(
                "INSERT INTO signal_devices (id, position, name) VALUES (?1, ?2, ?3)",
                params![id, i as i64, name],
            )?;
        }
        for (i, (cable, from, to, signal)) in r.links.iter().enumerate() {
            tx.execute(
                "INSERT INTO signal_links (cable_id, position, from_id, to_id, signal) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![cable, i as i64, from, to, signal],
            )?;
        }
        for (signal, max_um) in &r.limits_um {
            tx.execute(
                "INSERT INTO signal_limits (signal, max_um) VALUES (?1, ?2)",
                params![signal, max_um],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_signal_flow(&self) -> Result<SignalFlowRecord, StoreError> {
        let devices = self
            .conn
            .prepare("SELECT id, name FROM signal_devices ORDER BY position")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let links = self
            .conn
            .prepare("SELECT cable_id, from_id, to_id, signal FROM signal_links ORDER BY position")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<Result<_, _>>()?;
        let limits_um = self
            .conn
            .prepare("SELECT signal, max_um FROM signal_limits ORDER BY signal")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(SignalFlowRecord {
            devices,
            links,
            limits_um,
        })
    }
}
