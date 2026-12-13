---
type: Playbook
title: Run and deploy the API
description: How to build, test and run the colorpedia API server, and how to put it behind colorpedia.org.
resource: https://github.com/fhkit/colorpedia.org/tree/main/api
tags: [howto, api, aosabi, deploy, docker, reverse-proxy]
generated: { by: "claude-code/agent", at: "2026-12-13T21:00:00Z" }
status: stable
---
# What you need
* Rust through rustup. `api/rust-toolchain.toml` pins Rust 1.95.0, the toolchain Aosabi 0.1.1 builds
  with, so every `cargo` call inside `api/` uses it.
* The Aosabi CLI 0.1.1 from GitHub, at the same commit as `api/Cargo.toml`. Run this inside `api/`:
  ```sh
  cargo install --locked --git https://github.com/netsnek/aosabi --rev 55cc1f4c0740abf1273b5dd6ba6585d287d3040d aosabi-cli
  ```
* Python 3 for `tools/colorpedia.py` and `api/tests/e2e.py` (standard library only).

# Build, test and run
```sh
cd api
cargo test --locked                      # unit and resolver tests
cargo aosabi build --release --locked    # the server, and schema.graphql
PORT=3000 ./target/aosabi/dist/colorpedia-api-server
python3 tests/e2e.py http://localhost:3000    # in a second shell
```
* `cargo aosabi dev` serves on port 3000 and builds again on every change.
* `cargo aosabi verify` builds, type-checks and gives a verdict (pass, review or fail).
* The server reads `PORT` (or `AOSABI_PORT`, which wins), 3000 when unset, listens on every address and
  logs one line per request.
* A commit must carry the `schema.graphql` the build writes; CI fails otherwise.

# After changing colors
The data is compiled into the server. `python3 tools/colorpedia.py all` (or `build`) also writes
`api/src/colors.tsv`, and `check` fails while that file is stale. Commit it, then build and deploy the server
again.

# Deploy
## As a container
The Docker card of Aosabi builds an image in two stages: the slim Rust 1.95.0 image builds the server,
and the distroless `cc` image runs it as the user `nonroot` on port 3000. Both base images are pinned by
digest, and the image is built for the architecture of the host.
```sh
cd api
cargo aosabi build --device docker --locked   # tags localhost/colorpedia-api:0.1.0
docker run -d --name colorpedia-api --restart unless-stopped -p 127.0.0.1:3000:3000 localhost/colorpedia-api:0.1.0
```
The card uses podman or docker, whichever it finds. With `AOSABI_CONTAINER_ENGINE=none` it only writes
`target/aosabi/docker/Containerfile` and its ignore file, for building the image elsewhere.

## As a binary with systemd
The binary of `target/aosabi/dist/` links the glibc of the machine that built it, so build it on a system
with the same or an older glibc than the server, or use the container. Each CI run also keeps the binary
of an Ubuntu runner as the artifact `colorpedia-api-server-linux-x86_64`.
```ini
# /etc/systemd/system/colorpedia-api.service
[Unit]
Description=colorpedia API
After=network-online.target
Wants=network-online.target

[Service]
ExecStart=/opt/colorpedia/colorpedia-api-server
Environment=PORT=3000
DynamicUser=yes
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
Restart=on-failure

[Install]
WantedBy=multi-user.target
```
The server listens on every address, so keep port 3000 closed to the outside (firewall) and let only the
proxy reach it.

## Behind colorpedia.org
TLS and rate limits belong to the reverse proxy. There are two ways to place the API:

**1. On the site's own host name, `https://colorpedia.org/graphql`.** The web server of the site passes
`/graphql` to the service and serves everything else as before. This needs a server you run: GitHub Pages
cannot pass requests on. With Caddy:
```caddy
colorpedia.org {
	handle /graphql {
		reverse_proxy 127.0.0.1:3000
	}
	handle {
		root * /srv/colorpedia.org
		file_server
	}
}
```
With nginx, with a rate limit of 10 requests a second per address and bursts of 20:
```nginx
# in the http block
limit_req_zone $binary_remote_addr zone=colorpedia_api:10m rate=10r/s;

# in the server block of colorpedia.org
location = /graphql {
    limit_req zone=colorpedia_api burst=20 nodelay;
    proxy_pass http://127.0.0.1:3000;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto $scheme;
}
```

**2. On a host name of its own, such as `https://api.colorpedia.org/graphql`.** This works wherever the site
is hosted, GitHub Pages included: point a DNS record at the machine that runs the service. With Caddy,
which also gets the certificate:
```caddy
api.colorpedia.org {
	reverse_proxy 127.0.0.1:3000
}
```
The answers carry `Access-Control-Allow-Origin: *`, so the site and any other site can call the API from a
browser either way.

# Calling it
```sh
curl -s https://api.colorpedia.org/graphql -H 'content-type: application/json' \
  -d '{"query":"{ name(color: \"#ff8493\") { name exact distance color { hex names { en de ja } } } }"}'
curl -s -G https://api.colorpedia.org/graphql --data-urlencode 'query={ name(color: "teal", language: DE) { name } }'
```
```js
const answer = await fetch("https://api.colorpedia.org/graphql", {
  method: "POST",
  headers: { "content-type": "application/json" },
  body: JSON.stringify({
    query: "query ($c: String!) { name(color: $c) { name hex exact distance } }",
    variables: { c: "oklch(0.75 0.15 10)" },
  }),
}).then((r) => r.json());
```
Every query, argument and field is described in the schema, which tools read through introspection.
