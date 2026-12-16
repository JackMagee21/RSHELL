//! Background jobs (`cmd &`): the job record, and checking which ones have finished.

use super::Shell;

/// A command started with `&`.
#[derive(Clone)]
pub struct Job {
    pub id: usize,
    pub pid: u32,
    pub command: String,
    pub status: JobStatus,
}

/// Whether a background job is still running.
#[derive(Debug, Clone, PartialEq)]
pub enum JobStatus {
    Running,
    Done,
}

impl std::fmt::Display for JobStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobStatus::Running => write!(f, "Running"),
            JobStatus::Done => write!(f, "Done"),
        }
    }
}

impl Shell {
    /// Check for finished background jobs and mark them Done.
    pub fn reap_jobs(&mut self) {
        let mut done = Vec::new();
        for (id, job) in &self.jobs {
            #[cfg(unix)]
            {
                let result =
                    unsafe { libc::waitpid(job.pid as i32, std::ptr::null_mut(), libc::WNOHANG) };
                if result > 0 {
                    done.push(*id);
                }
            }
            #[cfg(windows)]
            {
                let alive = std::process::Command::new("tasklist")
                    .args(["/FI", &format!("PID eq {}", job.pid)])
                    .output()
                    .map(|o| String::from_utf8_lossy(&o.stdout).contains(&job.pid.to_string()))
                    .unwrap_or(false);
                if !alive {
                    done.push(*id);
                }
            }
        }
        for id in done {
            if let Some(job) = self.jobs.get_mut(&id) {
                job.status = JobStatus::Done;
            }
        }
    }
}
