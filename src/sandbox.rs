use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use tokio::process::Command;

const MAX_READ_BYTES: usize = 256 * 1024;
const MAX_WRITE_BYTES: usize = 1024 * 1024;
const MAX_OUTPUT_BYTES: usize = 64 * 1024;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize)]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommandOutput {
    pub command: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCommand {
    pub program: String,
    pub args: Vec<String>,
}

/// A bot's private workspace.
///
/// This is a path-jailed directory plus an allowlisted process runner. It is
/// **not** a VM or a hard security boundary: a container should wrap the whole
/// server for untrusted use. Within the process, every file path is checked
/// against the canonical workspace root and commands cannot use a shell.
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        std::fs::create_dir_all(&root)?;
        let root = root
            .canonicalize()
            .with_context(|| format!("canonicalize workspace {}", root.display()))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn resolve(&self, requested: &str) -> Result<PathBuf> {
        let requested = requested.trim();
        if requested.is_empty() {
            bail!("path is empty");
        }
        if requested == "." || requested == "./" {
            return Ok(self.root.clone());
        }
        let relative = Path::new(requested);
        if relative.is_absolute() {
            bail!("absolute paths are not allowed");
        }
        let mut clean = PathBuf::new();
        for component in relative.components() {
            match component {
                Component::Normal(part) => clean.push(part),
                Component::CurDir => {}
                Component::ParentDir => bail!("'..' is not allowed"),
                Component::RootDir | Component::Prefix(_) => {
                    bail!("absolute paths are not allowed")
                }
            }
        }
        if clean.as_os_str().is_empty() {
            return Ok(self.root.clone());
        }
        let joined = self.root.join(&clean);

        // Canonicalize the nearest existing ancestor. This catches symlinked
        // directories that point outside the workspace, including for writes.
        let mut existing = joined.as_path();
        while !existing.exists() {
            existing = existing
                .parent()
                .ok_or_else(|| anyhow::anyhow!("path has no existing ancestor"))?;
        }
        let canonical = existing
            .canonicalize()
            .with_context(|| format!("canonicalize {}", existing.display()))?;
        if !canonical.starts_with(&self.root) {
            bail!("path escapes the bot's computer");
        }
        if joined.exists() {
            let target = joined
                .canonicalize()
                .with_context(|| format!("canonicalize {}", joined.display()))?;
            if !target.starts_with(&self.root) {
                bail!("path escapes the bot's computer");
            }
        }
        Ok(joined)
    }

    pub fn list(&self, path: &str) -> Result<Vec<DirEntry>> {
        let dir = self.resolve(path)?;
        if !dir.is_dir() {
            bail!("not a directory: {path}");
        }
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            if entries.len() >= 500 {
                break;
            }
            let metadata = entry.metadata().ok();
            let relative = entry
                .path()
                .strip_prefix(&self.root)
                .unwrap_or(entry.path().as_path())
                .to_string_lossy()
                .to_string();
            entries.push(DirEntry {
                name: entry.file_name().to_string_lossy().to_string(),
                path: relative,
                kind: if entry.path().is_dir() {
                    "dir".to_owned()
                } else if entry.path().is_file() {
                    "file".to_owned()
                } else {
                    "other".to_owned()
                },
                size: metadata.and_then(|meta| meta.is_file().then_some(meta.len())),
            });
        }
        entries.sort_by(|a, b| {
            a.kind
                .cmp(&b.kind)
                .reverse()
                .then_with(|| a.name.cmp(&b.name))
        });
        Ok(entries)
    }

    pub fn read(&self, path: &str) -> Result<String> {
        let file = self.resolve(path)?;
        if !file.is_file() {
            bail!("not a file: {path}");
        }
        let metadata = std::fs::metadata(&file)?;
        if metadata.len() > MAX_READ_BYTES as u64 {
            bail!(
                "file is too large ({} bytes); limit is {MAX_READ_BYTES}",
                metadata.len()
            );
        }
        std::fs::read_to_string(&file).with_context(|| format!("read {path}"))
    }

    pub fn write(&self, path: &str, content: &str) -> Result<usize> {
        if content.len() > MAX_WRITE_BYTES {
            bail!(
                "content is too large ({} bytes); limit is {MAX_WRITE_BYTES}",
                content.len()
            );
        }
        let file = self.resolve(path)?;
        if file == self.root {
            bail!("cannot write to the workspace root");
        }
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&file, content).with_context(|| format!("write {path}"))?;
        Ok(content.len())
    }

    pub async fn run(&self, command_line: &str, allowlist: &[String]) -> Result<CommandOutput> {
        let parsed = check_command(command_line, allowlist)?;
        let mut command = Command::new(&parsed.program);
        command
            .args(&parsed.args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .env("HOME", &self.root)
            .env("LANG", "C.UTF-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let output = tokio::time::timeout(COMMAND_TIMEOUT, command.output())
            .await
            .context("command timed out")?
            .with_context(|| format!("run {}", parsed.program))?;
        let mut truncated = false;
        let mut cap = |bytes: &[u8]| -> String {
            if bytes.len() > MAX_OUTPUT_BYTES {
                truncated = true;
                String::from_utf8_lossy(&bytes[..MAX_OUTPUT_BYTES]).to_string()
            } else {
                String::from_utf8_lossy(bytes).to_string()
            }
        };
        Ok(CommandOutput {
            command: command_line.to_owned(),
            stdout: cap(&output.stdout),
            stderr: cap(&output.stderr),
            exit_code: output.status.code(),
            truncated,
        })
    }
}

/// Validate a command without a shell. Commands may only use an allowlisted
/// binary and relative paths inside the workspace.
pub fn check_command(command_line: &str, allowlist: &[String]) -> Result<ParsedCommand> {
    let command_line = command_line.trim();
    if command_line.is_empty() {
        bail!("command is empty");
    }
    if command_line.len() > 2000 {
        bail!("command is too long");
    }
    if command_line.chars().any(|ch| {
        matches!(
            ch,
            ';' | '|' | '&' | '$' | '>' | '<' | '`' | '\n' | '\r' | '\0'
        )
    }) {
        bail!("shell metacharacters are not allowed");
    }
    let parts = shell_words::split(command_line).context("parse command")?;
    let Some(program) = parts.first() else {
        bail!("command is empty");
    };
    if program.contains('/') {
        bail!("use a command name, not a path");
    }
    if !allowlist.iter().any(|allowed| allowed == program) {
        bail!(
            "command {program:?} is not in the allowlist ({})",
            allowlist.join(", ")
        );
    }
    let mut args = Vec::new();
    for arg in parts.iter().skip(1) {
        if arg.starts_with('~') {
            bail!("home-relative paths are not allowed");
        }
        let path = Path::new(arg);
        if path.is_absolute() {
            bail!("absolute paths are not allowed");
        }
        if path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        {
            bail!("'..' is not allowed");
        }
        args.push(arg.clone());
    }
    Ok(ParsedCommand {
        program: program.clone(),
        args,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowlist() -> Vec<String> {
        vec!["ls".to_owned(), "cat".to_owned(), "echo".to_owned()]
    }

    #[test]
    fn blocks_shell_metacharacters_and_paths() {
        assert!(check_command("cat file.txt", &allowlist()).is_ok());
        assert!(check_command("cat file.txt; rm -rf /", &allowlist()).is_err());
        assert!(check_command("cat /etc/passwd", &allowlist()).is_err());
        assert!(check_command("cat ../secret", &allowlist()).is_err());
        assert!(check_command("rm file.txt", &allowlist()).is_err());
        assert!(check_command("/bin/cat file.txt", &allowlist()).is_err());
    }

    #[tokio::test]
    async fn workspace_jails_paths_and_runs_allowlisted_commands() -> Result<()> {
        let dir = tempfile::tempdir()?;
        std::fs::write(dir.path().join("hello.txt"), "hi")?;
        let workspace = Workspace::new(dir.path())?;
        assert_eq!(workspace.read("hello.txt")?, "hi");
        assert!(workspace.read("../etc/passwd").is_err());
        assert!(workspace.write("../escape.txt", "no").is_err());

        let output = workspace.run("cat hello.txt", &allowlist()).await?;
        assert_eq!(output.stdout, "hi");
        assert!(workspace.run("rm hello.txt", &allowlist()).await.is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escape_is_rejected() -> Result<()> {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir()?;
        let outside = tempfile::tempdir()?;
        std::fs::write(outside.path().join("secret.txt"), "secret")?;
        symlink(outside.path(), dir.path().join("link"))?;
        let workspace = Workspace::new(dir.path())?;
        assert!(workspace.read("link/secret.txt").is_err());
        assert!(workspace.write("link/new.txt", "no").is_err());
        Ok(())
    }
}
