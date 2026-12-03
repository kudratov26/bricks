use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::model::{
    Bot, Decision, MemoryItem, MemoryKind, Policy, Routine, State, ToolCall, Workflow, new_id,
};
use crate::schedule::Schedule;
use crate::store::Store;

const SUPPORT_BOT: &str = include_str!("../templates/support-bot.toml");
const INVOICE_BOT: &str = include_str!("../templates/invoice-bot.toml");
const SALES_BOT: &str = include_str!("../templates/sales-bot.toml");
const CHIEF_BOT: &str = include_str!("../templates/chief-of-staff.toml");

const BUILTINS: &[(&str, &str)] = &[
    ("support-bot.toml", SUPPORT_BOT),
    ("invoice-bot.toml", INVOICE_BOT),
    ("sales-bot.toml", SALES_BOT),
    ("chief-of-staff.toml", CHIEF_BOT),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotTemplate {
    pub name: String,
    pub handle: String,
    pub title: String,
    pub description: String,
    pub instructions: String,
    pub avatar: String,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub policy: Policy,
    #[serde(default)]
    pub memory: Vec<TemplateMemory>,
    #[serde(default)]
    pub workflows: Vec<TemplateWorkflow>,
    #[serde(default)]
    pub routines: Vec<TemplateRoutine>,
    #[serde(default)]
    pub files: Vec<TemplateFile>,
    #[serde(default = "default_true")]
    pub shared: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateMemory {
    pub text: String,
    #[serde(default)]
    pub kind: MemoryKind,
    #[serde(default = "default_true")]
    pub shared: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateWorkflow {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub steps: Vec<TemplateStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateStep {
    pub tool: String,
    #[serde(default)]
    pub args: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateRoutine {
    pub name: String,
    pub schedule: String,
    pub prompt: String,
    #[serde(default)]
    pub channel: Option<String>,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateFile {
    pub path: String,
    pub content: String,
}

pub struct TemplateRegistry {
    templates: Vec<BotTemplate>,
}

impl TemplateRegistry {
    pub fn builtins() -> Result<Self> {
        let mut templates = Vec::new();
        for (file, source) in BUILTINS {
            let template: BotTemplate = toml::from_str(source)
                .with_context(|| format!("parse built-in template {file}"))?;
            validate_template(&template).with_context(|| format!("validate {file}"))?;
            templates.push(template);
        }
        Ok(Self { templates })
    }

    /// Add or replace a template from TOML source.
    pub fn upsert_toml(&mut self, source: &str, source_name: &str) -> Result<()> {
        let template: BotTemplate =
            toml::from_str(source).with_context(|| format!("parse template {source_name}"))?;
        validate_template(&template).with_context(|| format!("validate {source_name}"))?;
        if let Some(existing) = self
            .templates
            .iter_mut()
            .find(|item| item.handle == template.handle)
        {
            *existing = template;
        } else {
            self.templates.push(template);
        }
        Ok(())
    }

    pub fn list(&self) -> &[BotTemplate] {
        &self.templates
    }

    pub fn get(&self, handle: &str) -> Option<&BotTemplate> {
        self.templates
            .iter()
            .find(|template| template.handle.eq_ignore_ascii_case(handle))
    }
}

pub fn validate_template(template: &BotTemplate) -> Result<()> {
    if template.name.trim().is_empty() {
        bail!("template name is empty");
    }
    if !is_valid_handle(&template.handle) {
        bail!(
            "invalid handle {:?}: use lowercase letters, digits, '-' or '_'",
            template.handle
        );
    }
    for file in &template.files {
        safe_relative_path(&file.path)?;
    }
    for workflow in &template.workflows {
        if workflow.name.trim().is_empty() {
            bail!("workflow in {} has no name", template.handle);
        }
        if workflow.steps.is_empty() {
            bail!("workflow {:?} has no steps", workflow.name);
        }
        for step in &workflow.steps {
            if step.tool.trim().is_empty() {
                bail!("workflow {:?} has a step with no tool", workflow.name);
            }
        }
    }
    for routine in &template.routines {
        if routine.name.trim().is_empty() {
            bail!("routine in {} has no name", template.handle);
        }
        if routine.prompt.trim().is_empty() {
            bail!("routine {:?} has no prompt", routine.name);
        }
        Schedule::parse(&routine.schedule)
            .with_context(|| format!("routine {:?} schedule", routine.name))?;
    }
    Ok(())
}

pub fn is_valid_handle(handle: &str) -> bool {
    let mut chars = handle.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
}

/// Reject absolute paths and any `..` / prefix components.
pub fn safe_relative_path(path: &str) -> Result<PathBuf> {
    if path.trim().is_empty() {
        bail!("empty path");
    }
    let path = Path::new(path);
    if path.is_absolute() {
        bail!("absolute paths are not allowed");
    }
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir => bail!("'..' is not allowed"),
            Component::RootDir | Component::Prefix(_) => bail!("absolute paths are not allowed"),
        }
    }
    if out.as_os_str().is_empty() {
        bail!("path resolves to the workspace root");
    }
    Ok(out)
}

/// Install a template as a new bot: instructions, memory, workflows, routines,
/// and starter files for its computer. Templates are recipes, so every install
/// gets fresh IDs and a fresh workspace.
pub fn install_template(
    store: &Store,
    template: &BotTemplate,
    default_channel_id: Option<&str>,
    team_id: Option<&str>,
) -> Result<Bot> {
    validate_template(template)?;
    let existing = store.snapshot()?;
    if existing.bot_by_handle(&template.handle).is_some() {
        bail!("a bot with handle @{} already exists", template.handle);
    }

    let id = new_id("bot");
    let computer = store.ensure_computer(&id)?;
    for file in &template.files {
        let relative = safe_relative_path(&file.path)?;
        let target = computer.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, &file.content)?;
    }

    let now = Utc::now();
    let bot = Bot {
        id: id.clone(),
        handle: template.handle.clone(),
        name: template.name.clone(),
        title: template.title.clone(),
        description: template.description.clone(),
        instructions: template.instructions.clone(),
        avatar: template.avatar.clone(),
        tools: template.tools.clone(),
        policy: template.policy.clone(),
        memory: template
            .memory
            .iter()
            .map(|memory| MemoryItem {
                id: new_id("mem"),
                text: memory.text.clone(),
                kind: memory.kind,
                source: "template".to_owned(),
                created_at: now,
                shared: memory.shared,
            })
            .collect(),
        created_at: now,
        enabled: true,
        shared: template.shared,
        owner: existing.user_name.clone(),
        team_id: team_id.map(str::to_owned),
    };

    let mut new_workflows = Vec::new();
    for workflow in &template.workflows {
        let steps = workflow
            .steps
            .iter()
            .map(|step| ToolCall::new(&step.tool, step.args.clone()))
            .collect();
        new_workflows.push(Workflow {
            id: new_id("wf"),
            bot_id: id.clone(),
            name: workflow.name.clone(),
            description: workflow.description.clone(),
            steps,
            created_at: now,
            source_run_id: None,
        });
    }

    let mut new_routines = Vec::new();
    for routine in &template.routines {
        let channel_id = routine
            .channel
            .as_deref()
            .and_then(|name| existing.channel_by_name(name))
            .map(|channel| channel.id.clone())
            .or_else(|| default_channel_id.map(str::to_owned));
        let Some(channel_id) = channel_id else {
            continue;
        };
        new_routines.push(Routine {
            id: new_id("rtn"),
            bot_id: id.clone(),
            channel_id,
            name: routine.name.clone(),
            schedule: routine.schedule.clone(),
            prompt: routine.prompt.clone(),
            enabled: routine.enabled,
            last_run_at: None,
            created_at: now,
        });
    }

    store.update(|state: &mut State| {
        state.bots.push(bot.clone());
        state.workflows.extend(new_workflows);
        state.routines.extend(new_routines);
    })?;

    Ok(bot)
}

/// A convenience for tests and the policy documentation: resolve a tool
/// decision from a bot's policy.
pub fn policy_decision(policy: &Policy, tool: &str) -> Decision {
    policy
        .rule_for(tool)
        .map(|rule| rule.decision)
        .unwrap_or(policy.default)
}
