use crate::{Log::Log, Message::Message};

pub struct Logger {
    pub(crate) log_history : Vec<Log>,
}

impl Logger {
    
    pub fn new() -> Self {
        Self {
            log_history: Vec::new(),
        }
    }

    pub fn load_log(&mut self, log : Log) {
        self.log_history.push(log);
    }

    pub fn get_logs_at_time(&self, time : u64) -> Vec<Log> {
        let mut r = Vec::new();

        for log in self.log_history.clone() {
            if log.time == time {
                r.push(log);
            }
        }

        r
    }

    pub fn get_all_log(&self) -> Vec<Log> {
        self.log_history.clone()
    }
}