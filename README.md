# Sarita Spatial

An in-memory spatial database in Rust, as a library: points, shapes and 3D volumes with fields and expiry times,
searched by area, by distance or by field, and geofences that report when an object enters, leaves or crosses an area.
Its commands and geofence vocabulary follow [Tile38](https://github.com/tidwall/tile38)'s.

- `geometry`: points, lines, polygons, circles, boxes, spheres, cylinders and prisms; great-circle distances on a
  spherical Earth; GeoJSON; geohashes and Bing Maps quadkeys; clipping of polygons to a rectangle.
- `index`: R-trees in two and three dimensions, with nearest-neighbour search.
- `core`: collections of objects by key, and the queries `within`, `intersects`, `nearby`, `scan` and `search` with
  filters on fields.
- `geofence`: the events `enter`, `exit`, `inside`, `outside` and `cross`, for fixed areas and for objects near each other.
- `storage`: a write-ahead log, its compaction, replication to followers, and export as CSV.
- `server`: an HTTP and WebSocket router (Axum), and sessions that speak the Redis protocol (RESP) over any Tokio stream.
  There is no program to start: your own opens the ports.

## Status

Version 0.x: the interface may change between versions.

## Use

The crate is not on crates.io. Depend on it by git tag (replace `<tag>` with one from the repository's tag list):

```toml
[dependencies]
sarita-spatial = { git = "https://github.com/globalflea/sarita-spatial", tag = "<tag>" }
```

It depends on [sarita-core](https://github.com/globalflea/sarita-core), which cargo fetches the same way. Features:

- `server` (on by default): the `server` module. It includes `async`.
- `async`: the parts that need Tokio, namely live geofence subscriptions and the `storage` module.

With default features off, the geometry, the indexes, the queries and the evaluation of geofences remain.

## Build and test

Needs Rust 1.85 or newer.

```sh
cargo build
cargo test
cargo test --no-default-features
cargo test --all-features
```

## How this was built

Much of this code was written with AI coding assistants, Anthropic's Claude and Google's Gemini, under the author's direction and review. The author is responsible for it.

## Licence

Apache License, Version 2.0; parts are derived from work under the MIT licence and a similar one. See [LICENSE](LICENSE),
[NOTICE](NOTICE) and [LICENSES](LICENSES).
