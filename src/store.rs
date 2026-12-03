use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result, anyhow};
use serde_json::json;

use crate::model::State;

/// JSON-file backed state store.
///
/// The whole state is small (a demo workspace), so updates rewrite one atomic
/// file. Bot computers live beside it in `computers/<bot_id>`.
pub struct Store {
    data_dir: PathBuf,
    state_path: PathBuf,
    state: Mutex<State>,
}

impl Store {
    pub fn load_or_init(data_dir: impl Into<PathBuf>) -> Result<(Self, bool)> {
        let data_dir = data_dir.into();
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("create data dir {}", data_dir.display()))?;
        std::fs::create_dir_all(data_dir.join("computers"))?;
        let state_path = data_dir.join("state.json");
        let is_new = !state_path.exists();
        let state = if is_new {
            State::default()
        } else {
            let raw = std::fs::read_to_string(&state_path)
                .with_context(|| format!("read {}", state_path.display()))?;
            serde_json::from_str(&raw)
                .with_context(|| format!("parse {}", state_path.display()))?
        };
        let store = Self {
            data_dir,
            state_path,
            state: Mutex::new(state),
        };
        if is_new {
            let state = store.lock()?;
            store.persist(&state)?;
        }
        Ok((store, is_new))
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, State>> {
        self.state
            .lock()
            .map_err(|_| anyhow!("state lock poisoned"))
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn state_path(&self) -> &Path {
        &self.state_path
    }

    pub fn computers_dir(&self) -> PathBuf {
        self.data_dir.join("computers")
    }

    pub fn computer_dir(&self, bot_id: &str) -> PathBuf {
        self.computers_dir().join(bot_id)
    }

    pub fn ensure_computer(&self, bot_id: &str) -> Result<PathBuf> {
        let dir = self.computer_dir(bot_id);
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub fn snapshot(&self) -> Result<State> {
        Ok(self.lock()?.clone())
    }

    /// Apply a mutation and persist the resulting state.
    pub fn update<T>(&self, f: impl FnOnce(&mut State) -> T) -> Result<T> {
        let mut state = self.lock()?;
        let out = f(&mut state);
        self.persist(&state)?;
        Ok(out)
    }

    fn persist(&self, state: &State) -> Result<()> {
        let raw = serde_json::to_string_pretty(state)?;
        let tmp = self.state_path.with_extension("json.tmp");
        std::fs::write(&tmp, raw)
            .with_context(|| format!("write {}", tmp.display()))?;
        std::fs::rename(&tmp, &self.state_path)
            .with_context(|| format!("rename {}", tmp.display()))?;
        Ok(())
    }

    /// Record a plain message without going through the agent runtime.
    pub fn post_message(
        &self,
        channel_id: &str,
        thread_id: Option<&str>,
        author: crate::model::Author,
        text: &str,
    ) -> Result<crate::model::Message> {
        let message = crate::model::Message {
            id: crate::model::new_id("msg"),
            channel_id: channel_id.to_owned(),
            thread_id: thread_id.map(str::to_owned),
            author,
            text: text.to_owned(),
            created_at: crate::model::now(),
            run_id: None,
        };
        let stored = message.clone();
        self.update(|state| state.messages.push(stored))?;
        Ok(message)
    }

    pub fn health(&self) -> Result<serde_json::Value> {
        let state = self.snapshot()?;
        Ok(json!({
            "ok": true,
            "bots": state.bots.len(),
            "channels": state.channels.len(),
            "messages": state.messages.len(),
            "runs": state.runs.len(),
            "pending_approvals": state.approvals.iter().filter(|a| matches!(a.status, crate::model::ApprovalStatus::Pending)).count(),
            "data_dir": self.data_dir,
        }))
    }
}
