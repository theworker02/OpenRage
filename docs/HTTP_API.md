# OpenRage Knowledge API

`openrage-api` is a deliberately small, read-only HTTP interface to the OpenRage Knowledge Base (ORKB). It serves research records, source provenance, limitations, and full-text search results. It does **not** expose game binaries, commercial assets, process access, scripting execution, arbitrary files, or engine control.

## Run locally

```bash
cargo run -p openrage-api -- --orkb orkb
```

The default listener is `127.0.0.1:8080`. For a container or reverse-proxy deployment, explicitly select a public interface:

```bash
cargo run -p openrage-api -- --bind 0.0.0.0 --port 8080 --orkb /srv/openrage/orkb
```

Do not publish a development listener directly to the internet. Use TLS, request-size limits, rate limiting, monitoring, and an update process.

## API contract

All successful responses are JSON. Errors use a stable envelope:

```json
{ "error": { "code": "not_found", "message": "unknown record: sys.example" } }
```

| Endpoint | Purpose | Constraints |
| --- | --- | --- |
| `GET /healthz` | Service name, version, read-only state | No parameters |
| `GET /v1/search?q=<text>&limit=<1..50>` | Search ORKB records | Query ≤ 200 characters |
| `GET /v1/records/{id}` | Fetch one ORKB record | IDs are ASCII letters/digits plus `.`, `_`, `-`; ≤ 128 chars |
| `GET /v1/sources/{id}` | Fetch a source-provenance record | Same ID rules |
| `GET /openapi.json` | Machine-readable endpoint index | Informational OpenAPI 3.1 document |

```bash
curl http://127.0.0.1:8080/healthz
curl "http://127.0.0.1:8080/v1/search?q=cinematic&limit=5"
curl http://127.0.0.1:8080/v1/records/sys.cinematic-director
```

Search results and records carry evidence confidence and limitations. Consumers must treat `implemented`, `tested`, and `confidence` as separate dimensions; a result is neither a license to copy an external source nor a compatibility claim.

## Container distribution

Release tags build `ghcr.io/theworker02/openrage-api:<tag>` and `ghcr.io/theworker02/openrage-api:latest` through GitHub Actions. GitHub Container Registry distributes a runnable image; it does not run a permanent public service.

```bash
docker run --rm -p 8080:8080 ghcr.io/theworker02/openrage-api:v0.3.0
```

The image contains the release's ORKB snapshot. Rebuild or pull a newer release to receive research-record updates.
