# Layout artifacts

`layouts/` holds curated, tracked layouts. `layouts/shiro/` is the shipped
layout. Generated artifacts go to `runs/<name>/`, which is ignored by git.

`generate --layout <name>` creates `runs/<name>/` with:

- `layout.txt` — selected 30-character layout.
- `generate.txt`, `generate.json` — full generation record.
- `analysis.txt`, `analysis.json` — analysis under the saved config.
- `config.yaml.bak` — exact config snapshot used for the run.
- `README.md` — generated summary and reproduction command.
- `xkb/<name>`, `xkb/install.sh` — XKB symbols and installer.

`runs/latest` is a local convenience symlink to the current layout file. It is
ignored by git; the shipped layout is always at `layouts/shiro/layout.txt`.

To keep a generated layout in the repository, review the run artifacts and
curate them under `layouts/<name>/` before committing.
