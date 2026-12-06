use crate::MessageKind::MessageKind;

#[derive(Clone, Debug)]
pub struct Message {
    pub sender_uid: u64,
    pub time: u64,
    pub kind: MessageKind,
    pub info: String,
}