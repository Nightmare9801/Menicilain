struct Terminal {
    message_history: Vec<String>,
    command_history: Vec<String>,
    valid_commands: Vec<String>,
    environ: Environ,
}

impl Terminal {
    pub fn parse_commands(&mut self, command: String) {
        self.command_history.push(command.clone());

        if command.eq_ignore_ascii_case("help") {
            self.println("check-electricity -> Checks the electricity levels throughout the entire system, or through sub sections");
            self.println("check-shriekers -> Checks the list of shriekers");
            self.println("check-ai -> Checks the list of AI, and your current notes");

        } else if command == "check-electricity" {
            self.println(&format!(
                "Electricity Levels: {}%",
                self.environ.electricitySupply * 100.0
            ));

        } else if command == "check-shriekers" {
            let messages: Vec<String> = self.environ.shriekers
            .iter()
            .map(|shrieker| {
                format!(
                    "{} -> {}",
                    shrieker.uid,
                    shrieker.active
                )
            })
            .collect();

            for message in messages {
                self.println(&message);
            }

        } else if command == "check-ai" {
            let messages: Vec<String> = self.environ.ai
            .iter()
            .map(|ai| {
                format!(
                    "{} -> {}",
                    ai.uid,
                    ai.notes
                )
            })
            .collect();

            for message in messages {
                self.println(&message);
            }

        } else {
            self.println(
                "Command not recognized. Type help for information on available commands."
            );
        }
    }

    pub fn println(&mut self, message: &str) {
        self.message_history.push(message.to_string());
        println!("{}", message);
    }
}