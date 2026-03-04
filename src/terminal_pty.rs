use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

use portable_pty::{native_pty_system, CommandBuilder, PtySize};

pub struct PtySession {
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    _child: Box<dyn portable_pty::Child + Send>,
    pub shell_label: String,
}

impl PtySession {
    pub fn spawn(cwd: &Path) -> io::Result<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 36,
                cols: 140,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let shell = detect_shell();
        let mut command = CommandBuilder::new(&shell);
        command.cwd(cwd);
        command.env("TERM", "xterm-256color");

        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        thread::spawn(move || {
            let mut chunk = [0u8; 4096];

            loop {
                match reader.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            writer: Arc::new(Mutex::new(writer)),
            _child: child,
            shell_label: shell,
        })
    }

    pub fn send_line(&self, line: &str) -> io::Result<()> {
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "PTY writer lock poisoned"))?;

        writer.write_all(line.as_bytes())?;
        writer.write_all(b"\n")?;
        writer.flush()
    }
}

fn detect_shell() -> String {
    #[cfg(target_os = "windows")]
    {
        std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string())
    }

    #[cfg(not(target_os = "windows"))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())
    }
}

pub struct TerminalState {
    pub input: String,
    pub lines: Vec<String>,
    pub history: Vec<String>,
    pub session: Option<PtySession>,
}

impl Default for TerminalState {
    fn default() -> Self {
        Self {
            input: String::new(),
            lines: vec![
                "ForgeCode PTY terminal".to_string(),
                "A real shell session is created with portable-pty when you first run a command."
                    .to_string(),
            ],
            history: Vec::new(),
            session: None,
        }
    }
}

impl TerminalState {
    pub fn set_input(&mut self, value: String) {
        self.input = value;
    }

    pub fn ensure_session(&mut self, cwd: &Path) {
        if self.session.is_some() {
            return;
        }

        match PtySession::spawn(cwd) {
            Ok(session) => {
                self.lines
                    .push(format!("PTY shell started: {}", session.shell_label));
                self.session = Some(session);
            }
            Err(error) => {
                self.lines
                    .push(format!("failed to start PTY terminal: {error}"));
            }
        }

        self.trim();
    }

    pub fn restart(&mut self, cwd: &Path) {
        self.session = None;
        self.lines.push("PTY session reset.".to_string());
        self.ensure_session(cwd);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.lines.push("Terminal output cleared.".to_string());
    }

    pub fn run_current(&mut self, cwd: &Path) {
        let command_line = self.input.trim().to_string();

        if command_line.is_empty() {
            self.lines
                .push("Type a command before running the terminal.".to_string());
            self.trim();
            return;
        }

        self.ensure_session(cwd);
        self.history.push(command_line.clone());
        self.lines.push(format!("$ {command_line}"));

        if let Some(session) = &self.session {
            if let Err(error) = session.send_line(&command_line) {
                self.lines.push(format!("pty write failed: {error}"));
            }
        } else {
            self.lines.push("no PTY session is available".to_string());
        }

        self.input.clear();
        self.trim();
    }

    fn trim(&mut self) {
        const MAX_LINES: usize = 500;
        if self.lines.len() > MAX_LINES {
            let keep_from = self.lines.len() - MAX_LINES;
            self.lines.drain(0..keep_from);
        }
    }
}
