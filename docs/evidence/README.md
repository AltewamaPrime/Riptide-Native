# Evidence

Everything here is produced by a command we can name. One directory per date,
`YYYY-MM-DD/`.

Each file must start with:

```text
command: <exact command line>
date: <YYYY-MM-DD>
host: <machine / GPU / OS, enough to reproduce>
result: <one-line summary of what the file shows>
```

Rules:

- Logs, counts, hashes and text dumps only. **No title memory, no extracted assets, no
  frame captures.** Those stay outside the repository.
- A number that appears in `docs/STATUS.md` or a commit message must point at a file
  here, or at a primary source with a URL and date.
- Binary evidence that is ours (a rendered PNG of our own test scene) is allowed only
  if it contains no title content. When in doubt, leave it out.
- Large logs are truncated with the full command and the exact filter used to produce
  the excerpt.
