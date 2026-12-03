/* Bricks workspace UI — vanilla JS, no build step. */
(() => {
  "use strict";

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

  const app = {
    snapshot: null,
    templates: [],
    provider: "mock",
    channelId: localStorage.getItem("bricks.channel") || null,
    teamId: localStorage.getItem("bricks.team") || null,
    opsTab: "review",
    modal: null,
    lastRenderedChannel: null,
    sseOpen: false,
    refreshTimer: null,
    messageCount: 0,
  };

  // ---------- formatting ----------

  const HTML_ESCAPES = {
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    '"': "&quot;",
    "'": "&#39;",
  };

  function esc(value) {
    return String(value ?? "").replace(/[&<>"']/g, (ch) => HTML_ESCAPES[ch]);
  }

  function oneLine(value) {
    return String(value ?? "").replace(/\s+/g, " ").trim();
  }

  function clip(value, max = 120) {
    const text = String(value ?? "");
    return text.length > max ? text.slice(0, max - 1) + "…" : text;
  }

  function timeAgo(value) {
    if (!value) return "";
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return "";
    const seconds = Math.max(0, (Date.now() - date.getTime()) / 1000);
    if (seconds < 45) return "just now";
    if (seconds < 3600) return `${Math.round(seconds / 60)}m ago`;
    if (seconds < 86400) return `${Math.round(seconds / 3600)}h ago`;
    if (seconds < 604800) return `${Math.round(seconds / 86400)}d ago`;
    return date.toLocaleDateString(undefined, { month: "short", day: "numeric" });
  }

  function clock(value) {
    if (!value) return "";
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return "";
    return date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  }

  function dayKey(value) {
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return "unknown";
    return `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
  }

  function dayLabel(value) {
    const date = new Date(value);
    const today = new Date();
    const yesterday = new Date();
    yesterday.setDate(today.getDate() - 1);
    if (dayKey(date) === dayKey(today)) return "Today";
    if (dayKey(date) === dayKey(yesterday)) return "Yesterday";
    return date.toLocaleDateString(undefined, {
      weekday: "short",
      month: "short",
      day: "numeric",
    });
  }

  function pretty(value) {
    try {
      return JSON.stringify(value, null, 2);
    } catch {
      return String(value);
    }
  }

  function initials(name) {
    return esc((String(name || "?").trim()[0] || "?").toUpperCase());
  }

  // ---------- markdown-lite ----------

  function inlineMarkdown(raw) {
    let text = esc(raw);
    text = text.replace(/`([^`]+)`/g, "<code>$1</code>");
    text = text.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
    text = text.replace(
      /(^|[\s(])@([a-z0-9][a-z0-9_-]*)/gi,
      '$1<span class="mention">@$2</span>'
    );
    text = text.replace(
      /(https?:\/\/[^\s<]+)/g,
      '<a href="$1" target="_blank" rel="noreferrer noopener">$1</a>'
    );
    return text;
  }

  function renderMarkdown(raw) {
    const lines = String(raw ?? "").split("\n");
    const out = [];
    let list = null;
    let inCode = false;
    let code = [];

    const closeList = () => {
      if (list) {
        out.push(`</${list}>`);
        list = null;
      }
    };

    for (const line of lines) {
      if (inCode) {
        if (line.trim().startsWith("```")) {
          out.push(`<pre><code>${esc(code.join("\n"))}</code></pre>`);
          inCode = false;
          code = [];
        } else {
          code.push(line);
        }
        continue;
      }
      if (line.trim().startsWith("```")) {
        closeList();
        inCode = true;
        code = [];
        continue;
      }
      if (!line.trim()) {
        closeList();
        continue;
      }
      const heading = line.match(/^(#{1,4})\s+(.*)$/);
      if (heading) {
        closeList();
        out.push(`<p><strong>${inlineMarkdown(heading[2])}</strong></p>`);
        continue;
      }
      const bullet = line.match(/^\s*[-*]\s+(.*)$/);
      const ordered = line.match(/^\s*\d+[.)]\s+(.*)$/);
      if (bullet || ordered) {
        const wanted = bullet ? "ul" : "ol";
        if (list !== wanted) {
          closeList();
          list = wanted;
          out.push(`<${wanted}>`);
        }
        out.push(`<li>${inlineMarkdown((bullet || ordered)[1])}</li>`);
        continue;
      }
      if (line.trim().startsWith(">")) {
        closeList();
        out.push(`<p class="quote">${inlineMarkdown(line.trim().slice(1).trim())}</p>`);
        continue;
      }
      closeList();
      out.push(`<p>${inlineMarkdown(line)}</p>`);
    }
    if (inCode && code.length) {
      out.push(`<pre><code>${esc(code.join("\n"))}</code></pre>`);
    }
    closeList();
    return out.join("");
  }

  // ---------- data helpers ----------

  const snapshot = () => app.snapshot || {};
  const channels = () => snapshot().channels || [];
  const bots = () => snapshot().bots || [];
  const teams = () => snapshot().teams || [];
  const messages = () => snapshot().messages || [];
  const runs = () => snapshot().runs || [];
  const approvals = () => snapshot().approvals || [];
  const learnings = () => snapshot().learnings || [];
  const workflows = () => snapshot().workflows || [];
  const routines = () => snapshot().routines || [];
  const outbox = () => snapshot().outbox || [];

  function currentChannel() {
    return channels().find((channel) => channel.id === app.channelId) || null;
  }

  function botById(id) {
    return bots().find((bot) => bot.id === id) || null;
  }

  function botByHandle(handle) {
    return (
      bots().find((bot) => bot.handle.toLowerCase() === String(handle).toLowerCase()) || null
    );
  }

  function channelById(id) {
    return channels().find((channel) => channel.id === id) || null;
  }

  function runById(id) {
    return runs().find((run) => run.id === id) || null;
  }

  function botAvatar(bot, size = "") {
    return `<span class="avatar ${size}">${esc(bot?.avatar || initials(bot?.name))}</span>`;
  }

  function userAvatar(size = "") {
    const name = snapshot().user_name || "You";
    return `<span class="avatar ${size}">${initials(name)}</span>`;
  }

  function currentTeam() {
    return teams().find((team) => team.id === app.teamId) || null;
  }

  function currentTeamId() {
    return currentTeam()?.id || null;
  }

  function ensureTeam() {
    if (app.teamId && currentTeam()) return;
    app.teamId = teams()[0]?.id || null;
    if (app.teamId) localStorage.setItem("bricks.team", app.teamId);
    else localStorage.removeItem("bricks.team");
  }

  function channelsForCurrentTeam() {
    const teamId = currentTeamId();
    const list = channels();
    if (!teamId) return list.filter((channel) => !channel.team_id || channel.team_id === null);
    return list.filter((channel) => channel.team_id === teamId);
  }

  function botsForCurrentTeam() {
    const teamId = currentTeamId();
    const list = bots();
    if (!teamId) return list.filter((bot) => !bot.team_id || bot.team_id === null);
    return list.filter((bot) => bot.team_id === teamId);
  }

  function ensureChannel() {
    const teamChannels = channelsForCurrentTeam();
    if (app.channelId && teamChannels.some((channel) => channel.id === app.channelId)) return;
    const general = teamChannels.find((channel) => channel.name === "general");
    app.channelId = general?.id || teamChannels[0]?.id || null;
    if (app.channelId) localStorage.setItem("bricks.channel", app.channelId);
    else localStorage.removeItem("bricks.channel");
  }

  function pendingApprovals() {
    return approvals().filter((approval) => approval.status === "pending");
  }

  function pendingLearnings() {
    return learnings().filter((learning) => learning.status === "pending");
  }

  function statusLabel(status) {
    return (
      {
        queued: "queued",
        running: "running",
        waiting_approval: "waiting",
        completed: "done",
        failed: "failed",
        cancelled: "cancelled",
      }[status] || status
    );
  }

  function statusPill(status) {
    return `<span class="status-pill ${esc(status)}">${esc(statusLabel(status))}</span>`;
  }

  function humanTool(name) {
    return (
      {
        email_send: "Send email",
        computer_read: "Read file",
        computer_write: "Write file",
        computer_list: "List files",
        computer_run: "Run command",
        memory_search: "Search memory",
        memory_save: "Save memory",
        chat_post: "Post message",
        chat_history: "Read chat",
        delegate: "Delegate task",
        web_fetch: "Fetch web page",
      }[name] || String(name || "").replace(/_/g, " ")
    );
  }

  // ---------- api ----------

  async function api(path, options = {}) {
    const request = { ...options };
    request.headers = { ...(options.headers || {}) };
    if (request.body && typeof request.body !== "string") {
      request.body = JSON.stringify(request.body);
      request.headers["content-type"] = "application/json";
    }
    const response = await fetch(path, request);
    if (!response.ok) {
      let message = `${response.status} ${response.statusText}`;
      try {
        const payload = await response.json();
        if (payload?.error) message = payload.error;
      } catch {
        /* non-JSON error */
      }
      throw new Error(message);
    }
    if (response.status === 204) return null;
    const type = response.headers.get("content-type") || "";
    return type.includes("application/json") ? response.json() : response.text();
  }

  async function refresh() {
    if (app.refreshing) {
      app.refreshQueued = true;
      return;
    }
    app.refreshing = true;
    try {
      const data = await api("/api/state");
      app.snapshot = data.state;
      app.templates = data.templates || [];
      app.provider = data.provider || "mock";
      ensureTeam();
      ensureChannel();
      renderAll();
    } catch (error) {
      if (!app.snapshot) {
        const list = $("#messageList");
        if (list) {
          list.innerHTML = `<div class="empty-state"><div class="empty-mark">!</div><h2>Could not load the workspace</h2><p>${esc(
            error.message
          )}</p></div>`;
        }
      }
      console.error(error);
    } finally {
      app.refreshing = false;
      if (app.refreshQueued) {
        app.refreshQueued = false;
        refresh();
      }
    }
  }

  function scheduleRefresh() {
    clearTimeout(app.refreshTimer);
    app.refreshTimer = setTimeout(refresh, 120);
  }

  // ---------- rendering ----------

  function renderAll() {
    if (!app.snapshot) return;
    renderSidebar();
    renderHeader();
    renderMessages();
    renderTyping();
    renderMentions();
    renderOps();
    renderModal();
  }

  function renderSidebar() {
    renderTeamSwitcher();
    const channelList = $("#channelList");
    const channel = currentChannel();
    const teamChannels = channelsForCurrentTeam();
    channelList.innerHTML = teamChannels.length
      ? teamChannels
          .map((item) => {
            const active = channel && item.id === channel.id ? "active" : "";
            const count = (item.bot_ids || []).length;
            return `<button class="channel-item ${active}" data-action="select-channel" data-id="${esc(
              item.id
            )}">
              <span class="channel-hash">#</span>
              <span>${esc(item.name)}</span>
              <span class="channel-badge">${count || ""}</span>
            </button>`;
          })
          .join("")
      : `<div class="sidebar-empty">No channels yet.${currentTeam() ? ' <button class="link" data-action="create-channel">Create one</button>' : ""}</div>`;

    const teamBots = botsForCurrentTeam();
    $("#botList").innerHTML = teamBots.length
      ? teamBots
          .map(
            (bot) => `<button class="bot-list-item" data-action="open-bot" data-id="${esc(
              bot.id
            )}" title="Open ${esc(bot.name)}">
              ${botAvatar(bot)}
              <span class="bot-list-main">
                <span class="bot-list-name">${esc(bot.name)}</span>
                <span class="bot-list-title">${esc(bot.title || "Bot")}</span>
              </span>
              ${bot.enabled ? '<span class="online-dot"></span>' : ""}
            </button>`
          )
          .join("")
      : `<div class="sidebar-empty">No teammates yet. <button class="link" data-action="create-bot">Create a bot</button></div>`;

    const pending = pendingApprovals().length;
    $("#sidebarFoot").innerHTML = `<span class="foot-dot"></span>
      <span>${esc(app.provider)} provider</span>
      <span>·</span>
      <code>${pending ? `${pending} pending` : "all clear"}</code>`;
  }

  function renderTeamSwitcher() {
    const sel = $("#teamSwitch");
    if (!sel) return;
    const current = currentTeam();
    const list = teams();
    sel.innerHTML = list.length
      ? list
          .map(
            (team) =>
              `<option value="${esc(team.id)}" ${current?.id === team.id ? "selected" : ""}>${esc(
                team.name
              )}</option>`
          )
          .join("")
      : `<option value="">No teams yet</option>`;
    sel.disabled = !list.length;

    const actions = $("#teamActions");
    if (!actions) return;
    if (!current) {
      actions.innerHTML = `<button class="btn btn-sm" style="width:100%" data-action="create-team">Create a team</button>`;
    } else {
      actions.innerHTML = `<button class="btn btn-sm btn-ghost" data-action="team-settings">Team settings</button>
        <button class="btn btn-sm btn-red" data-action="delete-team">Delete team</button>`;
    }
  }

  function renderHeader() {
    const channel = currentChannel();
    if (!channel) return;
    $("#channelName").textContent = `#${channel.name}`;
    $("#channelPurpose").textContent = channel.purpose || "";
    const memberBots = (channel.bot_ids || []).map(botById).filter(Boolean);
    $("#memberRow").innerHTML = memberBots
      .map(
        (bot) => `<button class="member-chip" data-action="open-bot" data-id="${esc(bot.id)}">
          <span class="mini-avatar">${esc(bot.avatar || initials(bot.name))}</span>
          @${esc(bot.handle)}
        </button>`
      )
      .join("");
  }

  function runChip(run) {
    if (!run) return "";
    const kind =
      run.status === "completed"
        ? "done"
        : run.status === "failed" || run.status === "cancelled"
          ? "failed"
          : run.status === "waiting_approval"
            ? "waiting"
            : "working";
    const label =
      run.status === "completed"
        ? "done"
        : run.status === "waiting_approval"
          ? "waiting"
          : run.status === "failed" || run.status === "cancelled"
            ? "failed"
            : "working";
    return `<button class="run-chip ${kind}" data-action="open-run" data-id="${esc(run.id)}" title="Open run trace">${label}</button>`;
  }

  function renderMessages() {
    const list = $("#messageList");
    if (!list) return;
    const channel = currentChannel();
    if (!channel) {
      list.innerHTML = `<div class="empty-state"><h2>No channels yet</h2><p>Seed the workspace with <code>cargo run -- seed</code>.</p></div>`;
      return;
    }

    const nearBottom =
      list.scrollHeight - list.scrollTop - list.clientHeight < 140 || list.dataset.rendered !== "1";
    const channelChanged = app.lastRenderedChannel !== channel.id;
    app.lastRenderedChannel = channel.id;

    const items = messages()
      .filter((message) => message.channel_id === channel.id)
      .sort((a, b) => new Date(a.created_at) - new Date(b.created_at));

    if (!items.length) {
      const suggestions = suggestionsFor(channel.name);
      list.innerHTML = `<div class="empty-state">
        <div class="empty-mark">#</div>
        <h2>Start the ${esc(channel.name)} thread</h2>
        <p>${esc(channel.purpose || "Bring a bot in with a mention.")}</p>
        <div class="empty-actions">
          ${suggestions
            .map(
              (text) =>
                `<button class="suggest" data-action="prefill" data-text="${esc(text)}">${esc(
                  text
                )}</button>`
            )
            .join("")}
        </div>
      </div>`;
      list.dataset.rendered = "1";
      return;
    }

    let html = '<div class="messages-inner">';
    let lastDay = "";
    for (const message of items) {
      const key = dayKey(message.created_at);
      if (key !== lastDay) {
        html += `<div class="day-divider">${esc(dayLabel(message.created_at))}</div>`;
        lastDay = key;
      }
      const kind = message.author.kind;
      const bot = kind === "bot" ? botById(message.author.id) : null;
      const run = message.run_id ? runById(message.run_id) : null;
      const avatar =
        kind === "user" ? userAvatar() : kind === "bot" ? botAvatar(bot) : botAvatar({ avatar: "B" });
      const handle = message.author.handle
        ? `<span class="message-handle">@${esc(message.author.handle)}</span>`
        : "";
      html += `<article class="message ${esc(kind)}">
        ${avatar}
        <div class="message-body">
          <div class="message-meta">
            <span class="message-author">${esc(message.author.name)}</span>
            ${handle}
            ${run ? runChip(run) : ""}
            <span class="message-time" title="${esc(message.created_at)}">${clock(
              message.created_at
            )}</span>
          </div>
          <div class="message-text">${renderMarkdown(message.text)}</div>
        </div>
      </article>`;
    }
    html += "</div>";
    list.innerHTML = html;
    list.dataset.rendered = "1";
    if (channelChanged || nearBottom) {
      requestAnimationFrame(() => {
        list.scrollTop = list.scrollHeight;
      });
    }
  }

  function suggestionsFor(name) {
    switch (name) {
      case "general":
        return [
          "@chief Give me the daily huddle: priorities, blockers, and owners.",
          "@chief Triage support and prepare the invoice batch.",
          "What is waiting on my approval?",
        ];
      case "support":
        return [
          "@support Triage the queue and tell me what is urgent.",
          "@support Draft the Helios refund reply.",
          "@support Which tickets are blocked?",
        ];
      case "finance":
        return [
          "@invoice Check the invoice batch against the POs.",
          "@invoice Which payments are on hold?",
          "@invoice Reconcile the Marlow mismatch.",
        ];
      case "sales":
        return [
          "@sales Rank December renewals by risk.",
          "@sales Draft outreach for Northwind and Helios.",
          "@sales Which renewals need a billing fix?",
        ];
      default:
        return ["@chief What should we focus on today?"];
    }
  }

  function renderTyping() {
    const bar = $("#typingBar");
    if (!bar) return;
    const channel = currentChannel();
    if (!channel) {
      bar.hidden = true;
      return;
    }
    const active = runs().filter(
      (run) =>
        run.channel_id === channel.id &&
        (run.status === "queued" || run.status === "running") &&
        run.mode !== "workflow"
    );
    if (!active.length) {
      bar.hidden = true;
      bar.innerHTML = "";
      return;
    }
    bar.hidden = false;
    const names = active
      .slice(0, 2)
      .map((run) => botById(run.bot_id)?.name || "A bot")
      .join(" and ");
    bar.innerHTML = `<span class="typing-dots"><i></i><i></i><i></i></span>
      <span>${esc(names)} ${active.length > 1 ? "are" : "is"} working${
        active.length > 2 ? ` +${active.length - 2} more` : ""
      }</span>`;
  }

  function renderMentions() {
    const bar = $("#mentionBar");
    if (!bar) return;
    const channel = currentChannel();
    if (!channel) {
      bar.innerHTML = "";
      return;
    }
    let channelBots = (channel.bot_ids || []).map(botById).filter(Boolean);
    if (!channelBots.length) channelBots = bots();
    bar.innerHTML =
      `<span class="mention-label">Mention</span>` +
      channelBots
        .map(
          (bot) => `<button class="mention-btn" data-action="mention" data-handle="${esc(
            bot.handle
          )}"><span>${esc(bot.avatar || "@")}</span>@${esc(bot.handle)}</button>`
        )
        .join("");
  }

  function renderOps() {
    const tab = app.opsTab;
    const pending = pendingApprovals().length;
    $("#opsTabs").innerHTML = `
      <button data-tab="review" class="${tab === "review" ? "active" : ""}">Review${
        pending ? `<span class="tab-count">${pending}</span>` : ""
      }</button>
      <button data-tab="activity" class="${tab === "activity" ? "active" : ""}">Activity</button>
      <button data-tab="team" class="${tab === "team" ? "active" : ""}">Team</button>`;

    const body = $("#opsBody");
    if (tab === "activity") body.innerHTML = renderActivity();
    else if (tab === "team") body.innerHTML = renderTeam();
    else body.innerHTML = renderReview();
  }

  function sectionHead(title, count) {
    return `<div class="ops-section-head"><h2>${esc(title)}</h2>${
      count ? `<span class="count">${esc(count)}</span>` : ""
    }</div>`;
  }

  function emptyOps(title, text) {
    return `<div class="ops-empty"><strong>${esc(title)}</strong>${esc(text)}</div>`;
  }

  function renderReview() {
    const pending = pendingApprovals();
    const pendingLearn = pendingLearnings();
    const recentOutbox = [...outbox()].sort(
      (a, b) => new Date(b.created_at) - new Date(a.created_at)
    );

    let html = `<div class="ops-section">
      ${sectionHead("Waiting on you", pending.length ? `${pending.length}` : "")}
      ${
        pending.length
          ? pending.map(approvalCard).join("")
          : emptyOps("Nothing waiting", "External actions pause here for a human yes.")
      }
    </div>`;

    html += `<div class="ops-section">
      ${sectionHead("Team learnings", pendingLearn.length ? `${pendingLearn.length}` : "")}
      ${
        pendingLearn.length
          ? pendingLearn.map(learningCard).join("")
          : emptyOps("No suggestions", "Shared bot learnings appear here for review.")
      }
    </div>`;

    html += `<div class="ops-section">
      ${sectionHead("Local outbox", outbox().length ? `${outbox().length}` : "")}
      ${
        recentOutbox.length
          ? `<div class="card">${recentOutbox
              .slice(0, 6)
              .map(
                (item) => `<div class="outbox-item">
                  <span class="file-icon">✉</span>
                  <div class="outbox-main">
                    <div class="outbox-subject">${esc(item.subject)}</div>
                    <div class="outbox-meta">${esc(item.to)} · ${esc(
                      botById(item.bot_id)?.name || "bot"
                    )} · ${esc(timeAgo(item.created_at))}</div>
                  </div>
                </div>`
              )
              .join("")}</div>`
          : emptyOps("Outbox empty", "Approved email_send actions land here. Delivery is simulated.")
      }
    </div>`;
    return html;
  }

  function approvalPreview(approval) {
    const args = approval.arguments || {};
    if (approval.tool === "email_send") {
      return `<dl class="kv">
          <dt>To</dt><dd>${esc(args.to || "—")}</dd>
          <dt>Subject</dt><dd>${esc(args.subject || "—")}</dd>
        </dl>
        <div class="arg-block">${esc(clip(args.body || "", 1200))}</div>`;
    }
    if (approval.tool === "computer_run") {
      return `<div class="arg-block">$ ${esc(args.command || "")}</div>`;
    }
    if (approval.tool === "web_fetch") {
      return `<div class="arg-block">${esc(args.url || "")}</div>`;
    }
    if (approval.tool === "delegate") {
      return `<dl class="kv"><dt>Bot</dt><dd>@${esc(args.bot || "—")}</dd>
        <dt>Task</dt><dd>${esc(clip(args.task || "", 500))}</dd></dl>`;
    }
    return `<div class="arg-block">${esc(clip(pretty(args), 1200))}</div>`;
  }

  function approvalCard(approval) {
    const bot = botById(approval.bot_id);
    const run = runById(approval.run_id);
    return `<article class="card approval">
      <div class="card-top">
        ${botAvatar(bot, "small")}
        <div class="card-title">${esc(humanTool(approval.tool))}
          <div class="card-sub">${esc(bot?.name || "Bot")} · ${esc(
            clip(oneLine(run?.trigger || ""), 46)
          )}</div>
        </div>
        ${statusPill("waiting_approval")}
      </div>
      <div class="card-body">${esc(approval.reason)}</div>
      ${approvalPreview(approval)}
      <div class="card-actions">
        <button class="btn btn-sm btn-green" data-action="approve" data-id="${esc(
          approval.id
        )}">Approve</button>
        <button class="btn btn-sm btn-red" data-action="reject" data-id="${esc(
          approval.id
        )}">Reject</button>
        <button class="btn btn-sm btn-ghost" data-action="open-run" data-id="${esc(
          approval.run_id
        )}">Trace</button>
      </div>
    </article>`;
  }

  function learningCard(learning) {
    const bot = botById(learning.bot_id);
    return `<article class="card learning">
      <div class="card-top">
        ${botAvatar(bot, "small")}
        <div class="card-title">Team learning
          <div class="card-sub">${esc(bot?.name || "Bot")} · ${esc(timeAgo(learning.created_at))}</div>
        </div>
      </div>
      <div class="card-body">${esc(learning.text)}</div>
      <div class="card-actions">
        <button class="btn btn-sm btn-green" data-action="approve-learning" data-id="${esc(
          learning.id
        )}">Add to memory</button>
        <button class="btn btn-sm btn-red" data-action="reject-learning" data-id="${esc(
          learning.id
        )}">Dismiss</button>
      </div>
    </article>`;
  }

  function renderActivity() {
    const recent = [...runs()]
      .sort((a, b) => new Date(b.created_at) - new Date(a.created_at))
      .slice(0, 14);
    let html = `<div class="ops-section">
      ${sectionHead("Recent runs", `${runs().length}`)}
      ${
        recent.length
          ? recent
              .map((run) => {
                const bot = botById(run.bot_id);
                return `<button class="run-item" data-action="open-run" data-id="${esc(run.id)}">
                  <div class="run-item-top">
                    ${statusPill(run.status)}
                    <span class="run-trigger">${esc(clip(oneLine(run.trigger), 80))}</span>
                  </div>
                  <div class="run-meta">
                    <span>${esc(bot?.name || "Bot")}</span><span>·</span>
                    <span>${esc(timeAgo(run.created_at))}</span><span>·</span>
                    <span>${run.steps} step${run.steps === 1 ? "" : "s"}</span>
                    ${run.mode === "workflow" ? "<span>· workflow</span>" : ""}
                  </div>
                </button>`;
              })
              .join("")
          : emptyOps("No runs yet", "Mention a bot or run the demo.")
      }
    </div>`;

    html += `<div class="ops-section">
      ${sectionHead("Workflows", `${workflows().length}`)}
      ${
        workflows().length
          ? workflows().map(workflowCard).join("")
          : emptyOps("No workflows", "Record one from any run trace.")
      }
    </div>`;

    html += `<div class="ops-section">
      ${sectionHead("Routines", `${routines().length}`)}
      ${
        routines().length
          ? routines().map(routineCard).join("")
          : emptyOps("No routines", "Install a template with a routine.")
      }
    </div>`;
    return html;
  }

  function workflowCard(workflow) {
    const bot = botById(workflow.bot_id);
    return `<div class="automation-item">
      <div class="automation-top">
        <span class="file-icon">↻</span>
        <span class="automation-name">${esc(workflow.name)}</span>
        <span class="chip">${workflow.steps.length} steps</span>
      </div>
      <div class="automation-sub">${esc(bot?.name || "Bot")} · ${esc(
        workflow.description || "Replayable tool sequence"
      )}</div>
      <div class="automation-actions">
        <button class="btn btn-sm" data-action="run-workflow" data-id="${esc(
          workflow.id
        )}">Run</button>
        <button class="btn btn-sm btn-ghost" data-action="open-bot" data-id="${esc(
          workflow.bot_id
        )}" data-tab="automation">Open bot</button>
      </div>
    </div>`;
  }

  function routineCard(routine) {
    const channel = channelById(routine.channel_id);
    return `<div class="automation-item">
      <div class="automation-top">
        <button class="switch ${routine.enabled ? "on" : ""}" data-action="toggle-routine" data-id="${esc(
          routine.id
        )}" title="${routine.enabled ? "Disable" : "Enable"} routine"></button>
        <span class="automation-name">${esc(routine.name)}</span>
      </div>
      <div class="automation-sub">${esc(routine.schedule)} · #${esc(
        channel?.name || "unknown"
      )}${routine.last_run_at ? ` · ran ${esc(timeAgo(routine.last_run_at))}` : ""}</div>
      <div class="automation-actions">
        <button class="btn btn-sm" data-action="run-routine" data-id="${esc(
          routine.id
        )}">Run now</button>
        <button class="btn btn-sm btn-ghost" data-action="open-bot" data-id="${esc(
          routine.bot_id
        )}" data-tab="automation">Open bot</button>
      </div>
    </div>`;
  }

  function renderTeam() {
    const teamBots = botsForCurrentTeam();
    let html = `<div class="ops-section">
      ${sectionHead(currentTeam()?.name || "Your team", `${teamBots.length}`)}
      ${teamBots
        .map((bot) => {
          const memory = (bot.memory || []).length;
          const workflowsCount = workflows().filter((item) => item.bot_id === bot.id).length;
          const routinesCount = routines().filter((item) => item.bot_id === bot.id).length;
          return `<button class="team-card" data-action="open-bot" data-id="${esc(bot.id)}">
            ${botAvatar(bot, "small")}
            <span class="team-card-main">
              <span class="team-card-name">${esc(bot.name)}</span>
              <span class="team-card-title">@${esc(bot.handle)} · ${esc(bot.title)}</span>
              <span class="team-card-foot">
                <span>${esc(bot.tools?.length || 0)} tools</span>
                <span>${memory} memories</span>
                <span>${routinesCount} routines</span>
                <span>${workflowsCount} workflows</span>
              </span>
            </span>
          </button>`;
        })
        .join("")}
      <button class="btn" style="width:100%;margin-top:4px" data-action="create-bot">Create a bot</button>
      <button class="btn btn-ghost" style="width:100%;margin-top:4px" data-action="open-templates">Install a template</button>
    </div>`;
    html += `<div class="ops-section">
      ${sectionHead("How Bricks works", "")}
      <div class="card-body" style="margin:0">
        Mention a bot to start a run. It reads its own computer, calls tools, and pauses
        for a human yes before external actions. Shared learnings and replayable
        workflows stay reviewable.
      </div>
    </div>`;
    return html;
  }

  // ---------- modals ----------

  function openModal(modal) {
    app.modal = modal;
    document.body.classList.add("modal-open");
    renderModal();
  }

  function closeModal() {
    app.modal = null;
    document.body.classList.remove("modal-open");
    const root = $("#modalRoot");
    if (root) root.innerHTML = "";
  }

  function renderModal() {
    const root = $("#modalRoot");
    if (!root) return;
    if (!app.modal) {
      root.innerHTML = "";
      return;
    }
    let content = "";
    switch (app.modal.type) {
      case "demo":
        content = demoModal();
        break;
      case "bot":
        content = botModal();
        break;
      case "run":
        content = runModal();
        break;
      case "templates":
        content = templatesModal();
        break;
      case "create-team":
        content = createTeamModal();
        break;
      case "create-bot":
        content = createBotModal();
        break;
      case "create-channel":
        content = createChannelModal();
        break;
      case "team-settings":
        content = teamSettingsModal();
        break;
      default:
        content = "";
    }
    root.innerHTML = content
      ? `<div class="modal-backdrop" data-action="close-modal">${content}</div>`
      : "";
  }

  function modalCloseButton() {
    return `<button class="icon-btn" data-action="close-modal" aria-label="Close">×</button>`;
  }

  // ----- bot modal -----

  async function openBot(id, tab = "profile") {
    openModal({ type: "bot", id, tab, loading: true });
    try {
      const [detail, computer] = await Promise.all([
        api(`/api/bots/${encodeURIComponent(id)}`),
        api(`/api/bots/${encodeURIComponent(id)}/computer?path=.`),
      ]);
      if (!app.modal || app.modal.type !== "bot" || app.modal.id !== id) return;
      app.modal.detail = detail;
      app.modal.path = computer.path || ".";
      app.modal.entries = computer.entries || [];
      app.modal.file = null;
      app.modal.content = "";
      app.modal.loading = false;
      renderModal();
    } catch (error) {
      if (app.modal?.type === "bot") {
        app.modal.loading = false;
        app.modal.error = error.message;
        renderModal();
      }
    }
  }

  function botModal() {
    const modal = app.modal;
    if (modal.loading) {
      return modalShell("Bot", `<div class="loading-state">Loading the bot…</div>`);
    }
    if (modal.error) {
      return modalShell("Bot", `<div class="result-box error">${esc(modal.error)}</div>`);
    }
    const detail = modal.detail;
    const bot = botById(detail.bot.id) || detail.bot;
    const fresh = {
      ...detail,
      bot,
      routines: routines().filter((item) => item.bot_id === bot.id),
      workflows: workflows().filter((item) => item.bot_id === bot.id),
    };
    const tabs = ["profile", "computer", "memory", "automation"];
    const labels = {
      profile: "Profile",
      computer: "Computer",
      memory: `Memory${bot.memory?.length ? ` (${bot.memory.length})` : ""}`,
      automation: "Automation",
    };
    let body = "";
    if (modal.tab === "computer") body = botComputer(fresh, modal);
    else if (modal.tab === "memory") body = botMemory(bot);
    else if (modal.tab === "automation") body = botAutomation(fresh);
    else body = botProfile(bot);

    return `<section class="modal wide" data-modal="bot">
      <header class="modal-head">
        ${botAvatar(bot, "large")}
        <div class="modal-head-main">
          <h2>${esc(bot.name)}</h2>
          <p>@${esc(bot.handle)} · ${esc(bot.title)} · ${esc(
            bot.owner || snapshot().user_name || "team"
          )}'s teammate</p>
        </div>
        ${modalCloseButton()}
      </header>
      <div class="modal-tabs">
        ${tabs
          .map(
            (tab) =>
              `<button data-action="bot-tab" data-tab="${tab}" class="${
                modal.tab === tab ? "active" : ""
              }">${esc(labels[tab])}</button>`
          )
          .join("")}
      </div>
      <div class="modal-body">${body}</div>
      <footer class="modal-foot">
        <button class="btn btn-red" style="margin-right:auto" data-action="delete-bot" data-id="${esc(bot.id)}">Delete bot</button>
        <button class="btn btn-ghost" data-action="close-modal">Close</button>
      </footer>
    </section>`;
  }

  function botProfile(bot) {
    return `<div class="bot-hero">
        <div>
          <h3>${esc(bot.description || bot.title)}</h3>
          <p>${esc(bot.shared ? "Shared with the team" : "Private to you")} · ${
            bot.enabled ? "enabled" : "disabled"
          }</p>
        </div>
      </div>
      <div class="detail-block">
        <h4>Operating instructions</h4>
        <div class="prose">${esc(bot.instructions || "No instructions.")}</div>
      </div>
      <div class="detail-block">
        <h4>Tools</h4>
        <div class="chip-row">${(bot.tools || [])
          .map((tool) => `<span class="chip accent">${esc(tool)}</span>`)
          .join("")}</div>
      </div>
      <div class="detail-block">
        <h4>Policy</h4>
        <div class="policy-row"><code>default</code><span class="decision ${esc(
          bot.policy?.default || "allow"
        )}">${esc(bot.policy?.default || "allow")}</span></div>
        ${(bot.policy?.rules || [])
          .map(
            (rule) =>
              `<div class="policy-row"><code>${esc(rule.tool)}</code><span class="decision ${esc(
                rule.decision
              )}">${esc(rule.decision)}</span></div>`
          )
          .join("")}
      </div>
      <div class="detail-block">
        <h4>Computer</h4>
        <p>${esc(bot.handle)} has a private directory on this machine. Open the Computer tab to browse it.</p>
      </div>`;
  }

  function botComputer(detail, modal) {
    let body = `<div class="computer-path"><span class="root">~/${esc(
      detail.bot.handle
    )}</span><span>/</span><span>${esc(modal.path === "." ? "" : modal.path)}</span></div>`;
    if (modal.file) {
      body += `<div class="file-view-head">
        <span>${esc(modal.file)}</span>
        <button class="btn btn-sm btn-ghost" data-action="computer-back">Back to files</button>
      </div>
      <pre class="file-view">${esc(modal.content)}</pre>`;
      return body;
    }
    if (modal.path !== ".") {
      body += `<div style="margin-bottom:6px"><button class="btn btn-sm btn-ghost" data-action="computer-up" data-path="${esc(
        modal.path
      )}">← Up</button></div>`;
    }
    if (!modal.entries?.length) {
      body += emptyOps("Empty folder", "The bot has not written here yet.");
    } else {
      body += modal.entries
        .map(
          (entry) =>
            `<button class="file-row" data-action="${
              entry.kind === "dir" ? "computer-dir" : "computer-file"
            }" data-path="${esc(entry.path)}">
              <span class="file-icon">${entry.kind === "dir" ? "▸" : "·"}</span>
              <span>${esc(entry.name)}${entry.kind === "dir" ? "/" : ""}</span>
              <span class="file-size">${
                entry.size != null ? `${Math.max(1, Math.round(entry.size / 1024))} KB` : ""
              }</span>
            </button>`
        )
        .join("");
    }
    return body;
  }

  function botMemory(bot) {
    const memory = bot.memory || [];
    if (!memory.length) return emptyOps("No memory yet", "Approved learnings and notes appear here.");
    return memory
      .slice()
      .reverse()
      .map(
        (item) => `<div class="memory-item">
          <div class="memory-text">${esc(item.text)}</div>
          <div class="memory-meta">
            <span class="chip">${esc(item.kind)}</span>
            <span>${esc(item.source || "memory")}</span>
            ${item.shared ? '<span class="chip accent">shared</span>' : ""}
          </div>
        </div>`
      )
      .join("");
  }

  function botAutomation(detail) {
    let html = "";
    if (detail.routines?.length) {
      html += `<div class="detail-block"><h4>Routines</h4>${detail.routines
        .map(routineCard)
        .join("")}</div>`;
    } else {
      html += `<div class="detail-block"><h4>Routines</h4>${emptyOps(
        "No routines",
        "Add one to the bot template."
      )}</div>`;
    }
    if (detail.workflows?.length) {
      html += `<div class="detail-block"><h4>Workflows</h4>${detail.workflows
        .map(workflowCard)
        .join("")}</div>`;
    } else {
      html += `<div class="detail-block"><h4>Workflows</h4>${emptyOps(
        "No workflows",
        "Record one from a run trace."
      )}</div>`;
    }
    return html;
  }

  // ----- run modal -----

  async function openRun(id) {
    openModal({ type: "run", id, loading: true });
    try {
      const run = await api(`/api/runs/${encodeURIComponent(id)}`);
      if (!app.modal || app.modal.type !== "run" || app.modal.id !== id) return;
      app.modal.run = run;
      app.modal.loading = false;
      renderModal();
    } catch (error) {
      if (app.modal?.type === "run") {
        app.modal.loading = false;
        app.modal.error = error.message;
        renderModal();
      }
    }
  }

  function runModal() {
    const modal = app.modal;
    if (modal.loading) return modalShell("Run trace", `<div class="loading-state">Loading run…</div>`);
    if (modal.error || !modal.run) {
      return modalShell(
        "Run trace",
        `<div class="result-box error">${esc(modal.error || "Run not found")}</div>`
      );
    }
    const cached = modal.run;
    const freshRun = runById(cached.id);
    if (freshRun) modal.run = freshRun;
    const run = modal.run;
    const bot = botById(run.bot_id);
    const events = (run.events || []).slice().sort((a, b) => a.seq - b.seq);
    const toolCalls = run.tool_calls || [];
    const result = run.error
      ? `<div class="result-box error">${esc(run.error)}</div>`
      : run.result
        ? `<div class="result-box">${renderMarkdown(run.result)}</div>`
        : "";

    return `<section class="modal wide" data-modal="run">
      <header class="modal-head">
        ${botAvatar(bot, "large")}
        <div class="modal-head-main">
          <h2>${esc(bot?.name || "Run")} run</h2>
          <p>${esc(run.id)} · ${esc(timeAgo(run.created_at))} · ${run.steps} model step${
            run.steps === 1 ? "" : "s"
          }</p>
        </div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <div class="run-hero">
          <div class="run-hero-main">
            <h3>${esc(oneLine(run.trigger))}</h3>
            <p>${esc(run.mode)} mode · ${toolCalls.length} tool call${
              toolCalls.length === 1 ? "" : "s"
            } · ${events.length} trace events</p>
          </div>
          ${statusPill(run.status)}
        </div>
        ${result}
        ${
          toolCalls.length
            ? `<div class="detail-block"><h4>Tool calls</h4><div class="chip-row">${toolCalls
                .map((call) => `<span class="chip">${esc(call.name)}</span>`)
                .join("")}</div></div>`
            : ""
        }
        <div class="detail-block">
          <h4>Trace</h4>
          <div class="timeline">
            ${events
              .map(
                (event) => `<div class="timeline-item ${esc(event.kind)}">
                  <div class="timeline-top">
                    <span class="timeline-title">${esc(event.title)}</span>
                    <span class="timeline-kind">${esc(event.kind)}</span>
                    <span class="timeline-time">${esc(clock(event.at))}</span>
                  </div>
                  ${
                    event.detail && Object.keys(event.detail).length
                      ? `<details><summary>detail</summary><pre>${esc(
                          pretty(event.detail)
                        )}</pre></details>`
                      : ""
                  }
                </div>`
              )
              .join("")}
          </div>
        </div>
      </div>
      <footer class="modal-foot">
        <button class="btn btn-ghost" data-action="close-modal">Close</button>
        ${
          bot
            ? `<button class="btn" data-action="open-bot" data-id="${esc(
                bot.id
              )}">Open bot</button>`
            : ""
        }
        ${
          toolCalls.length
            ? `<button class="btn btn-accent" data-action="save-workflow" data-id="${esc(
                run.id
              )}">Save as workflow</button>`
            : ""
        }
      </footer>
    </section>`;
  }

  function modalShell(title, body) {
    return `<section class="modal">
      <header class="modal-head">
        <div class="modal-head-main"><h2>${esc(title)}</h2></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">${body}</div>
      <footer class="modal-foot"><button class="btn btn-ghost" data-action="close-modal">Close</button></footer>
    </section>`;
  }

  // ----- templates modal -----

  // ----- creation / management modals -----

  function createTeamModal() {
    return `<section class="modal">
      <header class="modal-head">
        <div class="modal-head-main"><h2>Create a team</h2><p>Teams group your bots and channels.</p></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <label class="field"><span>Team name</span><input id="ctName" type="text" placeholder="e.g. Finance" autocomplete="off"></label>
        <label class="field"><span>Description <span class="muted">(optional)</span></span><input id="ctDesc" type="text" placeholder="What this team does"></label>
      </div>
      <footer class="modal-foot">
        <button class="btn btn-ghost" data-action="close-modal">Cancel</button>
        <button class="btn btn-accent" data-action="submit-create-team">Create team</button>
      </footer>
    </section>`;
  }

  function createChannelModal() {
    return `<section class="modal">
      <header class="modal-head">
        <div class="modal-head-main"><h2>New channel</h2><p>Add a channel to ${esc(currentTeam()?.name || "this team")}.</p></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <label class="field"><span>Channel name</span><input id="ccName" type="text" placeholder="e.g. triage" autocomplete="off"></label>
        <label class="field"><span>Purpose <span class="muted">(optional)</span></span><input id="ccPurpose" type="text" placeholder="What this channel is for"></label>
      </div>
      <footer class="modal-foot">
        <button class="btn btn-ghost" data-action="close-modal">Cancel</button>
        <button class="btn btn-accent" data-action="submit-create-channel">Create channel</button>
      </footer>
    </section>`;
  }

  function createBotModal() {
    return `<section class="modal">
      <header class="modal-head">
        <div class="modal-head-main"><h2>Create a bot</h2><p>A specialist teammate with its own computer.</p></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <label class="field"><span>Name</span><input id="cbName" type="text" placeholder="e.g. Support Bot" autocomplete="off"></label>
        <label class="field"><span>Handle <span class="muted">(optional, @name)</span></span><input id="cbHandle" type="text" placeholder="support" autocomplete="off"></label>
        <label class="field"><span>Title <span class="muted">(optional)</span></span><input id="cbTitle" type="text" placeholder="Customer support"></label>
        <label class="field"><span>Avatar emoji <span class="muted">(optional)</span></span><input id="cbAvatar" type="text" placeholder="🤖" maxlength="4"></label>
        <label class="field"><span>Instructions <span class="muted">(optional)</span></span><textarea id="cbInstructions" rows="4" placeholder="How this bot should work…"></textarea></label>
        ${currentTeam() ? `<p class="muted" style="margin:0;font-size:11px">Creating in ${esc(currentTeam().name)}. The bot gets its own private computer.</p>` : `<p class="muted" style="margin:0;font-size:11px">No team selected. Create a team first, or create this bot unaffiliated.</p>`}
      </div>
      <footer class="modal-foot">
        <button class="btn btn-ghost" data-action="close-modal">Cancel</button>
        <button class="btn btn-accent" data-action="submit-create-bot">Create bot</button>
      </footer>
    </section>`;
  }

  function teamSettingsModal() {
    const team = currentTeam();
    if (!team) return modalShell("Team", `<div class="result-box">No team selected.</div>`);
    return `<section class="modal">
      <header class="modal-head">
        <div class="modal-head-main"><h2>Team settings</h2><p>${esc(team.id)}</p></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <label class="field"><span>Team name</span><input id="tsName" type="text" value="${esc(team.name)}"></label>
        <label class="field"><span>Description</span><input id="tsDesc" type="text" value="${esc(team.description || "")}"></label>
      </div>
      <footer class="modal-foot">
        <button class="btn btn-red" style="margin-right:auto" data-action="delete-team">Delete team</button>
        <button class="btn btn-ghost" data-action="close-modal">Cancel</button>
        <button class="btn btn-accent" data-action="submit-team-settings">Save</button>
      </footer>
    </section>`;
  }

  // ----- creation / management actions -----

  async function createTeam() {
    const name = ($("#ctName")?.value || "").trim();
    const description = ($("#ctDesc")?.value || "").trim();
    if (!name) { toast("Team name is required", "error"); return; }
    const team = await api("/api/teams", { method: "POST", body: { name, description } });
    app.teamId = team.id;
    localStorage.setItem("bricks.team", team.id);
    app.channelId = null;
    toast(`Created team ${team.name}`, "success");
    closeModal();
    await refresh();
  }

  async function createChannel() {
    const name = ($("#ccName")?.value || "").trim();
    const purpose = ($("#ccPurpose")?.value || "").trim();
    if (!name) { toast("Channel name is required", "error"); return; }
    const channel = await api("/api/channels", {
      method: "POST",
      body: { name, purpose, team_id: currentTeamId() },
    });
    app.channelId = channel.id;
    localStorage.setItem("bricks.channel", channel.id);
    toast(`Created #${channel.name}`, "success");
    closeModal();
    await refresh();
  }

  async function createBot() {
    const name = ($("#cbName")?.value || "").trim();
    if (!name) { toast("Bot name is required", "error"); return; }
    const handle = ($("#cbHandle")?.value || "").trim();
    const body = {
      name,
      title: ($("#cbTitle")?.value || "").trim(),
      instructions: ($("#cbInstructions")?.value || ""),
      team_id: currentTeamId(),
    };
    if (handle) body.handle = handle;
    const avatar = ($("#cbAvatar")?.value || "").trim();
    if (avatar) body.avatar = avatar;
    const bot = await api("/api/bots", { method: "POST", body });
    toast(`Created @${bot.handle}`, "success");
    closeModal();
    await refresh();
    openBot(bot.id, "profile");
  }

  async function saveTeamSettings() {
    const team = currentTeam();
    if (!team) return;
    const name = ($("#tsName")?.value || "").trim();
    const description = ($("#tsDesc")?.value || "").trim();
    if (!name) { toast("Team name is required", "error"); return; }
    await api(`/api/teams/${encodeURIComponent(team.id)}`, { method: "PATCH", body: { name, description } });
    toast("Team updated", "success");
    closeModal();
    await refresh();
  }

  async function deleteTeam() {
    const team = currentTeam();
    if (!team) return;
    const ok = window.confirm(`Delete team "${team.name}"?\n\nThis deletes its channels, messages, bots, and their computers. This cannot be undone.`);
    if (!ok) return;
    await api(`/api/teams/${encodeURIComponent(team.id)}`, { method: "DELETE" });
    app.teamId = null;
    app.channelId = null;
    localStorage.removeItem("bricks.team");
    localStorage.removeItem("bricks.channel");
    toast(`Deleted team ${team.name}`, "success");
    closeModal();
    await refresh();
  }

  async function deleteBot(id) {
    const bot = botById(id) || bots().find((b) => b.id === id);
    const name = bot?.name || "this bot";
    const ok = window.confirm(`Delete bot "${name}"?\n\nThis removes it, its memory, automation, and its private computer. This cannot be undone.`);
    if (!ok) return;
    await api(`/api/bots/${encodeURIComponent(id)}`, { method: "DELETE" });
    toast(`Deleted ${name}`, "success");
    closeModal();
    await refresh();
  }

  function openTemplates() {
    openModal({ type: "templates" });
  }

  function templatesModal() {
    const cards = app.templates
      .map(
        (template) => `<article class="template-card">
          <div class="template-top">
            <span class="avatar">${esc(template.avatar || "🧩")}</span>
            <div>
              <h3>${esc(template.name)}</h3>
              <p>@${esc(template.handle)} · ${esc(template.title)}</p>
            </div>
          </div>
          <div class="template-desc">${esc(template.description)}</div>
          <div class="template-foot">
            <span class="chip">${esc(template.tools?.length || 0)} tools</span>
            ${
              template.installed
                ? `<span class="chip" style="margin-left:auto">Installed</span>`
                : `<button class="btn btn-sm btn-accent" style="margin-left:auto" data-action="install-template" data-handle="${esc(
                    template.handle
                  )}">Install</button>`
            }
          </div>
        </article>`
      )
      .join("");
    return `<section class="modal wide">
      <header class="modal-head">
        <div class="modal-head-main">
          <h2>Templates</h2>
          <p>Recipes with instructions, tools, policy, memory, files, routines, and workflows.</p>
        </div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <div class="template-grid">${cards || emptyOps("No templates", "The registry is empty.")}</div>
      </div>
      <footer class="modal-foot"><button class="btn btn-ghost" data-action="close-modal">Close</button></footer>
    </section>`;
  }

  // ----- demo modal -----

  function latestDemoMessage() {
    const list = messages().filter(
      (message) =>
        message.author?.kind === "user" &&
        typeof message.text === "string" &&
        message.text.includes("Good morning! Please triage")
    );
    return list.length ? list[list.length - 1] : null;
  }

  function demoFacts() {
    const message = latestDemoMessage();
    if (!message) {
      return {
        message: null,
        runs: [],
        chiefRun: null,
        childRuns: [],
        approvals: [],
        outbox: [],
        learning: null,
        reports: 0,
      };
    }
    const since = new Date(message.created_at).getTime() - 1500;
    const recentRuns = runs().filter((run) => new Date(run.created_at).getTime() >= since);
    const runIds = new Set(recentRuns.map((run) => run.id));
    const chiefRun =
      recentRuns.find((run) => botById(run.bot_id)?.handle === "chief") || null;
    const childRuns = recentRuns.filter((run) => run.parent_run_id && runIds.has(run.parent_run_id));
    const demoApprovals = approvals().filter((approval) => runIds.has(approval.run_id));
    const childBotIds = new Set(childRuns.map((run) => run.bot_id));
    const demoOutbox = outbox().filter(
      (item) =>
        childBotIds.has(item.bot_id) && new Date(item.created_at).getTime() >= since
    );
    const learning =
      learnings()
        .filter((item) => new Date(item.created_at).getTime() >= since)
        .slice(-1)[0] || null;
    const reports = childRuns.filter((run) =>
      (run.tool_calls || []).some((call) => call.name === "computer_write")
    ).length;
    return {
      message,
      runs: recentRuns,
      chiefRun,
      childRuns,
      approvals: demoApprovals,
      outbox: demoOutbox,
      learning,
      reports,
    };
  }

  function demoModal() {
    const facts = demoFacts();
    const pending = facts.approvals.filter((approval) => approval.status === "pending").length;
    const approved = facts.approvals.filter((approval) => approval.status === "approved").length;
    const rejected = facts.approvals.filter((approval) => approval.status === "rejected").length;
    const complete = facts.outbox.length >= 2;
    const started = Boolean(facts.message);
    const learningDone = Boolean(facts.learning);
    const chiefDone = facts.chiefRun?.status === "completed" || learningDone;
    const delegated = facts.childRuns.length >= 2;
    const reportsDone = facts.reports >= 2;
    const approvalDone = approved >= 2 || complete;
    const outboxDone = complete;

    const steps = [
      {
        title: "Request reaches the chief",
        detail: "You ask @chief for the support triage and invoice batch.",
        state: started ? "done" : "active",
      },
      {
        title: "The chief checks memory and plans",
        detail: facts.learning
          ? "It searched team memory and left one learning for your review."
          : "It reads standing priorities before handing out work.",
        state: chiefDone ? "done" : facts.chiefRun ? "active" : "pending",
      },
      {
        title: "Specialists take their queues",
        detail: delegated
          ? `${facts.childRuns.length} delegated runs: support and invoice.`
          : "The chief delegates to @support and @invoice with concrete artifacts.",
        state: delegated
          ? "done"
          : facts.chiefRun?.status === "running" || facts.chiefRun?.status === "waiting_approval"
            ? "active"
            : "pending",
      },
      {
        title: "Reports land in their computers",
        detail: reportsDone
          ? "Both bots wrote reports into their own workspaces."
          : "Each bot reads its source files and writes a report to its private computer.",
        state: reportsDone ? "done" : facts.childRuns.length ? "active" : "pending",
      },
      {
        title: "External email pauses for you",
        detail:
          rejected > 0
            ? `${rejected} email action${rejected === 1 ? " was" : "s were"} rejected and stayed unsent.`
            : pending > 0
              ? `${pending} email summary${pending === 1 ? "" : "ies"} waiting in Review.`
              : approvalDone
                ? "Both external email actions were approved by a human."
                : "Nothing leaves the workspace without a human yes.",
        state: approvalDone ? "done" : pending > 0 ? "active" : "pending",
      },
      {
        title: "The outbox is filled, not the internet",
        detail: outboxDone
          ? "Both approvals landed in the local outbox. Delivery is simulated in this build."
          : "Approved actions become inspectable outbox items.",
        state: outboxDone ? "done" : approved >= 2 ? "active" : "pending",
      },
    ];

    const nextState = steps.find((step) => step.state !== "done");
    const stepHtml = steps
      .map(
        (step, index) => `<div class="demo-step ${step.state}">
          <div class="step-mark">${step.state === "done" ? "✓" : index + 1}</div>
          <div class="step-main">
            <strong>${esc(step.title)}</strong>
            <p>${esc(step.detail)}</p>
          </div>
        </div>`
      )
      .join("");

    const approveLabel =
      pending > 0
        ? `Approve all ${pending} external action${pending === 1 ? "" : "s"}`
        : complete
          ? "Demo complete"
          : "No approvals waiting";

    return `<section class="demo-modal">
      <header class="demo-head">
        ${modalCloseButton()}
        <div class="demo-eyebrow">Guided demo</div>
        <h2>One request. Two specialists.<br>No surprises.</h2>
        <p>
          Watch a chief-of-staff bot delegate to support and invoice. Every file stays
          in its own computer, every external email waits for you, and every step is
          visible in a run trace.
        </p>
      </header>
      <div class="demo-body">
        <div class="demo-steps">${stepHtml}</div>
        <div class="demo-summary">
          <div class="demo-stat"><strong>${facts.childRuns.length}</strong><span>delegated runs</span></div>
          <div class="demo-stat"><strong>${facts.reports}</strong><span>reports written</span></div>
          <div class="demo-stat"><strong>${pending}</strong><span>waiting approvals</span></div>
          <div class="demo-stat"><strong>${facts.outbox.length}</strong><span>outbox items</span></div>
        </div>
        <div class="demo-actions">
          ${
            pending > 0
              ? `<button class="btn btn-accent" data-action="demo-approve">${esc(
                  approveLabel
                )}</button>`
              : complete
                ? `<button class="btn btn-green" data-action="demo-outbox">View local outbox</button>`
                : `<button class="btn" data-action="demo-refresh">Refresh status</button>`
          }
          <button class="btn btn-ghost" data-action="demo-run-again">Run demo again</button>
          <span class="spacer"></span>
          <button class="btn btn-ghost" data-action="close-modal">Close</button>
        </div>
        <div class="demo-note">
          ${
            nextState
              ? `Next: ${esc(nextState.title)}.`
              : "Everything in this demo ran locally. No real email was sent."
          }
          ${facts.learning?.status === "pending" ? " One team learning is also waiting in Review." : ""}
        </div>
      </div>
    </section>`;
  }

  async function openDemo() {
    const facts = demoFacts();
    const complete = facts.outbox.length >= 2;
    if (!facts.message || complete) {
      try {
        await api("/api/demo/run", { method: "POST" });
        await refresh();
      } catch (error) {
        toast(error.message, "error");
        return;
      }
    }
    openModal({ type: "demo" });
  }

  // ---------- actions ----------

  async function approveOne(id, approved) {
    await api(`/api/approvals/${encodeURIComponent(id)}/${approved ? "approve" : "reject"}`, {
      method: "POST",
    });
    toast(approved ? "Action approved" : "Action rejected", approved ? "success" : "");
    await refresh();
  }

  async function approveAll() {
    const pending = pendingApprovals();
    if (!pending.length) {
      toast("Nothing is waiting");
      return;
    }
    for (const approval of pending) {
      await api(`/api/approvals/${encodeURIComponent(approval.id)}/approve`, {
        method: "POST",
      });
    }
    toast(`${pending.length} action${pending.length === 1 ? "" : "s"} approved`, "success");
    await refresh();
  }

  async function learningAction(id, approved) {
    await api(`/api/learnings/${encodeURIComponent(id)}/${approved ? "approve" : "reject"}`, {
      method: "POST",
    });
    toast(approved ? "Learning added to memory" : "Learning dismissed", approved ? "success" : "");
    await refresh();
  }

  async function installTemplate(handle) {
    await api(`/api/templates/${encodeURIComponent(handle)}/install`, {
      method: "POST",
      body: { team_id: currentTeamId() },
    });
    toast(`Installed @${handle}`, "success");
    await refresh();
  }

  async function toggleRoutine(id) {
    const routine = routines().find((item) => item.id === id);
    if (!routine) return;
    await api(`/api/routines/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body: { enabled: !routine.enabled },
    });
    toast(`${routine.name} ${routine.enabled ? "disabled" : "enabled"}`);
    await refresh();
  }

  async function runRoutine(id) {
    const run = await api(`/api/routines/${encodeURIComponent(id)}/run`, { method: "POST" });
    toast("Routine started", "success");
    await refresh();
    await openRun(run.id);
  }

  async function runWorkflow(id) {
    const run = await api(`/api/workflows/${encodeURIComponent(id)}/run`, {
      method: "POST",
      body: { channel_id: app.channelId || undefined },
    });
    toast("Workflow started", "success");
    await refresh();
    await openRun(run.id);
  }

  async function saveWorkflow(runId) {
    const run = runById(runId) || app.modal?.run;
    const fallback = `Replay ${clip(oneLine(run?.trigger || "run"), 40)}`;
    const name = window.prompt("Name this workflow", fallback);
    if (!name) return;
    const workflow = await api("/api/workflows", {
      method: "POST",
      body: {
        run_id: runId,
        name,
        description: "Recorded from a completed trace in the Bricks UI.",
      },
    });
    toast(`Saved workflow “${workflow.name}”`, "success");
    closeModal();
    app.opsTab = "activity";
    await refresh();
  }

  async function loadComputerDir(path) {
    if (!app.modal || app.modal.type !== "bot") return;
    const data = await api(
      `/api/bots/${encodeURIComponent(app.modal.id)}/computer?path=${encodeURIComponent(path)}`
    );
    app.modal.path = data.path || ".";
    app.modal.entries = data.entries || [];
    app.modal.file = null;
    app.modal.content = "";
    renderModal();
  }

  async function loadComputerFile(path) {
    if (!app.modal || app.modal.type !== "bot") return;
    const data = await api(
      `/api/bots/${encodeURIComponent(app.modal.id)}/computer/file?path=${encodeURIComponent(path)}`
    );
    app.modal.file = data.path;
    app.modal.content = data.content;
    renderModal();
  }

  async function sendMessage() {
    const input = $("#composerInput");
    const text = input.value.trim();
    if (!text || !app.channelId) return;
    const button = $(".send-btn");
    if (button) button.disabled = true;
    try {
      await api(`/api/channels/${encodeURIComponent(app.channelId)}/messages`, {
        method: "POST",
        body: { text },
      });
      input.value = "";
      resizeComposer();
      const mentioned = [...text.matchAll(/(?:^|[\s(])@([a-z0-9][a-z0-9_-]*)/gi)]
        .map((match) => match[1])
        .filter((handle) => botByHandle(handle));
      if (mentioned.length) {
        toast(`${mentioned.map((handle) => `@${handle}`).join(", ")} on it`, "success");
      }
      await refresh();
      requestAnimationFrame(() => {
        const list = $("#messageList");
        if (list) list.scrollTop = list.scrollHeight;
      });
    } catch (error) {
      toast(error.message, "error");
    } finally {
      if (button) button.disabled = false;
    }
  }

  function resizeComposer() {
    const input = $("#composerInput");
    if (!input) return;
    input.style.height = "auto";
    input.style.height = `${Math.min(input.scrollHeight, 190)}px`;
  }

  function insertMention(handle) {
    const input = $("#composerInput");
    if (!input) return;
    const mention = `@${handle} `;
    if (!input.value.includes(mention)) {
      input.value = `${input.value.trimEnd()}${input.value.trim() ? " " : ""}${mention}`;
    }
    input.focus();
    input.setSelectionRange(input.value.length, input.value.length);
    resizeComposer();
  }

  // ---------- event wiring ----------

  function toast(message, kind = "") {
    const root = $("#toastRoot");
    if (!root) return;
    const item = document.createElement("div");
    item.className = `toast ${kind}`.trim();
    item.textContent = message;
    root.appendChild(item);
    setTimeout(() => {
      item.style.opacity = "0";
      item.style.transform = "translateY(4px)";
      item.style.transition = "opacity .2s ease, transform .2s ease";
      setTimeout(() => item.remove(), 220);
    }, 3800);
  }

  function updateLive() {
    const pill = $("#livePill");
    if (!pill) return;
    pill.classList.toggle("offline", !app.sseOpen);
    pill.innerHTML = `<i></i> ${app.sseOpen ? "Live" : "Polling"}`;
  }

  function connectEvents() {
    if (!window.EventSource) {
      updateLive();
      return;
    }
    const source = new EventSource("/api/events");
    source.addEventListener("refresh", scheduleRefresh);
    source.onopen = () => {
      app.sseOpen = true;
      updateLive();
    };
    source.onerror = () => {
      app.sseOpen = false;
      updateLive();
    };
    source.onmessage = scheduleRefresh;
    app.eventSource = source;
  }

  function runAction(button, fn) {
    if (button.dataset.busy === "1") return;
    button.dataset.busy = "1";
    button.disabled = true;
    Promise.resolve()
      .then(fn)
      .catch((error) => toast(error.message, "error"))
      .finally(() => {
        delete button.dataset.busy;
        button.disabled = false;
      });
  }

  document.addEventListener("click", (event) => {
    const target = event.target.closest("[data-action]");
    if (!target) return;
    const action = target.dataset.action;
    const id = target.dataset.id;

    if (action === "close-modal") {
      if (target.classList.contains("modal-backdrop") && event.target !== target) return;
      closeModal();
      return;
    }

    if (action === "close-panels") {
      $("#app")?.classList.remove("sidebar-open", "ops-open");
      return;
    }
    if (action === "open-sidebar") {
      $("#app")?.classList.add("sidebar-open");
      return;
    }
    if (action === "toggle-ops") {
      $("#app")?.classList.toggle("ops-open");
      return;
    }

    event.preventDefault();

    if (action === "select-channel") {
      app.channelId = id;
      localStorage.setItem("bricks.channel", id);
      app.lastRenderedChannel = null;
      $("#app")?.classList.remove("sidebar-open", "ops-open");
      renderAll();
      return;
    }

    if (action === "prefill") {
      const input = $("#composerInput");
      input.value = target.dataset.text || "";
      input.focus();
      resizeComposer();
      return;
    }

    if (action === "mention") {
      insertMention(target.dataset.handle || "");
      return;
    }

    if (action === "open-demo") {
      runAction(target, openDemo);
      return;
    }
    if (action === "open-templates") {
      openTemplates();
      return;
    }
    if (action === "open-bot") {
      $("#app")?.classList.remove("sidebar-open", "ops-open");
      openBot(id, target.dataset.tab || "profile");
      return;
    }
    if (action === "open-run") {
      openRun(id);
      return;
    }
    if (action === "bot-tab") {
      if (!app.modal || app.modal.type !== "bot") return;
      app.modal.tab = target.dataset.tab;
      renderModal();
      return;
    }
    if (action === "computer-up") {
      runAction(target, () => {
        const parts = (target.dataset.path || ".").split("/").filter(Boolean);
        parts.pop();
        return loadComputerDir(parts.length ? parts.join("/") : ".");
      });
      return;
    }
    if (action === "computer-back") {
      if (app.modal) {
        app.modal.file = null;
        app.modal.content = "";
        renderModal();
      }
      return;
    }
    if (action === "computer-dir") {
      runAction(target, () => loadComputerDir(target.dataset.path));
      return;
    }
    if (action === "computer-file") {
      runAction(target, () => loadComputerFile(target.dataset.path));
      return;
    }

    if (action === "approve") {
      runAction(target, () => approveOne(id, true));
      return;
    }
    if (action === "reject") {
      runAction(target, () => approveOne(id, false));
      return;
    }
    if (action === "approve-learning") {
      runAction(target, () => learningAction(id, true));
      return;
    }
    if (action === "reject-learning") {
      runAction(target, () => learningAction(id, false));
      return;
    }
    if (action === "demo-approve") {
      runAction(target, approveAll);
      return;
    }
    if (action === "demo-refresh") {
      runAction(target, refresh);
      return;
    }
    if (action === "demo-run-again") {
      runAction(target, async () => {
        if (pendingApprovals().length) {
          const ok = window.confirm(
            "This starts a second demo while the first still has pending approvals. Continue?"
          );
          if (!ok) return;
        }
        await api("/api/demo/run", { method: "POST" });
        await refresh();
      });
      return;
    }
    if (action === "demo-outbox") {
      app.opsTab = "review";
      closeModal();
      renderOps();
      return;
    }

    if (action === "run-routine") {
      runAction(target, () => runRoutine(id));
      return;
    }
    if (action === "toggle-routine") {
      runAction(target, () => toggleRoutine(id));
      return;
    }
    if (action === "run-workflow") {
      runAction(target, () => runWorkflow(id));
      return;
    }
    if (action === "save-workflow") {
      runAction(target, () => saveWorkflow(id));
      return;
    }
    if (action === "install-template") {
      runAction(target, () => installTemplate(target.dataset.handle));
      return;
    }

    if (action === "select-tab") {
      app.opsTab = target.dataset.tab;
      renderOps();
      return;
    }

    if (action === "select-team") {
      app.teamId = target.dataset.id || null;
      if (app.teamId) localStorage.setItem("bricks.team", app.teamId);
      app.channelId = null;
      localStorage.removeItem("bricks.channel");
      ensureChannel();
      renderAll();
      return;
    }
    if (action === "create-team") {
      openModal({ type: "create-team" });
      return;
    }
    if (action === "submit-create-team") {
      runAction(target, createTeam);
      return;
    }
    if (action === "create-channel") {
      openModal({ type: "create-channel" });
      return;
    }
    if (action === "submit-create-channel") {
      runAction(target, createChannel);
      return;
    }
    if (action === "create-bot") {
      openModal({ type: "create-bot" });
      return;
    }
    if (action === "submit-create-bot") {
      runAction(target, createBot);
      return;
    }
    if (action === "team-settings") {
      openModal({ type: "team-settings" });
      return;
    }
    if (action === "submit-team-settings") {
      runAction(target, saveTeamSettings);
      return;
    }
    if (action === "delete-team") {
      runAction(target, deleteTeam);
      return;
    }
    if (action === "delete-bot") {
      runAction(target, () => deleteBot(id));
      return;
    }
  });

  document.addEventListener("click", (event) => {
    const tab = event.target.closest("[data-tab]");
    if (tab && tab.closest("#opsTabs")) {
      app.opsTab = tab.dataset.tab;
      renderOps();
    }
  });

  document.addEventListener("change", (event) => {
    if (event.target && event.target.id === "teamSwitch") {
      const value = event.target.value || null;
      app.teamId = value;
      if (value) localStorage.setItem("bricks.team", value);
      else localStorage.removeItem("bricks.team");
      app.channelId = null;
      localStorage.removeItem("bricks.channel");
      ensureChannel();
      renderAll();
    }
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && app.modal) closeModal();
  });

  function bind() {
    const form = $("#composer");
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      sendMessage();
    });
    const input = $("#composerInput");
    input.addEventListener("input", resizeComposer);
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.shiftKey) {
        event.preventDefault();
        sendMessage();
      }
    });
    resizeComposer();
  }

  async function boot() {
    bind();
    await refresh();
    connectEvents();
    setInterval(refresh, 10000);
  }

  boot();
})();
