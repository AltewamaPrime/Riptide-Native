command: git clone <remote> a && git clone <remote> b  # simulated concurrent master push
date: 2026-12-04
host: WSL/Linux; git 2.x; no network
result: A rejected dashboard push is rebased onto the new master and the retry succeeds; the observed non-fast-forward failure is reproduced and cleared.
title: Dashboard push retry after concurrent merges

# Dashboard push retry after concurrent merges

Run `47254010597` failed after the dashboard committed its generated files:

```text
To https://github.com/Nixitov/Riptide-Native
 ! [rejected]        master -> master (non-fast-forward)
error: failed to push some refs
```

The job now retries up to three times: on a rejected push it runs
`git pull --rebase origin master` and pushes the rebased bot commit again.

Simulated with a bare remote and two clones (A merges, B commits the generated file):

```text
$ git -C b push origin master
first_push_exit=1
To .../remote.git
 ! [rejected]        master -> master (fetch first)
$ git -C b pull --rebase origin master && git -C b push origin master
retry_push_exit=0
$ git -C remote.git log --oneline -2 master
86d1222 bot
2c7b8f8 merge
```

`python3 -c 'yaml.safe_load(...)'` accepts the workflow. The generated
STATUS/README/SVG step is unchanged; only the push is retried.
