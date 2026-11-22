//! Measurement settings and per-drawing scales (migration 6, ADR-0004).
//! Settings are display preferences; a drawing scale is evidence (a unit a
//! person confirmed, or a calibration) and every change is also appended to
//! an append-only history.

use crate::{ProjectStore, StoreError};
use cablepath_domain::measure::{
    Calibration, Code, DrawingScale, ImperialNotation, LengthFormat, LengthStyle,
    MeasurementSettings, MeasurementSystem, Rounding, ScaleOrigin,
};
use cablepath_domain::{Length, LinearUnit};
use rusqlite::{OptionalExtension, Row, params};

fn decode<T: Code>(what: &str, code: &str) -> Result<T, StoreError> {
    T::from_code(code).ok_or_else(|| StoreError::Corrupt(format!("{what} inconnu : {code}")))
}

fn format_from(row: &Row<'_>, at: usize) -> Result<LengthFormat, StoreError> {
    let style: String = row.get(at)?;
    let decimals: i64 = row.get(at + 1)?;
    let fraction: i64 = row.get(at + 2)?;
    let rounding: String = row.get(at + 3)?;
    let notation: String = row.get(at + 4)?;
    Ok(LengthFormat {
        style: decode::<LengthStyle>("style", &style)?,
        decimals: u8::try_from(decimals).map_err(|_| StoreError::Corrupt("décimales".into()))?,
        fraction_den: u16::try_from(fraction)
            .map_err(|_| StoreError::Corrupt("fraction".into()))?,
        rounding: decode::<Rounding>("arrondi", &rounding)?,
        notation: decode::<ImperialNotation>("notation", &notation)?,
    })
}

/// Columns for one saved scale: kind, unit, distance, known, entered, a, b.
type ScaleCols = (
    &'static str,
    Option<&'static str>,
    Option<f64>,
    Option<i64>,
    Option<String>,
    [Option<f64>; 4],
);

fn scale_cols(scale: &DrawingScale) -> Result<ScaleCols, StoreError> {
    match scale {
        DrawingScale::Units {
            unit,
            origin: ScaleOrigin::UserConfirmed,
        } => Ok(("units", Some(unit.code()), None, None, None, [None; 4])),
        DrawingScale::Calibrated(c) => {
            let [a, b] = c.points;
            Ok((
                "calibrated",
                None,
                Some(c.drawing_distance),
                Some(c.known.um()),
                Some(c.entered.clone()),
                [Some(a.0), Some(a.1), Some(b.0), Some(b.1)],
            ))
        }
        // The header scale comes from the file and Unknown is "no row":
        // neither is ever saved as a person's choice.
        DrawingScale::Unknown
        | DrawingScale::Units {
            origin: ScaleOrigin::FileHeader,
            ..
        } => Err(StoreError::Corrupt(
            "seule une unité confirmée ou un étalonnage s'enregistre".into(),
        )),
    }
}

impl ProjectStore {
    /// The project's measurement settings.
    pub fn load_measurement(&self) -> Result<MeasurementSettings, StoreError> {
        let s = self.conn.query_row(
            "SELECT system, input_unit, cable_length_unit, drawing_unit_hint,
                    metric_style, metric_decimals, metric_fraction, metric_rounding, metric_notation,
                    imperial_style, imperial_decimals, imperial_fraction, imperial_rounding,
                    imperial_notation
             FROM measurement_settings WHERE id = 1",
            [],
            |row| {
                Ok((|| -> Result<MeasurementSettings, StoreError> {
                    let code = |i: usize| -> Result<String, StoreError> { Ok(row.get(i)?) };
                    Ok(MeasurementSettings {
                        system: decode::<MeasurementSystem>("système", &code(0)?)?,
                        input_unit: decode::<LinearUnit>("unité", &code(1)?)?,
                        cable_length_unit: decode::<LinearUnit>("unité", &code(2)?)?,
                        drawing_unit_hint: decode::<LinearUnit>("unité", &code(3)?)?,
                        metric: format_from(row, 4)?,
                        imperial: format_from(row, 9)?,
                    })
                })())
            },
        )??;
        s.validate().map_err(StoreError::Corrupt)?;
        Ok(s)
    }

    /// Replace the measurement settings (validated first; nothing is
    /// written on an invalid value).
    pub fn save_measurement(&mut self, s: &MeasurementSettings) -> Result<(), StoreError> {
        s.validate().map_err(StoreError::Corrupt)?;
        let (m, i) = (&s.metric, &s.imperial);
        self.conn.execute(
            "UPDATE measurement_settings SET system = ?1, input_unit = ?2, cable_length_unit = ?3,
                 drawing_unit_hint = ?4, metric_style = ?5, metric_decimals = ?6,
                 metric_fraction = ?7, metric_rounding = ?8, metric_notation = ?9,
                 imperial_style = ?10, imperial_decimals = ?11, imperial_fraction = ?12,
                 imperial_rounding = ?13, imperial_notation = ?14 WHERE id = 1",
            params![
                s.system.code(),
                s.input_unit.code(),
                s.cable_length_unit.code(),
                s.drawing_unit_hint.code(),
                m.style.code(),
                m.decimals,
                m.fraction_den,
                m.rounding.code(),
                m.notation.code(),
                i.style.code(),
                i.decimals,
                i.fraction_den,
                i.rounding.code(),
                i.notation.code(),
            ],
        )?;
        Ok(())
    }

    /// The scale a person set for a registered drawing, if any.
    pub fn drawing_scale(&self, source_id: &str) -> Result<Option<DrawingScale>, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT kind, unit, drawing_distance, known_um, entered, ax, ay, bx, by
                 FROM drawing_scales WHERE source_id = ?1",
                [source_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<f64>>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        [
                            r.get::<_, Option<f64>>(5)?,
                            r.get::<_, Option<f64>>(6)?,
                            r.get::<_, Option<f64>>(7)?,
                            r.get::<_, Option<f64>>(8)?,
                        ],
                    ))
                },
            )
            .optional()?;
        let Some((kind, unit, dist, known, entered, pts)) = row else {
            return Ok(None);
        };
        let corrupt = || StoreError::Corrupt(format!("échelle du dessin {source_id} illisible"));
        Ok(Some(match kind.as_str() {
            "units" => DrawingScale::Units {
                unit: decode::<LinearUnit>("unité", &unit.ok_or_else(corrupt)?)?,
                origin: ScaleOrigin::UserConfirmed,
            },
            "calibrated" => {
                let [Some(ax), Some(ay), Some(bx), Some(by)] = pts else {
                    return Err(corrupt());
                };
                let dist = dist.ok_or_else(corrupt)?;
                let known = known.ok_or_else(corrupt)?;
                if !(dist.is_finite() && dist > 0.0 && known > 0) {
                    return Err(corrupt());
                }
                DrawingScale::Calibrated(Calibration {
                    drawing_distance: dist,
                    known: Length::from_um(known),
                    entered: entered.ok_or_else(corrupt)?,
                    points: [(ax, ay), (bx, by)],
                })
            }
            _ => return Err(corrupt()),
        }))
    }

    /// Set (or clear, with `None`) a drawing's scale, in one transaction
    /// with its history row.
    pub fn set_drawing_scale(
        &mut self,
        source_id: &str,
        scale: Option<&DrawingScale>,
    ) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        let known: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM source_files WHERE id = ?1)",
            [source_id],
            |r| r.get(0),
        )?;
        if !known {
            return Err(StoreError::UnknownSource(source_id.to_string()));
        }
        match scale {
            Some(scale) => {
                let (kind, unit, dist, known, entered, p) = scale_cols(scale)?;
                tx.execute(
                    "INSERT OR REPLACE INTO drawing_scales
                        (source_id, kind, unit, drawing_distance, known_um, entered, ax, ay, bx, by)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        source_id, kind, unit, dist, known, entered, p[0], p[1], p[2], p[3]
                    ],
                )?;
                tx.execute(
                    "INSERT INTO drawing_scale_history
                        (source_id, kind, unit, drawing_distance, known_um, entered, ax, ay, bx, by)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        source_id, kind, unit, dist, known, entered, p[0], p[1], p[2], p[3]
                    ],
                )?;
            }
            None => {
                tx.execute(
                    "DELETE FROM drawing_scales WHERE source_id = ?1",
                    [source_id],
                )?;
                tx.execute(
                    "INSERT INTO drawing_scale_history (source_id, kind) VALUES (?1, 'cleared')",
                    [source_id],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Number of drawing scale history rows (audit).
    pub fn drawing_scale_history_len(&self) -> Result<i64, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM drawing_scale_history", [], |r| {
                r.get(0)
            })?)
    }
}
