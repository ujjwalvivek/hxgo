# hxgo docs

The project's front page is the [README](../README.md) at the root of the repo.

| Doc | What's in it |
|---|---|
| [setup.md](setup.md) | Install, build, run, Tailscale, the home screen, language servers, configuration, tests, troubleshooting |
| [keymap.md](keymap.md) | The pad, the quick switcher, the key grid, the insert row, terminal and agent keys, `:` commands |
| [architecture.md](architecture.md) | How the PC and the phone fit together, the protocols, persistence, security and the design rules |
| [../PROTOCOL.md](../PROTOCOL.md) | The wire protocol, which is the source of truth |
| [media/](media/) | The README's hero image and the screenshots the keymap uses (made by `web/scripts/shots.mjs`, which also takes every newer screen) |
| [../media/](../media/) | The icons, wordmark and launch screens, paper and rose, made by `media/build.py` |

Screenshots are taken at iPhone size from the mock server: `cd web; npm run build; npm run mock`, then `npm run shots`.
