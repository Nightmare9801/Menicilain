use std::collections::HashMap;
use crate::Message::Message;

#[derive(Default)]
pub struct Inbox {
    message_list: HashMap<u64, Vec<Message>>,
    pub wiretap_history: Vec<(u64, Message)>,
}

impl Inbox {
    pub fn new() -> Self {
        Self {
            message_list: HashMap::new(),
            wiretap_history: Vec::new(),
        }
    }

    pub fn send_message(&mut self, to: u64, message: Message) {
        self.wiretap_history.push((to, message.clone()));
        self.message_list.entry(to).or_default().push(message);
    }

    pub fn get_message(&mut self, id: u64) -> Vec<Message> {
        self.message_list
            .get_mut(&id)
            .map(std::mem::take)
            .unwrap_or_default()
    }
}