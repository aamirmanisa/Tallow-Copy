use std::path::PathBuf;
pub struct CopyJob { pub src: String, pub dst: String }
impl CopyJob { pub fn copy(src: &str, dst: &str) -> Self { CopyJob { src: src.to_string(), dst: dst.to_string() } } }
pub enum CopyActionKind { Mkdir, CopyFile, Symlink, Hardlink, Chmod }
pub struct CopyAction { pub kind: CopyActionKind, pub src: PathBuf, pub dst: PathBuf }
pub struct CopyPlan { pub actions: Vec<CopyAction>, pub items: Vec<CopyJob> }
pub struct CopyReport { pub copied: usize, pub failed: usize, pub errors: Vec<String>, pub copied_files: usize, pub bytes_copied: u64 }
pub fn plan(job: CopyJob) -> Result<CopyPlan, Box<dyn std::error::Error>> { Ok(CopyPlan { actions: vec![], items: vec![job] }) }
pub fn execute(plan: &CopyPlan) -> CopyReport { CopyReport { copied: plan.items.len(), failed: 0, errors: vec![], copied_files: plan.items.len(), bytes_copied: 0 } }