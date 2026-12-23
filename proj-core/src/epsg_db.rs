//! Embedded EPSG registry with CRS, datum, operation, area-of-use, and grid tables.

use crate::crs::*;
use crate::datum::{Datum, DatumToWgs84, HelmertParams};
use crate::ellipsoid::Ellipsoid;
use crate::grid::{GridDefinition, GridFormat};
use crate::operation::{
    AreaOfUse, CoordinateOperation, CoordinateOperationId, GeocentricAffineParams, GridId,
    GridInterpolation, GridShiftDirection, OperationAccuracy, OperationDomain, OperationMethod,
    OperationStep, OperationStepDirection, VerticalGridOffsetConvention, VerticalGridOperation,
};
use smallvec::SmallVec;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

static EPSG_DATA: &[u8] = include_bytes!("../data/epsg.bin");
pub(crate) const PROVENANCE_JSON: &str = include_str!("../data/epsg.provenance.json");

// The container layout is defined once in `proj-epsg-format`, shared with
// the `gen-registry` writer.
use proj_epsg_format::{
    AXIS_ORDER_EAST_NORTH, AXIS_ORDER_NORTH_EAST, AXIS_ORDER_UNSUPPORTED,
    COMPOUND_CRS_RECORD_BASE_SIZE, DATUM_RECORD_SIZE, DATUM_SHIFT_IDENTITY, DATUM_SHIFT_UNKNOWN,
    ELLIPSOID_RECORD_SIZE, FLAG_APPROXIMATE, FLAG_DEPRECATED, FLAG_PREFERRED, FLAG_SUPERSEDED,
    GEOCENTRIC_CRS_RECORD_BASE_SIZE, GEO_CRS_AXIS_ORDER_OFFSET, GEO_CRS_RECORD_BASE_SIZE,
    GRID_FORMAT_GEOTIFF, GRID_FORMAT_GTX, GRID_FORMAT_NTV2, GRID_INTERPOLATION_BILINEAR,
    HEADER_SIZE, HORIZONTAL_CRS_GEOGRAPHIC, HORIZONTAL_CRS_PROJECTED, MAGIC, METHOD_ALBERS,
    METHOD_AMERICAN_POLYCONIC, METHOD_AZIMUTHAL_EQUIDISTANT, METHOD_CASSINI_SOLDNER,
    METHOD_COLOMBIA_URBAN, METHOD_EQUAL_EARTH, METHOD_EQUIDISTANT_CYL, METHOD_GUAM,
    METHOD_HOTINE_OBLIQUE_MERCATOR_A, METHOD_HOTINE_OBLIQUE_MERCATOR_B,
    METHOD_KROVAK_MODIFIED_NORTH_ORIENTATED, METHOD_KROVAK_NORTH_ORIENTATED, METHOD_LABORDE,
    METHOD_LAEA, METHOD_LAEA_SPHERICAL, METHOD_LCC, METHOD_LCC_1SP_VARIANT_B, METHOD_LCC_MICHIGAN,
    METHOD_MERCATOR, METHOD_OBLIQUE_STEREO, METHOD_POLAR_STEREO, METHOD_POLAR_STEREO_VARIANT_C,
    METHOD_TRANSVERSE_MERCATOR, METHOD_WEB_MERCATOR, OP_CONCATENATED, OP_GEOCENTRIC_AFFINE,
    OP_GRID_SHIFT, OP_HELMERT, OP_IDENTITY, PROJ_CRS_AXIS_ORDER_OFFSET, PROJ_CRS_RECORD_BASE_SIZE,
    VERSION, VERTICAL_COMPONENT_ELLIPSOIDAL, VERTICAL_COMPONENT_REGISTRY_CRS,
    VERTICAL_CRS_RECORD_BASE_SIZE, VERTICAL_OFFSET_GEOID_HEIGHT_METERS,
};

#[derive(Clone)]
struct GeographicRecord {
    datum_code: u32,
    authority_axes: Option<AxisOrder>,
    name: &'static str,
}

#[derive(Clone)]
struct GeocentricRecord {
    datum_code: u32,
    base_geographic_crs_epsg: u32,
    name: &'static str,
}

#[derive(Clone)]
struct ProjectedRecord {
    base_geographic_crs_epsg: u32,
    datum_code: u32,
    method: ProjectionMethod,
    linear_unit: LinearUnit,
    authority_axes: Option<AxisOrder>,
    name: &'static str,
}

#[derive(Clone)]
struct VerticalRecord {
    datum_code: u32,
    linear_unit: LinearUnit,
    name: &'static str,
}

#[derive(Clone)]
struct CompoundRecord {
    horizontal_kind: u8,
    horizontal_crs_epsg: u32,
    vertical_kind: u8,
    vertical_crs_epsg: u32,
    vertical_datum_epsg: u32,
    vertical_unit: LinearUnit,
    name: &'static str,
    vertical_name: &'static str,
}

#[derive(Clone)]
struct RegistryDb {
    datums: BTreeMap<u32, Datum>,
    datum_ellipsoid_codes: BTreeMap<u32, u32>,
    datum_codes_by_alias: BTreeMap<String, u32>,
    geographic_crs: BTreeMap<u32, GeographicRecord>,
    geocentric_crs: BTreeMap<u32, GeocentricRecord>,
    projected_crs: BTreeMap<u32, ProjectedRecord>,
    vertical_crs: BTreeMap<u32, VerticalRecord>,
    compound_crs: BTreeMap<u32, CompoundRecord>,
    grids: BTreeMap<u32, GridDefinition>,
    extents: BTreeMap<u32, AreaOfUse>,
    /// Extent codes of each CRS's own areas of use, by CRS code.
    crs_area_codes: HashMap<u32, SmallVec<[u32; 1]>>,
    operations: BTreeMap<u32, CoordinateOperation>,
    vertical_grid_operations: BTreeMap<u32, RegistryVerticalGridOperation>,
    operation_ids_by_crs_pair: HashMap<(u32, u32), Vec<u32>>,
    operation_ids_by_datum_pair: HashMap<(u32, u32), Vec<u32>>,
}

#[derive(Clone)]
struct RegistryVerticalGridOperation {
    operation: VerticalGridOperation,
    source_horizontal_crs_epsg: Option<u32>,
    target_horizontal_crs_epsg: Option<u32>,
    deprecated: bool,
}

fn db() -> &'static RegistryDb {
    static DB: OnceLock<RegistryDb> = OnceLock::new();
    DB.get_or_init(parse_db)
}

fn parse_db() -> RegistryDb {
    assert!(EPSG_DATA.len() >= HEADER_SIZE, "EPSG registry too small");
    assert_eq!(read_u32(EPSG_DATA, 0), MAGIC, "invalid EPSG registry magic");
    assert_eq!(
        read_u16(EPSG_DATA, 4),
        VERSION,
        "unsupported EPSG registry version"
    );

    let num_ellipsoids = read_u32(EPSG_DATA, 8) as usize;
    let num_datums = read_u32(EPSG_DATA, 12) as usize;
    let num_geo = read_u32(EPSG_DATA, 16) as usize;
    let num_proj = read_u32(EPSG_DATA, 20) as usize;
    let num_vertical_crs = read_u32(EPSG_DATA, 24) as usize;
    let num_compound_crs = read_u32(EPSG_DATA, 28) as usize;
    let num_extents = read_u32(EPSG_DATA, 32) as usize;
    let num_grids = read_u32(EPSG_DATA, 36) as usize;
    let num_operations = read_u32(EPSG_DATA, 40) as usize;
    let num_vertical_operations = read_u32(EPSG_DATA, 44) as usize;
    let num_datum_aliases = read_u32(EPSG_DATA, 48) as usize;
    let num_geocentric = read_u32(EPSG_DATA, 52) as usize;

    let mut offset = HEADER_SIZE;
    let mut crs_area_codes = HashMap::new();

    let mut ellipsoids = BTreeMap::new();
    for _ in 0..num_ellipsoids {
        let code = read_u32(EPSG_DATA, offset);
        let a = read_f64(EPSG_DATA, offset + 4);
        let inv_f = read_f64(EPSG_DATA, offset + 12);
        let ellipsoid = if inv_f == 0.0 {
            Ellipsoid::sphere(a)
        } else {
            Ellipsoid::from_a_rf(a, inv_f)
        }
        .unwrap_or_else(|err| panic!("invalid ellipsoid EPSG:{code}: {err}"));
        ellipsoids.insert(code, ellipsoid);
        offset += ELLIPSOID_RECORD_SIZE;
    }

    let mut datums = BTreeMap::new();
    let mut datum_ellipsoid_codes = BTreeMap::new();
    for _ in 0..num_datums {
        let code = read_u32(EPSG_DATA, offset);
        let ellipsoid_code = read_u32(EPSG_DATA, offset + 4);
        let ellipsoid = *ellipsoids
            .get(&ellipsoid_code)
            .unwrap_or_else(|| panic!("missing ellipsoid EPSG:{ellipsoid_code}"));
        let to_wgs84 = match EPSG_DATA[offset + 8] {
            DATUM_SHIFT_UNKNOWN => DatumToWgs84::Unknown,
            DATUM_SHIFT_IDENTITY => DatumToWgs84::Identity,
            other => panic!("unsupported datum shift kind: {other}"),
        };
        datums.insert(
            code,
            Datum::new(ellipsoid, to_wgs84)
                .unwrap_or_else(|err| panic!("invalid datum EPSG:{code}: {err}"))
                .with_epsg(code),
        );
        datum_ellipsoid_codes.insert(code, ellipsoid_code);
        offset += DATUM_RECORD_SIZE;
    }

    let mut geographic_crs = BTreeMap::new();
    for _ in 0..num_geo {
        let code = read_u32(EPSG_DATA, offset);
        let datum_code = read_u32(EPSG_DATA, offset + 4);
        let authority_axes = decode_axis_order(EPSG_DATA[offset + GEO_CRS_AXIS_ORDER_OFFSET]);
        let name_len = read_u16(EPSG_DATA, offset + GEO_CRS_RECORD_BASE_SIZE) as usize;
        let name = read_static_string(EPSG_DATA, offset + GEO_CRS_RECORD_BASE_SIZE + 2, name_len);
        offset = read_crs_area_codes(
            offset + GEO_CRS_RECORD_BASE_SIZE + 2 + name_len,
            code,
            &mut crs_area_codes,
        );
        geographic_crs.insert(
            code,
            GeographicRecord {
                datum_code,
                authority_axes,
                name,
            },
        );
    }

    let mut projected_crs = BTreeMap::new();
    for _ in 0..num_proj {
        let code = read_u32(EPSG_DATA, offset);
        let base_geographic_crs_epsg = read_u32(EPSG_DATA, offset + 4);
        let datum_code = read_u32(EPSG_DATA, offset + 8);
        let method_id = EPSG_DATA[offset + 12];
        let linear_unit = LinearUnit::from_meters_per_unit(read_f64(EPSG_DATA, offset + 16))
            .expect("valid linear unit in embedded registry");
        let params = [
            read_f64(EPSG_DATA, offset + 24),
            read_f64(EPSG_DATA, offset + 32),
            read_f64(EPSG_DATA, offset + 40),
            read_f64(EPSG_DATA, offset + 48),
            read_f64(EPSG_DATA, offset + 56),
            read_f64(EPSG_DATA, offset + 64),
            read_f64(EPSG_DATA, offset + 72),
        ];
        let name_len = read_u16(EPSG_DATA, offset + PROJ_CRS_RECORD_BASE_SIZE) as usize;
        let name = read_static_string(EPSG_DATA, offset + PROJ_CRS_RECORD_BASE_SIZE + 2, name_len);
        let method = decode_projection_method(method_id, params);
        projected_crs.insert(
            code,
            ProjectedRecord {
                base_geographic_crs_epsg,
                datum_code,
                method,
                linear_unit,
                authority_axes: decode_axis_order(EPSG_DATA[offset + PROJ_CRS_AXIS_ORDER_OFFSET]),
                name,
            },
        );
        offset = read_crs_area_codes(
            offset + PROJ_CRS_RECORD_BASE_SIZE + 2 + name_len,
            code,
            &mut crs_area_codes,
        );
    }

    let mut vertical_crs = BTreeMap::new();
    for _ in 0..num_vertical_crs {
        let code = read_u32(EPSG_DATA, offset);
        let datum_code = read_u32(EPSG_DATA, offset + 4);
        let linear_unit = LinearUnit::from_meters_per_unit(read_f64(EPSG_DATA, offset + 8))
            .expect("valid vertical linear unit in embedded registry");
        let name_len = read_u16(EPSG_DATA, offset + VERTICAL_CRS_RECORD_BASE_SIZE) as usize;
        let name = read_static_string(
            EPSG_DATA,
            offset + VERTICAL_CRS_RECORD_BASE_SIZE + 2,
            name_len,
        );
        vertical_crs.insert(
            code,
            VerticalRecord {
                datum_code,
                linear_unit,
                name,
            },
        );
        offset = read_crs_area_codes(
            offset + VERTICAL_CRS_RECORD_BASE_SIZE + 2 + name_len,
            code,
            &mut crs_area_codes,
        );
    }

    let mut compound_crs = BTreeMap::new();
    for _ in 0..num_compound_crs {
        let code = read_u32(EPSG_DATA, offset);
        let horizontal_kind = EPSG_DATA[offset + 4];
        let vertical_kind = EPSG_DATA[offset + 5];
        let horizontal_crs_epsg = read_u32(EPSG_DATA, offset + 8);
        let vertical_crs_epsg = read_u32(EPSG_DATA, offset + 12);
        let vertical_datum_epsg = read_u32(EPSG_DATA, offset + 16);
        let vertical_unit = LinearUnit::from_meters_per_unit(read_f64(EPSG_DATA, offset + 20))
            .unwrap_or_else(|_| LinearUnit::metre());
        let name_len = read_u16(EPSG_DATA, offset + COMPOUND_CRS_RECORD_BASE_SIZE) as usize;
        let mut cursor = offset + COMPOUND_CRS_RECORD_BASE_SIZE + 2;
        let name = read_static_string(EPSG_DATA, cursor, name_len);
        cursor += name_len;
        let vertical_name_len = read_u16(EPSG_DATA, cursor) as usize;
        cursor += 2;
        let vertical_name = read_static_string(EPSG_DATA, cursor, vertical_name_len);
        cursor += vertical_name_len;
        cursor = read_crs_area_codes(cursor, code, &mut crs_area_codes);
        compound_crs.insert(
            code,
            CompoundRecord {
                horizontal_kind,
                horizontal_crs_epsg,
                vertical_kind,
                vertical_crs_epsg,
                vertical_datum_epsg,
                vertical_unit,
                name,
                vertical_name,
            },
        );
        offset = cursor;
    }

    let mut extents = BTreeMap::new();
    for _ in 0..num_extents {
        let code = read_u32(EPSG_DATA, offset);
        let west = read_f64(EPSG_DATA, offset + 4);
        let south = read_f64(EPSG_DATA, offset + 12);
        let east = read_f64(EPSG_DATA, offset + 20);
        let north = read_f64(EPSG_DATA, offset + 28);
        let name_len = read_u16(EPSG_DATA, offset + 36) as usize;
        let name = read_string(EPSG_DATA, offset + 38, name_len);
        extents.insert(
            code,
            AreaOfUse {
                west,
                south,
                east,
                north,
                name,
            },
        );
        offset += 38 + name_len;
    }

    let mut grids = BTreeMap::new();
    for _ in 0..num_grids {
        let id = read_u32(EPSG_DATA, offset);
        let format = match EPSG_DATA[offset + 4] {
            GRID_FORMAT_NTV2 => GridFormat::Ntv2,
            GRID_FORMAT_GTX => GridFormat::Gtx,
            GRID_FORMAT_GEOTIFF => GridFormat::GeoTiff,
            _ => GridFormat::Unsupported,
        };
        let interpolation = match EPSG_DATA[offset + 5] {
            GRID_INTERPOLATION_BILINEAR => GridInterpolation::Bilinear,
            other => panic!("unsupported grid interpolation {other}"),
        };
        let resource_count = read_u16(EPSG_DATA, offset + 6) as usize;
        let area_code = read_u32(EPSG_DATA, offset + 8);
        let name_len = read_u16(EPSG_DATA, offset + 12) as usize;
        let mut cursor = offset + 14;
        let name = read_string(EPSG_DATA, cursor, name_len);
        cursor += name_len;
        let mut resource_names = SmallVec::<[String; 2]>::new();
        for _ in 0..resource_count {
            let len = read_u16(EPSG_DATA, cursor) as usize;
            cursor += 2;
            resource_names.push(read_string(EPSG_DATA, cursor, len));
            cursor += len;
        }
        let area_of_use = if area_code == 0 {
            None
        } else {
            extents.get(&area_code).cloned()
        };
        grids.insert(
            id,
            GridDefinition {
                id: GridId(id),
                name,
                format,
                interpolation,
                area_of_use,
                resource_names,
            },
        );
        offset = cursor;
    }

    let mut operations = BTreeMap::new();
    for _ in 0..num_operations {
        let id = read_u32(EPSG_DATA, offset);
        let method_kind = EPSG_DATA[offset + 4];
        let flags = EPSG_DATA[offset + 5];
        let area_count = read_u16(EPSG_DATA, offset + 6) as usize;
        let source_crs_epsg = read_u32(EPSG_DATA, offset + 8);
        let target_crs_epsg = read_u32(EPSG_DATA, offset + 12);
        let source_datum_epsg = read_u32(EPSG_DATA, offset + 16);
        let target_datum_epsg = read_u32(EPSG_DATA, offset + 20);
        let accuracy = read_f64(EPSG_DATA, offset + 24);
        let name_len = read_u16(EPSG_DATA, offset + 32) as usize;
        let mut cursor = offset + 34;
        let name = read_string(EPSG_DATA, cursor, name_len);
        cursor += name_len;
        let mut areas_of_use = SmallVec::<[AreaOfUse; 1]>::new();
        for _ in 0..area_count {
            let area_code = read_u32(EPSG_DATA, cursor);
            cursor += 4;
            if let Some(area) = extents.get(&area_code) {
                areas_of_use.push(area.clone());
            }
        }
        let method = match method_kind {
            OP_IDENTITY => OperationMethod::Identity,
            OP_HELMERT => {
                let params = HelmertParams::new(
                    read_f64(EPSG_DATA, cursor),
                    read_f64(EPSG_DATA, cursor + 8),
                    read_f64(EPSG_DATA, cursor + 16),
                    read_f64(EPSG_DATA, cursor + 24),
                    read_f64(EPSG_DATA, cursor + 32),
                    read_f64(EPSG_DATA, cursor + 40),
                    read_f64(EPSG_DATA, cursor + 48),
                )
                .unwrap_or_else(|err| panic!("invalid operation Helmert params: {err}"));
                cursor += 56;
                OperationMethod::Helmert { params }
            }
            OP_GEOCENTRIC_AFFINE => {
                let translation = [
                    read_f64(EPSG_DATA, cursor),
                    read_f64(EPSG_DATA, cursor + 8),
                    read_f64(EPSG_DATA, cursor + 16),
                ];
                let mut matrix = [0.0; 9];
                for (index, value) in matrix.iter_mut().enumerate() {
                    *value = read_f64(EPSG_DATA, cursor + 24 + index * 8);
                }
                let params = GeocentricAffineParams::new(translation, matrix)
                    .unwrap_or_else(|err| panic!("invalid geocentric affine params: {err}"));
                cursor += 96;
                OperationMethod::GeocentricAffine { params }
            }
            OP_GRID_SHIFT => {
                let grid_id = read_u32(EPSG_DATA, cursor);
                let direction = match EPSG_DATA[cursor + 4] {
                    0 => GridShiftDirection::Forward,
                    1 => GridShiftDirection::Reverse,
                    other => panic!("unsupported grid direction {other}"),
                };
                let interpolation = match EPSG_DATA[cursor + 5] {
                    GRID_INTERPOLATION_BILINEAR => GridInterpolation::Bilinear,
                    other => panic!("unsupported grid interpolation {other}"),
                };
                cursor += 8;
                OperationMethod::GridShift {
                    grid_id: GridId(grid_id),
                    interpolation,
                    direction,
                }
            }
            OP_CONCATENATED => {
                let step_count = read_u16(EPSG_DATA, cursor) as usize;
                cursor += 2;
                let mut steps = SmallVec::<[OperationStep; 4]>::new();
                for _ in 0..step_count {
                    let op_id = read_u32(EPSG_DATA, cursor);
                    let direction = match EPSG_DATA[cursor + 4] {
                        0 => OperationStepDirection::Forward,
                        1 => OperationStepDirection::Reverse,
                        other => panic!("unsupported concatenated step direction {other}"),
                    };
                    cursor += 8;
                    steps.push(OperationStep {
                        operation_id: CoordinateOperationId(op_id),
                        direction,
                    });
                }
                OperationMethod::Concatenated { steps }
            }
            other => panic!("unsupported operation method kind {other}"),
        };

        operations.insert(
            id,
            CoordinateOperation {
                id: Some(CoordinateOperationId(id)),
                name,
                source_crs_epsg: opt_code(source_crs_epsg),
                target_crs_epsg: opt_code(target_crs_epsg),
                source_crs_id: None,
                target_crs_id: None,
                source_datum_epsg: opt_code(source_datum_epsg),
                target_datum_epsg: opt_code(target_datum_epsg),
                accuracy: if accuracy.is_nan() {
                    None
                } else {
                    Some(OperationAccuracy { meters: accuracy })
                },
                areas_of_use,
                deprecated: flags & FLAG_DEPRECATED != 0,
                preferred: flags & FLAG_PREFERRED != 0,
                approximate: flags & FLAG_APPROXIMATE != 0,
                superseded: flags & FLAG_SUPERSEDED != 0,
                domain: OperationDomain::IncludesHeight,
                method,
            },
        );

        offset = cursor;
    }

    let mut vertical_grid_operations = BTreeMap::new();
    for _ in 0..num_vertical_operations {
        let id = read_u32(EPSG_DATA, offset);
        let flags = EPSG_DATA[offset + 4];
        let offset_convention = match EPSG_DATA[offset + 5] {
            VERTICAL_OFFSET_GEOID_HEIGHT_METERS => VerticalGridOffsetConvention::GeoidHeightMeters,
            other => panic!("unsupported vertical grid offset convention {other}"),
        };
        let area_count = read_u16(EPSG_DATA, offset + 6) as usize;
        let source_horizontal_crs_epsg = opt_code(read_u32(EPSG_DATA, offset + 8));
        let target_horizontal_crs_epsg = opt_code(read_u32(EPSG_DATA, offset + 12));
        let grid_horizontal_crs_epsg = opt_code(read_u32(EPSG_DATA, offset + 16));
        let source_vertical_crs_epsg = opt_code(read_u32(EPSG_DATA, offset + 20));
        let target_vertical_crs_epsg = opt_code(read_u32(EPSG_DATA, offset + 24));
        let source_vertical_datum_epsg = opt_code(read_u32(EPSG_DATA, offset + 28));
        let target_vertical_datum_epsg = opt_code(read_u32(EPSG_DATA, offset + 32));
        let grid_id = read_u32(EPSG_DATA, offset + 36);
        let accuracy = read_f64(EPSG_DATA, offset + 40);
        let name_len = read_u16(EPSG_DATA, offset + 48) as usize;
        let mut cursor = offset + 50;
        let name = read_string(EPSG_DATA, cursor, name_len);
        cursor += name_len;
        let mut area_of_use = None;
        for index in 0..area_count {
            let area_code = read_u32(EPSG_DATA, cursor);
            cursor += 4;
            if index == 0 {
                area_of_use = extents.get(&area_code).cloned();
            }
        }
        let grid = grids
            .get(&grid_id)
            .unwrap_or_else(|| panic!("missing vertical grid definition {grid_id}"))
            .clone();

        vertical_grid_operations.insert(
            id,
            RegistryVerticalGridOperation {
                operation: VerticalGridOperation {
                    name,
                    grid,
                    grid_horizontal_crs_epsg,
                    source_vertical_crs_epsg,
                    target_vertical_crs_epsg,
                    source_vertical_datum_epsg,
                    target_vertical_datum_epsg,
                    accuracy: if accuracy.is_nan() {
                        None
                    } else {
                        Some(OperationAccuracy { meters: accuracy })
                    },
                    area_of_use,
                    offset_convention,
                },
                source_horizontal_crs_epsg,
                target_horizontal_crs_epsg,
                deprecated: flags & FLAG_DEPRECATED != 0,
            },
        );

        offset = cursor;
    }

    let mut operation_ids_by_crs_pair = HashMap::new();
    let mut operation_ids_by_datum_pair = HashMap::new();
    for operation in operations.values() {
        if let (Some(source), Some(target)) = (operation.source_crs_epsg, operation.target_crs_epsg)
        {
            operation_ids_by_crs_pair
                .entry((source, target))
                .or_insert_with(Vec::new)
                .push(operation.id.expect("registry operation ids are present").0);
        }
        if let (Some(source), Some(target)) =
            (operation.source_datum_epsg, operation.target_datum_epsg)
        {
            operation_ids_by_datum_pair
                .entry((source, target))
                .or_insert_with(Vec::new)
                .push(operation.id.expect("registry operation ids are present").0);
        }
    }

    let mut datum_codes_by_alias = BTreeMap::new();
    for _ in 0..num_datum_aliases {
        let code = read_u32(EPSG_DATA, offset);
        let alias_len = read_u16(EPSG_DATA, offset + 4) as usize;
        let alias = read_static_string(EPSG_DATA, offset + 6, alias_len);
        datum_codes_by_alias.insert(normalize_datum_alias(alias), code);
        offset += 6 + alias_len;
    }

    let mut geocentric_crs = BTreeMap::new();
    for _ in 0..num_geocentric {
        let code = read_u32(EPSG_DATA, offset);
        let datum_code = read_u32(EPSG_DATA, offset + 4);
        let base_geographic_crs_epsg = read_u32(EPSG_DATA, offset + 8);
        let name_len = read_u16(EPSG_DATA, offset + GEOCENTRIC_CRS_RECORD_BASE_SIZE) as usize;
        let name = read_static_string(
            EPSG_DATA,
            offset + GEOCENTRIC_CRS_RECORD_BASE_SIZE + 2,
            name_len,
        );
        geocentric_crs.insert(
            code,
            GeocentricRecord {
                datum_code,
                base_geographic_crs_epsg,
                name,
            },
        );
        offset = read_crs_area_codes(
            offset + GEOCENTRIC_CRS_RECORD_BASE_SIZE + 2 + name_len,
            code,
            &mut crs_area_codes,
        );
    }
    let _ = offset;

    for operation in operations.values_mut() {
        operation.domain = operation_domain(
            operation.source_crs_epsg.unwrap_or(0),
            operation.target_crs_epsg.unwrap_or(0),
            &geocentric_crs,
            &compound_crs,
        );
    }

    RegistryDb {
        datums,
        datum_ellipsoid_codes,
        datum_codes_by_alias,
        geographic_crs,
        geocentric_crs,
        projected_crs,
        vertical_crs,
        compound_crs,
        grids,
        extents,
        crs_area_codes,
        operations,
        vertical_grid_operations,
        operation_ids_by_crs_pair,
        operation_ids_by_datum_pair,
    }
}

/// Infer an operation's domain from its source/target CRS records.
///
/// Geocentric CRS and ellipsoidal-height compounds include height.
/// Mixed pairs take `IncludesHeight`.
fn operation_domain(
    source_crs_epsg: u32,
    target_crs_epsg: u32,
    geocentric_crs: &BTreeMap<u32, GeocentricRecord>,
    compound_crs: &BTreeMap<u32, CompoundRecord>,
) -> OperationDomain {
    let source = crs_domain(source_crs_epsg, geocentric_crs, compound_crs);
    let target = crs_domain(target_crs_epsg, geocentric_crs, compound_crs);
    if source == OperationDomain::IncludesHeight || target == OperationDomain::IncludesHeight {
        OperationDomain::IncludesHeight
    } else {
        OperationDomain::HorizontalOnly
    }
}

fn crs_domain(
    code: u32,
    geocentric_crs: &BTreeMap<u32, GeocentricRecord>,
    compound_crs: &BTreeMap<u32, CompoundRecord>,
) -> OperationDomain {
    if geocentric_crs.contains_key(&code)
        || compound_crs
            .get(&code)
            .is_some_and(|crs| crs.vertical_kind == VERTICAL_COMPONENT_ELLIPSOIDAL)
    {
        OperationDomain::IncludesHeight
    } else {
        OperationDomain::HorizontalOnly
    }
}

fn decode_projection_method(method_id: u8, params: [f64; 7]) -> ProjectionMethod {
    let [p0, p1, p2, p3, p4, p5, p6] = params;
    match method_id {
        METHOD_WEB_MERCATOR => ProjectionMethod::WebMercator,
        METHOD_LCC_MICHIGAN => ProjectionMethod::LambertConformalConicMichigan {
            lon0: p0,
            lat0: p1,
            lat1: p2,
            lat2: p5,
            ellipsoid_scaling_factor: p4,
            false_easting: p3,
            false_northing: p6,
        },
        METHOD_LCC_1SP_VARIANT_B => ProjectionMethod::LambertConformalConic1SPVariantB {
            lon0: p0,
            lat0: p1,
            k0: p2,
            lat_false_origin: p4,
            false_easting: p3,
            false_northing: p6,
        },
        METHOD_COLOMBIA_URBAN => ProjectionMethod::ColombiaUrban {
            lon0: p0,
            lat0: p1,
            h0: p2,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_KROVAK_NORTH_ORIENTATED => ProjectionMethod::KrovakNorthOrientated {
            lon0: p0,
            lat0: p1,
            co_latitude_cone_axis: p2,
            lat_pseudo_standard_parallel: p5,
            k0: p4,
            false_easting: p3,
            false_northing: p6,
        },
        METHOD_KROVAK_MODIFIED_NORTH_ORIENTATED => {
            ProjectionMethod::KrovakModifiedNorthOrientated {
                lon0: p0,
                lat0: p1,
                co_latitude_cone_axis: p2,
                lat_pseudo_standard_parallel: p5,
                k0: p4,
                false_easting: p3,
                false_northing: p6,
            }
        }
        METHOD_EQUAL_EARTH => ProjectionMethod::EqualEarth {
            lon0: p0,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_AMERICAN_POLYCONIC => ProjectionMethod::AmericanPolyconic {
            lon0: p0,
            lat0: p1,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_AZIMUTHAL_EQUIDISTANT => ProjectionMethod::AzimuthalEquidistant {
            lon0: p0,
            lat0: p1,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_GUAM => ProjectionMethod::GuamProjection {
            lon0: p0,
            lat0: p1,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_POLAR_STEREO_VARIANT_C => ProjectionMethod::PolarStereographicVariantC {
            lon0: p0,
            lat_ts: p1,
            easting_false_origin: p3,
            northing_false_origin: p4,
        },
        METHOD_LABORDE => ProjectionMethod::LabordeObliqueMercator {
            lon0: p0,
            lat0: p1,
            azimuth: p2,
            k0: p5,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_TRANSVERSE_MERCATOR => ProjectionMethod::TransverseMercator {
            lon0: p0,
            lat0: p1,
            k0: p2,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_MERCATOR => ProjectionMethod::Mercator {
            lon0: p0,
            lat_ts: p1,
            k0: p2,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_LCC => ProjectionMethod::LambertConformalConic {
            lon0: p0,
            lat0: p1,
            lat1: p2,
            lat2: p5,
            k0: p4,
            false_easting: p3,
            false_northing: p6,
        },
        METHOD_ALBERS => ProjectionMethod::AlbersEqualArea {
            lon0: p0,
            lat0: p1,
            lat1: p2,
            lat2: p5,
            false_easting: p3,
            false_northing: p6,
        },
        METHOD_POLAR_STEREO => ProjectionMethod::PolarStereographic {
            lon0: p0,
            lat_ts: p1,
            k0: p2,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_EQUIDISTANT_CYL => ProjectionMethod::EquidistantCylindrical {
            lon0: p0,
            lat_ts: p1,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_LAEA => ProjectionMethod::LambertAzimuthalEqualArea {
            lon0: p0,
            lat0: p1,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_LAEA_SPHERICAL => ProjectionMethod::LambertAzimuthalEqualAreaSpherical {
            lon0: p0,
            lat0: p1,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_OBLIQUE_STEREO => ProjectionMethod::ObliqueStereographic {
            lon0: p0,
            lat0: p1,
            k0: p2,
            false_easting: p3,
            false_northing: p4,
        },
        METHOD_HOTINE_OBLIQUE_MERCATOR_A => ProjectionMethod::HotineObliqueMercator {
            latc: p0,
            lonc: p1,
            azimuth: p2,
            rectified_grid_angle: p3,
            k0: p4,
            false_easting: p5,
            false_northing: p6,
            variant_b: false,
        },
        METHOD_HOTINE_OBLIQUE_MERCATOR_B => ProjectionMethod::HotineObliqueMercator {
            latc: p0,
            lonc: p1,
            azimuth: p2,
            rectified_grid_angle: p3,
            k0: p4,
            false_easting: p5,
            false_northing: p6,
            variant_b: true,
        },
        METHOD_CASSINI_SOLDNER => ProjectionMethod::CassiniSoldner {
            lon0: p0,
            lat0: p1,
            false_easting: p3,
            false_northing: p4,
        },
        other => panic!("unsupported projection method id {other}"),
    }
}

/// Read a CRS record's trailing area list at `offset`, recording a non-empty
/// one for `crs_code`, and return the offset past it.
fn read_crs_area_codes(
    mut offset: usize,
    crs_code: u32,
    crs_area_codes: &mut HashMap<u32, SmallVec<[u32; 1]>>,
) -> usize {
    let count = read_u16(EPSG_DATA, offset) as usize;
    offset += 2;
    if count > 0 {
        let codes = (0..count)
            .map(|index| read_u32(EPSG_DATA, offset + index * 4))
            .collect();
        let previous = crs_area_codes.insert(crs_code, codes);
        assert!(
            previous.is_none(),
            "EPSG:{crs_code} has more than one CRS record in the embedded registry"
        );
    }
    offset + count * 4
}

fn opt_code(code: u32) -> Option<u32> {
    if code == 0 {
        None
    } else {
        Some(code)
    }
}

use proj_epsg_format::read::{f64 as read_f64, u16 as read_u16, u32 as read_u32};

fn read_string(data: &[u8], offset: usize, len: usize) -> String {
    String::from_utf8_lossy(&data[offset..offset + len]).into_owned()
}

/// Zero-copy string slice into the embedded registry blob.
///
/// The blob is compile-time embedded and CI-reproducibility-gated; invalid
/// UTF-8 in it is a build defect, matching the module's other assertions.
fn read_static_string(data: &'static [u8], offset: usize, len: usize) -> &'static str {
    if len == 0 {
        return "";
    }
    std::str::from_utf8(&data[offset..offset + len])
        .expect("embedded EPSG registry strings are UTF-8")
}

pub(crate) fn lookup_datum(code: u32) -> Option<Datum> {
    db().datums.get(&code).cloned()
}

/// Case- and punctuation-insensitive datum alias normalization; matches the
/// normalization the generator's alias table is queried with.
fn normalize_datum_alias(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub(crate) fn lookup_datum_code_by_name(name: &str) -> Option<u32> {
    let normalized = normalize_datum_alias(name);
    if normalized.is_empty() {
        return None;
    }
    db().datum_codes_by_alias.get(&normalized).copied()
}

pub(crate) fn lookup_ellipsoid_code_for_datum(code: u32) -> Option<u32> {
    db().datum_ellipsoid_codes.get(&code).copied()
}

fn decode_axis_order(tag: u8) -> Option<AxisOrder> {
    match tag {
        AXIS_ORDER_EAST_NORTH => Some(AxisOrder::EastNorth),
        AXIS_ORDER_NORTH_EAST => Some(AxisOrder::NorthEast),
        AXIS_ORDER_UNSUPPORTED => None,
        other => panic!("invalid axis order tag {other} in embedded registry"),
    }
}

/// Order the authority assigns a CRS's horizontal axes, when it is one
/// [`AxisOrder`] can state.
pub(crate) fn lookup_authority_axis_order(code: u32) -> Option<AxisOrder> {
    let db = db();
    let code = db
        .compound_crs
        .get(&code)
        .map_or(code, |compound| compound.horizontal_crs_epsg);
    db.geographic_crs
        .get(&code)
        .and_then(|record| record.authority_axes)
        .or_else(|| {
            db.projected_crs
                .get(&code)
                .and_then(|record| record.authority_axes)
        })
}

pub(crate) fn lookup_geographic(code: u32) -> Option<CrsDef> {
    let record = db().geographic_crs.get(&code)?;
    let datum = db().datums.get(&record.datum_code)?;
    Some(CrsDef::Geographic(GeographicCrsDef::new(
        code,
        datum.clone(),
        record.name,
    )))
}

pub(crate) fn lookup_geocentric(code: u32) -> Option<CrsDef> {
    let record = db().geocentric_crs.get(&code)?;
    let datum = db().datums.get(&record.datum_code)?;
    Some(CrsDef::Geocentric(GeocentricCrsDef::new(
        code,
        record.base_geographic_crs_epsg,
        datum.clone(),
        record.name,
    )))
}

pub(crate) fn lookup_projected(code: u32) -> Option<CrsDef> {
    let record = db().projected_crs.get(&code)?;
    let datum = db().datums.get(&record.datum_code)?;
    Some(CrsDef::Projected(
        ProjectedCrsDef::new_with_base_geographic_crs(
            code,
            record.base_geographic_crs_epsg,
            datum.clone(),
            record.method,
            record.linear_unit,
            record.name,
        ),
    ))
}

pub(crate) fn lookup_vertical(code: u32) -> Option<VerticalCrsDef> {
    let record = db().vertical_crs.get(&code)?;
    VerticalCrsDef::gravity_related_height(code, record.datum_code, record.linear_unit, record.name)
        .ok()
}

fn lookup_horizontal(kind: u8, code: u32) -> Option<HorizontalCrsDef> {
    match kind {
        HORIZONTAL_CRS_GEOGRAPHIC => {
            let CrsDef::Geographic(crs) = lookup_geographic(code)? else {
                return None;
            };
            Some(HorizontalCrsDef::Geographic(crs))
        }
        HORIZONTAL_CRS_PROJECTED => {
            let CrsDef::Projected(crs) = lookup_projected(code)? else {
                return None;
            };
            Some(HorizontalCrsDef::Projected(crs))
        }
        _ => None,
    }
}

fn lookup_compound_vertical(record: &CompoundRecord) -> Option<VerticalCrsDef> {
    match record.vertical_kind {
        VERTICAL_COMPONENT_ELLIPSOIDAL => {
            let datum = db().datums.get(&record.vertical_datum_epsg)?;
            Some(VerticalCrsDef::ellipsoidal_height(
                0,
                datum.clone(),
                record.vertical_unit,
                record.vertical_name,
            ))
        }
        VERTICAL_COMPONENT_REGISTRY_CRS => lookup_vertical(record.vertical_crs_epsg),
        _ => None,
    }
}

fn lookup_compound(code: u32) -> Option<CrsDef> {
    let record = db().compound_crs.get(&code)?;
    let horizontal = lookup_horizontal(record.horizontal_kind, record.horizontal_crs_epsg)?;
    let vertical = lookup_compound_vertical(record)?;
    Some(CrsDef::Compound(Box::new(CompoundCrsDef::new(
        code,
        horizontal,
        vertical,
        record.name,
    ))))
}

pub(crate) fn lookup(code: u32) -> Option<CrsDef> {
    lookup_geographic(code)
        .or_else(|| lookup_geocentric(code))
        .or_else(|| lookup_projected(code))
        .or_else(|| lookup_compound(code))
}

pub(crate) fn lookup_datum_code_for_crs(code: u32) -> Option<u32> {
    db().geographic_crs
        .get(&code)
        .map(|record| record.datum_code)
        .or_else(|| {
            db().geocentric_crs
                .get(&code)
                .map(|record| record.datum_code)
        })
        .or_else(|| {
            db().projected_crs
                .get(&code)
                .map(|record| record.datum_code)
        })
        .or_else(|| {
            db().compound_crs
                .get(&code)
                .and_then(|record| lookup_datum_code_for_crs(record.horizontal_crs_epsg))
        })
}

/// Areas of use the authority gives a registry CRS, in extent code order.
pub(crate) fn lookup_crs_areas_of_use(code: u32) -> Vec<AreaOfUse> {
    let db = db();
    db.crs_area_codes
        .get(&code)
        .into_iter()
        .flatten()
        .filter_map(|area_code| db.extents.get(area_code).cloned())
        .collect()
}

pub(crate) fn lookup_operation(code: u32) -> Option<CoordinateOperation> {
    db().operations.get(&code).cloned()
}

/// True for a Helmert with all-zero parameters, which compiles to a no-op.
pub(crate) fn is_null_helmert(operation: &CoordinateOperation) -> bool {
    matches!(&operation.method, OperationMethod::Helmert { params } if *params == HelmertParams::identity())
}

#[cfg(test)]
pub(crate) fn all_operations() -> impl Iterator<Item = &'static CoordinateOperation> {
    db().operations.values()
}

pub(crate) fn lookup_vertical_grid_operation(code: u32) -> Option<VerticalGridOperation> {
    db().vertical_grid_operations
        .get(&code)
        .map(|record| record.operation.clone())
}

pub(crate) fn vertical_grid_operations_between(
    source: &CrsDef,
    target: &CrsDef,
) -> Vec<VerticalGridOperation> {
    let (Some(source_vertical), Some(target_vertical)) =
        (source.vertical_crs(), target.vertical_crs())
    else {
        return Vec::new();
    };
    if !ellipsoidal_vertical_datum_matches_horizontal(source, source_vertical)
        || !ellipsoidal_vertical_datum_matches_horizontal(target, target_vertical)
    {
        return Vec::new();
    }

    let mut matches = Vec::new();
    for record in db().vertical_grid_operations.values() {
        if vertical_operation_matches(&record.operation, source_vertical, target_vertical)
            && horizontal_filter_matches(record.source_horizontal_crs_epsg, source)
            && horizontal_filter_matches(record.target_horizontal_crs_epsg, target)
        {
            matches.push((record.deprecated, record.operation.clone()));
            continue;
        }

        let inverse = record.operation.inverse();
        let reverse_source_horizontal = record
            .target_horizontal_crs_epsg
            .or(record.source_horizontal_crs_epsg);
        if vertical_operation_matches(&inverse, source_vertical, target_vertical)
            && horizontal_filter_matches(reverse_source_horizontal, source)
            && horizontal_filter_matches(record.source_horizontal_crs_epsg, target)
        {
            matches.push((record.deprecated, inverse));
        }
    }

    matches.sort_by_key(|left| left.0);
    matches
        .into_iter()
        .map(|(_, operation)| operation)
        .collect()
}

/// Registry identity of a CRS for operation lookup: its base geographic CRS
/// when it has one, and its geodetic datum, which definitions without an EPSG
/// code (PROJ strings, unlabelled WKT) can still name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OperationEndpoint {
    pub(crate) crs: Option<u32>,
    pub(crate) datum: Option<u32>,
}

impl OperationEndpoint {
    pub(crate) fn of(crs: &CrsDef) -> Self {
        // A definition's own shift replaces the registry's relationships.
        if crs.datum().declares_shift() {
            return Self {
                crs: None,
                datum: None,
            };
        }
        let base = crs.base_geographic_crs_epsg();
        let declared_datum = Some(crs.datum().epsg()).filter(|code| *code != 0);
        Self {
            crs: base,
            datum: base.and_then(lookup_datum_code_for_crs).or(declared_datum),
        }
    }

    /// True when `operation` runs from this endpoint to `target`, by exact CRS
    /// pair or by datum pair.
    pub(crate) fn connects_to(self, target: Self, operation: &CoordinateOperation) -> bool {
        let matches = |left: Option<u32>, right: Option<u32>, op_left, op_right| {
            left.is_some() && right.is_some() && left == op_left && right == op_right
        };
        matches(
            self.crs,
            target.crs,
            operation.source_crs_epsg,
            operation.target_crs_epsg,
        ) || matches(
            self.datum,
            target.datum,
            operation.source_datum_epsg,
            operation.target_datum_epsg,
        )
    }
}

fn operation_ids_between(source: OperationEndpoint, target: OperationEndpoint, ids: &mut Vec<u32>) {
    if let (Some(source), Some(target)) = (source.crs, target.crs) {
        extend_index_hits(ids, &db().operation_ids_by_crs_pair, (source, target));
    }
    if let (Some(source), Some(target)) = (source.datum, target.datum) {
        extend_index_hits(ids, &db().operation_ids_by_datum_pair, (source, target));
    }
}

fn operations_by_id(ids: Vec<u32>) -> Vec<&'static CoordinateOperation> {
    ids.into_iter()
        .filter_map(|id| db().operations.get(&id))
        .collect()
}

pub(crate) fn related_operations(
    source: OperationEndpoint,
    target: OperationEndpoint,
) -> Vec<&'static CoordinateOperation> {
    let mut ids = Vec::new();
    operation_ids_between(source, target, &mut ids);
    operation_ids_between(target, source, &mut ids);
    operations_by_id(ids)
}

pub(crate) fn forward_operations(
    source: OperationEndpoint,
    target: OperationEndpoint,
) -> Vec<&'static CoordinateOperation> {
    let mut ids = Vec::new();
    operation_ids_between(source, target, &mut ids);
    operations_by_id(ids)
}

pub(crate) fn lookup_grid(code: u32) -> Option<GridDefinition> {
    db().grids.get(&code).cloned()
}

fn vertical_operation_matches(
    operation: &VerticalGridOperation,
    source: &VerticalCrsDef,
    target: &VerticalCrsDef,
) -> bool {
    vertical_crs_filter_matches(operation.source_vertical_crs_epsg, source)
        && vertical_crs_filter_matches(operation.target_vertical_crs_epsg, target)
        && vertical_datum_filter_matches(operation.source_vertical_datum_epsg, source)
        && vertical_datum_filter_matches(operation.target_vertical_datum_epsg, target)
}

fn vertical_crs_filter_matches(filter: Option<u32>, vertical: &VerticalCrsDef) -> bool {
    filter.is_none_or(|epsg| {
        let vertical_epsg = vertical.epsg();
        vertical_epsg != 0 && vertical_epsg == epsg
    })
}

fn vertical_datum_filter_matches(filter: Option<u32>, vertical: &VerticalCrsDef) -> bool {
    filter.is_none_or(|epsg| vertical.vertical_datum_epsg() == Some(epsg))
}

fn horizontal_filter_matches(filter: Option<u32>, crs: &CrsDef) -> bool {
    filter.is_none_or(|epsg| crs.base_geographic_crs_epsg() == Some(epsg))
}

fn ellipsoidal_vertical_datum_matches_horizontal(crs: &CrsDef, vertical: &VerticalCrsDef) -> bool {
    match vertical.kind() {
        VerticalCrsKind::EllipsoidalHeight { datum } => crs.datum().same_datum(datum.as_ref()),
        VerticalCrsKind::GravityRelatedHeight { .. } => true,
    }
}

fn extend_index_hits(ids: &mut Vec<u32>, index: &HashMap<(u32, u32), Vec<u32>>, key: (u32, u32)) {
    if let Some(matches) = index.get(&key) {
        for id in matches {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_crs_record_has_an_area_of_use() {
        let db = db();
        let codes = db
            .geographic_crs
            .keys()
            .chain(db.geocentric_crs.keys())
            .chain(db.projected_crs.keys())
            .chain(db.vertical_crs.keys())
            .chain(db.compound_crs.keys());
        for code in codes {
            let area_codes = db
                .crs_area_codes
                .get(code)
                .unwrap_or_else(|| panic!("EPSG:{code} has no area of use"));
            for area_code in area_codes {
                assert!(
                    db.extents.contains_key(area_code),
                    "EPSG:{code} names missing extent {area_code}"
                );
            }
        }
        assert_eq!(db.crs_area_codes.len(), 7027);
    }

    #[test]
    fn db_header_valid() {
        assert_eq!(read_u32(EPSG_DATA, 0), MAGIC);
        assert_eq!(read_u16(EPSG_DATA, 4), VERSION);
    }

    #[test]
    fn lookup_wgs84() {
        let crs = lookup(4326).expect("should find 4326");
        assert!(crs.is_geographic());
    }

    #[test]
    fn authority_axis_order_covers_what_the_model_can_state() {
        assert_eq!(
            lookup_authority_axis_order(4326),
            Some(AxisOrder::NorthEast)
        );
        assert_eq!(
            lookup_authority_axis_order(3857),
            Some(AxisOrder::EastNorth)
        );
        // A compound CRS takes its horizontal component's order.
        assert_eq!(
            lookup_authority_axis_order(5845),
            Some(AxisOrder::NorthEast)
        );
        // Axes `AxisOrder` cannot state, and codes without horizontal axes.
        assert!(lookup(8044).is_some());
        assert_eq!(lookup_authority_axis_order(8044), None);
        assert_eq!(lookup_authority_axis_order(4978), None);
        assert_eq!(lookup_authority_axis_order(0), None);
    }

    #[test]
    fn lookup_web_mercator() {
        let crs = lookup(3857).expect("should find 3857");
        assert!(crs.is_projected());
    }

    #[test]
    fn lookup_utm_18n() {
        let crs = lookup(32618).expect("should find 32618");
        assert_eq!(crs.base_geographic_crs_epsg(), Some(4326));
    }

    #[test]
    fn lookup_operation_1313() {
        let operation = lookup_operation(1313).expect("operation 1313");
        assert!(matches!(
            operation.method,
            OperationMethod::GridShift { .. }
        ));
        assert!(!operation.areas_of_use.is_empty());
    }

    #[test]
    fn lookup_grid_ntv2() {
        let operation = lookup_operation(1313).expect("operation 1313");
        let OperationMethod::GridShift { grid_id, .. } = operation.method else {
            panic!("expected grid shift");
        };
        let grid = lookup_grid(grid_id.0).expect("grid definition");
        assert_eq!(grid.format, GridFormat::Ntv2);
        assert!(grid
            .resource_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case("ntv2_0.gsb")));
    }

    #[test]
    fn concatenated_grid_operation_reports_grid_usage() {
        let operation = lookup_operation(8243).expect("operation 8243");
        assert!(matches!(
            operation.method,
            OperationMethod::Concatenated { .. }
        ));
        assert!(operation.uses_grids());
        assert!(operation.metadata().uses_grids);
    }

    fn domain_of(code: u32) -> OperationDomain {
        lookup(code)
            .map(|crs| crs.operation_domain())
            .unwrap_or(OperationDomain::HorizontalOnly)
    }

    fn domain_of_pair(source: u32, target: u32) -> OperationDomain {
        match (domain_of(source), domain_of(target)) {
            (OperationDomain::HorizontalOnly, OperationDomain::HorizontalOnly) => {
                OperationDomain::HorizontalOnly
            }
            _ => OperationDomain::IncludesHeight,
        }
    }

    #[test]
    fn registry_operations_match_source_target_crs_domain() {
        for operation in db().operations.values() {
            let expected = domain_of_pair(
                operation.source_crs_epsg.unwrap_or(0),
                operation.target_crs_epsg.unwrap_or(0),
            );
            assert_eq!(operation.domain, expected, "operation {:?}", operation.id);
        }
    }
}
