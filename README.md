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

Any trace query params on `/preview/` are preserved through the redirect, so the tracing entrypoint stays the same whether you open the canonical player directly or go through the slide preview helper.

## Tracing

Use `VRX-64-tracing` to create a session and get the exact commands:

```bash
python3 /home/rodgerbenham/.openclaw/workspace/VRX-64-tracing/scripts/start_session.py \
  --start-collector \
  --label air-quality \
  --scene /home/rodgerbenham/.openclaw/workspace/lume-air_quality/air_quality.vzglyd \
  --player-url http://127.0.0.1:8765/preview/ \
  --repo-url http://127.0.0.1:8765/preview/repo/
```

The slide and sidecar already emit trace scopes around:

- `vzglyd_init`
- `vzglyd_update`
- `channel_poll`
- payload apply / overlay serialize
- live fetch / parse / encode

The host runtimes add the boundary traces around wasm calls, channel transfer, uploads, and render work.
