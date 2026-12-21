//! Past calibrations, kept in `calibration_history.json` next to the preferences.

use std::path::PathBuf;

use oxeye_core::calibration::{CalibrationMethod, SigmaTarget};
use oxeye_platform::savestate::SaveStateFile;
use serde::{Deserialize, Serialize};

pub const HISTORY_FILE_NAME: &str = "calibration_history.json";
const MAX_RECORDS: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationRecord {
    /// Seconds since the Unix epoch.
    pub timestamp: u64,
    /// [`CalibrationMethod::id`].
    pub method: String,
    pub manual: bool,
    /// [`SigmaTarget::key`].
    pub target: String,
    pub sigma: f64,
    pub throws: usize,
    pub ci_lower: f64,
    pub ci_upper: f64,
    /// The crosshair correction written with the σ, if the bias was corrected.
    #[serde(default)]
    pub crosshair_correction: Option<f64>,
    /// The σ this calibration replaced; `None` in files written before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_sigma: Option<f64>,
    /// The crosshair correction this calibration replaced, when it changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_crosshair_correction: Option<f64>,
}

impl CalibrationRecord {
    pub fn method(&self) -> Option<CalibrationMethod> {
        CalibrationMethod::from_id(&self.method)
    }

    pub fn target(&self) -> Option<SigmaTarget> {
        SigmaTarget::from_key(&self.target)
    }

    /// The UTC date as `YYYY-MM-DD`.
    pub fn date(&self) -> String {
        let (y, m, d) = civil_from_days((self.timestamp / 86_400) as i64);
        format!("{y:04}-{m:02}-{d:02}")
    }
}

/// Howard Hinnant's `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[derive(Debug, Default)]
pub struct CalibrationHistory {
    records: Vec<CalibrationRecord>,
    file: Option<SaveStateFile>,
}

impl CalibrationHistory {
    /// Without a path the history lives in memory only.
    pub fn load(path: Option<PathBuf>) -> Self {
        let file = path.map(SaveStateFile::at);
        let records = match file.as_ref().map(SaveStateFile::load::<Vec<CalibrationRecord>>) {
            Some(Ok(Some(records))) => records,
            Some(Err(e)) => {
                log::warn!("Could not read the calibration history: {e}");
                Vec::new()
            }
            _ => Vec::new(),
        };
        Self { records, file }
    }

    pub fn records(&self) -> &[CalibrationRecord] {
        &self.records
    }

    pub fn last_for(&self, target: SigmaTarget) -> Option<&CalibrationRecord> {
        self.records.iter().rev().find(|r| r.target() == Some(target))
    }

    pub fn push(&mut self, record: CalibrationRecord) {
        self.records.push(record);
        if self.records.len() > MAX_RECORDS {
            self.records.remove(0);
        }
        if let Some(file) = &self.file {
            if let Err(e) = file.save(&self.records) {
                log::warn!("Could not save the calibration history: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(target: SigmaTarget, sigma: f64) -> CalibrationRecord {
        CalibrationRecord {
            timestamp: 1_797_811_200,
            method: "zoomed".into(),
            manual: false,
            target: target.key().into(),
            sigma,
            throws: 25,
            ci_lower: sigma * 0.9,
            ci_upper: sigma * 1.1,
            crosshair_correction: None,
            previous_sigma: None,
            previous_crosshair_correction: None,
        }
    }

    #[test]
    fn records_survive_a_restart_and_the_latest_per_target_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(HISTORY_FILE_NAME);
        let mut history = CalibrationHistory::load(Some(path.clone()));
        history.push(record(SigmaTarget::Sigma, 0.01));
        history.push(record(SigmaTarget::SigmaBoat, 0.0008));
        history.push(record(SigmaTarget::Sigma, 0.012));
        let reloaded = CalibrationHistory::load(Some(path));
        assert_eq!(reloaded.records().len(), 3);
        assert_eq!(reloaded.last_for(SigmaTarget::Sigma).unwrap().sigma, 0.012);
        assert!(reloaded.last_for(SigmaTarget::SigmaManual).is_none());
        assert_eq!(reloaded.records()[0].method(), Some(CalibrationMethod::Zoomed));
    }

    #[test]
    fn dates_are_formatted_in_utc() {
        assert_eq!(record(SigmaTarget::Sigma, 0.1).date(), "2026-12-21");
        assert_eq!(CalibrationRecord { timestamp: 0, ..record(SigmaTarget::Sigma, 0.1) }.date(), "1970-01-01");
        assert_eq!(
            CalibrationRecord { timestamp: 951_782_400, ..record(SigmaTarget::Sigma, 0.1) }.date(),
            "2000-02-29"
        );
    }
}
