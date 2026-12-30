use serde::{Deserialize, Serialize};

/// Usage forecast state reported by Agent Runway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ForecastState {
    Exhausted,
    RunsOut,
    Lasts,
    Unknown,
}

impl ForecastState {
    #[must_use]
    pub const fn is_alert(self) -> bool {
        matches!(self, Self::Exhausted | Self::RunsOut)
    }
}

/// Unix timestamp (seconds) and percentage used.
pub type Reading = (i64, f64);

/// Agent Runway `/dashboard.json` payload.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Dashboard {
    pub generated_at: String,
    pub providers: Vec<Provider>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub plan: Option<String>,
    pub checked_at: Option<String>,
    pub state: ForecastState,
    pub headline: String,
    pub detail: String,
    /// How long before its reset the first limit to run out does so, such as `23h before reset`.
    pub before_reset: Option<String>,
    pub notice: Option<String>,
    pub sign_in_url: Option<String>,
    pub limits: Vec<Limit>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Limit {
    pub id: String,
    pub name: String,
    pub state: ForecastState,
    pub outlook: String,
    pub used: String,
    pub pace: Option<Pace>,
    pub burn_rate: Option<String>,
    pub sustainable_rate: Option<String>,
    pub unused_at_reset: Option<String>,
    pub runs_out_at: Option<String>,
    pub resets_at: Option<String>,
    pub chart: Option<LimitChart>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Pace {
    pub label: String,
    pub used_percent: f64,
    pub even_percent: f64,
    pub refill: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LimitChart {
    pub starts_at: i64,
    pub resets_at: i64,
    pub points: Vec<Reading>,
    pub projection: Option<Reading>,
}

impl Provider {
    /// Picks the primary weekly limit (preferring one with chart data) or the first limit.
    #[must_use]
    pub fn primary_limit(&self) -> Option<&Limit> {
        self.limits
            .iter()
            .find(|limit| limit.id.contains("weekly") && limit.chart.is_some())
            .or_else(|| self.limits.first())
    }

    /// Returns active secondary limits (excluding unused 0% limits with no pace reading).
    #[must_use]
    pub fn active_secondary_limits(&self) -> Vec<&Limit> {
        let primary_id = self.primary_limit().map(|limit| limit.id.as_str());
        self.limits
            .iter()
            .filter(|limit| Some(limit.id.as_str()) != primary_id)
            .filter(|limit| {
                limit.pace.is_some()
                    || (!limit.used.is_empty() && limit.used != "0%" && limit.used != "0.0%")
                    || limit.state.is_alert()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_limit(id: &str, used: &str, has_chart: bool, has_pace: bool) -> Limit {
        Limit {
            id: id.to_owned(),
            name: id.to_owned(),
            state: ForecastState::Lasts,
            outlook: "Lasts until reset".to_owned(),
            used: used.to_owned(),
            pace: has_pace.then(|| Pace {
                label: "under pace".to_owned(),
                used_percent: 5.0,
                even_percent: 20.0,
                refill: None,
            }),
            burn_rate: None,
            sustainable_rate: None,
            unused_at_reset: None,
            runs_out_at: None,
            resets_at: None,
            chart: has_chart.then(|| LimitChart {
                starts_at: 100,
                resets_at: 200,
                points: vec![(150, 5.0)],
                projection: None,
            }),
        }
    }

    #[test]
    fn selects_primary_weekly_and_filters_unused_secondary_limits() {
        let provider = Provider {
            id: "agy".to_owned(),
            name: "Antigravity".to_owned(),
            plan: None,
            checked_at: None,
            state: ForecastState::Lasts,
            headline: "Lasts until reset".to_owned(),
            detail: String::new(),
            before_reset: None,
            notice: None,
            sign_in_url: None,
            limits: vec![
                sample_limit("gemini-weekly", "3.4%", true, true),
                sample_limit("gemini-5h", "13%", true, true),
                sample_limit("3p-weekly", "0%", false, false),
                sample_limit("3p-5h", "0%", false, false),
            ],
        };

        assert_eq!(
            provider.primary_limit().map(|l| l.id.as_str()),
            Some("gemini-weekly")
        );
        let secondary: Vec<&str> = provider
            .active_secondary_limits()
            .into_iter()
            .map(|l| l.id.as_str())
            .collect();
        assert_eq!(secondary, vec!["gemini-5h"]);
    }

    #[test]
    fn alert_states_match_exhausted_and_runs_out() {
        assert!(ForecastState::Exhausted.is_alert());
        assert!(ForecastState::RunsOut.is_alert());
        assert!(!ForecastState::Lasts.is_alert());
        assert!(!ForecastState::Unknown.is_alert());
    }
}
