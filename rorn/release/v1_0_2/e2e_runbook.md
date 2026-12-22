# Rorn v1.0.2 Offline End-to-End Execution Runbook

Run all steps from the `rorn/` root, with network access disabled and no
third-party Rust dependencies.

## Exact execution order

1. Verify the release artifact lock:

   ```bash
   ./tests/artifact_lock/verify_artifact_lock.sh
   ```

2. When Cargo and a usable local cache/toolchain are present, test the three
   std-only release crates offline:

   ```bash
   RORN_RUN_CARGO_OFFLINE=1 cargo test --offline \
     --manifest-path bridge/ffi_rs/Cargo.toml
   RORN_RUN_CARGO_OFFLINE=1 cargo test --offline \
     --manifest-path tests/rir_decoder_rs/Cargo.toml
   RORN_RUN_CARGO_OFFLINE=1 cargo test --offline \
     --manifest-path tests/shard_engine_rs/Cargo.toml
   ```

   Cargo execution is optional for doc-only and toolchain-less hosts. It must
   never require a registry download or external crate cache.

3. Run the Python `ctypes` contract smoke test:

   ```bash
   python3 interop/python/rorn_ctypes.py --self-test
   ```

   If a Rust shared library is built locally, pass it with
   `--lib <librorn_ffi_bridge.so|dylib|dll>` for live C-ABI calls.

4. Run the complete consolidated gate:

   ```bash
   chmod +x scripts/build_phase.sh tests/e2e_offline/verify_e2e_offline.sh
   ./scripts/build_phase.sh --all
   ./tests/e2e_offline/verify_e2e_offline.sh
   ```

5. Record the release-commit handoff and tag only after every available gate
   passes and every skipped platform/toolchain check is explicitly noted:

   ```bash
   git add rorn
   git diff --cached --stat
   git tag -a v1.0.2 -m "Rorn v1.0.2"
   git push origin main
   git push origin v1.0.2
   ```

## Android fallback and ABI rules

Release handoff covers `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64`.
Fallback routing is fallback-only: native fallback may run only after an
explicit primary implementation error. It must never convert malformed `.rir`,
bad `.rshard` CRC, or memory-budget rejection into hidden success.

## Offline guarantees

No `.env` file is required or permitted. The release uses no network API,
telemetry sink, third-party crate dependency, runtime download, or registry
lookup. `RORI` and `RSHD` magic, C-ABI/WIT status codes, and artifact digests
remain deterministic and independently verifiable offline.
