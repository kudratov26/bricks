use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State as AxumState},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::broadcast;

use crate::engine::Engine;
use crate::model::{Approval, Bot, Message, Run};
use crate::store::Store;
use crate::template::{TemplateRegistry, install_template};

#[derive(Clone)]
pub struct AppState {
    pub store: Arc<Store>,
    pub templates: Arc<TemplateRegistry>,
    pub tx: broadcast::Sender<()>,
    pub engine: Arc<Engine>,
}

impl AppState {
    pub fn new(
        store: Arc<Store>,
        templates: Arc<TemplateRegistry>,
        tx: broadcast::Sender<()>,
        engine: Arc<Engine>,
    ) -> Self {
        Self {
            store,
            templates,
            tx,
            engine,
        }
    }

    pub fn notify(&self) {
        let _ = self.tx.send(());
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/api/state", get(get_state))
        .route("/api/demo/run", post(run_demo))
        .route("/api/templates", get(list_templates))
        .route("/api/templates/{handle}/install", post(install_template_route))
        .route("/api/bots", get(list_bots))
        .route("/api/bots/{id}", get(get_bot))
        .route("/api/runs", get(list_runs))
        .route("/api/runs/{id}", get(get_run))
        .route("/api/approvals", get(list_approvals))
        .route("/api/approvals/{id}/approve", post(approve))
        .route("/api/approvals/{id}/reject", post(reject))
        .route("/api/outbox", get(list_outbox))
        .route(
            "/api/channels/{id}/messages",
            get(list_messages).post(post_message),
        )
        .with_state(state)
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: message.into(),
        }
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        tracing::error!(%error, "api request failed");
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: error.to_string(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

async fn health(AxumState(state): AxumState<AppState>) -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(state.store.health()?))
}

async fn get_state(
    AxumState(state): AxumState<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let snapshot = state.store.snapshot()?;
    let templates = state
        .templates
        .list()
        .iter()
        .map(|template| {
            json!({
                "handle": template.handle,
                "name": template.name,
                "title": template.title,
                "description": template.description,
                "avatar": template.avatar,
                "tools": template.tools,
                "installed": snapshot.bot_by_handle(&template.handle).is_some(),
                "memory": template.memory.len(),
                "workflows": template.workflows.len(),
                "routines": template.routines.len(),
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({
        "state": snapshot,
        "templates": templates,
        "computers_dir": state.store.computers_dir().display().to_string(),
        "provider": state.engine.provider_name(),
    })))
}

async fn list_templates(
    AxumState(state): AxumState<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let snapshot = state.store.snapshot()?;
    let templates = state
        .templates
        .list()
        .iter()
        .map(|template| {
            json!({
                "handle": template.handle,
                "name": template.name,
                "title": template.title,
                "description": template.description,
                "avatar": template.avatar,
                "tools": template.tools,
                "instructions": template.instructions,
                "installed": snapshot.bot_by_handle(&template.handle).is_some(),
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({ "templates": templates })))
}

async fn install_template_route(
    AxumState(state): AxumState<AppState>,
    Path(handle): Path<String>,
) -> ApiResult<Bot> {
    let template = state
        .templates
        .get(&handle)
        .cloned()
        .ok_or_else(|| ApiError::not_found(format!("unknown template {handle}")))?;
    let general = state
        .store
        .snapshot()?
        .channel_by_name("general")
        .map(|channel| channel.id.clone());
    let bot = install_template(&state.store, &template, general.as_deref()).map_err(|error| {
        if error.to_string().contains("already exists") {
            ApiError::conflict(error.to_string())
        } else {
            ApiError::from(error)
        }
    })?;
    if let Some(channel_id) = general {
        state.store.update(|state| {
            if let Some(channel) = state
                .channels
                .iter_mut()
                .find(|channel| channel.id == channel_id)
                && !channel.bot_ids.contains(&bot.id)
            {
                channel.bot_ids.push(bot.id.clone());
            }
        })?;
    }
    state.notify();
    Ok(Json(bot))
}

async fn list_bots(AxumState(state): AxumState<AppState>) -> ApiResult<Vec<Bot>> {
    let snapshot = state.store.snapshot()?;
    Ok(Json(snapshot.bots))
}

async fn get_bot(
    AxumState(state): AxumState<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let snapshot = state.store.snapshot()?;
    let bot = snapshot
        .bot(&id)
        .cloned()
        .or_else(|| snapshot.bot_by_handle(&id).cloned())
        .ok_or_else(|| ApiError::not_found(format!("unknown bot {id}")))?;
    let runs = snapshot
        .runs
        .iter()
        .filter(|run| run.bot_id == bot.id)
        .rev()
        .take(20)
        .cloned()
        .collect::<Vec<_>>();
    let workflows = snapshot
        .workflows
        .iter()
        .filter(|workflow| workflow.bot_id == bot.id)
        .cloned()
        .collect::<Vec<_>>();
    let routines = snapshot
        .routines
        .iter()
        .filter(|routine| routine.bot_id == bot.id)
        .cloned()
        .collect::<Vec<_>>();
    Ok(Json(json!({
        "bot": bot,
        "computer": state.store.computer_dir(&bot.id).display().to_string(),
        "runs": runs,
        "workflows": workflows,
        "routines": routines,
    })))
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    #[serde(default)]
    thread_id: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

async fn list_messages(
    AxumState(state): AxumState<AppState>,
    Path(channel_id): Path<String>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Vec<Message>> {
    let snapshot = state.store.snapshot()?;
    if snapshot.channel(&channel_id).is_none() {
        return Err(ApiError::not_found(format!("unknown channel {channel_id}")));
    }
    let mut messages = snapshot
        .messages
        .into_iter()
        .filter(|message| message.channel_id == channel_id)
        .filter(|message| match &query.thread_id {
            Some(root) => {
                message.id == *root || message.thread_id.as_deref() == Some(root.as_str())
            }
            None => true,
        })
        .collect::<Vec<_>>();
    if let Some(limit) = query.limit
        && messages.len() > limit
    {
        messages = messages.split_off(messages.len() - limit);
    }
    Ok(Json(messages))
}

#[derive(Debug, Deserialize)]
struct PostMessageRequest {
    text: String,
    #[serde(default)]
    thread_id: Option<String>,
}

async fn post_message(
    AxumState(state): AxumState<AppState>,
    Path(channel_id): Path<String>,
    Json(request): Json<PostMessageRequest>,
) -> ApiResult<Message> {
    let text = request.text.trim().to_owned();
    if text.is_empty() {
        return Err(ApiError::bad_request("message text is empty"));
    }
    if text.len() > 20_000 {
        return Err(ApiError::bad_request("message is too long"));
    }
    let snapshot = state.store.snapshot()?;
    let channel = snapshot
        .channel(&channel_id)
        .ok_or_else(|| ApiError::not_found(format!("unknown channel {channel_id}")))?;
    let thread_id = match request.thread_id {
        Some(root) => {
            let root_message = snapshot
                .messages
                .iter()
                .find(|message| message.id == root && message.channel_id == channel.id)
                .ok_or_else(|| ApiError::bad_request("thread root does not exist in this channel"))?;
            Some(
                root_message
                    .thread_id
                    .clone()
                    .unwrap_or_else(|| root_message.id.clone()),
            )
        }
        None => None,
    };
    let author = crate::model::Author::user(&snapshot.user_name);
    let message = state
        .store
        .post_message(&channel.id, thread_id.as_deref(), author, &text)?;
    match state.engine.dispatch_message(&message) {
        Ok(triggered) if !triggered.is_empty() => {
            tracing::info!(handles = ?triggered, "dispatched message to bots");
        }
        Ok(_) => {}
        Err(error) => tracing::error!(%error, "failed to dispatch message"),
    }
    state.notify();
    Ok(Json(message))
}

async fn run_demo(AxumState(state): AxumState<AppState>) -> ApiResult<serde_json::Value> {
    let message = state.engine.start_demo()?;
    Ok(Json(json!({
        "ok": true,
        "message": message,
    })))
}

#[derive(Debug, Deserialize)]
struct RunsQuery {
    #[serde(default)]
    limit: Option<usize>,
}

async fn list_runs(
    AxumState(state): AxumState<AppState>,
    Query(query): Query<RunsQuery>,
) -> ApiResult<Vec<Run>> {
    let snapshot = state.store.snapshot()?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let mut runs = snapshot.runs;
    runs.reverse();
    runs.truncate(limit);
    Ok(Json(runs))
}

async fn get_run(
    AxumState(state): AxumState<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Run> {
    let snapshot = state.store.snapshot()?;
    let run = snapshot
        .run(&id)
        .cloned()
        .ok_or_else(|| ApiError::not_found(format!("unknown run {id}")))?;
    Ok(Json(run))
}

async fn list_approvals(AxumState(state): AxumState<AppState>) -> ApiResult<Vec<Approval>> {
    let snapshot = state.store.snapshot()?;
    let mut approvals = snapshot.approvals;
    approvals.sort_by_key(|approval| {
        (
            approval.status != crate::model::ApprovalStatus::Pending,
            std::cmp::Reverse(approval.created_at),
        )
    });
    Ok(Json(approvals))
}

async fn approve(
    AxumState(state): AxumState<AppState>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    resolve_approval_route(state, id, true).await
}

async fn reject(
    AxumState(state): AxumState<AppState>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    resolve_approval_route(state, id, false).await
}

async fn resolve_approval_route(
    state: AppState,
    id: String,
    approved: bool,
) -> ApiResult<serde_json::Value> {
    let user = state.store.snapshot()?.user_name;
    let run_id = state
        .engine
        .mark_approval(&id, approved, &user)
        .map_err(|error| {
            let message = format!("{error:#}");
            if message.contains("not found") {
                ApiError::not_found(message)
            } else if message.contains("already resolved") {
                ApiError::conflict(message)
            } else {
                ApiError::from(error)
            }
        })?;
    state.engine.spawn_run(run_id.clone());
    Ok(Json(json!({
        "ok": true,
        "approved": approved,
        "run_id": run_id,
    })))
}

async fn list_outbox(
    AxumState(state): AxumState<AppState>,
) -> ApiResult<Vec<crate::model::OutboxItem>> {
    let snapshot = state.store.snapshot()?;
    Ok(Json(snapshot.outbox))
}
