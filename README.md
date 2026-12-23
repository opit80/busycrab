<p align="center">
  <img src="./assets/readme/hero.svg" width="100%" alt="Busycrab: your Discord profile shows what Claude is doing right now. A sample card says: Claude, writing code, 3 of 5 steps.">
</p>

[![CI](https://github.com/opit80/busycrab/actions/workflows/ci.yml/badge.svg)](https://github.com/opit80/busycrab/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/opit80/busycrab)](https://github.com/opit80/busycrab/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-d97757)](LICENSE)

Busycrab puts an animated card on your Discord profile while you use the Claude desktop app or Claude Code. It appears when Claude opens, follows what Claude is doing, and disappears when Claude closes. There is nothing to add to Claude: no plugin, no hook.

<p align="center">
  <img src="https://raw.githubusercontent.com/opit80/claude-rpc-art/main/day/thinking-opus.gif" width="15%" alt="Thinking">
  <img src="https://raw.githubusercontent.com/opit80/claude-rpc-art/main/day/coding-sonnet.gif" width="15%" alt="Writing code">
  <img src="https://raw.githubusercontent.com/opit80/claude-rpc-art/main/day/reading-haiku.gif" width="15%" alt="Reading the code">
  <img src="https://raw.githubusercontent.com/opit80/claude-rpc-art/main/night/web-fable.gif" width="15%" alt="Browsing the web">
  <img src="https://raw.githubusercontent.com/opit80/claude-rpc-art/main/day/shipping.gif" width="15%" alt="Shipping code">
  <img src="https://raw.githubusercontent.com/opit80/claude-rpc-art/main/snow/done.gif" width="15%" alt="Task complete">
</p>

- **19 states, each with its own scene:** thinking, writing code, running tests, waiting for your answer, several agents at once, and more. Clawd dresses to match the model, and the scenery follows the time of day and the season.
- **Several sessions at once:** the picture shows every task, with all their agents circling in the sky behind them. The title counts them (“2× Opus 5.6 → 8 subagents”), and the tooltip counts sessions and agents together by model (“6× Opus 5.6 · 4× Fable 5.2”), with the tokens and the cost of the last 24 hours.
- **What you did:** model, steps, tokens, working time, changed lines, streak, and what the same tokens would cost on the Claude API.
- **Your card, your words:** change what each state says, shows and looks like, or switch the card off for that state.
- **16 languages**, set separately for the card and for the app.

## Install

You need Windows 10 or 11, the Discord desktop app, and [Node.js](https://nodejs.org) 22.18 or newer.

1. Download the zip from the [latest release](https://github.com/opit80/busycrab/releases/latest).
2. Unpack it into a folder where it can stay.
3. Run `setup.cmd`.

Busycrab now starts with Windows and waits for Claude. The programs are not signed, so Windows may warn you the first time. To remove Busycrab, run `uninstall.cmd` and delete the folder.

If your friends see nothing, turn on sharing of your activity in Discord under User Settings, Activity Privacy. For anything else, open **Settings** in Busycrab: the troubleshooter there checks the usual reasons and says what to do.

## Make it yours

Click the crab next to the clock for the quick panel, or double-click it for the app. Every switch on the Card page says what it writes on the card, and the card turns to it at once. **One state** gives each of the 19 states its own text, contents and animation.

<p align="center">
  <img src="./assets/readme/card.png" width="100%" alt="The Card page: the card with arrows to its pages, and beside it a switch for each thing it can show, with the text it would write">
</p>

Your texts can contain live values: `{model}` `{tokens}` `{month}` `{total}` `{time}` `{added}` `{removed}` `{streak}` `{rank}`.

<p align="center">
  <img src="./assets/readme/statistics.png" width="49%" alt="The Statistics page: tokens by day and model, cost, best day and busiest hour">
  <img src="./assets/readme/edit-layout.png" width="49%" alt="Edit mode: pages and blocks can be moved, resized and hidden">
</p>

**Edit layout** on the Settings page lets you drag pages and blocks into the order you like. (The numbers in these pictures are made up.)

## Privacy

Busycrab reads the session files that Claude Code keeps in `~/.claude`, and the desktop app's own session records to notice work over SSH. It never changes them.

| Goes to Discord | Never leaves your computer |
|---|---|
| What Claude is doing ("Writing code") | Chat titles and messages |
| Model name, number of agents and steps | Commands, file names and paths |
| Token count, cost, time, lines, streak, rank | The text of the steps |
| The project folder's name, **only if you turn it on** | Your Claude login, which is never read |

You can switch off each of these, or the whole card. There is no server and no telemetry. Discord loads the pictures from [claude-rpc-art](https://github.com/opit80/claude-rpc-art) on GitHub.

## Good to know

- The cost is an estimate from the public API prices. It is not what you pay for a Claude plan.
- The tray icon and the app are for Windows. On macOS and Linux only the card could work, with `npm start`; that is untested.
- Most translations were not checked by native speakers. Corrections are welcome.

## Build it yourself

```powershell
git clone https://github.com/opit80/busycrab
cd busycrab
npm run app     # the desktop app; needs Rust 1.99 and the Visual Studio C++ build tools
npm run setup   # downloads the animations (475 MB), builds the tray icon and starts everything
```

Without `npm run app` you still get the card, the tray icon and the quick panel. How the parts work together is described in [CONTRIBUTING.md](CONTRIBUTING.md).

All settings are in `~/.busycrab/config.json` and take effect when you save the file; [`src/config.ts`](src/config.ts) lists them.

## Credits

The Discord connection, the GIF encoder and the SVG helpers come from [T3Code RPC](https://github.com/SSHdotCodes/t3code-rpc) by SSHdotCodes (MIT). The desktop app is built with [GPUI](https://www.gpui.rs) and [gpui-component](https://github.com/longbridge/gpui-component).

Busycrab is unofficial fan work and not affiliated with Anthropic or Discord. Claude, the Claude logo and Clawd belong to Anthropic; the MIT license covers the code, not these marks.
