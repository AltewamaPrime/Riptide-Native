# CBV upload lifetime and submit refresh

The loader keeps one host upload buffer per `(title address, size, host descriptor
handle)` (`ConstantUpload` in `hle/d3d12_xs.rs`). The key is stable for the title's
constant-buffer source; creating another view over the same source reuses the same
host upload and only refreshes its bytes.

## Rule

1. **Creation** allocates a host `UPLOAD` buffer of `constant_bytes(size)` (rounded
   to 256 bytes, capped at 64 KiB), maps it persistently, copies the title bytes and
   zeroes the rounded tail.
2. **Reuse** is by the full key above. A new view with the same title/size/handle
   finds the existing record and refreshes it instead of allocating another buffer.
3. **Refresh** happens at the queue submit entry, in both `ExecuteCommandLists` and
   `ExecuteCommandListsX`: every live upload is re-copied from its title range before
   the host lists are submitted. This is the reference's submit-time rule, not a
   creation-time snapshot.
4. **Lifetime** is process-long. The host may still read the upload while the GPU is
   executing, so the loader does not release or recycle it without a completion fence;
   the per-key persistent buffer is the safe current policy. Recycling a frame's
   uploads belongs after a proven queue-idle/fence point, not in this slice.
5. **Failure** to read the title source is `CBV-SOURCE-UNREADABLE`, not a zero-filled
   substitute; the upload is left as-is so the next refresh can retry.

## Difference from the reference

The reference uses a per-list 256-byte scratch pool and copies constants at record or
submit time. The native path keeps the upload alive across submits because the live
queue contract does not yet expose a completion fence to the CBV cache; the keyed
persistent buffer avoids re-creating host resources and keeps the submit refresh
authoritative. The gap is bounded by the number of distinct keys the title uses.

## Test

`hle::d3d12_xs::tests::constant_upload_refresh_reuses_the_same_upload_across_two_submits`
builds the same `ConstantUpload`, refreshes it with `0x5A`, changes the source to
`0xA5`, refreshes again, and checks the first 16 bytes and the zeroed tail each time.
It runs in the Windows loader suite; no title or GPU is needed.
