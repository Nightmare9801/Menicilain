use std::io;

use crate::Accessor::Accessor;
use crate::Environ::Environ;
use crate::Inbox::Inbox;
use crate::Position::Position;
use crate::Terminal::Terminal;

pub struct Player {
    pub(crate) uid: u64,
    pub(crate) accessor: Accessor,
    pub(crate) terminal: Terminal,
    pub(crate) glue: u32,
}

impl Player {
    pub fn new(accessor: Accessor) -> Self {
        Self {
            uid: accessor.uid,
            accessor,
            terminal: Terminal {
                messageHistory: Vec::new(),
                commandHistory: Vec::new(),
                validCommands: Vec::new(),
            },
            glue: 16,
        }
    }

    pub fn spend_glue_repair(
        &mut self,
        environ: &mut Environ,
        pos: Position,
        amount: u32,
        time: u64,
    ) -> Result<String, String> {
        environ.repair_sector_with_glue(pos, &self.accessor, &mut self.glue, amount, time)
    }

    pub fn play_tick(&mut self, environ: &mut Environ, inbox: &mut Inbox, time: u64) {
        loop {
            let mut input = String::new();
            io::stdin()
                .read_line(&mut input)
                .expect("Failed to read line");

            input = input.trim().to_string();

            if input.eq_ignore_ascii_case("outlock") {
                return;
            } else {
                self.terminal
                    .parseCommand(input, environ, inbox, &self.accessor, &mut self.glue, time);
            }
        }
    }

    pub fn dummy() -> Self {
        Self {
            uid: 0,
            accessor: Accessor {
                uid: 0,
                access_cards: Vec::new(),
            },
            terminal: Terminal {
                messageHistory: Vec::new(),
                commandHistory: Vec::new(),
                validCommands: Vec::new(),
            },
            glue: 0,
        }
    }
}