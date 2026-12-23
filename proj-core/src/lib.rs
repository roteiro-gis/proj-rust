#![forbid(unsafe_code)]

//! Pure-Rust coordinate transformation library.
//!
//! No C dependencies, no unsafe, WASM-compatible.
//!
//! The primary type is [`Transform`], which provides CRS-to-CRS coordinate
//! transformation using authority codes (e.g., `"EPSG:4326"`).
//! For area-aware or policy-constrained selection, use
//! [`Transform::with_selection_options`] and inspect
//! [`Transform::selected_operation`] /
//! [`Transform::selection_diagnostics`].
//! Operation selection ranks only embedded registry/generated-registry
//! operations, explicit custom horizontal operations supplied in
//! [`SelectionOptions`] or by parsers such as `proj-wkt`, and internal
//! identity/no-datum-operation behavior. It does not synthesize Helmert, grid,
//! or WGS84-compatible identity operations from datum metadata.
//! The [`registry`], [`operation`], and [`grid`] modules expose the embedded
//! operation catalog, selection metadata, and NTv2 grid-provider interfaces.
//! Without vertical CRS components, `convert_3d` treats `z` as ellipsoidal
//! height. Horizontal-only operations preserve it when at least one requested
//! endpoint is 2D. Both-3D or both-geocentric pairs apply the full 3D Helmert.
//! Same-datum transforms preserve it. When source
//! and target compound CRS definitions have identical vertical components the
//! gravity-related `z` is preserved, and it is unit-converted when both vertical
//! components use the same vertical reference frame with different linear units.
//! Registry-backed GTX geoid operations can be selected for supported
//! ellipsoidal-to-gravity height CRS pairs, while grid files still resolve
//! through caller-supplied grid providers.
//! A strict transform constructor rejects a compound-to-horizontal-only CRS
//! pair because it cannot safely infer what to do with the explicit vertical
//! ordinate. Use [`Transform::new_horizontal`] or
//! [`Transform::from_horizontal_components`] when the operation is explicitly
//! limited to XY coordinates.
//! An engineering CRS ([`CrsDef::Engineering`]) reaches another CRS only
//! through a caller-supplied [`OperationMethod::Similarity3D`] operation in
//! [`SelectionOptions`], then the selected operation from that CRS on.
//! Geographic antimeridian AOIs use
//! [`AreaOfInterest::geographic_wrapped_bounds`], while ordinary projected and
//! source/target bounds keep strict `min <= max` validation.
//! With the default `geo-types` feature, [`Transform::convert_geometry`]
//! transforms whole 2D `geo-types` geometries and fails on the first invalid
//! coordinate without returning partial results.
//!
//! # Example
//!
//! ```
//! use proj_core::Transform;
//!
//! // Create a transform from WGS84 geographic to Web Mercator
//! let t = Transform::new("EPSG:4326", "EPSG:3857").unwrap();
//!
//! // Transform NYC coordinates (lon, lat in degrees) → (x, y in meters)
//! let (x, y) = t.convert((-74.006, 40.7128)).unwrap();
//! assert!((x - (-8238310.0)).abs() < 100.0);
//!
//! // Inverse: Web Mercator → WGS84
//! let inv = Transform::new("EPSG:3857", "EPSG:4326").unwrap();
//! let (lon, lat) = inv.convert((x, y)).unwrap();
//! assert!((lon - (-74.006)).abs() < 1e-6);
//! ```

pub mod coord;
pub mod crs;
pub mod datum;
pub mod ellipsoid;
mod epsg_db;
pub mod error;
mod geocentric;
pub mod grid;
mod helmert;
pub mod operation;
mod projection;
pub mod registry;
mod selector;
pub mod transform;

pub use coord::{
    Bounds, Coord, Coord3D, Transformable, Transformable3D, MAX_BOUNDS_DENSIFY_POINTS,
};
pub use crs::{
    AxisOrder, CompoundCrsDef, CrsDef, EngineeringCrsDef, GeocentricCrsDef, GeographicCrsDef,
    HorizontalCrsDef, Identifier, LinearUnit, ProjectedCrsDef, ProjectionMethod, VerticalCrsDef,
    VerticalCrsKind,
};
pub use datum::{Datum, DatumGridShift, DatumGridShiftEntry, DatumToWgs84, HelmertParams};
pub use ellipsoid::Ellipsoid;
pub use error::{Error, Result};
pub use grid::{
    EmbeddedGridProvider, FilesystemGridProvider, GridDefinition, GridError, GridFormat,
    GridHandle, GridProvider, GridSample, VerticalGridSample,
};
pub use operation::{
    AreaOfInterest, AreaOfInterestCrs, AreaOfUse, CoordinateOperation, CoordinateOperationId,
    CoordinateOperationMetadata, GeocentricAffineParams, GridCoverageMiss, GridId,
    GridInterpolation, GridShiftDirection, OperationAccuracy, OperationDomain, OperationMatchKind,
    OperationMethod, OperationSelectionDiagnostics, OperationStep, OperationStepDirection,
    RotationConvention, SelectionOptions, SelectionPolicy, SelectionReason, Similarity3DParams,
    SkippedOperation, SkippedOperationReason, TransformOutcome, VerticalGridOffsetConvention,
    VerticalGridOperation, VerticalGridProvenance, VerticalTransformAction,
    VerticalTransformDiagnostics,
};
pub use registry::{
    lookup_authority_axis_order, lookup_authority_code, lookup_crs_areas_of_use,
    lookup_datum_code_for_crs, lookup_datum_code_for_name, lookup_datum_epsg,
    lookup_ellipsoid_code_for_datum, lookup_epsg, lookup_operation, lookup_vertical_epsg,
    lookup_vertical_grid_operation, operation_candidates_between,
    operation_candidates_between_with_selection_options, operations_between,
    vertical_grid_operations_between,
};
pub use transform::Transform;
#[cfg(feature = "geo-types")]
pub use transform::TransformableGeometry;
