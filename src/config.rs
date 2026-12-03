use std::sync::Arc;

use anyhow::{Context, Result, bail};

use crate::llm::{LlmProvider, MockProvider, OpenAiProvider};

#[derive(Debug, Clone)]
pub struct Config {
    pub max_steps: usize,
    pub context_messages: usize,
    pub command_allowlist: Vec<String>,
    pub web_enabled: bool,
    pub max_delegation_depth: u8,
    pub llm: LlmConfig,
}

#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub provider: String,
    pub api_key: Option<String>,
    pub base_url: String,
    pub model: String,
    pub temperature: Option<f64>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_steps: 12,
            context_messages: 24,
            command_allowlist: [
                "ls", "cat", "head", "tail", "wc", "grep", "rg", "find", "pwd", "date", "echo",
            ]
            .iter()
            .map(|value| (*value).to_owned())
            .collect(),
            web_enabled: false,
            max_delegation_depth: 2,
            llm: LlmConfig {
                provider: "mock".to_owned(),
                api_key: None,
                base_url: "https://api.openai.com/v1".to_owned(),
                model: "gpt-4o-mini".to_owned(),
                temperature: Some(0.2),
            },
        }
    }
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let mut config = Self::default();
        let provider = std::env::var("BRICKS_LLM")
            .unwrap_or_else(|_| "mock".to_owned())
            .to_ascii_lowercase();
        config.llm.provider = provider;
        config.llm.base_url = std::env::var("BRICKS_BASE_URL")
            .or_else(|_| std::env::var("OPENAI_BASE_URL"))
            .unwrap_or(config.llm.base_url);
        config.llm.model = std::env::var("BRICKS_MODEL").unwrap_or(config.llm.model);
        config.llm.api_key = std::env::var("BRICKS_API_KEY")
            .ok()
            .or_else(|| std::env::var("OPENAI_API_KEY").ok())
            .or_else(|| std::env::var("XAI_API_KEY").ok())
            .filter(|value| !value.trim().is_empty());
        if let Ok(value) = std::env::var("BRICKS_TEMPERATURE") {
            config.llm.temperature = Some(
                value
                    .parse()
                    .with_context(|| format!("invalid BRICKS_TEMPERATURE {value:?}"))?,
            );
        }
        if let Ok(value) = std::env::var("BRICKS_MAX_STEPS") {
            config.max_steps = value
                .parse()
                .with_context(|| format!("invalid BRICKS_MAX_STEPS {value:?}"))?;
        }
        if let Ok(value) = std::env::var("BRICKS_COMMANDS") {
            config.command_allowlist = value
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if let Ok(value) = std::env::var("BRICKS_WEB") {
            config.web_enabled = matches!(
                value.to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            );
        }
        if let Ok(value) = std::env::var("BRICKS_MAX_DELEGATION_DEPTH") {
            config.max_delegation_depth = value
                .parse()
                .with_context(|| format!("invalid BRICKS_MAX_DELEGATION_DEPTH {value:?}"))?;
        }
        Ok(config)
    }

    pub fn build_provider(&self) -> Result<Arc<dyn LlmProvider>> {
        match self.llm.provider.as_str() {
            "mock" | "demo" => Ok(Arc::new(MockProvider::new())),
            "openai" | "compatible" | "xai" | "grok" => {
                if self.llm.provider == "openai" && self.llm.api_key.is_none() {
                    bail!(
                        "BRICKS_LLM=openai requires BRICKS_API_KEY (or OPENAI_API_KEY / XAI_API_KEY)"
                    );
                }
                let provider = OpenAiProvider::new(
                    self.llm.base_url.clone(),
                    self.llm.api_key.clone(),
                    self.llm.model.clone(),
                    self.llm.temperature,
                )?;
                Ok(Arc::new(provider))
            }
            other => bail!("unknown BRICKS_LLM provider {other:?}; use mock or openai"),
        }
    }
}
