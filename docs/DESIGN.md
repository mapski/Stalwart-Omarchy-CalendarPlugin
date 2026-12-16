# Stalwart Calendar · v0.2.0

A click on the center clock should answer three questions. What happens next? Which days are busy? Do I owe anyone a reply?

## Month and agenda

Keep the time readable on a glass bar. On the left, a six-week month with distinct marks for today, the selected day and each calendar. On the right, a scrolling week beginning on the selected date. Timed appointments use local time. Overnight events continue onto the next day. An invitation has its own reply action. Keep titles off the bar and out of notifications.

![Month and agenda](../preview.png)

## One meeting at a time

Selecting a row keeps the month in view. The detail pane shows the organizer, time and destination before any action. A reply should go through Stalwart once. A delete should say whether it will cancel a meeting. Do not attempt to resolve invitations that only exist in email. Open Bulwark for those, for recurring series management and for moderator privileges.

![Meeting detail](meeting.png)

## Accounts and calendars

Combine the selected calendars across saved sign-ins. Each sign-in owns its credentials, and each JMAP account owns its visibility, calendar choices and colours. Start with the previous account for each login. Additional shared accounts require a checkmark. A star identifies the preferred destination for new events. If that account cannot accept a write, ask the user to choose another. Keep read-only calendars visible and exclude them from the create menu.

![Account and calendar selection](calendars.png)

## Implementation and checks

1. Build a native bar widget using the scoped bar facade and a lazy KeyboardPanel. Preserve the center clock slot and route the existing calendar shortcut to the new ID. Compare the API on 4.5.0 and 4.6.1.
2. Discover the HTTPS session and OAuth endpoints. Request only the calendar scope. Keep rotating tokens in Secret Service and credentials out of QML. Use the server's JMAP Calendars API directly. No extension on the mail server is required.
3. Fetch a bounded date range. Query one calendar per filter with recurrence expansion, deduplicate by event ID within an account, then fetch in batches. Preserve events with identical IDs from different accounts. Merge them in local date and time order. Mark intersecting timed appointments with a single pass over the sorted list. Adjacent appointments and all-day entries do not trigger warnings. Use the server's UTC instants for timed events. Refresh on open, on demand, after writes and periodically while visible. Stop periodic work on close.
4. Capture the sign-in key, account ID and state when opening an event. Route each change to that exact account. Check the calendar, rights, sender or attendee identity and server state before writing. Send each requested change once. Refresh on conflicts or uncertain outcomes. Never queue a blind retry.
5. Exercise request and response handling against fixtures. Validate, lint, rescan, open and close in the running shell. Capture only synthetic appointments. Check live discovery and read access separately from the tests for destructive operations.

## Resource use

Run one helper per refresh. Up to three profiles connect concurrently and each profile reuses its JMAP session for all selected accounts. Store one account record per source in the response. Events carry an index into that same response. A new snapshot can reorder these indices, so actions use the captured account record. Keep colours stable across account reordering and temporary outages. Preserve healthy sources when a server rejects one account.

## Source notes

The [Omarchy manual](https://omarchy.org/manual/shell-plugins/), [developer guide](https://plugins.omarchy.org/develop.html), [4.6.1 shell contract](https://github.com/basecamp/omarchy/blob/v4.6.1/docs/omarchy-shell.md) and packaged clock establish the integration. The Arch package on the development machine omits the Markdown reference.

The [Stalwart calendar guide](https://stalw.art/docs/collaboration/calendar/), [scheduling policy](https://stalw.art/docs/collaboration/scheduling/), [OAuth registration](https://stalw.art/docs/auth/oauth/register-client/), [server query implementation](https://github.com/stalwartlabs/stalwart/blob/v1.2.4/crates/jmap/src/calendar_event/query.rs) and [Bulwark JMAP client](https://github.com/bulwarkmail/webmail/blob/1.22.2/lib/jmap/client.ts) determine the wire format. The [Bulwark calendar](https://bulwarkmail.org/docs/features/calendar) remains the full editor.

Design references include [tmn73's clock and month](https://github.com/tmn73/omarchy-calendar), [Datebook's invitations](https://github.com/jonspinks/omarchy-calendar) and [Calendar Agenda's date grouping](https://github.com/brm-src/omarchy-calendar-agenda). The implementation and screenshots are original.
