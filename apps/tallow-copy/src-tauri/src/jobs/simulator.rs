use std::collections::HashMap;
#[cfg(not(test))]
use std::sync::atomic::AtomicBool;
#[cfg(not(test))]
use std::sync::atomic::AtomicU64;
#[cfg(not(test))]
use std::sync::atomic::Ordering;
#[cfg(not(test))]
use std::sync::Arc;
use std::sync::{Mutex, OnceLock};
#[cfg(not(test))]
use std::thread;
#[cfg(not(test))]
use std::time::{Duration, Instant};

#[cfg(not(test))]
use tauri::{AppHandle, Emitter, Manager};

#[cfg(not(test))]
use crate::jobs::store::JobStore;
#[cfg(not(test))]
use crate::jobs::types::CommandError;
#[cfg(not(test))]
use crate::jobs::types::JobFileEvent;
use crate::jobs::types::{
    ActiveFile, ErrorCategory, JobError, JobPhase, JobProgress, JobRecord, JobRuntimeErrorEvent,
    JobSummary, OperationKind, RecommendedAction, EVENT_JOB_CANCELLED, EVENT_JOB_COMPLETED,
    EVENT_JOB_ERROR, EVENT_JOB_FILE_FINISHED, EVENT_JOB_FILE_STARTED, EVENT_JOB_PAUSED,
    EVENT_JOB_PROGRESS, EVENT_JOB_STARTED,
};

const TOTAL_TICKS: u64 = 28;
const DEFAULT_BYTES_TOTAL: u64 = 5_368_709_120;
const DEFAULT_FILES_TOTAL: u64 = 42;

#[derive(Clone)]
#[cfg(not(test))]
struct SimulatorControl {
    stop: Arc<AtomicBool>,
    last_tick: Arc<AtomicU64>,
}

#[cfg(not(test))]
fn simulator_registry() -> &'static Mutex<HashMap<String, SimulatorControl>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, SimulatorControl>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn last_tick_registry() -> &'static Mutex<HashMap<String, u64>> {
    static LAST_TICKS: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();
    LAST_TICKS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(not(test))]
pub fn start_job_simulator(app: AppHandle, record: JobRecord) -> Result<(), CommandError> {
    stop_job_simulator(&record.job_id)?;

    let start_tick = last_tick_registry()
        .lock()
        .map_err(|_| CommandError::store_unavailable())?
        .get(&record.job_id)
        .copied()
        .unwrap_or(0)
        .saturating_add(1);

    let control = SimulatorControl {
        stop: Arc::new(AtomicBool::new(false)),
        last_tick: Arc::new(AtomicU64::new(start_tick.saturating_sub(1))),
    };

    simulator_registry()
        .lock()
        .map_err(|_| CommandError::store_unavailable())?
        .insert(record.job_id.clone(), control.clone());

    thread::spawn(move || run_simulator(app, record, control, start_tick));

    Ok(())
}

#[cfg(not(test))]
pub fn pause_job_simulator(app: &AppHandle, record: &JobRecord) -> Result<(), CommandError> {
    stop_job_simulator(&record.job_id)?;
    let progress = paused_progress(record);
    let _ = app.emit(EVENT_JOB_PAUSED, progress);
    Ok(())
}

#[cfg(not(test))]
pub fn cancel_job_simulator(app: &AppHandle, record: &JobRecord) -> Result<(), CommandError> {
    stop_job_simulator(&record.job_id)?;
    let tick = take_saved_tick(&record.job_id).unwrap_or(1);
    let progress = cancelled_progress_for_tick(record, tick);
    let _ = app.emit(EVENT_JOB_CANCELLED, progress);
    Ok(())
}

#[cfg(not(test))]
fn stop_job_simulator(job_id: &str) -> Result<(), CommandError> {
    if let Some(control) = simulator_registry()
        .lock()
        .map_err(|_| CommandError::store_unavailable())?
        .remove(job_id)
    {
        control.stop.store(true, Ordering::SeqCst);
        let tick = control.last_tick.load(Ordering::SeqCst);
        last_tick_registry()
            .lock()
            .map_err(|_| CommandError::store_unavailable())?
            .insert(job_id.to_string(), tick);
    }

    Ok(())
}

#[cfg(not(test))]
fn run_simulator(app: AppHandle, record: JobRecord, control: SimulatorControl, start_tick: u64) {
    let started_at = Instant::now();
    let mut error_count = error_count_for_tick(start_tick.saturating_sub(1));
    let mut previous_file: Option<ActiveFile> = None;

    if simulator_stopped(&control) {
        return;
    }
    let _ = app.emit(EVENT_JOB_STARTED, &record);

    for tick in start_tick..=TOTAL_TICKS {
        if simulator_stopped(&control) {
            return;
        }

        let progress = simulated_progress_for_tick(&record, tick, error_count);
        if previous_file.as_ref().map(|file| &file.path)
            != progress.active_files.first().map(|file| &file.path)
        {
            if let Some(file) = previous_file.take() {
                if simulator_stopped(&control) {
                    return;
                }
                let _ = app.emit(
                    EVENT_JOB_FILE_FINISHED,
                    JobFileEvent {
                        job_id: record.job_id.clone(),
                        plan_id: record.plan_id.clone(),
                        file,
                    },
                );
            }

            if let Some(file) = progress.active_files.first().cloned() {
                if simulator_stopped(&control) {
                    return;
                }
                let _ = app.emit(
                    EVENT_JOB_FILE_STARTED,
                    JobFileEvent {
                        job_id: record.job_id.clone(),
                        plan_id: record.plan_id.clone(),
                        file: file.clone(),
                    },
                );
                previous_file = Some(file);
            }
        } else if let Some(file) = progress.active_files.first().cloned() {
            previous_file = Some(file);
        }

        if let Some(error) = recoverable_error_for_tick(&record, tick) {
            error_count = error_count_for_tick(tick);
            if simulator_stopped(&control) {
                return;
            }
            let _ = app.emit(EVENT_JOB_ERROR, error);
        }

        control.last_tick.store(tick, Ordering::SeqCst);
        if let Ok(mut ticks) = last_tick_registry().lock() {
            ticks.insert(record.job_id.clone(), tick);
        }

        if simulator_stopped(&control) {
            return;
        }
        let progress = simulated_progress_for_tick(&record, tick, error_count);
        let _ = app.emit(EVENT_JOB_PROGRESS, progress.clone());

        if tick == TOTAL_TICKS {
            if let Some(file) = previous_file.take() {
                if simulator_stopped(&control) {
                    return;
                }
                let _ = app.emit(
                    EVENT_JOB_FILE_FINISHED,
                    JobFileEvent {
                        job_id: record.job_id.clone(),
                        plan_id: record.plan_id.clone(),
                        file,
                    },
                );
            }
            let complete = completed_progress(&record, error_count);
            let summary = completed_summary(&record, &complete, started_at.elapsed().as_secs_f64());
            if simulator_stopped(&control)
                || app
                    .state::<JobStore>()
                    .complete_job(&record.job_id)
                    .is_err()
            {
                return;
            }
            if simulator_stopped(&control) {
                return;
            }
            let _ = app.emit(EVENT_JOB_PROGRESS, complete);
            if simulator_stopped(&control) {
                return;
            }
            let _ = app.emit(EVENT_JOB_COMPLETED, summary);
            if let Ok(mut registry) = simulator_registry().lock() {
                registry.remove(&record.job_id);
            }
            if let Ok(mut ticks) = last_tick_registry().lock() {
                ticks.remove(&record.job_id);
            }
            return;
        }

        thread::sleep(throttle_for_tick(tick));
    }
}

#[cfg(not(test))]
fn simulator_stopped(control: &SimulatorControl) -> bool {
    control.stop.load(Ordering::SeqCst)
}

fn take_saved_tick(job_id: &str) -> Option<u64> {
    last_tick_registry().lock().ok()?.remove(job_id)
}

#[cfg(not(test))]
fn saved_tick(job_id: &str) -> u64 {
    last_tick_registry()
        .lock()
        .ok()
        .and_then(|ticks| ticks.get(job_id).copied())
        .unwrap_or(1)
}

fn error_count_for_tick(tick: u64) -> u64 {
    if tick >= 6 {
        1
    } else {
        0
    }
}

#[cfg(not(test))]
fn throttle_for_tick(tick: u64) -> Duration {
    Duration::from_millis(150 + (tick % 5) * 25)
}

fn simulated_totals(record: &JobRecord) -> (u64, u64) {
    let bytes = if record.plan.totals.bytes > 0 {
        record.plan.totals.bytes
    } else {
        DEFAULT_BYTES_TOTAL
    };
    let files = if record.plan.totals.files > 0 {
        record.plan.totals.files
    } else {
        DEFAULT_FILES_TOTAL
    };
    (bytes, files)
}

fn simulated_file_path(record: &JobRecord, file_index: u64) -> String {
    const FILES: [&str; 8] = [
        "CameraA\\2026-05-12\\clip-001.raw",
        "CameraA\\2026-05-12\\clip-002.raw",
        "CameraB\\2026-05-12\\audio-stems.wav",
        "Exports\\proxy-cache\\scene-14.mov",
        "Projects\\timeline-v7.tallow",
        "Stills\\contact-sheet.avif",
        "Archive\\manifest.json",
        "Archive\\checksums.sha256",
    ];
    let name = FILES[(file_index as usize) % FILES.len()];
    format!("{}\\{}", record.plan.request.target, name)
}

fn simulated_progress_for_tick(record: &JobRecord, tick: u64, error_count: u64) -> JobProgress {
    let (bytes_total, files_total) = simulated_totals(record);
    let clamped_tick = tick.clamp(1, TOTAL_TICKS);
    let bytes_copied = (bytes_total * clamped_tick / TOTAL_TICKS).min(bytes_total);
    let files_copied = (files_total * clamped_tick / TOTAL_TICKS).min(files_total);
    let remaining = bytes_total.saturating_sub(bytes_copied);
    let rate_bytes_per_second = 220_000_000.0 + (clamped_tick % 7) as f64 * 18_000_000.0;
    let eta_seconds = if remaining == 0 {
        Some(0.0)
    } else {
        Some(remaining as f64 / rate_bytes_per_second)
    };
    let active_file_total = (bytes_total / files_total.max(1)).max(1);
    let active_file_copied = if bytes_copied == bytes_total {
        active_file_total
    } else {
        bytes_copied % active_file_total
    };

    JobProgress {
        job_id: record.job_id.clone(),
        plan_id: record.plan_id.clone(),
        phase: JobPhase::Copying,
        backend: record.plan.request.backend_mode.clone(),
        bytes_copied,
        bytes_total,
        files_copied,
        files_total,
        files_skipped: 0,
        error_count,
        rate_bytes_per_second,
        eta_seconds,
        active_files: vec![ActiveFile {
            path: simulated_file_path(record, files_copied),
            bytes_copied: active_file_copied,
            bytes_total: active_file_total,
            operation: OperationKind::Copy,
        }],
    }
}

#[cfg(not(test))]
fn paused_progress(record: &JobRecord) -> JobProgress {
    paused_progress_for_tick(record, saved_tick(&record.job_id))
}

fn paused_progress_for_tick(record: &JobRecord, tick: u64) -> JobProgress {
    let mut progress = simulated_progress_for_tick(record, tick, error_count_for_tick(tick));
    progress.phase = JobPhase::Paused;
    progress.rate_bytes_per_second = 0.0;
    progress.eta_seconds = None;
    progress
}

fn cancelled_progress_for_tick(record: &JobRecord, tick: u64) -> JobProgress {
    let mut progress = simulated_progress_for_tick(record, tick, error_count_for_tick(tick));
    progress.phase = JobPhase::Cancelled;
    progress.rate_bytes_per_second = 0.0;
    progress.eta_seconds = None;
    progress
}

fn completed_progress(record: &JobRecord, error_count: u64) -> JobProgress {
    let (bytes_total, files_total) = simulated_totals(record);
    JobProgress {
        job_id: record.job_id.clone(),
        plan_id: record.plan_id.clone(),
        phase: JobPhase::Completed,
        backend: record.plan.request.backend_mode.clone(),
        bytes_copied: bytes_total,
        bytes_total,
        files_copied: files_total,
        files_total,
        files_skipped: 0,
        error_count,
        rate_bytes_per_second: 248_000_000.0,
        eta_seconds: Some(0.0),
        active_files: Vec::new(),
    }
}

fn recoverable_error_for_tick(record: &JobRecord, tick: u64) -> Option<JobRuntimeErrorEvent> {
    if tick != 6 {
        return None;
    }

    Some(JobRuntimeErrorEvent {
        job_id: record.job_id.clone(),
        plan_id: record.plan_id.clone(),
        error: JobError {
            path: Some(format!(
                "{}\\CameraB\\2026-05-12\\audio-stems.wav",
                record.plan.request.target
            )),
            category: ErrorCategory::LockedFile,
            message: "Recoverable lock detected; retry succeeded on next pass.".to_string(),
            retryable: true,
            recommended_action: RecommendedAction::Retry,
        },
    })
}

fn completed_summary(
    record: &JobRecord,
    progress: &JobProgress,
    elapsed_seconds: f64,
) -> JobSummary {
    let elapsed = elapsed_seconds.max(0.001);
    JobSummary {
        job_id: record.job_id.clone(),
        plan_id: record.plan_id.clone(),
        source: record.plan.request.source.clone(),
        target: record.plan.request.target.clone(),
        mode: record.plan.request.mode.clone(),
        phase: JobPhase::Completed,
        verify_mode: record.plan.request.verify_mode.clone(),
        bytes_copied: progress.bytes_total,
        bytes_total: progress.bytes_total,
        files_copied: progress.files_total,
        files_skipped: progress.files_skipped,
        error_count: progress.error_count,
        elapsed_seconds: elapsed,
        average_rate_bytes_per_second: progress.bytes_total as f64 / elapsed,
        manifest_path: Some(format!(
            "{}\\Archive\\manifest.json",
            record.plan.request.target
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::types::{
        BackendMode, DeletePolicy, JobFilters, JobPhase, JobPlan, JobRecord, JobRequest, JobState,
        MetadataMode, PlanTotals, RiskSummary, TransferMode, VerifyMode,
    };

    fn sample_record() -> JobRecord {
        let request = JobRequest {
            source: "C:\\Source".to_string(),
            target: "D:\\Target".to_string(),
            mode: TransferMode::Copy,
            filters: JobFilters::default(),
            verify_mode: VerifyMode::Size,
            metadata_mode: MetadataMode::Timestamps,
            backend_mode: BackendMode::Iocp,
            thread_count: 4,
            buffer_size_bytes: 1_048_576,
            delete_policy: DeletePolicy::Never,
        };

        let plan = JobPlan {
            plan_id: "plan-1".to_string(),
            request,
            operations: Vec::new(),
            totals: PlanTotals::default(),
            risk_summary: RiskSummary::default(),
        };

        JobRecord {
            job_id: "plan-1".to_string(),
            plan_id: "plan-1".to_string(),
            state: JobState::Running,
            plan,
        }
    }

    #[test]
    fn event_names_match_task_contract() {
        assert_eq!(EVENT_JOB_STARTED, "job:started");
        assert_eq!(EVENT_JOB_PROGRESS, "job:progress");
        assert_eq!(EVENT_JOB_FILE_STARTED, "job:file-started");
        assert_eq!(EVENT_JOB_FILE_FINISHED, "job:file-finished");
        assert_eq!(EVENT_JOB_ERROR, "job:error");
        assert_eq!(EVENT_JOB_PAUSED, "job:paused");
        assert_eq!(EVENT_JOB_COMPLETED, "job:completed");
        assert_eq!(EVENT_JOB_CANCELLED, "job:cancelled");
    }

    #[test]
    fn progress_snapshot_simulates_copy_metrics() {
        let record = sample_record();

        let progress = simulated_progress_for_tick(&record, 3, 0);

        assert_eq!(progress.job_id, "plan-1");
        assert_eq!(progress.plan_id, "plan-1");
        assert_eq!(progress.phase, JobPhase::Copying);
        assert_eq!(progress.backend, BackendMode::Iocp);
        assert!(progress.bytes_total > 0);
        assert!(progress.bytes_copied > 0);
        assert!(progress.bytes_copied <= progress.bytes_total);
        assert!(progress.files_total > 0);
        assert!(progress.files_copied <= progress.files_total);
        assert!(progress.rate_bytes_per_second > 0.0);
        assert!(progress.eta_seconds.is_some());
        assert_eq!(progress.active_files.len(), 1);
        assert!(progress.active_files[0].path.contains("D:\\Target"));
    }

    #[test]
    fn recoverable_error_is_emitted_on_predictable_tick() {
        let record = sample_record();

        let event = recoverable_error_for_tick(&record, 6).expect("tick should emit an error");

        assert_eq!(event.job_id, "plan-1");
        assert_eq!(event.plan_id, "plan-1");
        assert!(event.error.retryable);
        assert!(event
            .error
            .path
            .expect("path should exist")
            .contains("D:\\Target"));
    }

    #[test]
    fn cancelled_progress_uses_saved_tick_after_registry_cleanup() {
        let record = sample_record();
        let saved_tick = 8;
        last_tick_registry()
            .lock()
            .expect("tick registry should lock")
            .insert(record.job_id.clone(), saved_tick);

        let tick = take_saved_tick(&record.job_id).expect("saved tick should be captured");
        let progress = cancelled_progress_for_tick(&record, tick);
        let expected =
            simulated_progress_for_tick(&record, saved_tick, error_count_for_tick(saved_tick));

        assert_eq!(progress.phase, JobPhase::Cancelled);
        assert_eq!(progress.bytes_copied, expected.bytes_copied);
        assert_eq!(progress.files_copied, expected.files_copied);
        assert_eq!(progress.error_count, 1);
        assert!(!last_tick_registry()
            .lock()
            .expect("tick registry should lock")
            .contains_key(&record.job_id));
    }

    #[test]
    fn tick_six_snapshots_include_recoverable_error_count() {
        let record = sample_record();

        let progress = simulated_progress_for_tick(&record, 6, error_count_for_tick(6));
        let paused = paused_progress_for_tick(&record, 6);
        let cancelled = cancelled_progress_for_tick(&record, 6);

        assert_eq!(progress.error_count, 1);
        assert_eq!(paused.error_count, 1);
        assert_eq!(cancelled.error_count, 1);
    }

    #[test]
    fn completed_summary_matches_final_progress() {
        let record = sample_record();
        let progress = completed_progress(&record, 1);

        let summary = completed_summary(&record, &progress, 2.0);

        assert_eq!(summary.job_id, "plan-1");
        assert_eq!(summary.plan_id, "plan-1");
        assert_eq!(summary.phase, JobPhase::Completed);
        assert_eq!(summary.bytes_copied, progress.bytes_total);
        assert_eq!(summary.files_copied, progress.files_total);
        assert!(summary.average_rate_bytes_per_second > 0.0);
    }
}
