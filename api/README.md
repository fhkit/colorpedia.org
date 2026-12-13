# colorpedia API

A GraphQL service that names any color with the names of [colorpedia.org](https://colorpedia.org): the
name colorpedia has for exactly that color, or else the nearest named colors with their CIEDE2000
distance. English, German, Japanese (with romaji) and brand names; CSS, RAL, ISCC-NBS and Pantone codes.

It is built on the Rust layer of [Aosabi](https://github.com/netsnek/aosabi) 0.1.1, taken from GitHub at
the head of pull request #1 (branch `release-0.1.1`). `/graphql` is the only route, for `POST` and `GET`.
The schema is [`schema.graphql`](schema.graphql).

```graphql
{
  name(color: "#ff8493") {
    name            # "Vivid Pink (ISCC-NBS)"
    exact           # true
    distance
    color { hex names { en de ja jaRomaji } codes css }
    alternatives { name distance color { hex } }
  }
}
```

`color` takes hex, any CSS color (`rgb()`, `hsl()`, `hwb()`, `lab()`, `lch()`, `oklab()`, `oklch()`,
`color(display-p3 …)` and the other `color()` spaces, `device-cmyk()`), a CSS keyword, or a name or code
colorpedia has (`Teerschwarz`, `RAL 9005`, `紅梅色`). The other queries are `nearest`, `color(hex)`,
`search`, `colors` (pages of the data) and `stats`. How it matches, its errors and its limits:
[okf/api/service.md](../okf/api/service.md).

## Run it

```sh
# once, inside api/ (rust-toolchain.toml pins Rust 1.95.0, which Aosabi 0.1.1 builds with)
cargo install --locked --git https://github.com/netsnek/aosabi --rev 55cc1f4c0740abf1273b5dd6ba6585d287d3040d aosabi-cli

cargo test --locked
cargo aosabi build --release --locked
PORT=3000 ./target/aosabi/dist/colorpedia-api-server
python3 tests/e2e.py http://localhost:3000
```

```sh
curl -s localhost:3000/graphql -H 'content-type: application/json' \
  -d '{"query":"{ name(color: \"oklch(0.75 0.15 10)\", language: DE) { name distance } }"}'
```

The data is compiled in from `src/colors.tsv`, which `python3 tools/colorpedia.py build` writes from
`colors.json`; rebuild the server after changing colors. Containers, systemd and the reverse proxy in front
of colorpedia.org: [okf/howto/run-and-deploy-api.md](../okf/howto/run-and-deploy-api.md).
