use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFCrashFinding {
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub suggestion: String,
    pub confidence: String,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFCrashSuspect {
    pub name: String,
    pub mod_id: String,
    pub version: String,
    pub file_name: String,
    pub file_path: String,
    pub confidence: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFCrashSource {
    pub kind: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFCrashAnalysis {
    pub exit_code: Option<i32>,
    pub summary: String,
    pub findings: Vec<NeoRFCrashFinding>,
    pub suspects: Vec<NeoRFCrashSuspect>,
    pub sources: Vec<NeoRFCrashSource>,
    pub installed_mod_count: u32,
}

pub fn neorf_analyze_game_crash(
    log_path: String,
    exit_code: Option<i32>,
    pid: Option<u32>,
) -> Result<NeoRFCrashAnalysis, String> {
    crate::neorf::crash_analysis::neorf_analyze(&log_path, exit_code, pid)
}
