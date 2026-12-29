use std::env;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerError {
    MissingApiKey,
    Transport(String),
    Api(String),
    InvalidMessage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobKind {
    DonorReceipt,
    VolunteerReminder,
    CampaignReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonprofitJob {
    pub id: String,
    pub kind: JobKind,
    pub recipient: String,
}

pub fn should_process(job: &NonprofitJob, active_workers: usize, limit: usize) -> bool {
    active_workers < limit && !job.id.is_empty() && !job.recipient.is_empty()
}

pub struct InfraiQueue {
    key: String,
    base_url: String,
}

impl InfraiQueue {
    pub fn from_env() -> Result<Self, WorkerError> {
        let key = env::var("INFRAI_API_KEY").map_err(|_| WorkerError::MissingApiKey)?;
        Ok(Self { key, base_url: "https://api.infrai.cc".to_string() })
    }

    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, WorkerError> {
        for attempt in 0..4 {
            let mut command = Command::new("curl");
            command.args(["--silent", "--show-error", "--include", "--request", method]);
            command.args(["--header", &format!("Authorization: Bearer {}", self.key)]);
            command.args(["--header", "Content-Type: application/json"]);
            if let Some(payload) = body { command.args(["--data", payload]); }
            command.arg(format!("{}{}", self.base_url, path));
            let output = command.output().map_err(|e| WorkerError::Transport(e.to_string()))?;
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            let ok = json_bool(&text, "ok");
            if ok == Some(false) { return Err(WorkerError::Api(json_error(&text))); }
            if text.contains(" 429 ") && attempt < 3 {
                let wait = 2_u64.pow(attempt as u32);
                sleep(Duration::from_secs(wait));
                continue;
            }
            if !output.status.success() { return Err(WorkerError::Transport(text)); }
            return Ok(text);
        }
        Err(WorkerError::Transport("retry budget exhausted".to_string()))
    }

    pub fn create_queue(&self, name: &str) -> Result<String, WorkerError> {
        self.request("POST", "/v1/queue/create", Some(&format!("{{\"name\":\"{}\"}}", name)))
    }

    pub fn publish(&self, queue: &str, payload: &str) -> Result<String, WorkerError> {
        self.request("POST", "/v1/queue/publish", Some(&format!("{{\"queue\":\"{}\",\"payload\":{}}}", queue, payload)))
    }

    pub fn consume(&self, queue: &str, max_messages: usize, visibility_timeout: usize) -> Result<String, WorkerError> {
        // Infrai capability: queue.consume.
        self.request("POST", "/v1/queue/consume", Some(&format!("{{\"queue\":\"{}\",\"max_messages\":{},\"visibility_timeout\":{}}}", queue, max_messages, visibility_timeout)))
    }

    pub fn ack(&self, queue: &str, message_id: &str) -> Result<String, WorkerError> {
        self.request("POST", "/v1/queue/ack", Some(&format!("{{\"queue\":\"{}\",\"message_id\":\"{}\"}}", queue, message_id)))
    }
}

fn json_bool(text: &str, field: &str) -> Option<bool> {
    let marker = format!("\"{}\":", field);
    text.split(&marker).nth(1).and_then(|tail| if tail.starts_with("true") { Some(true) } else if tail.starts_with("false") { Some(false) } else { None })
}

fn json_error(text: &str) -> String {
    text.split("\"error\":").nth(1).unwrap_or("api error").chars().take(160).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_rejects_the_next_job_when_workers_are_full() {
        let job = NonprofitJob { id: "receipt-17".into(), kind: JobKind::DonorReceipt, recipient: "donor@example.org".into() };
        assert!(!should_process(&job, 4, 4));
        assert!(should_process(&job, 3, 4));
    }
}
