command: cargo test --locked -p riptide-pack --test pack_build
date: 2026-12-03
host: WSL/Linux; synthetic census/blobs; no title, no GPU
result: 9 tests pass, including ./in.census, blobs/<hash>, and symlink-to-census conflicts. The repro now exits 1 before opening the output; census hash is unchanged.

# pack-build canonical output conflicts (#403)

`pack-build` now canonicalizes `--census`, `--blobs`, `--out`, `--report`, and `--manifest` before any write. An output that resolves to the census, inside the blobs directory, or to another output is rejected with both paths named. The check runs before the output is opened.

```text
pack-build --census in.census --blobs blobs --out ./in.census
exit=1
pack-build: pack /tmp/.../in.census resolves to the census /tmp/.../in.census
before=cb9d5ba4f2d23a26543a906808ec3eb0f8e5f58165c84e551526eba1b82a63b8
after =cb9d5ba4f2d23a26543a906808ec3eb0f8e5f58165c84e551526eba1b82a63b8
```

Tests also cover `--out blobs/<hash>` and a Unix symlink to the census. `cargo test -p riptide-pack --test pack_build` reports 9 passed.
