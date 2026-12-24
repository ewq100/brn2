//! A library remembers one model and effort per client. A turn gets a copy.
use crate::{Failure, Notes, usage};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex};

/// Shared for one turn. Counts come from BRN's successful reads, never model text.
#[derive(Default)]
pub struct Progress {
    pub cancel: AtomicBool,
    pub opened: AtomicUsize,
    pub pages: AtomicUsize,
    // Display only. The client must still confirm a complete result.
    pub partial: Arc<Mutex<String>>,
}

#[derive(Clone)]
pub struct Agent {
    pub name: &'static str,
    pub model: String,
    pub effort: String,
}

impl Agent {
    fn defaults(name: &str) -> Result<Self, Failure> {
        let (name, model, effort) = match name {
            "codex" => ("codex", "gpt-6.3-astra", "persistent"),
            "kiro" => ("kiro", "claude-opus-5.5", "medium"),
            _ => return Err(usage()),
        };
        Ok(Self {
            name,
            model: model.into(),
            effort: effort.into(),
        })
    }

    pub fn load(db: &Notes, name: &str) -> Result<Self, Failure> {
        let mut agent = Self::defaults(name)?;
        if let Some((model, effort)) = db.agent_settings(name)? {
            agent.model = model;
            agent.effort = effort;
            agent.validate()?;
        }
        Ok(agent)
    }

    pub fn efforts(&self) -> &'static str {
        match self.name {
            "codex" => "low medium high xhigh max ultra persistent",
            _ => "low medium high xhigh max",
        }
    }

    fn validate(&self) -> Result<(), Failure> {
        if self.model.is_empty()
            || self.model.starts_with('-')
            || self.model.eq_ignore_ascii_case("auto")
            || self
                .model
                .contains(|c: char| c.is_control() || c.is_whitespace())
        {
            return Err((
                2,
                "input",
                "Use an explicit model ID, e.g. gpt-6.3-astra or claude-opus-5.5.".into(),
            ));
        }
        if !self.efforts().split_whitespace().any(|e| e == self.effort) {
            return Err((
                2,
                "input",
                format!("Choose an effort for {} from {}", self.name, self.efforts()),
            ));
        }
        Ok(())
    }

    pub fn save(&self, db: &Notes) -> Result<(), Failure> {
        self.validate()?;
        db.set_agent(self.name, &self.model, &self.effort)
            .map_err(Failure::from)
    }

    pub fn parse<'a>(db: &Notes, args: &'a [String]) -> Result<(Self, &'a [String]), Failure> {
        let (name, mut rest) = args.split_first().ok_or_else(usage)?;
        let mut agent = Self::load(db, name)?;
        while let [flag, tail @ ..] = rest {
            match flag.as_str() {
                "--" => {
                    rest = tail;
                    break;
                }
                "--model" => agent.model = tail.first().ok_or_else(usage)?.clone(),
                "--effort" => agent.effort = tail.first().ok_or_else(usage)?.clone(),
                _ if flag.starts_with("--") => return Err(usage()),
                _ => break,
            }
            rest = &tail[1..];
        }
        agent.validate()?;
        Ok((agent, rest))
    }

    fn settings(&self) -> Value {
        json!({"model":self.model,"effort":self.effort})
    }

    pub fn configure(db: &Notes, args: &[String]) -> Result<Value, Failure> {
        match args {
            [] => Ok(json!({
                "codex":Self::load(db, "codex")?.settings(),
                "kiro":Self::load(db, "kiro")?.settings(),
            })),
            [name] => Ok(Self::load(db, name)?.settings()),
            [name, flag] if flag == "--reset" => {
                let agent = Self::defaults(name)?;
                db.reset_agent(name)?;
                Ok(agent.settings())
            }
            _ => {
                let (agent, rest) = Self::parse(db, args)?;
                if !rest.is_empty() {
                    return Err(usage());
                }
                agent.save(db)?;
                Ok(agent.settings())
            }
        }
    }
}

#[cfg(target_os = "macos")]
impl Agent {
    pub fn turn(
        &self,
        dir: &std::path::Path,
        prompt: &str,
        tools: Vec<Value>,
        progress: &Progress,
        mut call: impl FnMut(&str, &Value) -> Value,
    ) -> Result<Value, Failure> {
        use crate::{codex, kiro};
        let binary = if self.name == "kiro" {
            "kiro-cli"
        } else {
            self.name
        };
        if crate::setup::executable(binary).is_none() {
            return Err((
                5,
                "agent",
                format!(
                    "Cannot find {binary} on PATH. Install the CLI or check your PATH with brn2 doctor."
                ),
            ));
        }
        match self.name {
            "codex" => codex::turn(
                dir,
                (&self.model, &self.effort),
                prompt,
                &progress.cancel,
                tools,
                |tool, args| Some(call(tool, args)),
                |text| progress.partial.lock().unwrap().push_str(text),
            )
            .map_err(|e| (5, "agent", format!("Codex: {e}")))?
            .ok_or((5, "agent", "Codex interrupted".into())),
            "kiro" => kiro::turn(dir, self, prompt, progress, &tools, &mut call)
                .map_err(|e| (5, "agent", format!("Kiro: {e}"))),
            _ => unreachable!(),
        }
    }
}
