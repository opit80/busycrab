# Desktop app contract

The app is a view. The Node service owns the data, the settings and every translation.

## Locations
- Home: `$BUSYCRAB_HOME`, else `%USERPROFILE%\.busycrab`.
- Root (repo or install folder): `$BUSYCRAB_ROOT`, else the parent of the folder that holds the exe. The exe ships as `<root>/app/busycrab-app.exe`.
- Animations: `<root>/art/<path>`, for example `snow/coding-opus.gif`. Rank badges: `<root>/art/rank-<0-5>.png`.

## Read
- `<home>/state.json`, field `panel`. `state` is `live`, `waiting` (for Discord), `hidden` or `closed` (Claude is not running; `details` is then empty). Type: `Panel` in `src/menu.ts`. Rewritten whenever something changes (about every 2 s while Claude works). A read can land mid-write: keep the last good value.
- `<home>/stats.json`. Type: `StatsView` in `src/stats.ts`. Written only on the `app` command, atomically.
- All text shown to the user comes from these two files. The app has no strings of its own except the name Busycrab.

`panel.discord` is the card as Discord accepted it last (`details`, `state`, both tooltips, the badge under art/) with Discord's own heading; `details`, `art` and `start` go with it. Discord limits updates, so a change may show here a few seconds after it shows in `preview`. It is filled while the card is hidden too, and empty when Claude is closed.

## Arrangement
`panel.layout` (rules in `src/layout.ts`): the pages in order and whether they are shown; every block with its `place` (a page, `side` for the left column, or `hidden`), `half` width, and what it allows: `fixed` (keeps its page, cannot be hidden), `small` (also fits the left column), `halves` (may take half the width). `custom` is true when it differs from the default. The live card is not a block: it always tops the left column. The button that starts the arranging (`layout.text.edit`) is only on the Settings page; the one that ends it is on every page.

## States
`panel.preview` holds every state of the card (coding, waiting, finished …) exactly as Discord would show it, made by the same code as the live card, and what the user changed for that state only. `current` is the state on Discord right now; its preview is the newest card, which Discord may get a few seconds later, and the others are made from the live sessions (what those do not know, such as steps, is an example). `lines` are the texts the second line goes through, each of them once; each stays for `rotateSec` seconds (0: only the first). `general` is the card without the settings of single states: its `parts` are the general switches (the same ids as in `chips`), its `ownLine` the general one. A part's `note` is what it puts on the card and `at` the line that holds it (-1 while it is off); in `look` and `tone` the `note` says what the choice does. `picture`, `costume` and `background` are ids from the lists next to `states`; `dressed` is false when the chosen picture has no costumes. A hidden state (`shown.checked` false) still has its preview.

## Write
Send a command as UTF-8 to the pipe `\\.\pipe\busycrab-<home with every run of characters outside [A-Za-z0-9_] replaced by "-">`, one command per connection (see `Send` in `tray/Tray.cs`). The service greets with its pid.
If the pipe does not exist (Claude is closed), run `node <root>/src/cli.ts send "<command>"` without a console window. It edits the settings file and rewrites state.json and stats.json. The first run can take 15 s, later ones about 1 s.

| Command | Effect |
|---|---|
| `app` | refresh stats.json (on start, and when the statistics page opens or the language changes) |
| `show`, `snooze` | show or hide the card, hide for an hour |
| any `id` in `chips`, `look`, `tone`, `switches`, `languages.card`, `languages.panel` | toggle or select it |
| `text:<field id>=<value>` | set a text from `editor`; an empty value restores the built-in one (max 120 characters) |
| `text-reset` | restore every text |
| `preview.states[].shown.id`, `.parts[].id` | toggle it for that state only; a state follows the general settings until then |
| `<text.id or ownLine.id>=<value>` of a state | set its text; empty: the built-in text, or the general own line. Both know the placeholders below, the text also {n} |
| `state:<id>:art:<picture id>` | show another animation; the state's own id restores it |
| `state:<id>:costume:<id>`, `state:<id>:background:<id>` | choose one from the lists; `general` follows the general settings |
| `state:<id>:reset` | forget everything for that state, its text included |
| `layout:<json>` | save the arrangement: `{"pages":[{"id","shown"}],"blocks":[{"id","place","half"}]}`; the whole arrangement each time, blocks of one place in their order. Impossible places are corrected |
| `layout-reset` | back to the default arrangement |

Troubleshooter: `node <root>/src/cli.ts doctor --json` prints `[{ ok: true|false|null, name, fix? }]` (null is a note, not a failure). It takes a few seconds.

## Own-line placeholders
`{model} {tokens} {month} {total} {time} {added} {removed} {streak} {rank}`

## Start arguments
`busycrab-app.exe [--page card|animations|stats|settings]`. The tray uses it: the open button and a double-click pass nothing, the numbers in the popup pass `--page stats`. Without a page the first visible one opens, and a hidden page never does (see Arrangement). If the app is already open, the second start hands the page to it, brings it to the front and exits.
