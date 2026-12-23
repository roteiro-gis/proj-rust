# proj-rust

[![proj-core crates.io](https://img.shields.io/crates/v/proj-core.svg)](https://crates.io/crates/proj-core)
[![proj-core docs.rs](https://docs.rs/proj-core/badge.svg)](https://docs.rs/proj-core)
[![proj-wkt crates.io](https://img.shields.io/crates/v/proj-wkt.svg)](https://crates.io/crates/proj-wkt)
[![proj-wkt docs.rs](https://docs.rs/proj-wkt/badge.svg)](https://docs.rs/proj-wkt)

Pure-Rust coordinate transformation library. The default library surface has no
C libraries, no build scripts, and no unsafe code.

## Crates

- `proj-core`: CRS definitions, operation selection, projection math, datum shifts, grid sampling, and transforms.
- `proj-epsg-format`: the zero-dependency binary layout shared by the embedded EPSG registry reader and generator.
- `proj-wkt`: parsing for EPSG codes, WKT, PROJ strings, PROJJSON, and a small `Proj` compatibility facade.

## Usage

```rust
use proj_core::{Bounds, Transform};

let t = Transform::new("EPSG:4326", "EPSG:3857").unwrap();
let (x, y) = t.convert((-74.006, 40.7128)).unwrap();

let inv = t.inverse().unwrap();
let (lon, lat) = inv.convert((x, y)).unwrap();

let coords = vec![(-74.006, 40.7128); 1000];
let projected = t.convert_batch(&coords).unwrap();

let (x3, y3, z3) = t.convert_3d((-74.006, 40.7128, 15.0)).unwrap();

let bounds = Bounds::new(-74.3, 40.45, -73.65, 40.95);
let projected_bounds = t.transform_bounds(bounds, 8).unwrap();
```

Coordinates use CRS-native units:

- Geographic CRS coordinates are longitude/latitude in degrees.
- Projected CRS coordinates use the CRS linear unit, such as metres or US survey feet.
- Without explicit vertical components, `convert_3d()` treats `z` as
  ellipsoidal height. Projection-only paths preserve it. Horizontal-only
  datum shifts also preserve it when at least one endpoint is 2D
  (`push`/`pop` `v_3`, like libproj). Both-3D or both-geocentric pairs
  apply the full 3D Helmert. Explicit vertical components preserve,
  convert, or transform `z` according to their declared reference frames
  and units.

Strict transform constructors reject a compound-to-2D CRS pair because that
would silently discard an explicit vertical reference. For an intentionally
XY-only operation, use `Transform::new_horizontal("EPSG:5845", "EPSG:4326")`;
the returned transform uses EPSG:5845's EPSG:3006 horizontal component.

With the default `geo-types` feature, `Transform` also supports `geo_types::Coord<f64>` and full 2D geometry conversion through `convert_geometry()`.

## CRS Input

`proj-core` accepts registry-backed EPSG codes such as `"EPSG:4326"` and `"EPSG:3857"`. `lookup_crs_areas_of_use()` returns the area of use EPSG gives each of those CRSs, such as "Netherlands - onshore" for `EPSG:28992`.

`proj-wkt` accepts:

- EPSG authority codes, bare EPSG numbers, compound `EPSG:horizontal+vertical` codes, and OGC URNs and `opengis.net` URIs for EPSG codes, which use the authority's axis order as OGC defines them.
- OGC `CRS84`, `CRS83`, and `CRS27` in their short, URN, and URI forms, such as `urn:ogc:def:crs:OGC:1.3:CRS84`.
- Common PROJ strings for the implemented projection families, including `+proj=cart` / `+proj=geocent` ECEF CRS definitions, custom `+a`/`+b`/`+rf`/`+f`/`+R` ellipsoids, the legacy spherical Web Mercator `+proj=merc +nadgrids=@null` form, and legacy `+init=epsg:XXXX`.
- WKT1 and supported WKT2 geographic/projected/geocentric CRS definitions.
- WKT1 `GEOCCS`, WKT2 geocentric `GEODCRS`, and PROJJSON Cartesian `GeodeticCRS` for ECEF definitions such as EPSG:4978.
- WKT1 `COMPD_CS` and WKT2 `COMPOUNDCRS` definitions with explicit vertical components.
- Basic PROJJSON geographic, projected, geocentric, and compound CRS definitions.
- WKT2 `ENGCRS`, WKT1 `LOCAL_CS`, and PROJJSON `EngineeringCRS` local frames, and WKT2/PROJJSON bound engineering CRSs (see [Local Frames](#local-frames)).

Custom definitions are accepted only when they map to this library's CRS model: longitude and latitude in degrees with a Greenwich prime meridian; geocentric ECEF X/Y/Z axes in metres; projected easting and northing in a single linear unit; and engineering east, north, and up axes in a single linear unit. Other axis directions, prime meridians, angular units, projections, and vertical transformation semantics return errors.

Coordinates follow the CRS's axis order. Codes such as `EPSG:4326` are longitude/easting first whatever the authority's order, while the OGC URN and URI forms use the authority's order, as in C PROJ, and are rejected for a CRS whose axes the model cannot state. A WKT or PROJJSON definition keeps the order it declares, tagged or not, as in C PROJ, so `pyproj.CRS(4326).to_wkt()` takes latitude first and `transform_bounds` takes its bounds in that order too. `CrsDef::axis_order` reports the order, and `CrsDef::with_axis_order` reads a definition in another order deliberately. The axis order of a projected CRS's base geographic CRS does not affect its coordinates and is ignored.

## Supported CRS

| CRS or projection | EPSG examples |
|---|---|
| Geographic CRS and datum identity | EPSG:4326, EPSG:4269, EPSG:4267, EPSG:4258 |
| Geocentric / ECEF | EPSG:4978 |
| 3D geographic and compatible compound CRS | EPSG:4979 |
| Generated vertical CRS metadata and same-reference unit conversion | EPSG:3855, EPSG:5702, EPSG:5703, EPSG:5773, EPSG:6360, EPSG:5709, and other supported EPSG vertical CRS records |
| Grid-based 3D compound (with `geotiff`) | EPSG:7415 (RD New + NAP, RDNAPTRANS2018) |
| Web Mercator | EPSG:3857 |
| Transverse Mercator / UTM | EPSG:32601-32660, EPSG:32701-32760 |
| Polar Stereographic | EPSG:3413, EPSG:3031, EPSG:3995, EPSG:32661, EPSG:32761 |
| Lambert Conformal Conic, including 1SP, Michigan, and 1SP variant B | EPSG:2154, EPSG:3347, EPSG:24200, EPSG:6201, EPSG:9549 |
| Albers Equal Area | EPSG:5070, EPSG:3005 |
| Lambert Azimuthal Equal Area | EPSG:3035, EPSG:3408, EPSG:6931, EPSG:9311 |
| Oblique Stereographic | EPSG:28992, EPSG:2953 |
| Hotine Oblique Mercator / RSO | EPSG:2056, EPSG:3078, EPSG:3375 |
| Cassini-Soldner | EPSG:30200, EPSG:3377 |
| Mercator | EPSG:3395 |
| Equidistant Cylindrical | EPSG:4087, EPSG:32662 |
| Colombia Urban | EPSG:6247 |
| Krovak north-orientated and modified north-orientated | EPSG:5514, EPSG:5516, EPSG:8353 |
| Equal Earth | EPSG:8857, EPSG:8858, EPSG:8859 |
| American Polyconic | EPSG:5880, EPSG:29101 |
| Azimuthal Equidistant, Modified Azimuthal Equidistant, and Guam Projection | EPSG:27701, EPSG:3295, EPSG:3993 |

`Transform::new()` and `Transform::from_crs_defs()` select the best supported operation for a CRS pair. Use `Transform::with_selection_options()` or `Transform::from_crs_defs_with_selection_options()` to set an area of interest, require grid-backed operations, require exact area matches, provide a `GridProvider`, select an explicit registry operation, or provide explicit custom horizontal `CoordinateOperation` candidates.

Operation selection candidates come only from the embedded registry, deterministic generated-registry records, explicit caller/parser-provided coordinate operations, and internal identity/no-datum-operation behavior. CRS definitions without an EPSG code, such as `+proj=utm +zone=18 +datum=NAD83` or ESRI WKT, match registry operations through their recognized datum. Selection does not synthesize Helmert, grid, or WGS84-compatible identity operations from datum metadata. CRS pairs without a registry/generated-registry operation, explicit operation, or identity path fail during transform construction.

Shifts a definition declares itself are explicit operations: `proj-wkt` applies `+towgs84`, `+nadgrids`, WKT1 `TOWGS84`, and WKT2/PROJJSON bound CRS shifts to WGS 84-compatible targets through `transform_from_crs_strings` and the `Proj` facade, including on an EPSG-tagged definition, as C PROJ does. `parse_crs` keeps the shift in the CRS's datum, so `Transform::from_crs_defs` rejects such a definition rather than choosing a registry operation in its place, and the WKT and PROJJSON writers emit it.

Geodetic to geocentric pairs such as `EPSG:4326` or `EPSG:4979` to `EPSG:4978`, and cross-datum ellipsoidal-height compounds such as `EPSG:4937` to `EPSG:4978`, use the selected horizontal operation plus geocentric framing. Gravity-related heights cannot target ECEF. Use `convert_3d` for ECEF coordinates.

`SelectionOptions::with_wgs84_pivot()` opts in to chaining two registry operations through WGS84 when no direct operation can run, as C PROJ does, for example `EPSG:27700` to `EPSG:3035` without the OSTN15 grid. Chains require overlapping areas of use and rank after every direct operation.

## Local Frames

An engineering CRS (`CrsDef::Engineering`) is a local Cartesian frame, such as a plant grid, a total-station frame, or a scanner's own frame, with axes east, north and, in 3D, up. It has no relation to the earth of its own, so a transform reaches only the same frame, or another CRS through an operation the caller supplies: a seven-parameter `OperationMethod::Similarity3D` on the frame's (x, y, h) and a projected or compound CRS's (easting, northing, height), with the exact rotation matrix of C PROJ's `+proj=helmert +exact`. The transform runs that operation, then the registry's own from that CRS on:

```rust
use proj_core::{
    lookup_epsg, CoordinateOperation, CrsDef, EngineeringCrsDef, Identifier, OperationDomain,
    OperationMethod, RotationConvention, SelectionOptions, Similarity3DParams, Transform,
};

let site_grid = CrsDef::Engineering(Box::new(
    EngineeringCrsDef::new("Site grid", "Site grid", 3)?
        .with_identifier(Identifier::new("GEORIZON", "12")?),
));
let positioning = CoordinateOperation {
    id: None,
    name: "Site grid to RD + NAP".into(),
    source_crs_epsg: None,
    target_crs_epsg: Some(7415),
    source_crs_id: site_grid.identifier().cloned(),
    target_crs_id: None,
    source_datum_epsg: None,
    target_datum_epsg: None,
    accuracy: None,
    areas_of_use: Default::default(),
    deprecated: false,
    preferred: true,
    approximate: false,
    superseded: false,
    domain: OperationDomain::IncludesHeight,
    method: OperationMethod::Similarity3D {
        params: Similarity3DParams::new(
            [90512.334, 435870.112, -3.418],   // metres
            [-12.6, 31.4, 133200.0],           // arc-seconds
            -41.7,                             // parts per million
            RotationConvention::PositionVector,
        )?,
    },
};
let options = SelectionOptions::new().with_coordinate_operation(positioning);
let to_rd_nap =
    Transform::from_crs_defs_with_selection_options(&site_grid, &lookup_epsg(7415).unwrap(), options)?;
let (x, y, h) = to_rd_nap.convert_3d((1000.0, 2000.0, 10.0))?;
```

`convert` takes 2D frame coordinates as points on the frame's `h = 0` plane, so both directions stay exact inverses however the frame is tilted. `proj-wkt` reads and writes the frame as WKT2 `ENGCRS`, WKT1 `LOCAL_CS`, and PROJJSON `EngineeringCRS`; the operation as WKT2 `COORDINATEOPERATION` and PROJJSON `Transformation` (`parse_operation`, `operation_to_wkt2`, `operation_to_projjson`); and both together as a `BOUNDCRS` (`parse_bound_crs`, `bound_crs_to_wkt2`, `bound_crs_to_projjson`). `transform_from_crs_strings` and the `Proj` facade run the operation a bound frame carries. EPSG has no method for this similarity, so its WKT names it `Similarity transformation 3D, position vector` (or `coordinate frame`), which C PROJ reads but cannot run.

## Grids

Horizontal NTv2 grid shifts are supported through embedded registry operations, parsed PROJ `+nadgrids` definitions built with `proj-wkt` transform helpers or the `Proj` facade, `EmbeddedGridProvider`, `FilesystemGridProvider`, and custom `GridProvider` implementations.

Vertical GTX geoid operations are supported for registry-backed ellipsoidal-to-gravity height pairs and explicit `VerticalGridOperation` values. Grid files are resolved through a caller-provided `FilesystemGridProvider` or custom `GridProvider`; geoid grid files are not bundled.

With the `geotiff` feature, PROJ-format GeoTIFF/COG grids (`.tif`, as distributed on the PROJ CDN) are decoded for both horizontal (NTv2-equivalent latitude/longitude offsets, including nested subgrids) and vertical (geoid undulation) shifts. This enables grid-based transforms such as **RDNAPTRANS™2018** — ETRS89/WGS 84 3D (`EPSG:4979`) to RD New + NAP height (`EPSG:7415`) — matching PROJ to sub-millimetre. Supply the `nl_nsgi_rdtrans2018.tif` and `nl_nsgi_nlgeo2018.tif` grids through a `FilesystemGridProvider`:

```rust
use std::sync::Arc;
use proj_core::{FilesystemGridProvider, SelectionOptions, Transform};

let provider = Arc::new(FilesystemGridProvider::new(vec!["/path/to/grids".into()]));
let options = SelectionOptions::new().with_grid_provider(provider);
let t = Transform::with_selection_options("EPSG:4979", "EPSG:7415", options).unwrap();
let (rd_x, rd_y, nap) = t.convert_3d((6.605585, 53.294378, 50.0)).unwrap();
```

Grid diagnostics expose selected operation metadata and resolved grid SHA-256 checksums.

## Feature Flags

| Flag | Default | Description |
|---|---|---|
| `rayon` | yes | Parallel batch transforms via `convert_batch_parallel()` |
| `geo-types` | yes | `geo_types::Coord<f64>` conversions and geometry transforms |
| `geotiff` | no | Decode PROJ-format GeoTIFF/COG datum-shift and geoid grids (e.g. RDNAPTRANS2018) via the pure-Rust `geotiff-reader` crate |
| `serde` | no | `Serialize`/`Deserialize` for coordinate and operation-metadata value types |
| `c-proj-compat` | no | Reference-compatibility tests against an installed C PROJ 9.8+ |

## Development

```sh
cargo test --workspace
cargo test -p proj-core --no-default-features
cargo clippy --workspace --all-targets -- -D warnings
```

The optional `c-proj-compat` feature requires C PROJ 9.8 or newer, discoverable
through `pkg-config` (`PKG_CONFIG_PATH` can select an installation). Earlier
versions use the spherical Equidistant Cylindrical formula even on ellipsoids.
CI builds and caches PROJ 9.8.1 for live comparisons. These C dependencies are
not part of the default library surface.

For installations outside the system library paths, also set `LD_LIBRARY_PATH`
(Linux) or `DYLD_LIBRARY_PATH` (macOS) to the installation's `lib` directory.

To regenerate coordinate references with that installation:

```sh
cargo run --manifest-path gen-reference/Cargo.toml --no-default-features --bin gen-reference > testdata/reference_values.json
./scripts/run-reference-parity.sh
```

Registry generation stays pinned to the bundled PROJ 9.6.2 `proj.db` through
the generator's default `bundled-proj` feature:

```sh
cargo run --manifest-path gen-reference/Cargo.toml --bin gen-registry
./scripts/check-registry-generation.sh
```

During generation, supported PROJ grid alternatives can be composed with known
zero/identity bridge operations to create deterministic generated coordinate
operations when EPSG source or target CRS definitions need bridging.

Reference comparisons and benchmark results are in [docs/benchmark-report.md](docs/benchmark-report.md).

## License

MIT OR Apache-2.0
