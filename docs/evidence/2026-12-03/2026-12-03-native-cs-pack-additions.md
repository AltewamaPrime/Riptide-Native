# #499: the missing (Cs) containers and the first AOT pack additions

**Status:** partial. 2441 of the 2682 unique missing `(Cs)` containers are
translated and merged offline; 240/241 are blocked by `riptide-verify`
(`unknown instruction record code 38`); console slot 57
`CreateGraphicsPipelineStateX` is still pending.

- Issue: #499.
- Parent: #483 / #490 (the bind is a PSO-creation gap).
- Run 30: `%TEMP%\opencode\riptide-wall-30\stderr.log`, `wall-report.md`
  (first refused Dispatch at line 67383; 2682 missing Cs).
- Run 31: `%TEMP%\opencode\riptide-wall-31\stderr.log`, `wall-report.md`;
  dump `%TEMP%\opencode\riptide-cs-dump-31`.
- Merge log: `%TEMP%\opencode\native-pack-run.log`.
- Run 32: `%TEMP%\opencode\riptide-wall-32\stderr.log`, `wall-report.md`.
- Pack: `%TEMP%\opencode\riptide-native-pso-release.hsh` (260,488,262 bytes).

## Enumeration

`tools/missing-cs.py` parses the loader log:

```text
SHADER-PREPARE native console shader: native container <key> is not in the
  translation pack: pipeline <key> (Cs) is not in the pack ... bytes=...
  blake3=... -> E_FAIL
D3D12-PSO compute call #<n> ... blake3=... node_mask=<n> flags=0x<n>
```

Run 31 was made with `RIPTIDE_PSO_LOG_ALL=1` (all compute calls, not only the
first 64) and `RIPTIDE_SHADER_DUMP`:

```text
missing-cs: lines=2689 unique=2682 dumps=2682/0 inferred=0
  stages={'Cs': 2682} node_masks={'1/0x0': 2682}
```

So every missing container is a compute shader, all with `node_mask=1` and
`flags=0`, and every one has a dumped container. The manifest is
`%TEMP%\opencode\missing-cs-run31.tsv` (container, node_mask, flags, expected
key, blake3, bytes, line).

## Offline merge

`tools/missing-cs.py` writes the manifest; the offline builder consumes it:

```text
native_pack --merge-manifest <out.hsh> <existing.hsh> <manifest.tsv>
```

The new mode is needed because the existing `--merge` hardcodes
`native_pack_flags(0, 0)`; these compute keys use `node_mask=1`, so a (0, 0)
merge would produce different keys. The mode translates and verifies each
container and compares the computed key to the manifest's expected key before
inserting.

Run:

```text
NATIVE-PACK manifest merged=2441 failed=241 mismatch=0 duplicate=0
  pack=260488262 path=%TEMP%\opencode\riptide-native-pso-release.hsh
```

The 241 failures are 240 unique verify rejections
`ModuleParse: Cannot parse the DXIL module: unknown instruction record code
38.` plus one non-verify failure. No key mismatches and no duplicate keys: the
2441 added entries match the runtime keys exactly.

## Run 32: the pack unlocks the compute dispatches

`RIPTIDE_NATIVE_PACK=riptide-native-pso-release.hsh`, no dump, no all-call log:

```text
result: timed out after 300s (killed)
presents=2173
translated=1994
native_refused=151
draws=0
first DEVICE-REMOVED: absent
```

- `SHADER-PREPARE ... (Cs) is not in the pack` drops from 2682 to **151**.
- `Dispatch without a bound host pipeline` drops from **25 to 0**.
- The run no longer stops at the `0x40` VCRUNTIME access violation: it keeps
  presenting (2173 frames) until the 300 s harness bound.
- It still has `draws=0`, so the graphics PSO path (slot 57) is still the
  draw wall.

Of the 151 remaining misses, **150 match the 240 verifier-rejected files**;
90 rejected files were not reached in this run; one miss is not in the failed
file set and needs its own look. The immediate blocker for the 150 is the
verifier's record-code-38 gap, not the front end translation.

## What is next

1. Teach `riptide-verify` the DXIL instruction record code 38, re-run the
   offline merge for the 240 rejected containers, and verify the 151 drop.
2. Implement console slot 57 `CreateGraphicsPipelineStateX` from the console
   pipeline state to a real host PSO (no stub bind, no fabricated PSO); this is
   still why `draws=0`.
3. #490 stays draft: the Game Init return branch is no longer the immediate
   wall in run 32 (the pack removed the `0x40` crash), and the item remains
   unproven.

The depth-53 UAV skip, slot 25, identity, pack/profile and phase guard are
unchanged. No runtime translation was added.
