# lume-air_quality

Air-quality slide bundle and sidecar for the VRX-64 stack.

## Build

```bash
cd /home/rodgerbenham/.openclaw/workspace/lume-air_quality
./build.sh
```

Outputs:

- `air_quality.vzglyd`
- `air_quality_slide.wasm`
- `sidecar.wasm`

## Run On Native

```bash
cargo run --manifest-path /home/rodgerbenham/.openclaw/workspace/VRX-64-native/Cargo.toml -- \
  --scene /home/rodgerbenham/.openclaw/workspace/lume-air_quality/air_quality.vzglyd
```

## Local Web Preview

The preview crate no longer ships its own browser player shell. It builds the bundle, builds `VRX-64-web`, serves a one-slide local repo, and redirects `/preview/` into the canonical `VRX-64-web/web-preview/view.html` player.

```bash
cargo run --manifest-path /home/rodgerbenham/.openclaw/workspace/lume-air_quality/preview/Cargo.toml --
```

Open:

```text
http://127.0.0.1:8765/preview/
```

## Tracing

### Native

```bash
cargo run --manifest-path /home/rodgerbenham/.openclaw/workspace/VRX-64-native/Cargo.toml -- \
  --trace \
  --scene /home/rodgerbenham/.openclaw/workspace/lume-air_quality/air_quality.vzglyd
```

### Web

1. Run the local preview server shown above.
2. Open `http://127.0.0.1:8765/preview/`.
3. Click `Start Trace`.
4. Reproduce the issue.
5. Click `Stop & Download`.

Both hosts produce direct `*.perfetto.json` artifacts that open in Perfetto.

The slide and sidecar already emit trace scopes around:

- `vzglyd_init`
- `vzglyd_update`
- `channel_poll`
- payload apply / overlay serialize
- live fetch / parse / encode

This repo is also the reference example for the automatic wrapper path:

- `vzglyd_slide::export_traced_entrypoints!` for the slide ABI
- `vzglyd_sidecar::export_traced_main!` for the sidecar

The host runtimes add the boundary traces around wasm calls, channel transfer, uploads, and render work.
