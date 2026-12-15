/* Bricks workspace UI - vanilla JS, no build step. */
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
    modalReturnFocus: null,
    modalOpenRendered: false,
    mention: { open: false, items: [], index: 0, start: -1 },
    busyActions: {},
    lastRenderedChannel: null,
    sseOpen: false,
    refreshTimer: null,
    messageCount: 0,
  };

  // ---------- icons and formatting ----------

  function icon(name, size = 16) {
    return window.bricksIcon ? window.bricksIcon(name, size) : "";
  }

  function iconSlot(name, size = 16) {
    return `<span class="icon-slot">${icon(name, size)}</span>`;
  }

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

  function formatNumber(value) {
    const number = Number(value);
    return Number.isFinite(number) ? number.toLocaleString() : "0";
  }

  function formatDuration(ms) {
    if (ms == null || Number.isNaN(Number(ms))) return "";
    const total = Math.max(0, Number(ms));
    if (total < 10000) {
      return `${(total / 1000).toFixed(1).replace(/\.0$/, "")}s`;
    }
    if (total < 59500) {
      return `${Math.round(total / 1000)}s`;
    }
    let minutes = Math.floor(total / 60000);
    let seconds = Math.round((total % 60000) / 1000);
    if (seconds === 60) {
      minutes += 1;
      seconds = 0;
    }
    return `${minutes}m ${String(seconds).padStart(2, "0")}s`;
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
    // Decorative: the adjacent name/handle carries the identity, so the
    // emoji or initial is kept out of the accessibility tree.
    return `<span class="avatar ${size}" aria-hidden="true">${esc(bot?.avatar || initials(bot?.name))}</span>`;
  }

  function userAvatar(size = "") {
    const name = snapshot().user_name || "You";
    return `<span class="avatar ${size}" aria-hidden="true">${initials(name)}</span>`;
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
        queued: "Queued",
        running: "Running",
        waiting_approval: "Waiting",
        completed: "Completed",
        failed: "Failed",
        cancelled: "Cancelled",
      }[status] || status
    );
  }

  function statusKind(status) {
    if (status === "completed") return "green";
    if (status === "failed" || status === "cancelled") return "red";
    if (status === "waiting_approval") return "amber";
    if (status === "running" || status === "queued") return "blue";
    return "neutral";
  }

  function statusPill(status) {
    return `<span class="pill pill-${statusKind(status)}">${esc(statusLabel(status))}</span>`;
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

  function traceIcon(kind) {
    const map = {
      context: "book",
      run_started: "play",
      run_resumed: "play",
      llm_response: "spark",
      policy: "settings",
      tool_result: "check",
      approval_requested: "alert",
      approval_granted: "check",
      approval_used: "check",
      approval_denied: "close",
      approval_rejected: "close",
      run_completed: "check",
      run_failed: "alert",
      workflow_loaded: "book",
    };
    return map[kind] || "clock";
  }

  // ---------- focus helpers ----------

  function focusDescriptor(container) {
    const active = document.activeElement;
    if (!active || !container.contains(active)) return null;
    if (!active.dataset) return null;
    return {
      action: active.dataset.action || "",
      id: active.dataset.id || "",
      tab: active.dataset.tab || "",
      handle: active.dataset.handle || "",
      // Form fields (modal inputs, the team switch) carry no data-action;
      // their element id is what lets a re-render hand focus back to the
      // field the user was typing in instead of dropping it to <body>.
      elementId: active.id || "",
    };
  }

  // Returns true when focus landed somewhere inside the container, so
  // callers (the modal renderer) can fall back instead of dropping focus
  // to <body> when the element that held it was rebuilt away.
  function restoreFocusDescriptor(container, descriptor) {
    if (!descriptor || !container) return false;
    if (descriptor.elementId) {
      const byId = document.getElementById(descriptor.elementId);
      if (byId && container.contains(byId)) {
        byId.focus({ preventScroll: true });
        return true;
      }
    }
    const candidates = $$("[data-action]", container);
    const exact = candidates.filter(
      (element) =>
        (element.dataset.action || "") === descriptor.action &&
        (!descriptor.id || (element.dataset.id || "") === descriptor.id) &&
        (!descriptor.tab || (element.dataset.tab || "") === descriptor.tab) &&
        (!descriptor.handle || (element.dataset.handle || "") === descriptor.handle)
    );
    // The exact row is gone (deleted channel, dismissed approval): land
    // on the next row with the same action instead of <body>.
    const neighbour = descriptor.action
      ? candidates.filter((element) => (element.dataset.action || "") === descriptor.action)
      : [];
    const target = exact[0] || neighbour[0] || null;
    if (!target) return false;
    target.focus({ preventScroll: true });
    return true;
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
          list.innerHTML = `<div class="empty-state error-state" role="alert">
            <div class="empty-mark">${icon("alert", 20)}</div>
            <h2>Could not load the workspace</h2>
            <p>${esc(error.message)}</p>
            <div class="empty-actions">
              <button class="btn btn-secondary" data-action="retry">${icon("refresh")} Retry</button>
            </div>
          </div>`;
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
    const sidebar = $("#sidebar");
    const focus = sidebar ? focusDescriptor(sidebar) : null;
    renderTeamSwitcher();
    const channelList = $("#channelList");
    const channel = currentChannel();
    const teamChannels = channelsForCurrentTeam();
    const channelCount = $("#channelCount");
    if (channelCount) {
      channelCount.textContent = teamChannels.length;
      channelCount.hidden = !teamChannels.length;
    }
    channelList.innerHTML = teamChannels.length
      ? teamChannels
          .map((item) => {
            const active = channel && item.id === channel.id;
            const count = (item.bot_ids || []).length;
            return `<button class="channel-item ${active ? "active" : ""}" data-action="select-channel" data-id="${esc(
              item.id
            )}" ${active ? 'aria-current="true"' : ""}>
              <span class="channel-hash" aria-hidden="true">#</span>
              <span class="channel-name">${esc(item.name)}</span>
              ${count ? `<span class="channel-badge" aria-hidden="true">${count}</span><span class="sr-only">${count} bot${count === 1 ? "" : "s"} in channel</span>` : ""}
            </button>`;
          })
          .join("")
      : `<div class="empty-state compact sidebar-empty"><p>No channels yet.</p>${
          currentTeam()
            ? '<button class="btn btn-sm btn-secondary" data-action="create-channel">Create a channel</button>'
            : '<button class="btn btn-sm btn-secondary" data-action="create-team">Create a team</button>'
        }</div>`;

    const teamBots = botsForCurrentTeam();
    const botCount = $("#botCount");
    if (botCount) {
      botCount.textContent = teamBots.length;
      botCount.hidden = !teamBots.length;
    }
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
              <span class="online-dot ${bot.enabled ? "" : "off"}" aria-hidden="true"></span><span class="sr-only">${bot.enabled ? "enabled" : "disabled"}</span>
            </button>`
          )
          .join("")
      : `<div class="empty-state compact sidebar-empty"><p>No teammates yet.</p><button class="btn btn-sm btn-secondary" data-action="create-bot">Create a bot</button></div>`;

    renderSidebarFooter();
    if (sidebar) restoreFocusDescriptor(sidebar, focus);
  }

  function renderSidebarFooter() {
    const foot = $("#sidebarFoot");
    if (!foot) return;
    const pending = pendingApprovals().length;
    foot.innerHTML = `<span class="foot-status ${app.sseOpen ? "online" : "polling"}"><span class="foot-dot" aria-hidden="true"></span><span>${
      app.sseOpen ? "Live" : "Polling"
    }</span></span>
      <span class="foot-sep" aria-hidden="true">·</span>
      <span>${esc(app.provider)} provider</span>
      <span class="foot-sep" aria-hidden="true">·</span>
      <span class="foot-meta">${pending ? `${pending} pending approval${pending === 1 ? "" : "s"}` : "All clear"}</span>`;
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
    const actionsFocus = focusDescriptor(actions);
    if (!current) {
      actions.innerHTML = `<button class="btn btn-sm btn-secondary w-full" data-action="create-team">${icon(
        "team"
      )} Create a team</button>`;
    } else {
      actions.innerHTML = `<button class="btn btn-sm btn-ghost" data-action="team-settings">${icon(
        "settings"
      )} Team settings</button>
        <button class="btn btn-sm btn-danger" data-action="delete-team">${icon(
          "trash"
        )} Delete team</button>`;
    }
    restoreFocusDescriptor(actions, actionsFocus);
  }

  // With no channel selected (empty workspace or a team with no channels)
  // there is nowhere to send, so the composer is parked instead of silently
  // swallowing keystrokes; the empty states carry the create actions.
  function syncComposerState() {
    const input = $("#composerInput");
    if (!input) return;
    const channel = currentChannel();
    input.disabled = !channel;
    input.placeholder = channel
      ? "Message the channel - use @ to bring in a bot"
      : currentTeam()
        ? "Create a channel to start messaging"
        : "Create a team to get started";
    const hint = $("#composerHint");
    if (hint) {
      hint.textContent = channel
        ? "Bots respond when mentioned. Actions that need approval pause for a person."
        : "Create a channel, then mention a teammate to start.";
    }
    updateSendButton();
  }

  function renderHeader() {
    const channel = currentChannel();
    if (!channel) {
      $("#channelName").textContent = teams().length ? "No channel yet" : "Bricks";
      $("#channelPurpose").textContent = "";
      $("#memberRow").innerHTML = "";
      syncComposerState();
      return;
    }
    syncComposerState();
    $("#channelName").textContent = `#${channel.name}`;
    $("#channelPurpose").textContent = channel.purpose || "";
    const memberBots = (channel.bot_ids || []).map(botById).filter(Boolean);
    const memberRow = $("#memberRow");
    const memberFocus = memberRow ? focusDescriptor(memberRow) : null;
    memberRow.innerHTML = memberBots
      .map(
        (bot) => `<button class="member-chip" data-action="open-bot" data-id="${esc(
          bot.id
        )}" title="${esc(bot.name)}${bot.title ? ` - ${esc(bot.title)}` : ""}" aria-label="Open ${esc(
          bot.name
        )}">
          <span class="mini-avatar" aria-hidden="true">${esc(bot.avatar || initials(bot.name))}</span>
          @${esc(bot.handle)}
        </button>`
      )
      .join("");
    if (memberRow) restoreFocusDescriptor(memberRow, memberFocus);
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
        ? "Done"
        : run.status === "waiting_approval"
          ? "Waiting"
          : run.status === "failed"
            ? "Failed"
            : run.status === "cancelled"
              ? "Cancelled"
              : run.status === "queued"
                ? "Queued"
                : "Running";
    const chipIcon = kind === "done" ? "check" : kind === "failed" ? "alert" : kind === "waiting" ? "clock" : "refresh";
    const meta = [];
    const latestCall = (run.tool_calls || []).at(-1);
    if (latestCall?.name) meta.push(humanTool(latestCall.name));
    if (run.steps) meta.push(`${run.steps} step${run.steps === 1 ? "" : "s"}`);
    if (run.duration_ms != null) meta.push(formatDuration(run.duration_ms));
    return `<button class="run-chip run-chip-${kind}" data-action="open-run" data-id="${esc(
      run.id
    )}" title="Open run trace">${icon(chipIcon, 14)}<span>${label}</span>${
      meta.length ? `<span class="run-chip-meta">${esc(meta.join(" · "))}</span>` : ""
    }</button>`;
  }

  function renderWelcome(list) {
    list.innerHTML = `<div class="empty-state welcome-panel">
      <div class="empty-mark welcome-mark" aria-hidden="true"><img src="/assets/bricks-mark.svg" alt=""></div>
      <h2>Welcome to Bricks</h2>
      <p>Bricks gives AI teammates their own computers, tools, and approval gates, so they can work in channels while you stay in control.</p>
      <div class="welcome-actions">
        <button class="btn btn-primary" data-action="open-templates">${icon(
          "spark"
        )} Install a template</button>
        <button class="btn btn-secondary" data-action="create-bot">${icon(
          "bot"
        )} Create a bot</button>
        <button class="btn btn-secondary" data-action="create-team">${icon(
          "team"
        )} Create a team</button>
      </div>
    </div>`;
    list.dataset.rendered = "1";
  }

  function renderMessages() {
    const list = $("#messageList");
    if (!list) return;
    const channel = currentChannel();
    if (!channel) {
      if (!teams().length && !bots().length && !channels().length) {
        renderWelcome(list);
        return;
      }
      list.innerHTML = `<div class="empty-state">
        <div class="empty-mark">${icon("folder", 20)}</div>
        <h2>No channels yet</h2>
        <p>${
          currentTeam()
            ? "Create a channel to start a conversation with your teammates."
            : "Create a team first, then add a channel."
        }</p>
        <div class="empty-actions">
          ${
            currentTeam()
              ? `<button class="btn btn-primary btn-sm" data-action="create-channel">${icon("plus")} Create a channel</button>`
              : `<button class="btn btn-primary btn-sm" data-action="create-team">${icon("team")} Create a team</button>`
          }
          <button class="btn btn-secondary btn-sm" data-action="open-templates">${icon(
            "spark"
          )} Install a template</button>
        </div>
      </div>`;
      list.dataset.rendered = "1";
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
      const firstBot = (channel.bot_ids || []).map(botById).filter(Boolean)[0];
      list.innerHTML = `<div class="empty-state">
        <div class="empty-mark">${icon("team", 20)}</div>
        <h2>Start the ${esc(channel.name)} thread</h2>
        <p>Bots only respond when mentioned. Type @ to bring in a teammate.</p>
        <div class="empty-actions">
          <button class="btn btn-primary btn-sm" data-action="insert-mention" data-handle="${esc(
            firstBot?.handle || ""
          )}">${icon("plus")} Mention a teammate</button>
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
    let previous = null;
    for (const message of items) {
      const key = dayKey(message.created_at);
      if (key !== lastDay) {
        html += `<div class="day-divider"><span>${esc(
          dayLabel(message.created_at)
        )}</span></div>`;
        lastDay = key;
        previous = null;
      }
      const kind = message.author.kind;
      const bot = kind === "bot" ? botById(message.author.id) : null;
      const run = message.run_id ? runById(message.run_id) : null;
      const grouped =
        previous &&
        previous.author.kind === message.author.kind &&
        previous.author.id === message.author.id;
      const avatar = grouped
        ? '<span class="avatar-spacer" aria-hidden="true"></span>'
        : kind === "user"
          ? userAvatar()
          : kind === "bot"
            ? botAvatar(bot)
            : botAvatar({ avatar: "B" });
      const handle =
        !grouped && message.author.handle
          ? `<span class="message-handle">@${esc(message.author.handle)}</span>`
          : "";
      const author = grouped
        ? ""
        : `<span class="message-author">${esc(message.author.name)}</span>`;
      html += `<article class="message ${esc(kind)} ${grouped ? "grouped" : ""}">
        ${avatar}
        <div class="message-body">
          <div class="message-meta">
            ${author}
            ${handle}
            ${run ? runChip(run) : ""}
            <span class="message-time" title="${esc(message.created_at)}">${clock(
              message.created_at
            )}</span>
          </div>
          <div class="message-text">${renderMarkdown(message.text)}</div>
        </div>
      </article>`;
      previous = message;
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
    const active = channel
      ? runs().filter(
          (run) =>
            run.channel_id === channel.id &&
            (run.status === "queued" || run.status === "running") &&
            run.mode !== "workflow"
        )
      : [];
    if (!active.length) {
      if (!bar.hidden) {
        bar.hidden = true;
        bar.innerHTML = "";
        bar.dataset.state = "";
      }
      return;
    }
    const names = active
      .slice(0, 2)
      .map((run) => botById(run.bot_id)?.name || "A bot")
      .join(" and ");
    const text = `${names} ${active.length > 1 ? "are" : "is"} working${
      active.length > 2 ? ` +${active.length - 2} more` : ""
    }`;
    if (bar.dataset.state === text && !bar.hidden) return;
    bar.dataset.state = text;
    bar.hidden = false;
    bar.innerHTML = `<span class="typing-dots" aria-hidden="true"><i></i><i></i><i></i></span><span>${esc(
      text
    )}</span>`;
  }

  function renderMentions() {
    const bar = $("#mentionBar");
    if (!bar) return;
    const channel = currentChannel();
    if (!channel) {
      bar.innerHTML = "";
      renderMentionPopover();
      return;
    }
    let channelBots = (channel.bot_ids || []).map(botById).filter(Boolean);
    if (!channelBots.length) channelBots = bots();
    const mentionFocus = focusDescriptor(bar);
    bar.innerHTML =
      `<span class="mention-label">Mention</span>` +
      channelBots
        .map(
          (bot) => `<button class="mention-btn" data-action="mention" data-handle="${esc(
            bot.handle
          )}" title="Mention ${esc(bot.name)}"><span class="mini-avatar" aria-hidden="true">${esc(
            bot.avatar || "@"
          )}</span>@${esc(bot.handle)}</button>`
        )
        .join("");
    restoreFocusDescriptor(bar, mentionFocus);
    updateMentionPopover();
  }

  // ---------- mention autocomplete ----------

  function mentionCandidates(query) {
    const channel = currentChannel();
    let channelBots = channel ? (channel.bot_ids || []).map(botById).filter(Boolean) : [];
    if (!channelBots.length) channelBots = bots();
    const needle = String(query || "").toLowerCase();
    return channelBots
      .filter(
        (bot) =>
          bot.handle.toLowerCase().includes(needle) ||
          bot.name.toLowerCase().includes(needle)
      )
      .slice(0, 6);
  }

  function closeMentionPopover() {
    if (!app.mention.open) return;
    app.mention = { open: false, items: [], index: 0, start: -1 };
    renderMentionPopover();
  }

  function updateMentionPopover() {
    const input = $("#composerInput");
    if (!input) return;
    const caret = input.selectionStart ?? input.value.length;
    const before = input.value.slice(0, caret);
    const match = before.match(/(^|[\s(])@([a-z0-9_-]*)$/i);
    if (!match) {
      closeMentionPopover();
      return;
    }
    const query = match[2];
    const items = mentionCandidates(query);
    if (!items.length) {
      closeMentionPopover();
      return;
    }
    const start = caret - query.length - 1;
    const previousHandle = app.mention.open ? app.mention.items[app.mention.index]?.handle : null;
    let index = app.mention.open ? items.findIndex((bot) => bot.handle === previousHandle) : 0;
    if (index < 0) index = 0;
    app.mention = { open: true, items, index, start };
    renderMentionPopover();
  }

  function renderMentionPopover() {
    const popover = $("#mentionPopover");
    const input = $("#composerInput");
    if (!popover || !input) return;
    if (!app.mention.open) {
      popover.hidden = true;
      popover.innerHTML = "";
      input.setAttribute("aria-expanded", "false");
      input.removeAttribute("aria-activedescendant");
      return;
    }
    popover.hidden = false;
    input.setAttribute("aria-expanded", "true");
    popover.innerHTML = app.mention.items
      .map((bot, index) => {
        const active = index === app.mention.index;
        const subtitle =
          bot.title && bot.title !== bot.name
            ? `${bot.name} · ${bot.title}`
            : bot.title || bot.name;
        // tabindex="-1": the input owns focus and aria-activedescendant
        // names the active row, so options stay out of the tab order.
        return `<button type="button" role="option" id="mention-option-${index}" tabindex="-1" class="mention-option ${
          active ? "active" : ""
        }" aria-selected="${active}" data-action="select-mention" data-index="${index}">
          <span class="mini-avatar" aria-hidden="true">${esc(bot.avatar || initials(bot.name))}</span>
          <span class="mention-option-main"><strong>@${esc(bot.handle)}</strong><span>${esc(
            subtitle
          )}</span></span>
          <kbd class="mention-option-hint" data-shortcut-hint>↵</kbd>
        </button>`;
      })
      .join("");
    const activeId = `mention-option-${app.mention.index}`;
    input.setAttribute("aria-activedescendant", activeId);
    const active = popover.querySelector(".mention-option.active");
    if (active) active.scrollIntoView({ block: "nearest" });
  }

  function selectMention(index) {
    const input = $("#composerInput");
    const item = app.mention.items[index];
    if (!input || !item) return;
    const caret = input.selectionStart ?? input.value.length;
    const before = input.value.slice(0, app.mention.start);
    const after = input.value.slice(caret);
    const inserted = `@${item.handle} `;
    input.value = `${before}${inserted}${after}`;
    const position = before.length + inserted.length;
    closeMentionPopover();
    input.focus();
    input.setSelectionRange(position, position);
    resizeComposer();
    updateSendButton();
  }

  // ---------- operations rail ----------

  function renderOps() {
    const tab = app.opsTab;
    const pending = pendingApprovals().length;
    // The rail body is rebuilt wholesale on every refresh; remember which
    // control held focus (tab button or a card action) so the repaint
    // hands it back instead of dropping keyboard users to <body>.
    const opsEl = $("#ops");
    const focus = opsEl ? focusDescriptor(opsEl) : null;
    const labels = { review: "Review", activity: "Activity", team: "Team" };
    $$("#opsTabs [data-tab]").forEach((button) => {
      const active = button.dataset.tab === tab;
      button.classList.toggle("active", active);
      button.setAttribute("aria-selected", String(active));
      button.tabIndex = active ? 0 : -1;
      const count =
        button.dataset.tab === "review" && pending
          ? `<span class="tab-count">${pending}</span>`
          : "";
      button.innerHTML = `${esc(labels[button.dataset.tab] || button.dataset.tab)}${count}`;
    });

    const body = $("#opsBody");
    body.setAttribute("aria-labelledby", `ops-tab-${tab}`);
    if (tab === "activity") body.innerHTML = renderActivity();
    else if (tab === "team") body.innerHTML = renderTeam();
    else body.innerHTML = renderReview();
    if (opsEl) restoreFocusDescriptor(opsEl, focus);
  }

  function setOpsTab(tab, moveFocus = false) {
    if (!["review", "activity", "team"].includes(tab)) return;
    app.opsTab = tab;
    renderOps();
    if (moveFocus) {
      const button = $(`#opsTabs [data-tab="${tab}"]`);
      if (button) button.focus();
    }
  }

  function sectionHead(title, count) {
    return `<div class="ops-section-head"><h2>${esc(title)}</h2>${
      count ? `<span class="pill pill-neutral">${esc(count)}</span>` : ""
    }</div>`;
  }

  function emptyOps(title, text, iconName, actionHtml) {
    const mark = iconName
      ? `<div class="empty-mark" aria-hidden="true">${icon(iconName, 20)}</div>`
      : "";
    const actions = actionHtml ? `<div class="empty-actions">${actionHtml}</div>` : "";
    return `<div class="empty-state compact">${mark}<strong>${esc(title)}</strong><p>${esc(
      text
    )}</p>${actions}</div>`;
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
          : emptyOps(
              "Nothing waiting",
              "Actions that leave the workspace pause here for a human decision.",
              "check"
            )
      }
    </div>`;

    html += `<div class="ops-section">
      ${sectionHead("Team learnings", pendingLearn.length ? `${pendingLearn.length}` : "")}
      ${
        pendingLearn.length
          ? pendingLearn.map(learningCard).join("")
          : emptyOps(
              "No suggestions",
              "Shared bot learnings appear here for your review.",
              "book"
            )
      }
    </div>`;

    html += `<div class="ops-section">
      ${sectionHead("Local outbox", outbox().length ? `${outbox().length}` : "")}
      ${
        recentOutbox.length
          ? `<div class="card outbox-card"><p class="outbox-note">${icon(
              "mail",
              14
            )}<span>Delivery is simulated and local to this workspace; nothing leaves this machine.</span></p>${recentOutbox
              .slice(0, 6)
              .map(
                (item) => `<div class="outbox-item">
                  <span class="outbox-icon" aria-hidden="true">${icon("mail", 16)}</span>
                  <div class="outbox-main">
                    <div class="outbox-subject" title="${esc(item.subject)}">${esc(
                      item.subject
                    )}</div>
                    <div class="outbox-meta"><span class="outbox-recipient" title="${esc(
                      item.to
                    )}">To: ${esc(item.to)}</span> · ${esc(
                      botById(item.bot_id)?.name || "bot"
                    )} · ${esc(timeAgo(item.created_at))}</div>
                  </div>
                  <span class="pill pill-${
                    item.status === "sent" ? "green" : "neutral"
                  }">${esc(item.status === "sent" ? "Sent" : "Pending")}</span>
                </div>`
              )
              .join("")}</div>`
          : emptyOps(
              "Outbox empty",
              "Approved email actions appear here; delivery is simulated and local, so nothing leaves this workspace.",
              "mail"
            )
      }
    </div>`;
    return html;
  }

  // Compact argument preview for the narrow ops rail: the specialized
  // tools keep their readable labels with clipped values, and every other
  // tool reuses the run modal's key/value rows instead of a raw JSON blob.
  // The full arguments stay available in the run trace.
  function approvalPreview(approval) {
    const args = approval.arguments || {};
    if (approval.tool === "email_send") {
      return `<dl class="kv">
          <dt>To</dt><dd>${esc(clip(oneLine(args.to || "Not set"), 120))}</dd>
          <dt>Subject</dt><dd>${esc(clip(oneLine(args.subject || "Not set"), 120))}</dd>
        </dl>
        <div class="arg-block">${esc(clip(args.body || "", 240))}</div>`;
    }
    if (approval.tool === "computer_run") {
      return `<div class="arg-block">$ ${esc(clip(args.command || "", 240))}</div>`;
    }
    if (approval.tool === "web_fetch") {
      return `<div class="arg-block">${esc(clip(args.url || "", 240))}</div>`;
    }
    if (approval.tool === "delegate") {
      return `<dl class="kv"><dt>Bot</dt><dd>@${esc(args.bot || "Not set")}</dd>
        <dt>Task</dt><dd>${esc(clip(args.task || "", 240))}</dd></dl>`;
    }
    const argRows = toolArgumentsRows(args);
    if (argRows) {
      return `<div class="tool-args-block approval-args">${argRows}</div>`;
    }
    if (
      args &&
      typeof args === "object" &&
      !Array.isArray(args) &&
      !Object.keys(args).length
    ) {
      return `<div class="arg-block">No arguments</div>`;
    }
    return `<div class="arg-block">${esc(clip(pretty(args), 360))}</div>`;
  }

  function approvalCard(approval) {
    const bot = botById(approval.bot_id);
    const run = runById(approval.run_id);
    const toolLabel = humanTool(approval.tool);
    const botName = bot?.name || "Bot";
    const trigger = oneLine(run?.trigger || "");
    const busyApprove = isActionBusy("approve", approval.id);
    const busyReject = isActionBusy("reject", approval.id);
    const decisionAttrs =
      busyApprove || busyReject ? 'disabled aria-busy="true"' : "";
    return `<article class="card approval">
      <div class="card-top">
        ${botAvatar(bot, "small")}
        <div class="card-title">${esc(toolLabel)}
          <div class="card-sub">${esc(botName)}${
            bot?.handle ? ` · @${esc(bot.handle)}` : ""
          }${approval.created_at ? ` · ${esc(timeAgo(approval.created_at))}` : ""}</div>
        </div>
        ${statusPill("waiting_approval")}
      </div>
      <div class="card-body">
        <p class="approval-reason">${esc(approval.reason)}</p>
        ${
          trigger
            ? `<p class="approval-trigger" title="${esc(
                trigger
              )}"><span class="approval-trigger-label">From run</span>${esc(
                clip(trigger, 80)
              )}</p>`
            : ""
        }
        <div class="approval-preview">
          <span class="card-label">Preview</span>
          ${approvalPreview(approval)}
        </div>
      </div>
      <div class="card-actions approval-actions">
        <button type="button" class="btn btn-sm btn-ghost push-right" data-action="open-run" data-id="${esc(
          approval.run_id
        )}" aria-label="Open run trace for ${esc(toolLabel)} from ${esc(
          botName
        )}">${icon("history", 14)} Trace</button>
        <button type="button" class="btn btn-sm btn-secondary" data-action="reject" data-id="${esc(
          approval.id
        )}" aria-label="Reject ${esc(toolLabel)} from ${esc(botName)}" ${decisionAttrs}>${icon(
          "close",
          14
        )} ${busyReject ? "Rejecting…" : "Reject"}</button>
        <button type="button" class="btn btn-sm btn-primary" data-action="approve" data-id="${esc(
          approval.id
        )}" aria-label="Approve ${esc(toolLabel)} from ${esc(
          botName
        )}" ${decisionAttrs}>${icon("check", 14)} ${
          busyApprove ? "Approving…" : "Approve"
        }</button>
      </div>
    </article>`;
  }

  function learningCard(learning) {
    const bot = botById(learning.bot_id);
    const botName = bot?.name || "Bot";
    const busyApprove = isActionBusy("approve-learning", learning.id);
    const busyReject = isActionBusy("reject-learning", learning.id);
    const reviewAttrs =
      busyApprove || busyReject ? 'disabled aria-busy="true"' : "";
    return `<article class="card learning">
      <span class="card-label">Proposed learning</span>
      <div class="card-body learning-text">${esc(learning.text)}</div>
      <div class="learning-meta">
        ${botAvatar(bot, "small")}
        <span class="learning-meta-text">${esc(botName)}${
          bot?.handle ? ` · @${esc(bot.handle)}` : ""
        } · ${esc(timeAgo(learning.created_at))}</span>
      </div>
      <p class="card-note">Approving shares this learning with the team.</p>
      <div class="card-actions">
        <button type="button" class="btn btn-sm btn-secondary" data-action="reject-learning" data-id="${esc(
          learning.id
        )}" aria-label="Dismiss learning from ${esc(
          botName
        )}" ${reviewAttrs}>${icon("close", 14)} ${
          busyReject ? "Dismissing…" : "Dismiss"
        }</button>
        <button type="button" class="btn btn-sm btn-primary" data-action="approve-learning" data-id="${esc(
          learning.id
        )}" aria-label="Add learning from ${esc(
          botName
        )} to team memory" ${reviewAttrs}>${icon("check", 14)} ${
          busyApprove ? "Adding…" : "Add to memory"
        }</button>
      </div>
    </article>`;
  }

  function renderActivity() {
    const recent = [...runs()]
      .sort((a, b) => new Date(b.created_at) - new Date(a.created_at))
      .slice(0, 14);
    let runRows = "";
    if (recent.length) {
      let lastDay = "";
      for (const run of recent) {
        const key = dayKey(run.created_at);
        if (key !== lastDay) {
          runRows += `<h3 class="activity-day">${esc(dayLabel(run.created_at))}</h3>`;
          lastDay = key;
        }
        const bot = botById(run.bot_id);
        const stepCount = Number(run.steps || 0);
        const meta = [
          `<span>by ${esc(bot?.name || "Bot")}</span>`,
          `<span>${esc(timeAgo(run.created_at))}</span>`,
          `<span>${stepCount} step${stepCount === 1 ? "" : "s"}</span>`,
        ];
        if (run.duration_ms != null) {
          meta.push(
            `<span class="run-duration" title="Elapsed">${esc(formatDuration(run.duration_ms))}</span>`
          );
        }
        if (run.mode === "workflow") meta.push("<span>workflow</span>");
        runRows += `<button type="button" class="run-item" data-action="open-run" data-id="${esc(
          run.id
        )}" title="${esc(oneLine(run.trigger))}">
          ${botAvatar(bot, "small")}
          <span class="run-item-main">
            <span class="run-item-top">
              ${statusPill(run.status)}
              <span class="run-trigger">${esc(clip(oneLine(run.trigger), 80))}</span>
            </span>
            <span class="run-meta">${meta.join('<span aria-hidden="true">·</span>')}</span>
          </span>
          <span class="run-chevron" aria-hidden="true">${icon("chevron-right", 14)}</span>
        </button>`;
      }
    }

    let html = `<div class="ops-section">
      ${sectionHead("Recent runs", `${runs().length}`)}
      ${
        recent.length
          ? `<div class="run-list">${runRows}</div>`
          : emptyOps(
              "No runs yet",
              "Mention a bot in a channel to start your first run.",
              "history"
            )
      }
    </div>`;

    html += `<div class="ops-section">
      ${sectionHead("Workflows", `${workflows().length}`)}
      ${
        workflows().length
          ? workflows().map(workflowCard).join("")
          : emptyOps(
              "No workflows",
              "Open a run with tool calls and choose Save as workflow to record one.",
              "play"
            )
      }
    </div>`;

    html += `<div class="ops-section">
      ${sectionHead("Routines", `${routines().length}`)}
      ${
        routines().length
          ? routines().map(routineCard).join("")
          : emptyOps(
              "No routines",
              "Install a template to add a scheduled routine for a bot.",
              "clock",
              `<button type="button" class="btn btn-sm btn-secondary" data-action="open-templates">${icon(
                "spark",
                14
              )} Install a template</button>`
            )
      }
    </div>`;
    return html;
  }

  function workflowCard(workflow) {
    const bot = botById(workflow.bot_id);
    const stepCount = (workflow.steps || []).length;
    const busy = isActionBusy("run-workflow", workflow.id);
    return `<div class="card automation-item">
      <div class="automation-top">
        <span class="automation-icon" aria-hidden="true">${icon("history", 16)}</span>
        <span class="automation-name">${esc(workflow.name)}</span>
        <span class="pill pill-neutral">${stepCount} step${stepCount === 1 ? "" : "s"}</span>
      </div>
      <div class="automation-sub">${esc(bot?.name || "Bot")} · ${esc(
        workflow.description || "Replayable tool sequence"
      )}</div>
      <div class="automation-actions">
        <button type="button" class="btn btn-sm btn-primary" data-action="run-workflow" data-id="${esc(
          workflow.id
        )}" ${busyAttrs("run-workflow", workflow.id)}>${icon("play", 14)} ${
          busy ? "Running…" : "Run"
        }</button>
        <button type="button" class="btn btn-sm btn-ghost" data-action="open-bot" data-id="${esc(
          workflow.bot_id
        )}" data-tab="automation">${icon("bot", 14)} Open bot</button>
      </div>
    </div>`;
  }

  function routineCard(routine) {
    const channel = channelById(routine.channel_id);
    const enabled = Boolean(routine.enabled);
    const busyRun = isActionBusy("run-routine", routine.id);
    const nameId = `routine-name-${routine.id}`;
    const stateId = `routine-state-${routine.id}`;
    return `<div class="card automation-item">
      <div class="automation-top">
        <button type="button" class="switch ${
          enabled ? "on" : ""
        }" role="switch" aria-checked="${enabled}" aria-labelledby="${esc(
          nameId
        )} ${esc(stateId)}" data-action="toggle-routine" data-id="${esc(routine.id)}" ${busyAttrs("toggle-routine", routine.id)}>
          <span class="switch-thumb" aria-hidden="true"></span>
        </button>
        <span class="switch-text" id="${esc(stateId)}">${enabled ? "Enabled" : "Disabled"}</span>
        <span class="automation-name" id="${esc(nameId)}">${esc(routine.name)}</span>
      </div>
      <div class="automation-sub">${esc(routine.schedule)} · #${esc(
        channel?.name || "unknown"
      )}${
        routine.last_run_at
          ? ` · last run ${esc(timeAgo(routine.last_run_at))}`
          : " · never run"
      }</div>
      <div class="automation-actions">
        <button type="button" class="btn btn-sm btn-primary" data-action="run-routine" data-id="${esc(
          routine.id
        )}" ${busyAttrs("run-routine", routine.id)}>${icon("play", 14)} ${
          busyRun ? "Running…" : "Run now"
        }</button>
        <button type="button" class="btn btn-sm btn-ghost" data-action="open-bot" data-id="${esc(
          routine.bot_id
        )}" data-tab="automation">${icon("bot", 14)} Open bot</button>
      </div>
    </div>`;
  }

  function renderTeam() {
    const teamBots = botsForCurrentTeam();
    let html = `<div class="ops-section">
      ${sectionHead(currentTeam()?.name || "Your team", `${teamBots.length}`)}
      ${
        teamBots.length
          ? teamBots
              .map((bot) => {
                const memory = (bot.memory || []).length;
                const workflowsCount = workflows().filter((item) => item.bot_id === bot.id).length;
                const routinesCount = routines().filter((item) => item.bot_id === bot.id).length;
                return `<article class="card team-card${
                  bot.enabled ? "" : " is-disabled"
                }">
                  <div class="team-card-top">
                    ${botAvatar(bot, "small")}
                    <span class="team-card-main">
                      <span class="team-card-name" title="${esc(bot.name)}">${esc(
                        bot.name
                      )}</span>
                      <span class="team-card-title" title="@${esc(
                        bot.handle
                      )} · ${esc(bot.title)}">@${esc(bot.handle)} · ${esc(
                        bot.title
                      )}</span>
                    </span>
                    <span class="pill pill-${bot.enabled ? "green" : "neutral"}">${
                      bot.enabled ? "Enabled" : "Disabled"
                    }</span>
                  </div>
                  <div class="team-card-foot">
                    <span>${esc(bot.tools?.length || 0)} tools</span>
                    <span>${memory} memories</span>
                    <span>${routinesCount} routines</span>
                    <span>${workflowsCount} workflows</span>
                  </div>
                  <div class="card-actions">
                    <button type="button" class="btn btn-sm btn-secondary" data-action="open-bot" data-id="${esc(
                      bot.id
                    )}" aria-label="Open ${esc(bot.name)}">${icon(
                      "bot",
                      14
                    )} Open</button>
                    <button type="button" class="btn btn-sm btn-ghost" data-action="open-bot" data-id="${esc(
                      bot.id
                    )}" data-tab="automation" aria-label="Open run and automation for ${esc(
                      bot.name
                    )}">${icon("play", 14)} Run / automation</button>
                  </div>
                </article>`;
              })
              .join("")
          : emptyOps(
              "No teammates yet",
              "Create a bot or install a template to get started.",
              "team"
            )
      }
      <div class="stack mt-1">
        <button type="button" class="btn btn-secondary w-full" data-action="create-bot">${icon(
          "plus",
          14
        )} Create a bot</button>
        <button type="button" class="btn btn-primary w-full" data-action="open-templates">${icon(
          "spark",
          14
        )} Install a template</button>
      </div>
    </div>`;
    html += `<div class="ops-section">
      ${sectionHead("How Bricks works", "")}
      <div class="card card-body">
        Mention a bot to start a run. It reads its own computer, calls tools, and pauses
        for a human yes before external actions. Shared learnings and replayable
        workflows stay reviewable.
      </div>
    </div>`;
    return html;
  }

  // ---------- modals ----------

  function openModal(modal) {
    if (!app.modal) {
      app.modalReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    app.modal = modal;
    app.modalOpenRendered = false;
    document.body.classList.add("modal-open");
    renderModal();
  }

  function closeModal() {
    const returnFocus = app.modalReturnFocus;
    app.modal = null;
    app.modalReturnFocus = null;
    app.modalOpenRendered = false;
    document.body.classList.remove("modal-open");
    const root = $("#modalRoot");
    if (root) root.innerHTML = "";
    if (returnFocus && document.contains(returnFocus)) {
      returnFocus.focus({ preventScroll: true });
    }
  }

  function focusableIn(container) {
    return $$(
      'a[href], button:not([disabled]), textarea:not([disabled]), input:not([disabled]), select:not([disabled]), summary, [tabindex]:not([tabindex="-1"])',
      container
    ).filter((element) => element.offsetParent !== null || element === document.activeElement);
  }

  // First form field wins on open so create/edit modals land on the input
  // the user came to type in; the header close button (the first focusable
  // in DOM order) is only the fallback for field-less dialogs.
  function initialModalFocus(dialog) {
    const field = $(
      "input:not([disabled]), textarea:not([disabled]), select:not([disabled])",
      dialog
    );
    const target = field || focusableIn(dialog)[0] || dialog;
    target.focus({ preventScroll: true });
  }

  function renderModal() {
    const root = $("#modalRoot");
    if (!root) return;
    if (!app.modal) {
      root.innerHTML = "";
      return;
    }
    const previousFocus = focusDescriptor(root);
    let content = "";
    switch (app.modal.type) {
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
    if (!content) return;
    if (previousFocus && restoreFocusDescriptor(root, previousFocus)) {
      return;
    }
    const dialog = root.querySelector('[role="dialog"]');
    if (!dialog) return;
    if (!app.modalOpenRendered) {
      app.modalOpenRendered = true;
      initialModalFocus(dialog);
    } else if (previousFocus) {
      // Focus was inside the modal but its element was rebuilt away (a
      // background refresh landing mid-interaction); keep keyboard users
      // inside the dialog instead of dropping focus to <body>.
      initialModalFocus(dialog);
    }
  }

  function modalCloseButton() {
    return `<button class="icon-btn" data-action="close-modal" aria-label="Close dialog">${icon(
      "close"
    )}</button>`;
  }

  function dialogAttrs(extraClass = "") {
    const cls = extraClass ? `modal ${extraClass}` : "modal";
    return `class="${cls}" role="dialog" aria-modal="true" aria-labelledby="modalTitle" tabindex="-1"`;
  }

  function loadingState(text) {
    return `<div class="loading-state" role="status"><span class="loading-dot"></span><span class="loading-dot"></span><span class="loading-dot"></span><span class="sr-only">${esc(
      text
    )}</span></div>`;
  }

  function modalShell(title, body) {
    return `<section ${dialogAttrs()} data-modal="shell">
      <header class="modal-head">
        <div class="modal-head-main"><h2 id="modalTitle">${esc(title)}</h2></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">${body}</div>
      <footer class="modal-foot"><button class="btn btn-secondary" data-action="close-modal">Close</button></footer>
    </section>`;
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
      return modalShell("Bot", loadingState("Loading the bot…"));
    }
    if (modal.error) {
      return modalShell("Bot", `<div class="result-box error" role="alert">${esc(modal.error)}</div>`);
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

    return `<section ${dialogAttrs("wide")} data-modal="bot">
      <header class="modal-head">
        ${botAvatar(bot, "large")}
        <div class="modal-head-main">
          <h2 id="modalTitle">${esc(bot.name)}</h2>
          <p>@${esc(bot.handle)} · ${esc(bot.title)} · ${esc(
            bot.owner || snapshot().user_name || "team"
          )}'s teammate</p>
        </div>
        ${modalCloseButton()}
      </header>
      <div class="modal-tabs" role="tablist" aria-label="Bot sections">
        ${tabs
          .map(
            (tab) =>
              `<button type="button" role="tab" id="bot-tab-${tab}" aria-controls="bot-tabpanel" aria-selected="${
                modal.tab === tab
              }" tabindex="${modal.tab === tab ? 0 : -1}" data-action="bot-tab" data-tab="${tab}" class="tab ${
                modal.tab === tab ? "active" : ""
              }">${esc(labels[tab])}</button>`
          )
          .join("")}
      </div>
      <div class="modal-body" role="tabpanel" id="bot-tabpanel" aria-labelledby="bot-tab-${
        modal.tab
      }" tabindex="0">${body}</div>
      <footer class="modal-foot">
        <button class="btn btn-danger push-right" data-action="delete-bot" data-id="${esc(
          bot.id
        )}">${icon("trash")} Delete bot</button>
        <button class="btn btn-secondary" data-action="close-modal">Close</button>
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
        <span class="file-view-name">${icon("file", 14)} ${esc(modal.file)}</span>
        <button class="btn btn-sm btn-ghost" data-action="computer-back">${icon(
          "chevron-up",
          14
        )} Back to files</button>
      </div>
      <pre class="file-view">${esc(modal.content)}</pre>`;
      return body;
    }
    if (modal.path !== ".") {
      body += `<div class="mt-1"><button class="btn btn-sm btn-ghost" data-action="computer-up" data-path="${esc(
        modal.path
      )}">${icon("chevron-up", 14)} Up</button></div>`;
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
              <span class="file-icon" aria-hidden="true">${icon(
                entry.kind === "dir" ? "folder" : "file",
                16
              )}</span>
              <span class="file-name">${esc(entry.name)}${entry.kind === "dir" ? "/" : ""}</span>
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
            <span class="pill pill-neutral">${esc(item.kind)}</span>
            <span>${esc(item.source || "memory")}</span>
            ${item.shared ? '<span class="pill pill-blue">shared</span>' : ""}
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
        "Install a template with a routine to add one."
      )}</div>`;
    }
    if (detail.workflows?.length) {
      html += `<div class="detail-block"><h4>Workflows</h4>${detail.workflows
        .map(workflowCard)
        .join("")}</div>`;
    } else {
      html += `<div class="detail-block"><h4>Workflows</h4>${emptyOps(
        "No workflows",
        "Record one from a completed run trace."
      )}</div>`;
    }
    return html;
  }

  // ----- run modal -----

  // Duration for the summary header: the recorded value when present,
  // otherwise the span between the start and finish stamps (legacy runs
  // recorded the stamps before duration_ms existed).
  function runDurationMs(run) {
    if (run.duration_ms != null) return Number(run.duration_ms);
    const start = new Date(run.started_at || "").getTime();
    const finish = new Date(run.finished_at || "").getTime();
    return Number.isFinite(start) && Number.isFinite(finish) && finish >= start
      ? finish - start
      : null;
  }

  function argumentValue(value) {
    if (value == null) return "";
    if (typeof value === "string") return clip(value, 600);
    return clip(pretty(value), 600);
  }

  // Compact key/value rendering for a tool call's arguments. Returns ""
  // for non-object arguments so the caller can fall back to raw JSON.
  function toolArgumentsRows(args) {
    if (!args || typeof args !== "object" || Array.isArray(args)) return "";
    const entries = Object.entries(args);
    if (!entries.length) return "";
    return `<dl class="tool-args">${entries
      .map(
        ([key, value]) =>
          `<dt>${esc(key)}</dt><dd>${esc(argumentValue(value))}</dd>`
      )
      .join("")}</dl>`;
  }

  // Tool failures come back as plain text ("ERROR: ..." from the engine's
  // json_error helper, "DENIED: ..." for policy denials) or, occasionally,
  // as a JSON payload carrying an error field.
  function toolOutputIsError(output) {
    const text = String(output ?? "").trim();
    if (/^(ERROR|DENIED):/i.test(text)) return true;
    try {
      const parsed = JSON.parse(text);
      return Boolean(
        parsed && typeof parsed === "object" && !Array.isArray(parsed) && "error" in parsed
      );
    } catch {
      return false;
    }
  }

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
    if (modal.loading) return modalShell("Run trace", loadingState("Loading run…"));
    if (modal.error || !modal.run) {
      return modalShell(
        "Run trace",
        `<div class="result-box error" role="alert">${esc(modal.error || "Run not found")}</div>`
      );
    }
    const cached = modal.run;
    const freshRun = runById(cached.id);
    if (freshRun) modal.run = freshRun;
    const run = modal.run;
    const bot = botById(run.bot_id);
    const events = (run.events || []).slice().sort((a, b) => a.seq - b.seq);
    const toolCalls = run.tool_calls || [];
    const startedAt = run.started_at || run.created_at;
    const baseTime = new Date(startedAt).getTime();
    const result = run.error
      ? `<div class="result-box error" role="alert">${esc(run.error)}</div>`
      : run.result
        ? `<div class="card result-card"><div class="card-label">Result</div><div class="result-body">${renderMarkdown(
            run.result
          )}</div></div>`
        : "";
    const promptTokens = Number(run.prompt_tokens || 0);
    const completionTokens = Number(run.completion_tokens || 0);
    const totalTokens = promptTokens + completionTokens;
    const durationMs = runDurationMs(run);
    const elapsed =
      durationMs != null
        ? formatDuration(durationMs)
        : ["completed", "failed", "cancelled"].includes(run.status)
          ? "Not recorded"
          : "In progress";
    const tokenSummary = totalTokens
      ? `<div><dt>Tokens</dt><dd>${formatNumber(promptTokens)} prompt + ${formatNumber(
          completionTokens
        )} completion (${formatNumber(totalTokens)} total)</dd></div>`
      : "";
    const finishedSummary = run.finished_at
      ? `<div><dt>Finished</dt><dd>${esc(new Date(run.finished_at).toLocaleString())}</dd></div>`
      : "";
    // Match each tool call to its own tool_result event, in order. The
    // first unconsumed result for the same tool (and, when available, the
    // same arguments) wins, so repeated calls to one tool never all show
    // the last call's output.
    const toolResults = events.filter(
      (event) => event.kind === "tool_result" && event.detail && event.detail.tool
    );
    const consumedResults = new Set();
    function matchToolResult(call) {
      const wanted = JSON.stringify(call.arguments || {});
      let fallback = null;
      for (const event of toolResults) {
        if (consumedResults.has(event)) continue;
        if (event.detail.tool !== call.name) continue;
        if (JSON.stringify(event.detail.arguments || {}) === wanted) {
          consumedResults.add(event);
          return event;
        }
        if (!fallback) fallback = event;
      }
      if (fallback) consumedResults.add(fallback);
      return fallback;
    }

    return `<section ${dialogAttrs("wide")} data-modal="run">
      <header class="modal-head">
        ${botAvatar(bot, "large")}
        <div class="modal-head-main">
          <h2 id="modalTitle">${esc(bot?.name || "Run")} run</h2>
          <p>${esc(run.id)}${bot?.handle ? ` · @${esc(bot.handle)}` : ""} · ${esc(
            timeAgo(run.created_at)
          )}</p>
        </div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <div class="run-hero">
          <div class="run-hero-main">
            <h3 title="${esc(run.trigger || "")}">${esc(oneLine(run.trigger))}</h3>
            <p>${esc(run.mode)} mode · ${toolCalls.length} tool call${
              toolCalls.length === 1 ? "" : "s"
            } · ${events.length} trace events</p>
          </div>
          ${statusPill(run.status)}
        </div>
        <dl class="run-stats">
          <div><dt>Started</dt><dd>${esc(startedAt ? new Date(startedAt).toLocaleString() : "Not recorded")}</dd></div>
          ${finishedSummary}
          <div><dt>Elapsed</dt><dd>${esc(elapsed)}</dd></div>
          <div><dt>Steps</dt><dd>${run.steps}</dd></div>
          ${tokenSummary}
        </dl>
        ${result}
        ${
          toolCalls.length
            ? `<div class="detail-block"><h4>Tool calls</h4>${toolCalls
                .map((call) => {
                  const match = matchToolResult(call);
                  const output =
                    match && match.detail && match.detail.result != null
                      ? String(match.detail.result)
                      : "";
                  const outputIsError = output ? toolOutputIsError(output) : false;
                  const callStatus = match
                    ? outputIsError
                      ? "failed"
                      : "completed"
                    : run.status === "failed" || run.status === "cancelled"
                      ? "failed"
                      : run.status;
                  const argRows = toolArgumentsRows(call.arguments);
                  const matchTime = match ? new Date(match.at).getTime() : NaN;
                  const callOffset =
                    Number.isFinite(matchTime) && Number.isFinite(baseTime)
                      ? Math.max(0, matchTime - baseTime)
                      : null;
                  return `<article class="card tool-call">
                    <div class="card-top">
                      <div class="card-title">${esc(humanTool(call.name))}
                        <div class="card-sub"><code>${esc(call.name)}</code>${
                          callOffset != null ? ` · +${esc(formatDuration(callOffset))}` : ""
                        }</div>
                      </div>
                      ${statusPill(callStatus)}
                    </div>
                    ${
                      argRows
                        ? `<div class="tool-args-block">${argRows}</div>`
                        : `<details class="arguments-block"><summary>${icon(
                            "chevron-right",
                            14
                          )} Arguments</summary><pre class="code-block">${esc(
                            pretty(call.arguments || {})
                          )}</pre></details>`
                    }
                    ${
                      output
                        ? `<div class="tool-output${outputIsError ? " is-error" : ""}"><span class="card-label">${
                            outputIsError ? "Error" : "Result"
                          }</span><pre class="tool-result">${esc(
                            clip(output, 4000)
                          )}</pre></div>`
                        : ""
                    }
                  </article>`;
                })
                .join("")}</div>`
            : ""
        }
        <div class="detail-block">
          <h4>Trace</h4>
          ${events.length ? `<div class="timeline">${events.map((event) => {
                const eventTime = new Date(event.at).getTime();
                const offset = Number.isFinite(eventTime) && Number.isFinite(baseTime) ? Math.max(0, eventTime - baseTime) : null;
                const isError =
                  event.kind.includes("error") ||
                  event.kind.includes("failed") ||
                  event.kind.includes("denied") ||
                  event.kind.includes("rejected") ||
                  Boolean(event.detail && event.detail.error);
                const hasDetail =
                  event.detail != null &&
                  event.detail !== "" &&
                  !(typeof event.detail === "object" && !Object.keys(event.detail).length);
                return `<div class="timeline-item ${esc(event.kind)}${isError ? " is-error" : ""}">
                  <span class="timeline-icon" aria-hidden="true">${icon(traceIcon(event.kind), 16)}</span>
                  <div class="timeline-main">
                    <div class="timeline-top">
                      <span class="timeline-title">${esc(event.title)}</span>
                      <span class="timeline-kind">${esc(event.kind)}</span>
                      <span class="timeline-time">${esc(clock(event.at))}${
                        offset != null ? ` · +${esc(formatDuration(offset))}` : ""
                      }</span>
                    </div>
                    ${
                      hasDetail
                        ? `<details class="timeline-details" ${isError ? "open" : ""}><summary>${icon(
                            "chevron-right",
                            14
                          )} Details</summary><pre class="code-block">${esc(
                            pretty(event.detail)
                          )}</pre></details>`
                        : ""
                    }
                  </div>
                </div>`;
              }).join("")}</div>` : emptyOps("No trace yet", "Trace events appear here while the run is in progress.", "history")}
        </div>
      </div>
      <footer class="modal-foot">
        <button class="btn btn-secondary" data-action="close-modal">Close</button>
        ${
          bot
            ? `<button class="btn btn-secondary" data-action="open-bot" data-id="${esc(
                bot.id
              )}">${icon("bot")} Open bot</button>`
            : ""
        }
        ${
          toolCalls.length
            ? `<button class="btn btn-primary" data-action="save-workflow" data-id="${esc(
                run.id
              )}">${icon("book")} Save as workflow</button>`
            : ""
        }
      </footer>
    </section>`;
  }

  // ----- templates and management modals -----

  function createTeamModal() {
    return `<section ${dialogAttrs()} data-modal="create-team">
      <header class="modal-head">
        <div class="modal-head-main"><h2 id="modalTitle">Create a team</h2><p>Teams group your bots and channels.</p></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <label class="field"><span>Team name</span><input class="input" id="ctName" type="text" placeholder="e.g. Finance" autocomplete="off"></label>
        <label class="field"><span>Description <span class="muted">(optional)</span></span><input class="input" id="ctDesc" type="text" placeholder="What this team does"></label>
      </div>
      <footer class="modal-foot">
        <button class="btn btn-secondary" data-action="close-modal">Cancel</button>
        <button class="btn btn-primary" data-action="submit-create-team">Create team</button>
      </footer>
    </section>`;
  }

  function createChannelModal() {
    return `<section ${dialogAttrs()} data-modal="create-channel">
      <header class="modal-head">
        <div class="modal-head-main"><h2 id="modalTitle">New channel</h2><p>Add a channel to ${esc(currentTeam()?.name || "this team")}.</p></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <label class="field"><span>Channel name</span><input class="input" id="ccName" type="text" placeholder="e.g. triage" autocomplete="off"></label>
        <label class="field"><span>Purpose <span class="muted">(optional)</span></span><input class="input" id="ccPurpose" type="text" placeholder="What this channel is for"></label>
      </div>
      <footer class="modal-foot">
        <button class="btn btn-secondary" data-action="close-modal">Cancel</button>
        <button class="btn btn-primary" data-action="submit-create-channel">Create channel</button>
      </footer>
    </section>`;
  }

  function createBotModal() {
    return `<section ${dialogAttrs()} data-modal="create-bot">
      <header class="modal-head">
        <div class="modal-head-main"><h2 id="modalTitle">Create a bot</h2><p>A specialist teammate with its own computer.</p></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <label class="field"><span>Name</span><input class="input" id="cbName" type="text" placeholder="e.g. Support Bot" autocomplete="off"></label>
        <label class="field"><span>Handle <span class="muted">(optional, @name)</span></span><input class="input" id="cbHandle" type="text" placeholder="support" autocomplete="off"></label>
        <label class="field"><span>Title <span class="muted">(optional)</span></span><input class="input" id="cbTitle" type="text" placeholder="Customer support"></label>
        <label class="field"><span>Avatar emoji <span class="muted">(optional)</span></span><input class="input" id="cbAvatar" type="text" placeholder="🤖" maxlength="4"></label>
        <label class="field"><span>Instructions <span class="muted">(optional)</span></span><textarea class="textarea" id="cbInstructions" rows="4" placeholder="How this bot should work…"></textarea></label>
        ${
          currentTeam()
            ? `<p class="muted form-note">Creating in ${esc(currentTeam().name)}. The bot gets its own private computer.</p>`
            : `<p class="muted form-note">No team selected. Create a team first, or create this bot unaffiliated.</p>`
        }
      </div>
      <footer class="modal-foot">
        <button class="btn btn-secondary" data-action="close-modal">Cancel</button>
        <button class="btn btn-primary" data-action="submit-create-bot">Create bot</button>
      </footer>
    </section>`;
  }

  function teamSettingsModal() {
    const team = currentTeam();
    if (!team) return modalShell("Team", `<div class="result-box">No team selected.</div>`);
    return `<section ${dialogAttrs()} data-modal="team-settings">
      <header class="modal-head">
        <div class="modal-head-main"><h2 id="modalTitle">Team settings</h2><p>${esc(team.id)}</p></div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <label class="field"><span>Team name</span><input class="input" id="tsName" type="text" value="${esc(team.name)}"></label>
        <label class="field"><span>Description</span><input class="input" id="tsDesc" type="text" value="${esc(team.description || "")}"></label>
      </div>
      <footer class="modal-foot">
        <button class="btn btn-danger push-right" data-action="delete-team">${icon("trash")} Delete team</button>
        <button class="btn btn-secondary" data-action="close-modal">Cancel</button>
        <button class="btn btn-primary" data-action="submit-team-settings">Save</button>
      </footer>
    </section>`;
  }

  function openTemplates() {
    openModal({ type: "templates" });
  }

  function templatesModal() {
    const cards = app.templates
      .map(
        (template) => `<article class="card template-card">
          <div class="template-top">
            <span class="avatar">${esc(template.avatar || initials(template.name))}</span>
            <div>
              <h3>${esc(template.name)}</h3>
              <p>@${esc(template.handle)} · ${esc(template.title)}</p>
            </div>
          </div>
          <div class="template-desc">${esc(template.description)}</div>
          <div class="template-foot">
            <span class="pill pill-neutral">${esc(template.tools?.length || 0)} tools</span>
            ${
              template.installed
                ? `<span class="pill pill-green push-right">Installed</span>`
                : `<button class="btn btn-sm btn-primary push-right" data-action="install-template" data-handle="${esc(
                    template.handle
                  )}">${icon("plus", 14)} Install</button>`
            }
          </div>
        </article>`
      )
      .join("");
    return `<section ${dialogAttrs("wide")} data-modal="templates">
      <header class="modal-head">
        <div class="modal-head-main">
          <h2 id="modalTitle">Templates</h2>
          <p>Recipes with instructions, tools, policy, memory, files, routines, and workflows.</p>
        </div>
        ${modalCloseButton()}
      </header>
      <div class="modal-body">
        <div class="template-grid">${cards || emptyOps("No templates", "The registry is empty.")}</div>
      </div>
      <footer class="modal-foot"><button class="btn btn-secondary" data-action="close-modal">Close</button></footer>
    </section>`;
  }

  // ----- creation / management actions -----

  async function createTeam() {
    const name = ($("#ctName")?.value || "").trim();
    const description = ($("#ctDesc")?.value || "").trim();
    if (!name) {
      toast("Team name is required", "error");
      return;
    }
    const team = await api("/api/teams", {
      method: "POST",
      body: { name, description },
    });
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
    if (!name) {
      toast("Channel name is required", "error");
      return;
    }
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
    if (!name) {
      toast("Bot name is required", "error");
      return;
    }
    const handle = ($("#cbHandle")?.value || "").trim();
    const body = {
      name,
      title: ($("#cbTitle")?.value || "").trim(),
      instructions: $("#cbInstructions")?.value || "",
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
    if (!name) {
      toast("Team name is required", "error");
      return;
    }
    await api(`/api/teams/${encodeURIComponent(team.id)}`, {
      method: "PATCH",
      body: { name, description },
    });
    toast("Team updated", "success");
    closeModal();
    await refresh();
  }

  async function deleteTeam() {
    const team = currentTeam();
    if (!team) return;
    const ok = window.confirm(
      `Delete team "${team.name}"?\n\nThis deletes its channels, messages, bots, and their computers. This cannot be undone.`
    );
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
    const ok = window.confirm(
      `Delete bot "${name}"?\n\nThis removes it, its memory, automation, and its private computer. This cannot be undone.`
    );
    if (!ok) return;
    await api(`/api/bots/${encodeURIComponent(id)}`, { method: "DELETE" });
    toast(`Deleted ${name}`, "success");
    closeModal();
    await refresh();
  }

  // ---------- actions ----------

  async function approveOne(id, approved) {
    await api(`/api/approvals/${encodeURIComponent(id)}/${approved ? "approve" : "reject"}`, {
      method: "POST",
    });
    toast(approved ? "Action approved" : "Action rejected", approved ? "success" : "");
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
    toast(`Saved workflow "${workflow.name}"`, "success");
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
    closeMentionPopover();
    const button = $(".send-btn");
    if (button) {
      button.disabled = true;
      button.setAttribute("aria-busy", "true");
    }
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
      if (button) {
        button.removeAttribute("aria-busy");
      }
      updateSendButton();
    }
  }

  function resizeComposer() {
    const input = $("#composerInput");
    if (!input) return;
    input.style.height = "auto";
    input.style.height = `${Math.min(input.scrollHeight, 190)}px`;
  }

  function updateSendButton() {
    const input = $("#composerInput");
    const button = $(".send-btn");
    if (!input || !button || button.getAttribute("aria-busy") === "true") return;
    button.disabled = !input.value.trim() || !currentChannel();
  }

  function insertMention(handle) {
    const input = $("#composerInput");
    if (!input) return;
    if (handle) {
      const mention = `@${handle} `;
      if (!input.value.includes(mention)) {
        input.value = `${input.value.trimEnd()}${input.value.trim() ? " " : ""}${mention}`;
      }
      input.focus();
      input.setSelectionRange(input.value.length, input.value.length);
      closeMentionPopover();
    } else {
      const prefix = input.value && !/\s$/.test(input.value) ? " " : "";
      input.value = `${input.value}${prefix}@`;
      input.focus();
      input.setSelectionRange(input.value.length, input.value.length);
      updateMentionPopover();
    }
    resizeComposer();
    updateSendButton();
  }

  // ---------- drawers and live connection ----------

  function setDrawer(name) {
    const appEl = $("#app");
    if (!appEl) return;
    const sidebarOpen = name === "sidebar";
    const opsOpen = name === "ops";
    const drawer = sidebarOpen ? $("#sidebar") : opsOpen ? $("#ops") : null;
    // Capture the opener before the panels behind the scrim go inert, so
    // closing (Escape, scrim, toggle, resize) can hand focus back to it.
    if (drawer && !app.drawerReturnFocus) {
      app.drawerReturnFocus =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    appEl.classList.toggle("sidebar-open", sidebarOpen);
    appEl.classList.toggle("ops-open", opsOpen);
    document.body.classList.toggle("drawer-open", sidebarOpen || opsOpen);
    const openSidebar = $('[data-action="open-sidebar"]');
    const toggleOps = $('[data-action="toggle-ops"]');
    if (openSidebar) openSidebar.setAttribute("aria-expanded", String(sidebarOpen));
    if (toggleOps) toggleOps.setAttribute("aria-expanded", String(opsOpen));
    const main = $("#main");
    const sidebar = $("#sidebar");
    const ops = $("#ops");
    const back = [main, sidebar, ops].filter(Boolean);
    if (sidebarOpen) {
      main?.setAttribute("inert", "");
      main?.setAttribute("aria-hidden", "true");
      ops?.setAttribute("inert", "");
      ops?.setAttribute("aria-hidden", "true");
      sidebar?.removeAttribute("inert");
      sidebar?.removeAttribute("aria-hidden");
    } else if (opsOpen) {
      main?.setAttribute("inert", "");
      main?.setAttribute("aria-hidden", "true");
      sidebar?.setAttribute("inert", "");
      sidebar?.setAttribute("aria-hidden", "true");
      ops?.removeAttribute("inert");
      ops?.removeAttribute("aria-hidden");
    } else {
      back.forEach((panel) => {
        panel.removeAttribute("inert");
        panel.removeAttribute("aria-hidden");
      });
    }
    if (drawer) {
      // Move focus inside the drawer (its close control first) once the
      // slide-in starts; keyboard users land in the panel they opened
      // instead of on a toggle that just went inert.
      const target =
        $('[data-action="close-panels"]', drawer) || focusableIn(drawer)[0] || drawer;
      requestAnimationFrame(() => target.focus({ preventScroll: true }));
    } else {
      const returnFocus = app.drawerReturnFocus;
      app.drawerReturnFocus = null;
      if (returnFocus && document.contains(returnFocus)) {
        returnFocus.focus({ preventScroll: true });
      }
    }
  }

  function closeDrawers() {
    setDrawer(null);
  }

  // ---------- event wiring ----------

  function toast(message, kind = "") {
    const root = $("#toastRoot");
    if (!root) return;
    const item = document.createElement("div");
    item.className = `toast ${kind}`.trim();
    item.setAttribute("role", kind === "error" ? "alert" : "status");
    item.textContent = message;
    root.appendChild(item);
    setTimeout(() => {
      item.classList.add("leaving");
      setTimeout(() => item.remove(), 220);
    }, 3800);
  }

  function updateLive() {
    const pill = $("#livePill");
    if (pill) {
      pill.classList.toggle("offline", !app.sseOpen);
      pill.innerHTML = `<i aria-hidden="true"></i> ${app.sseOpen ? "Live" : "Polling"}`;
    }
    renderSidebarFooter();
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

  function isActionBusy(action, id) {
    return Boolean(app.busyActions[`${action}:${id || ""}`]);
  }

  function busyAttrs(action, id) {
    return isActionBusy(action, id) ? 'disabled aria-busy="true"' : "";
  }

  function runAction(button, fn) {
    if (!button || button.dataset.busy === "1") return;
    const key = `${button.dataset.action || ""}:${button.dataset.id || ""}`;
    if (app.busyActions[key]) return;
    app.busyActions[key] = true;
    button.dataset.busy = "1";
    button.disabled = true;
    button.setAttribute("aria-busy", "true");
    Promise.resolve()
      .then(fn)
      .catch((error) => toast(error.message, "error"))
      .finally(() => {
        delete app.busyActions[key];
        delete button.dataset.busy;
        if (document.contains(button)) {
          button.disabled = false;
          button.removeAttribute("aria-busy");
        } else {
          // A refresh replaced the ops rail while the action ran. Repaint
          // it so the fresh button reflects the cleared busy state instead
          // of staying disabled under the new markup.
          renderOps();
        }
      });
  }

  document.addEventListener("click", (event) => {
    const target = event.target.closest("[data-action]");
    if (!target) {
      if (app.mention.open && !event.target.closest(".composer, .mention-popover")) {
        closeMentionPopover();
      }
      return;
    }
    const action = target.dataset.action;
    const id = target.dataset.id;

    if (action === "close-modal") {
      if (target.classList.contains("modal-backdrop") && event.target !== target) return;
      closeModal();
      return;
    }

    if (action === "close-panels") {
      closeDrawers();
      return;
    }
    if (action === "open-sidebar") {
      setDrawer($("#app")?.classList.contains("sidebar-open") ? null : "sidebar");
      return;
    }
    if (action === "toggle-ops") {
      setDrawer($("#app")?.classList.contains("ops-open") ? null : "ops");
      return;
    }
    if (action === "select-mention") {
      event.preventDefault();
      selectMention(Number(target.dataset.index));
      return;
    }
    if (action === "retry") {
      runAction(target, refresh);
      return;
    }

    event.preventDefault();

    if (action === "select-channel") {
      app.channelId = id;
      localStorage.setItem("bricks.channel", id);
      app.lastRenderedChannel = null;
      closeDrawers();
      renderAll();
      return;
    }

    if (action === "prefill") {
      const input = $("#composerInput");
      input.value = target.dataset.text || "";
      input.focus();
      resizeComposer();
      updateSendButton();
      updateMentionPopover();
      return;
    }

    if (action === "mention") {
      insertMention(target.dataset.handle || "");
      return;
    }

    if (action === "insert-mention") {
      insertMention(target.dataset.handle || "");
      return;
    }
    if (action === "open-templates") {
      openTemplates();
      return;
    }
    if (action === "open-bot") {
      closeDrawers();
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
    const tab = event.target.closest("#opsTabs [data-tab]");
    if (!tab) return;
    setOpsTab(tab.dataset.tab);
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
    if (event.key === "Escape") {
      if (app.modal) {
        event.preventDefault();
        closeModal();
        return;
      }
      if (app.mention.open) {
        event.preventDefault();
        closeMentionPopover();
        return;
      }
      if ($("#app")?.classList.contains("sidebar-open") || $("#app")?.classList.contains("ops-open")) {
        event.preventDefault();
        closeDrawers();
        return;
      }
    }
    if (app.modal && event.key === "Tab") {
      const dialog = $("#modalRoot")?.querySelector('[role="dialog"]');
      if (!dialog) return;
      const focusable = focusableIn(dialog);
      if (!focusable.length) {
        event.preventDefault();
        dialog.focus({ preventScroll: true });
        return;
      }
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      const active = document.activeElement;
      if (event.shiftKey) {
        if (active === first || !dialog.contains(active)) {
          event.preventDefault();
          last.focus({ preventScroll: true });
        }
      } else if (active === last || !dialog.contains(active)) {
        event.preventDefault();
        first.focus({ preventScroll: true });
      }
    }
  });

  function bind() {
    const form = $("#composer");
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      sendMessage();
    });
    const input = $("#composerInput");
    input.addEventListener("input", () => {
      resizeComposer();
      updateSendButton();
      updateMentionPopover();
    });
    input.addEventListener("keydown", (event) => {
      if (app.mention.open) {
        if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          event.preventDefault();
          const count = app.mention.items.length;
          const delta = event.key === "ArrowDown" ? 1 : -1;
          app.mention.index = (app.mention.index + delta + count) % count;
          renderMentionPopover();
          return;
        }
        if (event.key === "Enter" || event.key === "Tab") {
          event.preventDefault();
          selectMention(app.mention.index);
          return;
        }
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          closeMentionPopover();
          return;
        }
      }
      if (event.key === "Enter" && !event.shiftKey) {
        event.preventDefault();
        sendMessage();
      }
    });
    const opsTabs = $("#opsTabs");
    if (opsTabs) {
      opsTabs.addEventListener("keydown", (event) => {
        const currentIndex = ["review", "activity", "team"].indexOf(app.opsTab);
        if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
          event.preventDefault();
          const delta = event.key === "ArrowRight" ? 1 : -1;
          const tabs = ["review", "activity", "team"];
          const next = tabs[(currentIndex + delta + tabs.length) % tabs.length];
          setOpsTab(next, true);
        } else if (event.key === "Home") {
          event.preventDefault();
          setOpsTab("review", true);
        } else if (event.key === "End") {
          event.preventDefault();
          setOpsTab("team", true);
        }
      });
    }
    // Bot modal tabs follow the same WAI-ARIA pattern as the ops rail:
    // roving tabindex (rendered in botModal) plus Left/Right/Home/End.
    // Delegated because the modal markup is rendered on demand.
    document.addEventListener("keydown", (event) => {
      const tabButton = event.target.closest?.(".modal-tabs [data-action='bot-tab']");
      if (!tabButton || !app.modal || app.modal.type !== "bot") return;
      const tabs = ["profile", "computer", "memory", "automation"];
      const current = tabs.indexOf(app.modal.tab);
      let next = null;
      if (event.key === "ArrowRight") next = tabs[(current + 1) % tabs.length];
      else if (event.key === "ArrowLeft") next = tabs[(current - 1 + tabs.length) % tabs.length];
      else if (event.key === "Home") next = tabs[0];
      else if (event.key === "End") next = tabs[tabs.length - 1];
      if (!next) return;
      event.preventDefault();
      app.modal.tab = next;
      renderModal();
      // renderModal's focus restore lands back on the previously active
      // tab button (it still exists, now tabindex="-1"); move explicitly.
      const button = $(`#bot-tab-${next}`);
      if (button) button.focus();
    });
    // A drawer opened at phone width must not stay "open" (with the main
    // column inert) after the window grows past the drawer breakpoints.
    window.addEventListener("resize", () => {
      const appEl = $("#app");
      if (!appEl) return;
      if (
        window.innerWidth > 1180 &&
        (appEl.classList.contains("sidebar-open") || appEl.classList.contains("ops-open"))
      ) {
        closeDrawers();
      }
    });
    resizeComposer();
    updateSendButton();
  }

  async function boot() {
    bind();
    await refresh();
    connectEvents();
    setInterval(refresh, 10000);
  }

  boot();
})();
