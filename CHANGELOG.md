# Changelog

## Unreleased

## 0.14.0 - 2026-12-22

- add `lookup_crs_areas_of_use`, the areas of use EPSG gives each registry CRS, such as "Austria - west of 11°50'E" for `EPSG:31257`, with the embedded registry format bumped to v13 to record them; areas across the antimeridian keep `west > east`
- breaking: add `CrsDef::Engineering` and `EngineeringCrsDef` for local Cartesian frames (plant grids, total-station and scanner frames), identified by an authority code such as `GEORIZON:12` through the new `Identifier`; exhaustive matches on `CrsDef` must handle the new variant. A frame transforms to the same frame, converting units and axis order, and to nothing else without an operation
- breaking: add `OperationMethod::Similarity3D` and `Similarity3DParams`, a seven-parameter similarity with the exact rotation matrix of C PROJ's `+proj=helmert +exact` and an explicit `RotationConvention`, matching `cct` to 1e-9 m; `Similarity3DParams::from_rotation_matrix` takes a fitted rotation matrix and returns the angles in that convention; exhaustive matches on `OperationMethod` must handle the new variant
- breaking: `CoordinateOperation` gains `source_crs_id` and `target_crs_id`, so struct-literal construction must set them; a custom operation that names one only matches a CRS with that identifier
- transform from an engineering CRS through a caller-supplied `Similarity3D` operation to an EPSG projected or compound CRS, then the registry's operation from there, and back; two frames positioned on the same CRS transform to each other, an area of interest in frame coordinates selects like one in the base CRS, and the reported operation names both steps. 2D conversions read frame coordinates on the frame's `h = 0` plane and fail for a near-vertical one; `Transform::engineering_base_crs` reports the CRS a frame is reached through. Frames without identifiers are the same frame only when their CRS and datum names both match
- read and write WKT2 `ENGCRS`, WKT1 `LOCAL_CS`, and PROJJSON `EngineeringCRS` in `proj-wkt`
- add `proj_wkt::OperationDefinition` with `parse_operation`, `operation_to_wkt2`, and `operation_to_projjson` for WKT2 `COORDINATEOPERATION` and PROJJSON `Transformation`, and `parse_bound_crs`, `bound_crs_to_wkt2`, and `bound_crs_to_projjson` for a frame bound to the CRS it is positioned on; `parse_crs` reads such a bound CRS as the frame, and `transform_from_crs_strings` and the `Proj` facade run its operation, applying a declared `+towgs84` or `+nadgrids` shift on the other side from the frame's base CRS
- rank deprecated operations below current ones for the same CRS pair whatever their stated accuracy, as C PROJ leaves them out; this stops the wrong-sign EPSG:15749 being used for `EPSG:4326` → `EPSG:4313` and `EPSG:31370`, and the wrong-scale EPSG:1508 for `EPSG:4149` → `EPSG:4326`
- break remaining selection ties in C PROJ's listing order (larger area of use, null Helmert, shorter name, greater name), improving direct C PROJ selection matches from 218 to 236 of 250 probes; default selection without an area of interest changes between equal-accuracy operations for 46 EPSG code pairs
- route the horizontal leg of a compound CRS transform through the geographic CRS of its geoid grid like C PROJ, so `EPSG:4979` → `EPSG:6190` uses BD72 to ETRS89 (3) while `EPSG:4326` → `EPSG:4313` keeps the direct Helmert
- sum step accuracies on generated concatenated operations like C PROJ instead of taking the largest, and sample bridged geoid grids in their own geographic CRS
- fix `EPSG:4979` ↔ `EPSG:8370` and other WGS 84 3D transforms to compounds on the geoid grid's own CRS failing with no supported vertical grid operation; the embedded registry gains 80 generated vertical bridges in format v13
- update `rustix` to 1.1.6 and `serde_json` to 1.0.157 for security fixes

## 0.13.1 - 2026-11-01

- fix incorrect longitude when converting southern Lambert Conformal Conic and Albers Equal Area coordinates back to geographic coordinates, including NSW Lambert (`EPSG:8058`) and Australian Albers (`EPSG:9473`)
- fix Equidistant Cylindrical projections on ellipsoids, including `EPSG:4087` and `EPSG:32662`, using the meridian arc for northing and the prime-vertical radius at the standard parallel for easting, matching EPSG and PROJ 9.8

## 0.13.0 - 2026-11-01

- fix CRS definitions without an EPSG code, such as `+proj=utm +zone=18 +datum=NAD83` and ESRI WKT, failing to select registry operations across datums by matching on their recognized datum
- fix `transform_bounds` and area-of-interest bounds missing a pole inside a projected extent when reprojecting to a geographic CRS
- breaking: WKT and PROJJSON definitions keep their declared axis order through the new `AxisOrder`, and `Transform` and `transform_bounds` take coordinates in it, so latitude-first EPSG-tagged WKT1 is no longer read as longitude first; `CrsDef::with_axis_order` reads a definition in another order deliberately
- breaking: EPSG URNs and `/def/crs/EPSG/` URIs use the authority's axis order, with the embedded registry format bumped to v12 to record it
- breaking: `semantically_equivalent` compares axis order
- breaking: keep every declared datum shift in the CRS's datum, honoring it on EPSG-tagged WKT, so `Transform::from_crs_defs` rejects such a definition instead of selecting a registry operation
- apply declared `+towgs84`, WKT1 `TOWGS84`, and WKT2/PROJJSON bound CRS Helmert shifts through `proj-wkt` transform helpers and the `Proj` facade
- write declared Helmert shifts from `to_wkt`, `to_wkt2`, and `to_projjson`, and reject declared grid shifts those formats cannot state
- reject WKT abridged transformation parameters that name a unit instead of reading them in the implied unit
- fix Polar Stereographic Variant A coordinates, including UPS, being about 1% off in distance from the pole
- breaking: reject PROJ strings whose parameters conflict, such as `+datum=WGS84 +a=6000000`, repeated parameters with different values, and `+alpha` on Krovak other than the standard cone axis
- accept projected WKT and PROJJSON definitions whose base geographic CRS is latitude-first, as PROJ writes them
- reject a non-Greenwich WKT2 `PRIMEMERIDIAN` instead of parsing it as Greenwich
- honor `GDAL_NODATA` and explicit `PixelIsArea` when decoding GeoTIFF grids, and report null horizontal grid cells as coverage misses
- accept OGC CRS84, CRS83, and CRS27 identifiers, `opengis.net` CRS URIs, and compound `EPSG:horizontal+vertical` codes and URNs in `proj-wkt`
- accept ISO 19162 long-form WKT2 keywords such as `GEOGRAPHICCRS` and `PROJECTEDCRS`
- parse `+proj=webmerc`, `eqearth`, `poly`, `aeqd`, and `krovak`, custom `+a`/`+b`/`+rf`/`+f`/`+R` ellipsoids, more `+ellps` names, and the legacy spherical Web Mercator PROJ string
- breaking: add `SelectionOptions::with_wgs84_pivot` for opt-in chaining of two registry operations through WGS 84; `SelectionOptions` gains the public `allow_wgs84_pivot` field, so struct-literal construction must set it or use `SelectionOptions::new()` / `Default`
- replace iterative geocentric to geodetic conversion with C PROJ's closed form, refined above 100 km, speeding up Helmert pipelines
- keep grid coverage detail in `convert` and `convert_3d` errors

## 0.12.1 - 2026-10-27

- fix RDNAPTRANS2018 (`EPSG:4979` → `EPSG:7415`) failing construction since 0.10: horizontal-only operations into a gravity-related compound now preserve ellipsoidal height like C PROJ's `push`/`pop` `v_3`, composing with geoid grids whose heights are on the ellipsoidal-height endpoint's datum
- compile zero-parameter Helmerts, including zero `towgs84`, between the same ellipsoid or GRS80 and WGS 84 (for example EPSG:1149 ETRS89 to WGS 84) to a no-op like C PROJ
- run the RDNAPTRANS2018 parity test in CI by fetching its checksum-pinned grids from `cdn.proj.org` when `PROJ_NETWORK=ON`

## 0.12.0 - 2026-10-18

- reject ZSTD-compressed GeoTIFF grids, including LERC+ZSTD, before decoding until the upstream TIFF reader upgrades past RUSTSEC-2026-0344
- breaking: preserve ellipsoidal height across horizontal-only datum operations when at least one requested endpoint is 2D (`+proj=push +v_3` / `+proj=pop +v_3`); both-3D or both-geocentric pairs apply the full 3D Helmert
- breaking: add `CoordinateOperation.domain` (`HorizontalOnly` or `IncludesHeight`), inferred from the source/target CRS tables
- breaking: add `CrsDef::Geocentric` and `GeocentricCrsDef` and bump the embedded registry format to v11 with a geocentric CRS section; exhaustive matches on `CrsDef` must handle the new variant
- expose WGS 84 ECEF (`EPSG:4978`) and other same-ellipsoid geocentric CRS records from the generated registry, with geodetic to ECEF transforms via `Transform::new` and `convert_3d`
- add WKT1 `GEOCCS`, WKT2 geocentric `GEODCRS`, and PROJJSON Cartesian `GeodeticCRS` serialize/parse support for geocentric CRS definitions; declared geocentric axis units must resolve to metre, and the WKT1 `other, other, north` axis pattern is accepted only on `GEOCCS` with `Geocentric X/Y/Z` names
- accept `+proj=cart` / `+proj=geocent` PROJ strings as metre ECEF CRS definitions (same-datum geodetic to ECEF via `convert_3d`)
- make 2D `Transform::convert` reject geocentric (ECEF) endpoints so callers must use `convert_3d` instead of silently dropping Z
- allow ellipsoidal-height compound CRS to geocentric transforms across datums (for example `EPSG:4937` → `EPSG:4978`); convert native ellipsoidal height to metres into ECEF and back to the target unit on the way out; reject gravity-related heights and compounds whose ellipsoidal-height datum does not match the horizontal datum
- add C PROJ live and corpus ECEF reference cases for `EPSG:4978`, geocentric fuzz seeds, and cancel redundant geodetic to ECEF framing around Helmert sandwiches

## 0.11.0 - 2026-08-10

- breaking: add `OperationMethod::GeocentricAffine` and `GeocentricAffineParams` for exact full-matrix transformations, and bump the embedded registry format to v10; exhaustive matches on `OperationMethod` must handle the new variant
- make EPSG Helmert generation method-specific: convert all parameter units, fold Molodensky-Badekas pivots, preserve full-matrix rotations exactly, and reject unsupported or dynamic semantics instead of silently misinterpreting them
- normalize EPSG coordinate-frame Helmert rotations to the runtime position-vector convention, fixing tens-of-metres errors in operations such as WGS 84 to Amersfoort / RD New

## 0.10.0 - 2026-07-23

- fix `Transform::inverse()` dropping skipped-operation diagnostics; inverse diagnostics now preserve every skip reason and reorient the operation direction, CRS, and datum metadata
- remove the unnecessary `Clone` bound and per-coordinate clone from Rayon batch transforms; borrowed custom coordinate types now work in both sequential and parallel batch APIs
- replace delimiter-built grid runtime and filesystem cache keys with typed structural keys, preventing distinct resource-name lists from aliasing the same cached definition, handle, or path
- reject unsupported grid formats before reading their filesystem resources, so every file-backed grid read has an explicit byte cap
- make the shared registry string writer fail atomically with a typed error when a UTF-8 value exceeds the `u16` format limit, and remove an internal PROJJSON serializer panic
- make promoted-3D reference generation use the same point area of interest as the corpus test, resolve the last two deferred operation-selection cases, and remove the `pending_fix` skip mechanism so every reference is mandatory
- accept EPSG-tagged WKT1 `COMPD_CS` definitions whose horizontal component uses the authority-native axis permutation, including SWEREF99 TM + RH2000 height (EPSG:5845), while continuing to reject unsupported custom axis semantics
- add `Transform::new_horizontal`, `Transform::new_horizontal_with_selection_options`, and `Transform::from_epsg_horizontal` for explicit XY-only transforms from compound authority-code CRSs without silently weakening the vertical-safe constructors
- add the Laborde Oblique Mercator projection (EPSG method 9813, Tananarive / Laborde Grid)
- fix grad-unit conversion parameters in the registry generator, which produced wrong coordinates for the CRSs with grad-valued parameters such as the NTF (Paris) Lambert zones
- add Polar Stereographic variant C (EPSG method 9830, Terre Adelie grids)
- add the Azimuthal Equidistant family (EPSG methods 1125 and 9832) using Karney geodesics via `geographiclib-rs`, and the Guam projection (EPSG method 9831)
- replace the meridional-arc series with C PROJ 9's third-flattening expansion and add its inverse
- add the American Polyconic projection (EPSG method 9818, Brazil Polyconic grids)
- add the Equal Earth projection (EPSG method 1078)
- add the Krovak north-orientated projections (EPSG methods 1041 and 1043)
- fix `CrsDef::semantically_equivalent` returning false for identical definitions of newer projection methods
- fix Lambert Conformal Conic 1SP registry parameters, which left all LCC 1SP CRSs unusable at transform construction; the LCC model gains the natural-origin scale factor
- add LCC 2SP Michigan (EPSG method 1051) and LCC 1SP variant B (EPSG method 1102)
- add the Colombia Urban projection (EPSG method 1052)
- fail closed when a geoid-grid vertical transform would compose with a Helmert or geocentric horizontal pipeline
- breaking: registry format v9 replaces stored datum Helmert values with EPSG-code identity and adds a datum name/alias index used by WKT and PROJ-string datum resolution
- breaking: `Error`, `GridError`, and `ParseError` are `#[non_exhaustive]`; non-convergent inverses report a structured `Error::NonConvergence`
- breaking: `Transformable`/`Transformable3D` conversion methods are borrow-based; sequential and Rayon batch transforms no longer require `Clone`
- breaking: `TransformOutcome::operation` and `GridCoverageMiss::operation` are `Arc<CoordinateOperationMetadata>`
- add `proj_wkt::to_wkt2` for serializing geographic, projected, and compound definitions to WKT2
- serve registry CRS names zero-copy from the embedded blob
- add `proj_wkt::to_projjson` for serializing geographic, projected, and compound definitions to PROJJSON, fixing latent parser gaps surfaced by roundtrip testing
- implement `Clone` and a summary `Debug` for `Transform`
- add an optional `serde` feature for coordinate and operation-metadata value types
- model EPSG supersession in the registry and rank superseded operations below their replacements, improving direct C PROJ selection matches from 202 to 217 of 250 probes
- add coverage-guided fuzzing for the CRS and grid parsers with a nightly/PR CI workflow
- fix compound ellipsoidal-height WKT serialization emitting `VERT_DATUM["Unknown datum"]`
- add `proj-epsg-format`, a shared crate defining the registry binary layout for the reader and generator
- replace the hand-rolled SHA-256 grid checksum implementation with the `sha2` crate
- gate supply-chain health with cargo-deny in CI, deny unreviewed duplicate dependency versions, and update the release lockfile past RUSTSEC-2026-0186, RUSTSEC-2026-0190, and RUSTSEC-2026-0204
- add a CI coverage job and expand the live C PROJ parity workflow triggers
- breaking: 3D transforms between CRSs without vertical components propagate datum-shift-induced height changes instead of preserving the caller's `z`
- breaking: polar stereographic maps opposite-hemisphere inputs continuously instead of mirroring them into the projection's hemisphere
- breaking: iterative inverse computations return a typed error on non-convergence instead of silently returning the last iterate
- replace the Snyder transverse Mercator series with the exact Poder/Engsager formulation
- compute the exact closed-form Helmert inverse instead of the first-order parameter negation
- wrap out-of-branch longitudes into the grid frame during NTv2 sampling
- rank equally accurate area-matched operations by area-of-use specificity, as C PROJ does
- add a 250-entry operation-selection parity corpus generated from C PROJ's choices, with 19 documented patterns covering 32 residual registry or tie-break probes and one probe outside the registry subset
- expand the reference corpus from 161 to 218 points with projection precision, edge-case, and mandatory 3D cross-datum coverage
- fix the property-test RNG seed for deterministic runs and verify the declared MSRV in CI

## 0.9.0 - 2026-07-06

- breaking: remove opt-in synthetic Helmert datum-shift fallback selection and related legacy API surface; `SelectionPolicy::AllowApproximateHelmertFallback`, `SelectionOptions::allow_approximate_helmert_fallback`, `Datum::approximate_helmert_to`, and `proj-wkt` compatibility aliases for that option are no longer supported, and CRS pairs without a registry, identity, or supported grid/identity custom datum operation now fail during transform construction
- add `proj_wkt::to_wkt` for serializing `CrsDef` values to WKT1-style `GEOGCS`, `PROJCS`, and `COMPD_CS` definitions, including datum, spheroid, prime meridian, unit, authority, and vertical CRS metadata
- add WKT serializer coverage for every `ProjectionMethod` variant currently represented by `proj-core`, including fail-closed errors for invalid projection emission state
- preserve metre, US survey foot, and international foot linear units in emitted WKT, with round-trip coverage for foot-based State Plane CRS definitions and compound vertical CRS definitions
- expose datum and ellipsoid authority lookup helpers from `proj-core` so serializers can preserve generated EPSG registry metadata
- replace the RDNAP-specific registry generator aliases with a generic generated-operation graph pass that composes PROJ grid alternatives with known zero/identity bridge operations
- document and test the registry-only operation-selection model: selector candidates are limited to registry/generated-registry operations, explicit caller/parser-provided operations, and internal identity behavior
- reduce datum WGS84 relationship values to definition metadata during operation selection; registry or explicit custom operations now remain authoritative for CRS-to-CRS transforms
- move parsed PROJ `+nadgrids` horizontal datum shifts out of selector internals and into explicit custom coordinate operations supplied by `proj-wkt` transform construction paths
- add explicit custom horizontal coordinate operation candidates through `SelectionOptions::with_coordinate_operation` and `SelectionOptions::with_coordinate_operations`, with custom selection diagnostics and direct pipeline compilation

## 0.8.0 - 2026-06-24

- breaking: bump the workspace crates to `0.8.0`; `SelectionOptions` now includes the public `area_bounds_densify_points` field for configurable AOI bounds sampling, so downstream struct-literal construction must set it or use `SelectionOptions::new()` / `Default`
- add generated EPSG vertical CRS and compound CRS records, including generated registry metadata for RDNAPTRANS2018 compound CRS/grid operations instead of hand-coded RDNAP entries
- add configurable AOI bounds densification through `SelectionOptions::with_area_bounds_densify_points`, with `MAX_BOUNDS_DENSIFY_POINTS` bounding CPU work for AOI and bounds sampling APIs
- add `Transform::convert_rect` so `geo_types::Rect` callers can choose bounds sampling density; default `convert_geometry` rectangle conversion now densifies edges instead of using corners only
- fix 3D horizontal transforms so Helmert/geocentric coordinate math uses the source height while horizontal-only transforms continue to preserve the caller's `z`
- revalidate cached filesystem grid paths before reuse and open grid files without following symlinks on Unix to reject stale path and symlink swaps
- bound GeoTIFF grid parsing with IFD, dimension, total-cell, and band-count limits before decoding untrusted grid data
- add CodeQL analysis coverage

## 0.7.0 - 2026-06-12

- add optional `geotiff` feature decoding PROJ-format GeoTIFF/COG grids (horizontal NTv2-equivalent offset grids with nested subgrids, and vertical geoid grids) into the existing NTv2/GTX sampling paths via the pure-Rust `geotiff-reader` crate
- add RDNAPTRANS2018 support: register EPSG:5709 (NAP height) and EPSG:7415 (Amersfoort / RD New + NAP height), and select the grid-backed ETRS89/WGS 84 3D ↔ RD New + NAP operation (nested `nl_nsgi_rdtrans2018.tif` horizontal shift + `nl_nsgi_nlgeo2018.tif` geoid), matching PROJ 9.8 to sub-millimetre when grids are supplied through a `GridProvider`

## 0.6.0 - 2026-05-30

- add registry-backed GTX vertical grid operation metadata and automatic ellipsoidal-to-gravity height selection while keeping geoid grid assets caller-supplied
- add `geo-types` geometry-level transform support for points, line strings, polygons with holes, multi-geometries, rectangles, geometry collections, and `Geometry` enum values
- add antimeridian-aware geographic AOI and bounds support without weakening projected bounds validation
- add fluent `SelectionOptions` builders and option-aware `proj-wkt::Proj` facade constructors for area-of-interest, grid policy, approximate fallback, and explicit operation selection
- add EPSG:32662 Plate Carree registry lookup, operation selection, and reference-corpus coverage
- make approximate Helmert fallback an explicit opt-in policy: `BestAvailable` no longer synthesizes approximate Helmert fallbacks, and selection errors explain how to enable them
- fix `Transform::inverse()` so inverse transforms preserve compiled fallback pipelines and diagnostics, including grid coverage miss reporting when an inverse falls back to another operation
- fix 2D diagnostic conversion so XY-only callers do not sample vertical grids
- reject invalid source coordinates on identity/same-datum transform paths instead of allowing non-finite or out-of-range values to bypass projection validation
- normalize projection longitude deltas across implemented projection families so wrapped longitudes remain stable near projection centers and seams
- optimize transform execution by compiling source/target XY unit conversion modes into the pipeline and reducing Rayon parallel batch temporary allocations
- optimize grid loading with a single-flight parse/checksum cache and filesystem grid path caching so repeated lookups avoid duplicated parsing and filesystem traversal
- bound grid loading and parsing with filesystem read limits, NTv2 and GTX resource size limits, NTv2 cell-count and non-finite shift validation, GTX cell-count validation, and safer GTX edge/longitude handling
- fix PROJ-string projected unit handling so `+x_0` and `+y_0` remain PROJ-compatible meter parameters while `+units` controls output coordinates
- reject malformed WKT and PROJJSON projection parameter values and non-finite unit factors instead of silently ignoring invalid fields
- fix WKT2 axis-unit handling so projected axis `LENGTHUNIT` declarations drive native linear units when no top-level unit exists, geographic axis angular units are validated, and inconsistent axis units are rejected
- validate CRS URN structure and authority so only `urn:ogc:def:crs:EPSG:...` URNs resolve through the EPSG registry
- validate CRS definition ellipsoid dimensions and Helmert/datum parameters before transform construction
- deduplicate WKT and PROJJSON semantic parsing helpers for datum candidates, unit normalization, parameter mapping, and vertical unit authority validation without intended behavior changes

## 0.5.0 - 2026-04-29

- add explicit `VerticalCrsDef`, `VerticalCrsKind`, `HorizontalCrsDef`, and `CompoundCrsDef` CRS model types for ellipsoidal-height and gravity-related vertical components
- add EPSG:4979 and WKT/PROJJSON 3D geographic and compound CRS parsing paths while preserving `z` only when vertical CRS components are identical
- reject explicit vertical CRS mismatches, standalone vertical CRS transform requests, and vertical/geoid transformation semantics instead of silently preserving ambiguous heights
- add horizontal-only transform constructors for compound CRS inputs, covering XY AOI/preview workflows without weakening default vertical fail-closed behavior
- add vertical transform diagnostics and same-reference vertical unit conversion for compound CRS definitions
- add caller-supplied `VerticalGridOperation` support for ellipsoidal-to-gravity height transforms backed by NOAA/VDatum binary GTX grids
- select vertical grids with declared sampling CRS handling, area-of-use ordering, runtime fallback across coverage misses, resolved SHA-256 grid checksums, and safe filesystem resource paths
- add supported vertical CRS lookup for EPSG:3855, 5702, 5703, 5773, and 6360 and canonicalize WKT/PROJJSON vertical components from vertical CRS EPSG identifiers when datum identifiers are absent
- make embedded EPSG registry generation deterministic with PROJ database provenance from `registry::embedded_registry_provenance_json()`, `epsg.bin` reproducibility checks, and CI coverage for the generator crate

## 0.4.0 - 2026-04-28

- add Lambert Azimuthal Equal Area, EPSG Oblique Stereographic, Hotine Oblique Mercator variants A/B, and Cassini-Soldner projection families, extending embedded projected CRS coverage for common European, Swiss, North American, Malaysian, and Caribbean grids
- add PROJ string `+nadgrids` support for NTv2-backed custom datum shifts through the existing `GridProvider` pipeline, including optional grid entries and explicit rejection of conflicting or unsupported grid parameters
- expose grid-backed datum shifts in the public CRS model and add CRS-definition transform constructors with selection options for caller-supplied grid providers
- make public CRS and datum definition values owned rather than `Copy` so grid-backed metadata can be represented without static-only constraints
- normalize non-metre EPSG ellipsoid axes to metres in the generated registry so historical CRS definitions with foot-based ellipsoids use correct projection radii
- tighten Swiss Hotine Oblique Mercator variant B parity with C PROJ, including the Swiss right-angle kernel and inverse convergence behavior
- refresh live bundled C PROJ parity coverage, reference values, and benchmark coverage for the new projection and grid cases
- continue to scope the release as a supported `0.x` line rather than a claim of full PROJ feature parity

## 0.3.0 - 2026-04-16

- add embedded coordinate-operation metadata and selection APIs, including explicit operation lookup, `Transform::from_operation`, `Transform::with_selection_options`, selected-operation introspection, and detailed selection diagnostics
- add NTv2 grid runtime support with embedded and application-provided grid providers, recursive concatenated operation handling, and bundled registry-backed grid resources
- expand the embedded EPSG registry with explicit datum-shift states, coordinate operations, areas of use, grid definitions, and CRS names
- make transform construction operation-aware with typed area-of-interest selection, inverse-aware metadata, and indexed operation lookup instead of registry-wide scans
- switch projections onto precomputed enum-backed hot paths and compiled transform pipelines, improving construction and execution costs
- tighten CRS parsing semantics across WKT, PROJJSON, and authority wrappers, rejecting contradictory or unsupported inputs instead of silently normalizing them
- refresh live bundled C PROJ parity coverage, benchmark coverage, and the published benchmark report for the new operation-selection and 3D paths
- continue to scope the release as a supported `0.x` line rather than a claim of full PROJ feature parity

## 0.2.0 - 2026-04-01

- redesign the public CRS API around constructors/getters and a typed `LinearUnit`, replacing raw projected-unit scalars and making the native-unit model explicit
- add projected native-unit support across `proj-core`, `proj-wkt`, and the embedded EPSG registry so foot-based and other non-meter projected CRS definitions transform correctly
- add native 3D coordinate APIs in `proj-core` and `proj-wkt`, with `z` preserved by the current horizontal-only transform pipeline
- add live bundled C PROJ parity coverage and benchmark coverage for the new 3D transform path
- optimize exact same-definition custom CRS transforms to use the identity pipeline
- add `Transform::inverse()` plus source/target CRS introspection for reusable forward/reverse transform pairs
- add `Bounds` and sampled `transform_bounds()` APIs in `proj-core`, with matching `Proj` facade support in `proj-wkt`
- fix WKT EPSG detection to respect top-level CRS identifiers instead of nested base CRS metadata, and add WKT2 `ID["EPSG", ...]` support
- add legacy `+init=epsg:XXXX` parsing support for downstream `Proj`-style compatibility flows
- reject custom WKT, PROJJSON, and PROJ definitions that require unsupported geographic axis-order, prime-meridian, or angular-unit semantics instead of silently degrading them
- make Rayon-backed batch transforms adaptive by chunking large inputs and falling back to the sequential path when parallel overhead would dominate
- add staged release-packaging verification for the `proj-core` then `proj-wkt` publish order, and run it in CI

## 0.1.0 - 2026-03-21

- initial public release
- add a pure-Rust CRS transform engine with no C dependencies, no build scripts, and no unsafe code
- add a built-in EPSG registry for supported geographic and projected CRS definitions
- add projection support for Web Mercator, Transverse Mercator / UTM, Polar Stereographic, Lambert Conformal Conic, Albers Equal Area, Mercator, and Equidistant Cylindrical
- add datum-shift support for the built-in Helmert-backed datums in the registry
- add `proj-wkt` parser support for EPSG codes, common WKT, PROJ strings, and basic PROJJSON inputs for the implemented projection families
- add a lightweight compatibility facade for common downstream `Proj`-style construction and coordinate conversion flows
- scope the release as production-ready for the supported projection families and CRS formats in this repository
- avoid claiming full PROJ feature parity
