# How Grok Bot works — evidence dossier

Research date: **2026-12-03**. All quotes below are from official grok.com pages
fetched on that date. This document separates **documented product behavior** from
**inferences** and from **what Bricks implements**.

## TL;DR

Grok Bot is marketed as an **AI teammate with a computer**. The official material
describes seven core mechanisms:

1. **A chat surface** — bots live in Slack and Teams, work in threads, and can be
   handed work like a colleague.
2. **A persistent cloud computer per person** — desktop, filesystem, terminal,
   apps, and signed-in websites; bots can use it like a remote desktop.
3. **Workflow learning** — teach a task by recording it or describing it once;
   the bot remembers the steps and repeats them.
4. **Three ways to invoke work** — direct chat, routines/triggers (schedules and
   events), and other bots.
5. **Multi-bot collaboration** — specialists message and trigger each other, work
   in group chats, and expose their steps to humans.
6. **Memory with governance** — conversations and team preferences persist;
   shared learnings can be reviewed before they change the team bot.
7. **Policy and approvals** — a separate review agent plus allow/block lists
   decides what a bot may do; sends, spend, deletes, and publishes can require a
   human "yes". Work happens in an isolated environment.

## Evidence

### 1. Bots act as chat teammates

Source: <https://grok.com/product/bot> (fetched 2026-12-03)

> "Bots work right in Slack and Teams, like any teammate. Ask them questions, hand
> them work, or loop them into a thread."

> "People and Bots work together in Slack or Teams. Bots bring in other Bots when
> they need help, and your team sees every step."

> "Bots work with your entire team, know your business, take initiative, and come
> back with finished work."

### 2. Every bot has its own computer

Source: <https://grok.com/product/bot>

> "Every Bot works inside the limits you set, on its own machine, with your
> credentials kept safe."
>
> "One machine per person — Everyone gets their own cloud computer, and only their
> Bots can use it."
>
> "Credentials stay with you — Passwords, 2FA codes, and payment details stay
> private. Bots work inside the sessions you sign in to."

Source: <https://grok.com/guides/bot/grok-bot-101> (Grok Bot 101, Sep 11 2026)

> "Grok Bot is an agent with a computer."
>
> "The computer lives in the cloud. It has a desktop, a filesystem, a terminal,
> and apps. If I click the bot's window, I can use that machine like a remote
> desktop. The bot has the same access I do."

> "When a flow needs me, the bot can hand the desktop back the same way a remote
> computer would. I fill in a CAPTCHA or 2FA login. It can also send me a secure
> form for a password or an API key."

### 3. Workflows can be taught once and replayed

Source: <https://grok.com/product/bot>

> "Show your Bot a workflow once. It remembers the steps and does them on its own
> after that."

Source: <https://grok.com/guides/bot/grok-bot-101>

> "Because it has a real computer, I can teach it a workflow by recording a task
> or by writing a prompt."

### 4. Three invocation modes: chat, routines/triggers, other bots

Source: <https://grok.com/guides/bot/grok-bot-101>

> "There are three ways to talk to a bot.
> 1. **Chat:** Send it a message.
> 2. **Routines and triggers:** A bot can set its own schedule or listen for
>    events from other apps. It can watch a Slack thread or a GitHub PR.
> 3. **Other bots:** Bots can message each other and trigger each other."

> "Bots notice what's coming up and suggest what they can take on."
> — product page, on initiative

### 5. Specialists collaborate

Source: <https://grok.com/guides/bot/grok-bot-101>

> "I treat bots as specialists. Because they can talk to each other, one
> specialist can ask another for help."
>
> "You can drop several into a group chat. A weekday routine can route a request
> through different bots until the job is done."

Source: <https://grok.com/marketplace> — many listed bots are deliberately narrow
("one job"), e.g. Projects Manager "never does the specialist work itself".

### 6. Memory and reviewable team learning

Source: <https://grok.com/product/bot>

> "Bots keep context from conversations, learn how your team works, and suggest
> ways to improve themselves."

Source: <https://grok.com/guides/bot/grok-bot-for-admins> (Nov 30 2026)

> "Each Team Bot builds a shared memory of how your team works: its decisions,
> preferences, and best practices."
>
> "When someone teaches the Bot something meant for the whole team, it saves that
> as a suggestion, and the owner or a Manager approves or rejects it before it
> changes the Bot for everyone."

### 7. Policy, review, and human approval

Source: <https://grok.com/product/bot>

> "Approval before it ships — You choose which actions need a yes, like sending,
> spending, deleting, and publishing."

Source: <https://grok.com/guides/bot/grok-bot-101>

> "Bots are kept in check by permissions, a reviewer, and allow/block lists. You
> write the rules in natural language in Settings > General > Agent. A separate
> review agent checks proposed actions and can allow, block, or escalate to you.
> Allow and block lists steer that reviewer. You are trusting the model to follow
> what you wrote. The work still happens in an isolated environment."

Source: <https://grok.com/guides/bot/grok-bot-for-admins>

> "Enforce Auto-review ... Then add **Ask first** rules for actions such as
> external emails, payments, production deployments, and accepting legal terms."

> "To inspect actions Bots took, use **Action Recording** with OpenTelemetry
> Export."

### 8. Templates are recipes, not clones

Source: <https://grok.com/guides/bot/templates-for-grok-bot> (Sep 8 2026)

> "Templates create a blueprint for another user to launch a copy of your bot.
> That means they're not getting an exact one-to-one clone of your bot, so
> sensitive information like custom code and scripts are not included."

> "When you create a template, you create a copy of the bot's instructions,
> relevant memories and skills, and specific plugins."

> "Templates will not share any personal or private skills, or private
> information."

Source: <https://grok.com/marketplace> — "94 ready-made Bots"; add-to-Bot links are
one-click installs.

### 9. Access control and audit (enterprise)

Source: <https://grok.com/guides/bot/grok-bot-for-admins>

> "Owners have full control to change, train, and delete the bot."
> "Managers can change its settings, share it, and review what it learns."
> "Collaborators can use it, chat with it, and teach it."

> "Chats are private. The owner and Managers can't read another member's
> individual chat with the Bot."

> "On Enterprise, use **Conversation Insights** ... **Audit Log** ... **Action
> Recording**."

### 10. Meetings and voice (adjacent features)

Source: <https://grok.com/product/bot>

> "Add a Bot to your Google Meet, Zoom, or Teams call. It listens in, jumps into
> the chat when it can help, and follows through after."

Source: <https://grok.com/guides/bot> — 24 guides including "Giving Grok Bot a
Voice".

These are real product surfaces but outside the scope of this reference build.

## What is publicly documented vs. inferred

| Claim | Status |
|---|---|
| Chat teammate in Slack/Teams | Documented |
| Cloud desktop + filesystem + terminal + apps | Documented |
| Human takes over for CAPTCHA/2FA; secure secret form | Documented |
| Teach by recording a workflow | Documented |
| Routines, schedules, event triggers | Documented |
| Bot-to-bot messages/triggers, group chats | Documented |
| Persistent memory, reviewable shared learnings | Documented |
| Separate review agent, allow/block lists, approvals | Documented |
| Templates include instructions/memories/skills/plugins, not secrets | Documented |
| How the VM is built (Firecracker? containers? VNC?) | **Not documented** |
| Which model/version powers a Bot | **Not documented** on these pages |
| How the Slack/Teams app is implemented | **Not documented** |
| How recordings are converted into reusable steps | **Not documented** |
| Marketplace review/security pipeline | **Not documented** here |

The implementation in this repo therefore copies **observable mechanics**, not
Grok's internal architecture. See `docs/ARCHITECTURE.md` for the mapping and the
deliberate simplifications.

## Sources

- <https://grok.com/product/bot>
- <https://grok.com/guides/bot>
- <https://grok.com/guides/bot/grok-bot-101>
- <https://grok.com/guides/bot/grok-bot-for-admins>
- <https://grok.com/guides/bot/templates-for-grok-bot>
- <https://grok.com/marketplace>
- <https://grok.com/guides/bot/giving-grok-bot-a-voice> (referenced, not used)
