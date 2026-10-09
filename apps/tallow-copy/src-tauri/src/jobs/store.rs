use std::collections::HashMap;
use std::sync::Mutex;

use crate::jobs::types::{
    AppSettings, AppSettingsPatch, BackendMode, CommandError, DeletePolicy, EngineCapabilities,
    JobPlan, JobRecord, JobRequest, JobState, MetadataMode, PlanTotals, RiskSummary, TransferMode,
    ValidationIssue, VerifyMode,
};

pub struct JobStore {
    jobs: Mutex<HashMap<String, JobRecord>>,
    next_id: Mutex<u64>,
    settings: Mutex<AppSettings>,
}

impl Default for JobStore {
    fn default() -> Self {
        Self {
            jobs: Mutex::new(HashMap::new()),
            next_id: Mutex::new(1),
            settings: Mutex::new(default_settings()),
        }
    }
}

impl JobStore {
    pub fn plan_job(&self, request: JobRequest) -> Result<JobPlan, CommandError> {
        let destructive =
            request.mode == TransferMode::Mirror && request.delete_policy != DeletePolicy::Never;
        let requires_review = destructive
            && (request.delete_policy == DeletePolicy::Review
                || !self.get_settings()?.allow_mirror_deletes_without_review);

        self.plan_job_with_details(
            request,
            Vec::new(),
            PlanTotals::default(),
            RiskSummary {
                destructive,
                requires_review,
                delete_count: 0,
                conflict_count: 0,
                locked_file_count: 0,
                estimated_error_count: 0,
                warnings: Vec::new(),
            },
        )
    }

    pub fn plan_job_with_details(
        &self,
        request: JobRequest,
        operations: Vec<crate::jobs::types::PlannedOperation>,
        totals: PlanTotals,
        mut risk_summary: RiskSummary,
    ) -> Result<JobPlan, CommandError> {
        self.validate_job_request(&request)?;

        let plan_id = self.next_plan_id()?;
        let effective_threads = crate::jobs::engine::effective_thread_count(&request);
        let hint = crate::jobs::engine::bundling_hint(&request);
        // Surface the recommendation through the warnings the UI already renders, so it reaches the
        // operator instead of staying inside the engine.
        if let Some(text) = &hint {
            risk_summary.warnings.push(text.clone());
        }
        let plan = JobPlan {
            plan_id: plan_id.clone(),
            request,
            effective_threads,
            bundling_hint: hint,
            operations,
            totals,
            risk_summary,
        };
        let record = JobRecord {
            job_id: plan_id.clone(),
            plan_id: plan_id.clone(),
            state: JobState::Planned,
            plan: plan.clone(),
        };

        let mut jobs = self
            .jobs
            .lock()
            .map_err(|_| CommandError::store_unavailable())?;
        jobs.insert(plan_id, record);

        Ok(plan)
    }

    pub fn execute_job(&self, job_id: &str) -> Result<JobRecord, CommandError> {
        self.transition_job(job_id, &[JobState::Planned], JobState::Running, "planned")
    }

    pub fn pause_job(&self, job_id: &str) -> Result<JobRecord, CommandError> {
        self.transition_job(job_id, &[JobState::Running], JobState::Paused, "running")
    }

    pub fn resume_job(&self, job_id: &str) -> Result<JobRecord, CommandError> {
        self.transition_job(job_id, &[JobState::Paused], JobState::Running, "paused")
    }

    pub fn cancel_job(&self, job_id: &str) -> Result<JobRecord, CommandError> {
        self.transition_job(
            job_id,
            &[JobState::Running, JobState::Paused],
            JobState::Cancelled,
            "running or paused",
        )
    }

    pub fn complete_job(&self, job_id: &str) -> Result<JobRecord, CommandError> {
        self.transition_job(job_id, &[JobState::Running], JobState::Completed, "running")
    }

    pub fn fail_job(&self, job_id: &str) -> Result<JobRecord, CommandError> {
        self.transition_job(job_id, &[JobState::Running], JobState::Failed, "running")
    }

    pub fn list_jobs(&self) -> Result<Vec<JobRecord>, CommandError> {
        let jobs = self
            .jobs
            .lock()
            .map_err(|_| CommandError::store_unavailable())?;
        let mut records = jobs.values().cloned().collect::<Vec<_>>();
        records.sort_by(|left, right| left.job_id.cmp(&right.job_id));
        Ok(records)
    }

    pub fn get_job(&self, job_id: &str) -> Result<JobRecord, CommandError> {
        let jobs = self
            .jobs
            .lock()
            .map_err(|_| CommandError::store_unavailable())?;
        jobs.get(job_id)
            .cloned()
            .ok_or_else(|| CommandError::job_not_found(job_id))
    }

    pub fn get_settings(&self) -> Result<AppSettings, CommandError> {
        self.settings
            .lock()
            .map(|settings| settings.clone())
            .map_err(|_| CommandError::store_unavailable())
    }

    pub fn update_settings(&self, patch: AppSettingsPatch) -> Result<AppSettings, CommandError> {
        let mut settings = self
            .settings
            .lock()
            .map_err(|_| CommandError::store_unavailable())?;

        if let Some(value) = patch.default_verify_mode {
            settings.default_verify_mode = value;
        }
        if let Some(value) = patch.default_metadata_mode {
            settings.default_metadata_mode = value;
        }
        if let Some(value) = patch.default_backend_mode {
            settings.default_backend_mode = value;
        }
        if let Some(value) = patch.default_thread_count {
            settings.default_thread_count = value;
        }
        if let Some(value) = patch.default_buffer_size_bytes {
            settings.default_buffer_size_bytes = value;
        }
        if let Some(value) = patch.delete_policy {
            settings.delete_policy = value;
        }
        if let Some(value) = patch.allow_mirror_deletes_without_review {
            settings.allow_mirror_deletes_without_review = value;
        }
        if let Some(value) = patch.throttle_progress_millis {
            settings.throttle_progress_millis = value;
        }
        if let Some(value) = patch.preserve_window_state {
            settings.preserve_window_state = value;
        }

        Ok(settings.clone())
    }

    pub fn validate_job_request(&self, request: &JobRequest) -> Result<(), CommandError> {
        let issues = validate_job_request(request);
        if issues.is_empty() {
            Ok(())
        } else {
            Err(CommandError::request_validation_failed(issues))
        }
    }

    fn next_plan_id(&self) -> Result<String, CommandError> {
        let mut next_id = self
            .next_id
            .lock()
            .map_err(|_| CommandError::store_unavailable())?;
        let plan_id = format!("plan-{}", *next_id);
        *next_id += 1;
        Ok(plan_id)
    }

    fn transition_job(
        &self,
        job_id: &str,
        allowed_states: &[JobState],
        next_state: JobState,
        expected: &str,
    ) -> Result<JobRecord, CommandError> {
        let mut jobs = self
            .jobs
            .lock()
            .map_err(|_| CommandError::store_unavailable())?;
        let record = jobs
            .get_mut(job_id)
            .ok_or_else(|| CommandError::job_not_found(job_id))?;

        if !allowed_states.contains(&record.state) {
            return Err(CommandError::invalid_job_state(
                job_id,
                expected,
                &record.state,
            ));
        }

        record.state = next_state;
        Ok(record.clone())
    }
}

fn validate_job_request(request: &JobRequest) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let source = request.source.trim();
    let target = request.target.trim();

    if source.is_empty() {
        issues.push(ValidationIssue::new(
            "empty_source",
            Some("source"),
            "Choose a source path before planning.",
            false,
            false,
        ));
    }

    if target.is_empty() {
        issues.push(ValidationIssue::new(
            "empty_target",
            Some("target"),
            "Choose a target path before planning.",
            false,
            false,
        ));
    }

    if !source.is_empty() && !target.is_empty() {
        let source_path = comparable_path(source);
        let target_path = comparable_path(target);

        if source_path == target_path {
            issues.push(ValidationIssue::new(
                "identical_paths",
                Some("target"),
                "Source and target must be different paths.",
                false,
                false,
            ));
        } else if request.mode == TransferMode::Mirror
            && is_descendant_path(&source_path, &target_path)
        {
            issues.push(ValidationIssue::new(
                "target_inside_source",
                Some("target"),
                "A mirror target cannot be inside the source tree.",
                request.delete_policy != DeletePolicy::Never,
                request.delete_policy != DeletePolicy::Never,
            ));
        }
    }

    if request.mode == TransferMode::Mirror && request.delete_policy == DeletePolicy::Allow {
        issues.push(ValidationIssue::new(
            "mirror_delete_review_required",
            Some("deletePolicy"),
            "Mirror deletes require review before they can be allowed.",
            true,
            true,
        ));
    }

    issues
}

fn comparable_path(path: &str) -> String {
    let mut normalized = path.trim().replace('/', "\\");
    while normalized.len() > 3 && normalized.ends_with('\\') {
        normalized.pop();
    }
    normalized.to_ascii_lowercase()
}

fn is_descendant_path(parent: &str, child: &str) -> bool {
    let mut prefix = parent.to_string();
    if !prefix.ends_with('\\') {
        prefix.push('\\');
    }
    child.starts_with(&prefix)
}

pub fn default_engine_capabilities() -> EngineCapabilities {
    EngineCapabilities {
        supported_modes: vec![TransferMode::Copy, TransferMode::Mirror, TransferMode::Sync],
        supported_verify_modes: vec![
            VerifyMode::None,
            VerifyMode::Size,
            VerifyMode::FullHash,
            VerifyMode::ReadAfterWrite,
        ],
        supported_metadata_modes: vec![
            MetadataMode::DataOnly,
            MetadataMode::Timestamps,
            MetadataMode::Attributes,
            MetadataMode::All,
        ],
        supported_backend_modes: vec![BackendMode::Auto, BackendMode::ThreadPool],
        default_backend_mode: BackendMode::Auto,
        default_thread_count: 4,
        max_thread_count: 64,
        default_buffer_size_bytes: 1_048_576,
        max_buffer_size_bytes: 67_108_864,
        supports_resume: false,
        supports_manifest: false,
        supports_security_metadata: false,
        supports_direct_io: false,
    }
}

fn default_settings() -> AppSettings {
    AppSettings {
        default_verify_mode: VerifyMode::Size,
        default_metadata_mode: MetadataMode::Timestamps,
        default_backend_mode: BackendMode::Auto,
        default_thread_count: 4,
        default_buffer_size_bytes: 1_048_576,
        delete_policy: DeletePolicy::Review,
        allow_mirror_deletes_without_review: false,
        throttle_progress_millis: 150,
        preserve_window_state: true,
    }
}
