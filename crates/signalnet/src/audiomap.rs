//! NDI sound channel map (ADR-0019 slice 7): which source channel feeds which
//! named output, with a gain and a mute per output.
//!
//! Pure. It reshapes *levels* that a receiver already reported; it touches no
//! sample and opens no device. Output levels are what the chosen gain would
//! give, so a meter beside an output can show the truth of the setting.
//! Gain is limited to [`GAIN_MIN_DB`]..=[`GAIN_MAX_DB`]; nothing is clamped
//! silently: `check` reports what is out of range.

/// Level shown for silence, as in the meters.
pub const SILENCE_DBFS: f32 = -90.0;
pub const GAIN_MIN_DB: f32 = -60.0;
pub const GAIN_MAX_DB: f32 = 12.0;

/// One named output fed by one source channel (1-based).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OutputChannel {
    pub name: String,
    /// Source channel, 1-based. `None` = nothing feeds this output.
    pub source: Option<u32>,
    #[serde(default)]
    pub gain_db: f32,
    #[serde(default)]
    pub mute: bool,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AudioMap {
    pub outputs: Vec<OutputChannel>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Finding {
    /// The output names a source channel the source does not have.
    SourceChannelMissing {
        output: String,
        channel: u32,
    },
    /// Channel 0 is not a channel (channels count from 1).
    SourceChannelZero {
        output: String,
    },
    GainOutOfRange {
        output: String,
        gain_db: f32,
    },
    DuplicateOutputName {
        name: String,
    },
    EmptyOutputName,
}

impl AudioMap {
    /// Straight-through map for `channels` source channels: `1` to `1`, and so on.
    pub fn straight(channels: u32) -> Self {
        Self {
            outputs: (1..=channels)
                .map(|c| OutputChannel {
                    name: format!("{c}"),
                    source: Some(c),
                    gain_db: 0.0,
                    mute: false,
                })
                .collect(),
        }
    }

    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Everything wrong with the map, given how many channels the source has
    /// (`0` = not known yet: channel-count checks are then skipped).
    pub fn check(&self, source_channels: u32) -> Vec<Finding> {
        let mut out = Vec::new();
        for (i, o) in self.outputs.iter().enumerate() {
            if o.name.trim().is_empty() {
                out.push(Finding::EmptyOutputName);
            } else if self.outputs[..i].iter().any(|p| p.name == o.name)
                && !out.contains(&Finding::DuplicateOutputName {
                    name: o.name.clone(),
                })
            {
                out.push(Finding::DuplicateOutputName {
                    name: o.name.clone(),
                });
            }
            match o.source {
                Some(0) => out.push(Finding::SourceChannelZero {
                    output: o.name.clone(),
                }),
                Some(c) if source_channels > 0 && c > source_channels => {
                    out.push(Finding::SourceChannelMissing {
                        output: o.name.clone(),
                        channel: c,
                    })
                }
                _ => {}
            }
            if !(GAIN_MIN_DB..=GAIN_MAX_DB).contains(&o.gain_db) || o.gain_db.is_nan() {
                out.push(Finding::GainOutOfRange {
                    output: o.name.clone(),
                    gain_db: o.gain_db,
                });
            }
        }
        out
    }

    /// Level of each output in dBFS, given the source peaks (`source_dbfs[0]`
    /// is channel 1). A muted, unfed or missing channel reads silence. Gain
    /// adds in dB; the result never falls below silence.
    pub fn output_levels(&self, source_dbfs: &[f32]) -> Vec<f32> {
        self.outputs
            .iter()
            .map(|o| {
                if o.mute {
                    return SILENCE_DBFS;
                }
                let Some(c) = o.source.filter(|c| *c >= 1) else {
                    return SILENCE_DBFS;
                };
                match source_dbfs.get(c as usize - 1) {
                    Some(l) if *l > SILENCE_DBFS => (l + o.gain_db).max(SILENCE_DBFS),
                    _ => SILENCE_DBFS,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(name: &str, source: Option<u32>, gain_db: f32, mute: bool) -> OutputChannel {
        OutputChannel {
            name: name.into(),
            source,
            gain_db,
            mute,
        }
    }

    #[test]
    fn straight_map_passes_levels_through() {
        let m = AudioMap::straight(2);
        assert!(m.check(2).is_empty());
        assert_eq!(m.output_levels(&[-12.0, -20.0]), vec![-12.0, -20.0]);
    }

    #[test]
    fn swap_gain_mute_and_unfed() {
        let m = AudioMap {
            outputs: vec![
                out("L", Some(2), 6.0, false),
                out("R", Some(1), 0.0, true),
                out("Spare", None, 0.0, false),
                out("Far", Some(9), 0.0, false),
            ],
        };
        assert_eq!(
            m.output_levels(&[-10.0, -30.0]),
            vec![-24.0, SILENCE_DBFS, SILENCE_DBFS, SILENCE_DBFS]
        );
    }

    #[test]
    fn silence_stays_silence_under_gain() {
        let m = AudioMap {
            outputs: vec![out("L", Some(1), 12.0, false)],
        };
        assert_eq!(m.output_levels(&[SILENCE_DBFS]), vec![SILENCE_DBFS]);
        let m = AudioMap {
            outputs: vec![out("L", Some(1), -60.0, false)],
        };
        assert_eq!(m.output_levels(&[-50.0]), vec![SILENCE_DBFS]);
    }

    #[test]
    fn check_reports_each_problem_and_never_clamps() {
        let m = AudioMap {
            outputs: vec![
                out("A", Some(3), 0.0, false),
                out("A", Some(0), 20.0, false),
                out(" ", Some(1), f32::NAN, false),
            ],
        };
        let f = m.check(2);
        assert!(f.contains(&Finding::SourceChannelMissing {
            output: "A".into(),
            channel: 3
        }));
        assert!(f.contains(&Finding::SourceChannelZero { output: "A".into() }));
        assert!(f.contains(&Finding::DuplicateOutputName { name: "A".into() }));
        assert!(f.contains(&Finding::EmptyOutputName));
        assert_eq!(
            f.iter()
                .filter(|x| matches!(x, Finding::GainOutOfRange { .. }))
                .count(),
            2
        );
        // Unknown channel count skips the range check only.
        assert!(
            !m.check(0)
                .iter()
                .any(|x| matches!(x, Finding::SourceChannelMissing { .. }))
        );
    }

    #[test]
    fn json_round_trip_with_defaults() {
        let m = AudioMap::parse(r#"{"outputs":[{"name":"L","source":1}]}"#).unwrap();
        assert_eq!(m.outputs[0].gain_db, 0.0);
        assert!(!m.outputs[0].mute);
        assert_eq!(AudioMap::parse(&m.to_json()).unwrap(), m);
        assert!(AudioMap::parse("nope").is_err());
    }
}
