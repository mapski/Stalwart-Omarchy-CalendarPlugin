# Stalwart Calendar for Omarchy

**v0.2.1** brings your Stalwart accounts together in one month view, a seven-day agenda and a single list of meeting requests. Click the clock, pick a date and see where your calendars overlap.

![Month grid and seven-day agenda in the Omarchy shell](preview.png)

*Captured in the running Omarchy shell with synthetic appointments. Preview mode disables network calls and writes.*

## What you can do

- **Keep your clock.** Choose 12-hour or 24-hour time, with or without seconds, weekday, date, ISO week or a stacked vertical layout. The panel follows your theme, language settings and motion preferences.
- **See several accounts together.** Choose any combination of accounts and calendars. Each event shows its source and colour. Timed appointments that overlap stay in separate rows with an overlap label.
- **Plan a week.** Up to three coloured dots per date show which calendars have events. The agenda includes all-day appointments, overnight events and recurring occurrences. Stalwart expands recurrences in the local time zone.
- **Schedule a meeting.** Enter guest addresses and review the invitation before sending. Open a meeting to accept, tentatively accept or decline. A Join button appears for HTTPS conference links in the event’s virtual locations.
- **Make changes safely.** Remove a single event or confirm an organizer cancellation. The helper checks access and the server’s state before a change. Refresh if someone else has changed the calendar.

| Answer an invitation | Choose the calendars to show |
| --- | --- |
| ![Meeting request with organizer and RSVP actions](docs/meeting.png) | ![Sign-in, account and multi-calendar picker](docs/calendars.png) |

## Choose calendars and colours

Open **Calendars** or press **C**. Each account has its own checkbox. Hide an entire account for the weekend or uncheck individual calendars. Turning an account back on restores its selection. Click a calendar’s coloured dot to choose another colour. A unique server colour is used first when available. The plugin picks a local alternative for missing or duplicate colours. Changes stay on this computer.

Click the star next to your preferred account to make it the default for new events. The **+ Event** form lets you change the account and calendar before saving. If the default is hidden or unavailable, choose the destination explicitly. Only selected, writable calendars appear. For invitations, review the sender and guests before confirming. Replies and removals use the account that owns the selected event.

![New event with a choice of account and calendar](docs/new-event.png)

## Install

The target is Omarchy 4.5.x and 4.6.x using the built-in bar. This version was run on Omarchy 4.6.1, Qt 6.12.1 and Hyprland 0.57.2. The 4.5.0 shell was checked statically and its menu was tested with isolated settings. No second Quickshell instance is needed.

### Dependencies

Use Git, stable Rust with Cargo, a C/C++ build toolchain, CMake and the Arch `libsecret` package for `secret-tool`. Unlock a Secret Service keyring such as GNOME Keyring. The browser login uses `xdg-open`. Omarchy supplies the terminal and web app launchers. For development checks, install Node.js, Clippy, rustfmt and Qt’s `qmllint`.

The repository is public. Review the source before enabling the plugin. If you want to replace the built-in clock, confirm the download and **decline the prompt to enable it immediately**. The replacement step below puts the new clock in the original slot.

Build the helper locally after installation. Cargo uses the committed lockfile and builds in the user cache, outside the watched plugin directory. The build installs the helper at `~/.local/bin/stalwart-calendar`. No root access is required.

```bash
omarchy plugin add https://github.com/mapski/Stalwart-Omarchy-CalendarPlugin.git
cd ~/.config/omarchy/plugins/io.github.mapski.stalwart-calendar
./tools/build
omarchy plugin validate "$PWD"
omarchy-shell shell rescanPlugins
```

### Replace the built-in clock

Version 0.2.1 fixes a privacy issue in `replace-clock` and `restore-clock`. Rebuild the helper before using either command. Each temporary copy starts with owner-only access. The helper preserves the original file permissions on replacement and removes the temporary copy if a step fails.

Run this with the built-in clock still on your bar. It preserves the position and format, adapts the Clock menu and routes **Super + Ctrl + Alt + D** to the plugin. It backs up the affected files in `~/.config/stalwart-calendar/before-*` and prints the path.

```bash
~/.local/bin/stalwart-calendar replace-clock
omarchy-shell shell reloadConfig
hyprctl reload
hyprctl configerrors
```

The automatic setup expects the standard user `shell.json`, menu extension and Hyprland Lua bindings. If you manage linked dotfiles or already override these shortcuts, edit your own configuration instead. Set the center clock entry’s `id` to `io.github.mapski.stalwart-calendar` and retain its other keys. A plain plugin enable puts it beside the clock.

### Connect to Stalwart

Open the clock, then **Calendars → Add account**. The first connection opens the method chooser directly. Pick a short local profile name, your Stalwart HTTPS origin (for example `https://mail.example.org`) and optionally the Bulwark webmail origin. Use a different profile name for each login. Reusing a name replaces its local sign-in.

- **Browser sign-in** requests only `urn:ietf:params:oauth:scope:calendars` through [Stalwart’s device flow](https://stalw.art/docs/auth/oauth/authorization/). Verify the displayed code and approve calendar access in your browser. This uses your usual interactive login and MFA.
- **App password** uses [a separate device credential](https://stalw.art/docs/auth/authentication/app-password/) under **Account → Credentials → App Passwords**. Enter your account name and the new app password in the masked local prompt. Restrict permissions on the server. The default can inherit account permissions and bypass the interactive second factor. Keep your phone’s credential separate.

Reopen the clock to load the account. Repeat **Add account** for each independent login, even on the same server. Check which identity your browser shows before approving the device code. Each sign-in can also expose shared JMAP accounts. Enable those individually in **Calendars**. A terminal check prints counts without event names.

```bash
~/.local/bin/stalwart-calendar check
```

## Usage

| Control | What it does |
| --- | --- |
| Left-click the clock or **Super + Ctrl + Alt + D** | Open or close the calendar |
| Right-click the clock | Cycle through the available clock formats |
| Middle-click the clock | Open the system time zone picker |
| **Display** | Preview clock formats and change the first weekday or automatic refresh |
| **W** or the week-number heading | Switch between Sunday and Monday |
| Left / Right, **[** / **]**, or scroll over the grid | Move one month |
| Up / Down or **{** / **}** | Move one year |
| **T** or Enter | Return to today |
| **N**, **C**, **R** | New event, calendars, refresh |
| Tab / Shift + Tab in the agenda | Move between bar panels |
| Escape | Go back or dismiss the panel |

![Display controls showing the built-in time and date formats](docs/display.png)

Double-click the year bar to open Display. A birth year and life expectancy enable the optional life progress bar. Double-click that bar to clear it. Event times follow the bar’s 12/24-hour preference. New timed events use a 24-hour start and a duration in minutes.

## Sync and privacy

The widget runs in `omarchy-shell`. A short-lived Rust process connects directly to the [Stalwart calendar API](https://stalw.art/docs/collaboration/calendar/). It reads a 49-day window covering the month grid and agenda, on open, after a write, on refresh and once a minute while browsing. Disable periodic refresh in Display. Closing the panel stops polling.

The helper reads up to three sign-ins in parallel. Each sign-in uses its own authenticated session. Automatic refresh skips sign-ins with all accounts hidden. If a source fails, the others stay visible. Open **Calendars** for the error and press the refresh button to retry. There is no separate calendar daemon or disk cache of events.

Each request uses verified HTTPS. The JMAP session and OAuth endpoints must stay on the configured Stalwart origin. Secrets stay in Secret Service. Profile names, account labels, origins, IDs, colours and visibility preferences are stored in the user configuration directory. The panel receives event details through a local process pipe. As with all Omarchy plugins, installed shell code runs with your user permissions.

**Requests** lists pending invitations across enabled calendars for the displayed seven days. A meeting spanning several days appears once per occurrence. Stalwart handles [scheduling mail](https://stalw.art/docs/collaboration/scheduling/) once per operation. A successful save confirms the calendar change. Guest delivery depends on the server. Use **Bulwark** for invitations still only in your mailbox, editing series, deleting recurring or multi-calendar events, and moderator controls. The button opens the selected date in the web app, which has its own sign-in and account selection. Calendar-only access does not read mail.

The helper supports up to 32 selected calendars per account and 2,048 displayed occurrences across the combined window. Large responses, errors and conflicts are surfaced in the panel. Refresh before retrying an uncertain write. No offline changes are queued.

## Update or remove

After `omarchy plugin update io.github.mapski.stalwart-calendar`, review the changes, run `./tools/build` in the plugin checkout and run `omarchy-shell shell reloadPlugins`. If the shell still shows the previous panel, sign out and back in to clear cached QML. Reapply `replace-clock` if an Omarchy update changes the Clock menu.

When upgrading from 0.1, the previous active sign-in remains the default. Each saved login starts with its previously selected JMAP account and calendar choices. Review **Calendars** to hide any you prefer to keep separate.

To remove a saved login, substitute its local profile name for `Personal`. Repeat for each profile you want to disconnect. Also revoke the connected app or device password in Stalwart if retiring the device. Run `restore-clock` only if you previously used `replace-clock`. Otherwise remove the widget from its bar slot before removing the checkout.

```bash
~/.local/bin/stalwart-calendar forget Personal
~/.local/bin/stalwart-calendar restore-clock
omarchy-shell shell reloadConfig
hyprctl reload
hyprctl configerrors
omarchy plugin remove io.github.mapski.stalwart-calendar
rm -f ~/.local/bin/stalwart-calendar
```

Backups and build artifacts remain in the user configuration and cache directories. Removing the plugin does not delete server calendars.

## Development

Run `./tools/check` for the Rust tests, date and rendering safeguards, manifest validation and strict QML lint. Fixtures exercise three accounts with identical event IDs, independent selections, partial failures and write routing. The script exposes the shell’s runtime `qs` import namespace in a temporary directory outside the checkout.

See the [design and source notes](docs/DESIGN.md) for the API choices and references. Released under the [MIT license](LICENSE).
