# Contributing

Bug reports, corrected translations and new scenes are welcome.

## How it fits together

| Part | Where | What it does |
|---|---|---|
| Service | `src/` | Reads Claude's session files, decides what the card says and sends it to Discord. TypeScript that Node runs directly, without a build. |
| Tray icon | `tray/` | Waits for Claude, starts and stops the service, shows the quick panel. C# and WPF, built with the compiler that comes with Windows. |
| Desktop app | `app/` | Preview, statistics and settings. Rust and GPUI. It only shows what the service writes; see [`app/CONTRACT.md`](app/CONTRACT.md). |
| Animations | `src/render/` | Every scene is drawn as SVG and encoded as a GIF. The results are in [claude-rpc-art](https://github.com/opit80/claude-rpc-art). |

## Before you open a pull request

```powershell
npm ci
npm run check   # types
npm test
cd app; cargo clippy --all-targets -- -D warnings; cargo test
```

`cargo test` needs the normal profile: with `--release` the tests cannot find the buttons.

## Translate

1. Correct a language in `src/locales/` and, for the troubleshooter, in `src/doctor-text.ts`.
2. To add one, copy `src/locales/en.ts`, register it in `src/i18n.ts` and add it to `src/doctor-text.ts`.
3. Run `npm test`. It finds missing texts, lost placeholders and lines that are too long for the card.

## Change a scene

The scenes are in `src/render/scenes.ts`. `node scripts/sheet.ts sheet.png` draws all of them on one sheet; `npm run art -- --only coding` renders one into `art/` (needs `npm ci` and ffmpeg).

## Rules

- Nothing that Claude or the user wrote may reach the card: no messages, titles, commands or paths.
- The service has no runtime dependencies.
