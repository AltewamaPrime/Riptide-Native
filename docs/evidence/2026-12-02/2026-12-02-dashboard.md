command: GH_TOKEN=$(gh auth token) python3 tools/dashboard.py --readme README.md
date: 2026-12-02
host: WSL Kali Linux; Python 3.14.7; network only to api.github.com; no title
result: the marked README block is generated idempotently; two runs produce the same SHA-256; the block reports 38 merged PRs and 64 closed issues for the last 7 days.

## Two runs

```text
$ GH_TOKEN=$(gh auth token) python3 tools/dashboard.py
updated README.md: 7 days, 2537 bytes
$ sha256sum README.md
2eb0ce2c684fcd2ac0dd443eddc6b5b6d6355f35b5fa3751ecfed36043150816  README.md
$ GH_TOKEN=$(gh auth token) python3 tools/dashboard.py
updated README.md: 7 days, 2537 bytes
$ sha256sum README.md
2eb0ce2c684fcd2ac0dd443eddc6b5b6d6355f35b5fa3751ecfed36043150816  README.md
```

Only `README.md` between `<!-- dashboard:start -->` and `<!-- dashboard:end -->` changes.
The block counts are complete (`38` merged PRs, `64` closed issues) and the lists are
capped at 10 with a `+N more` line.

## Workflow

`.github/workflows/dashboard.yml` parses with `yaml.safe_load`; it runs daily at 04:23 UTC
and on `workflow_dispatch`, with `contents: write`. It runs the same Python command with
`GH_TOKEN: ${{ github.token }}`, then commits with the Actions bot identity only when
`README.md` changed. No other file is added by the workflow.

## Scope

One Python tool, one workflow and the marked README block. No game data. The scheduled
run itself is not exercised locally; its commands and YAML are.
