//! The ball-bearing bore (0.5.0): a gear that idles on a bolt. The bolt passes through a ball
//! bearing's inner ring; the outer ring is pressed into a pocket in the gear. A lip at the end of
//! the pocket keeps the bearing from passing through; the lip's hole clears the inner ring, so
//! only the outer ring bears on the gear. One bearing sits centred under the teeth; two (one
//! pressed in from each face, flush with it) when the gear and its hub are long enough. Lengths
//! in mm. `GearSpec::validate` applies these rules and the builder cuts these sizes, so the two
//! cannot drift apart.

use crate::dims::cyl_dims;
use crate::limits::{BEARING_FIT_MAX, WORM_CORE_WALL_MIN};
use crate::ranges::{self, bound, Range, Unit};
use crate::spec::{Bore, GearSpec, GearType, SpecError};
use serde::{Deserialize, Serialize};

/// The bearings offered, smallest bore first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BearingSize {
    #[serde(rename = "623")]
    B623,
    #[serde(rename = "624")]
    B624,
    #[serde(rename = "MR105")]
    MR105,
    #[serde(rename = "625")]
    B625,
    #[serde(rename = "626")]
    B626,
    #[serde(rename = "688")]
    B688,
    #[serde(rename = "608")]
    B608,
    #[serde(rename = "6000")]
    B6000,
    #[serde(rename = "6001")]
    B6001,
}

/// A bearing's sizes as its maker's catalogue gives them, and the bolt it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bearing {
    /// The name it is sold by.
    pub code: &'static str,
    /// d: the inner ring's bore, the bolt's size.
    pub bore: f64,
    /// D: the outer ring's diameter, the pocket's size before the fit.
    pub outer: f64,
    /// B: its width, the pocket's depth.
    pub width: f64,
    /// d1: the inner ring's outside (its shoulder): a washer at most this wide touches the inner
    /// ring alone.
    pub inner_ring: f64,
    /// Da max: the widest shoulder that still holds the outer ring, the lip's hole. It clears the
    /// inner ring (`inner_ring`) by at least 1 mm on the diameter.
    pub lip_hole: f64,
    /// The bolt through its inner ring.
    pub bolt: &'static str,
}

// Catalogue values (open bearings; every one read from the makers' PDF catalogues, 2026-12-05):
// - SKF, Rolling bearings catalogue, product table 1.1 "Single row deep groove ball bearings"
//   (d 3-6 mm, pp. 260-261, and d 7-12 mm): 623, 624, 625, 626, 608, 6000, 6001: d, D, B, d1, Da max.
// - MR105 (5 x 10 x 4, the shielded width; SKF does not list it): NSK "Miniature Ball Bearings"
//   CAT. No. E126h, MR105ZZ: housing abutment Db max 8.4; NMB/MinebeaMitsumi Bearing Product
//   Catalog (Oct 2019), L-1050ZZ: inner ring shoulder Li 6.40.
// - 688 (8 x 16 x 5; SKF lists the size only as 628/8-2Z): NSK E126h, 688A: Da max 14.4; SKF
//   628/8-2Z: d1 10.1.
// Cross-checked with NSK E126h (623 to 608): its Da max are within 0.4 mm of SKF's; SKF's, the
// smaller where they differ, are used (the larger lip).
pub const BEARINGS: [(BearingSize, Bearing); 9] = [
    (BearingSize::B623, Bearing { code: "623", bore: 3.0, outer: 10.0, width: 4.0, inner_ring: 5.2, lip_hole: 8.8, bolt: "M3" }),
    (BearingSize::B624, Bearing { code: "624", bore: 4.0, outer: 13.0, width: 5.0, inner_ring: 6.7, lip_hole: 11.2, bolt: "M4" }),
    (BearingSize::MR105, Bearing { code: "MR105", bore: 5.0, outer: 10.0, width: 4.0, inner_ring: 6.4, lip_hole: 8.4, bolt: "M5" }),
    (BearingSize::B625, Bearing { code: "625", bore: 5.0, outer: 16.0, width: 5.0, inner_ring: 8.4, lip_hole: 13.6, bolt: "M5" }),
    (BearingSize::B626, Bearing { code: "626", bore: 6.0, outer: 19.0, width: 6.0, inner_ring: 11.1, lip_hole: 16.6, bolt: "M6" }),
    (BearingSize::B688, Bearing { code: "688", bore: 8.0, outer: 16.0, width: 5.0, inner_ring: 10.1, lip_hole: 14.4, bolt: "M8" }),
    (BearingSize::B608, Bearing { code: "608", bore: 8.0, outer: 22.0, width: 7.0, inner_ring: 12.1, lip_hole: 20.0, bolt: "M8" }),
    (BearingSize::B6000, Bearing { code: "6000", bore: 10.0, outer: 26.0, width: 8.0, inner_ring: 14.8, lip_hole: 24.0, bolt: "M10" }),
    (BearingSize::B6001, Bearing { code: "6001", bore: 12.0, outer: 28.0, width: 8.0, inner_ring: 17.0, lip_hole: 26.0, bolt: "M12" }),
];

impl BearingSize {
    /// Every bearing, in the dialog's order.
    pub const ALL: [BearingSize; 9] = [
        BearingSize::B623,
        BearingSize::B624,
        BearingSize::MR105,
        BearingSize::B625,
        BearingSize::B626,
        BearingSize::B688,
        BearingSize::B608,
        BearingSize::B6000,
        BearingSize::B6001,
    ];

    pub fn get(self) -> &'static Bearing {
        &BEARINGS.iter().find(|(s, _)| *s == self).expect("every size is in the table").1
    }

    /// The name it is sold by, also its value in the dialog.
    pub fn code(self) -> &'static str {
        self.get().code
    }

    pub fn from_code(code: &str) -> Option<BearingSize> {
        BearingSize::ALL.into_iter().find(|s| s.code() == code)
    }
}

/// The least wall round a bearing's pocket, mm: three lines of a 0.4 mm nozzle. Under the roots
/// the wall is also at least the plain bore's (1 module; a worm's `WORM_CORE_WALL_MIN`).
pub const POCKET_WALL_MIN: f64 = 1.2;
/// The thinnest lip, mm: two lines of a 0.4 mm nozzle, four layers of 0.2 mm.
pub const LIP_MIN: f64 = 0.8;
/// The lip a grown hub leaves, mm: as thick as the least pocket wall.
pub const LIP_GROWN: f64 = 1.2;
/// The lip between two bearings, mm at least: two bearings need the gear and its hub at least
/// twice the bearing's width and this long.
pub const MIDDLE_LIP_MIN: f64 = 1.0;

/// Lengths compared with a limit pass this close past it, so a value given at the limit is not
/// refused for rounding.
const ROUNDING: f64 = 1e-9;

/// The wall a bearing's pocket leaves under the roots of `spec`, at least: 1 module (a worm:
/// `WORM_CORE_WALL_MIN` under its thread), and never under `POCKET_WALL_MIN`.
pub fn wall_under_roots(spec: &GearSpec) -> f64 {
    match spec.gear_type {
        GearType::Worm => WORM_CORE_WALL_MIN.max(POCKET_WALL_MIN),
        _ => spec.module.max(POCKET_WALL_MIN),
    }
}

/// The widest pocket `spec` leaves room for: its root diameter (a worm's thread root, a worm
/// wheel's as its plain helical wheel's) less the wall on each side.
pub fn pocket_room(spec: &GearSpec) -> f64 {
    let root_r = match spec.gear_type {
        GearType::Worm => crate::worm::thread(spec).rf1,
        // judged as its plain helical wheel, as `GearSpec::validate` judges a worm wheel's centre
        GearType::WormWheel => return pocket_room(&crate::worm::plain_wheel(spec)),
        _ => cyl_dims(spec).root_r,
    };
    2.0 * (root_r - wall_under_roots(spec))
}

/// The pocket's diameter: the outer ring's with the fit.
pub fn pocket_diameter(size: BearingSize, fit: f64) -> f64 {
    size.get().outer + fit
}

/// How long the gear is along its axis, with its hub as built ([`built_hub`]).
pub fn length(spec: &GearSpec) -> f64 {
    spec.face_width + built_hub(spec).map_or(0.0, |(_, h)| h)
}

/// How long the gear is with the hub asked for.
fn asked_length(spec: &GearSpec) -> f64 {
    spec.face_width + spec.centre.hub.map_or(0.0, |(_, h)| h)
}

/// The refusal of a bearing in a worm.
pub const WORM_TAKES_NO_BEARING: &str = "a worm is turned by its shaft, so it is fixed to it: it takes no ball bearing";

/// Whether gears of `gear_type` take a bearing: not a ring or a rack (they have no bore), nor a
/// worm (it drives its wheel from its shaft; one on bearings, which builds, could not be
/// turned); spur to double helical gears and worm wheels (plain and strong, both built on
/// SolidCraft 0.55.0) do.
pub fn type_takes_bearing(gear_type: &GearType) -> Result<(), SpecError> {
    match gear_type {
        GearType::Ring | GearType::Rack => Err(SpecError { field: "bore_type", reason: "a ring gear or a rack has no bore".into() }),
        GearType::Worm => Err(SpecError { field: "bore_type", reason: WORM_TAKES_NO_BEARING.into() }),
        _ => Ok(()),
    }
}

/// Whether `size` fits under the roots of `spec` (with no fit): its pocket leaves the wall of
/// [`wall_under_roots`]. The refusal names the bearing and what it needs.
pub fn size_fits(spec: &GearSpec, size: BearingSize) -> Result<(), SpecError> {
    let b = size.get();
    let room = pocket_room(spec);
    if b.outer <= room + ROUNDING {
        return Ok(());
    }
    let wall = ranges::number(wall_under_roots(spec));
    let reason = format!(
        "a {} bearing ({} mm across) needs {wall} mm of the gear round it under the roots: choose a smaller bearing, or a larger gear",
        b.code,
        ranges::number(b.outer)
    );
    Err(SpecError { field: "bearing", reason })
}

/// The range of the bearing fit for `size` in `spec`: 0 to `BEARING_FIT_MAX`, and at most what
/// leaves the wall under the roots. `None` when the bearing does not fit at all.
pub fn fit_range(spec: &GearSpec, size: BearingSize) -> Option<Range> {
    let most = (pocket_room(spec) - size.get().outer).min(BEARING_FIT_MAX);
    let most = if most >= BEARING_FIT_MAX { BEARING_FIT_MAX } else { bound(most, false) };
    (most >= 0.0).then(|| Range::closed(0.0, most, Unit::Mm))
}

/// Whether two bearings of `size` fit the length of `spec`: twice their width and
/// `MIDDLE_LIP_MIN`.
pub fn two_fit(spec: &GearSpec, size: BearingSize) -> bool {
    length(spec) >= two_length(size) - ROUNDING
}

/// The length two bearings of `size` need.
pub fn two_length(size: BearingSize) -> f64 {
    2.0 * size.get().width + MIDDLE_LIP_MIN
}

/// The least hub diameter round a bearing's pocket: the pocket and `POCKET_WALL_MIN` on each side.
pub fn least_hub_diameter(size: BearingSize, fit: f64) -> f64 {
    pocket_diameter(size, fit) + 2.0 * POCKET_WALL_MIN
}

/// The pockets and lip of a bearing bore as the builder cuts them, along the gear's axis from its
/// lower face (z = 0; the hub on the upper side).
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub pocket_d: f64,
    pub lip_hole: f64,
    /// Each pocket's (from, to) along the axis: from the face it opens to the lip.
    pub pockets: Vec<(f64, f64)>,
    /// Where each bearing sits, pressed against its lip: (from, to) along the axis.
    pub bearings: Vec<(f64, f64)>,
}

/// The pockets of `spec`'s bearing bore; `None` for another bore. One bearing is centred under
/// the teeth, moved towards the lower face as far as needed to leave a lip of `LIP_MIN` at the
/// upper end, and never past the lower face; its pocket opens on the lower face and ends at the
/// lip, so it is pressed in from there. Two are flush with the two ends.
pub fn layout(spec: &GearSpec) -> Option<Layout> {
    let Bore::Bearing { size, count, fit } = spec.centre.bore else { return None };
    let b = size.get();
    let total = length(spec);
    let (pockets, bearings) = if count >= 2 {
        let both = vec![(0.0, b.width), (total - b.width, total)];
        (both.clone(), both)
    } else {
        let z0 = ((spec.face_width - b.width) / 2.0).min(total - LIP_MIN - b.width).max(0.0);
        (vec![(0.0, z0 + b.width)], vec![(z0, z0 + b.width)])
    };
    Some(Layout { pocket_d: pocket_diameter(size, fit), lip_hole: b.lip_hole, pockets, bearings })
}

/// The hub a single bearing needs when the gear is too short for it and its lip: grown to leave a
/// lip of `LIP_GROWN`, as wide as a hub asked for (its diameter is still judged), else the pocket
/// with the wall under the roots on each side. Returns the hub `spec` gets, or `None` when it
/// needs none (or has another bore, or two bearings: they are offered only where they fit).
pub fn grown_hub(spec: &GearSpec) -> Option<(f64, f64)> {
    let Bore::Bearing { size, count: 1, fit } = spec.centre.bore else { return None };
    let b = size.get();
    if !(fit.is_finite() && spec.face_width.is_finite()) || asked_length(spec) >= b.width + LIP_MIN - ROUNDING {
        return None;
    }
    let height = bound(b.width + LIP_GROWN - spec.face_width, true);
    let diameter = spec.centre.hub.map_or_else(|| pocket_diameter(size, fit) + 2.0 * wall_under_roots(spec), |(d, _)| d);
    Some((diameter, height))
}

/// The hub as it is built: the grown one ([`grown_hub`]) where the bearing needs it, else the one
/// asked for. The specification keeps the hub asked for, so an edit to a narrower bearing or a
/// wider gear shrinks it again; everything that measures the gear along its axis asks this.
pub fn built_hub(spec: &GearSpec) -> Option<(f64, f64)> {
    grown_hub(spec).or(spec.centre.hub)
}

/// The advice the reply gives for a bearing bore: what to buy and the washers.
pub fn advice(spec: &GearSpec) -> Option<String> {
    let Bore::Bearing { size, count, .. } = spec.centre.bore else { return None };
    let b = size.get();
    let bearings = if count >= 2 { format!("two {} bearings", b.code) } else { format!("one {} bearing", b.code) };
    // the washer touches the inner ring alone, and holds the gear's faces off the frame
    let layout = layout(spec)?;
    let total = length(spec);
    let (lower, upper) = (layout.bearings[0].0, total - layout.bearings.last().map_or(total, |p| p.1));
    let thick = lower.max(upper);
    let washer = format!("at most {} mm across", ranges::number((b.inner_ring * 10.0).floor() / 10.0));
    let thickness = if thick > ROUNDING { format!(", more than {} mm thick,", ranges::number(bound(thick, true))) } else { String::new() };
    Some(format!(
        "for this gear buy {bearings} ({} x {} x {} mm) and an {} bolt; put a washer {washer}{thickness} on each side against the inner ring, so that the inner ring, not the gear, rubs the frame",
        ranges::number(b.bore),
        ranges::number(b.outer),
        ranges::number(b.width),
        b.bolt
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::Bore;

    fn bearing(size: BearingSize, count: u32) -> GearSpec {
        let mut s = GearSpec::default();
        s.centre.bore = Bore::Bearing { size, count, fit: 0.1 };
        s
    }

    #[test]
    fn the_table_is_whole_and_in_order() {
        for (i, size) in BearingSize::ALL.into_iter().enumerate() {
            assert_eq!(BEARINGS[i].0, size);
            assert_eq!(BearingSize::from_code(size.code()), Some(size));
            let b = size.get();
            // the lip's hole clears the inner ring and stays inside the outer ring
            assert!(b.lip_hole >= b.inner_ring + 1.0 && b.lip_hole < b.outer, "{b:?}");
            assert!(b.bore < b.inner_ring);
            assert_eq!(b.bolt, format!("M{}", b.bore));
            // serde writes the code
            assert_eq!(serde_json::to_value(size).unwrap(), serde_json::json!(b.code));
        }
        assert_eq!(BearingSize::from_code("609"), None);
    }

    #[test]
    fn the_608_fits_the_default_gear_alone_centred() {
        // m2 z20: root diameter 35, wall 2: room 31
        let s = bearing(BearingSize::B608, 1);
        assert!((pocket_room(&s) - 31.0).abs() < 1e-9);
        assert_eq!(size_fits(&s, BearingSize::B608), Ok(()));
        assert_eq!(size_fits(&s, BearingSize::B6001), Ok(()));
        assert!(!two_fit(&s, BearingSize::B608));
        let l = layout(&s).unwrap();
        assert_eq!(l.pockets, vec![(0.0, 8.5)]);
        assert_eq!(l.bearings, vec![(1.5, 8.5)]);
        assert!((l.pocket_d - 22.1).abs() < 1e-12);
        assert_eq!(l.lip_hole, 20.0);
        assert_eq!(grown_hub(&s), None);
    }

    #[test]
    fn a_small_gear_refuses_a_large_bearing() {
        // m1 z15: root diameter 12.5, wall 1.2: room 10.1
        let mut s = bearing(BearingSize::B623, 1);
        s.module = 1.0;
        s.teeth = 15;
        assert_eq!(size_fits(&s, BearingSize::B623), Ok(()));
        let e = size_fits(&s, BearingSize::B624).unwrap_err();
        assert_eq!(e.field, "bearing");
        assert_eq!(e.reason, "a 624 bearing (13 mm across) needs 1.2 mm of the gear round it under the roots: choose a smaller bearing, or a larger gear");
        // the fit's range ends where the wall would be thinner
        assert_eq!(fit_range(&s, BearingSize::B623), Some(Range::closed(0.0, 0.1, Unit::Mm)));
        assert_eq!(fit_range(&s, BearingSize::B624), None);
    }

    #[test]
    fn two_bearings_need_twice_their_width_and_a_millimetre() {
        let mut s = bearing(BearingSize::B625, 2);
        s.face_width = 11.0;
        assert!(two_fit(&s, BearingSize::B625));
        assert_eq!(layout(&s).unwrap().pockets, vec![(0.0, 5.0), (6.0, 11.0)]);
        s.face_width = 10.99;
        assert!(!two_fit(&s, BearingSize::B625));
        // a hub counts
        s.centre.hub = Some((20.0, 0.01));
        assert!(two_fit(&s, BearingSize::B625));
    }

    #[test]
    fn a_short_gear_grows_a_hub() {
        let mut s = bearing(BearingSize::B608, 1);
        s.face_width = 5.0;
        // 7 + 1.2 - 5; the pocket 22.1 with 2 mm round it
        assert_eq!(grown_hub(&s), Some((26.1, 3.2)));
        assert_eq!(built_hub(&s), Some((26.1, 3.2)));
        // the pocket from the lower face, the lip of 1.2 at the hub's end
        assert_eq!(layout(&s).unwrap().pockets, vec![(0.0, 7.0)]);
        assert!((length(&s) - 8.2).abs() < 1e-12);
        s.centre.hub = Some((26.1, 3.2));
        assert_eq!(grown_hub(&s), None, "grown once");
        // a lip of 0.8 is enough: no growth
        let mut s = bearing(BearingSize::B608, 1);
        s.face_width = 7.8;
        assert_eq!(grown_hub(&s), None);
        assert_eq!(layout(&s).unwrap().pockets, vec![(0.0, 7.0)]);
        // a hub asked for keeps its diameter
        s.face_width = 6.0;
        s.centre.hub = Some((30.0, 1.0));
        assert_eq!(grown_hub(&s), Some((30.0, 2.2)));
    }

    #[test]
    fn the_advice_names_bearing_bolt_and_washer() {
        let s = bearing(BearingSize::B608, 1);
        assert_eq!(
            advice(&s).unwrap(),
            "for this gear buy one 608 bearing (8 x 22 x 7 mm) and an M8 bolt; put a washer at most 12.1 mm across, more than 1.5 mm thick, on each side against the inner ring, so that the inner ring, not the gear, rubs the frame"
        );
        let mut s = bearing(BearingSize::B625, 2);
        s.face_width = 12.0;
        let a = advice(&s).unwrap();
        assert!(a.starts_with("for this gear buy two 625 bearings (5 x 16 x 5 mm) and an M5 bolt; put a washer at most 8.4 mm across on each side"), "{a}");
    }

    fn valid(s: &GearSpec) -> Result<(), SpecError> {
        s.validate()
    }

    #[test]
    fn validate_applies_the_rules() {
        // the default gear takes every bearing but the two widest... it takes them all: room 31
        for size in BearingSize::ALL {
            assert_eq!(valid(&bearing(size, 1)), Ok(()), "{size:?}");
        }
        // too large for m1 z15
        let mut s = bearing(BearingSize::B624, 1);
        s.module = 1.0;
        s.teeth = 15;
        assert_eq!(valid(&s).unwrap_err().field, "bearing");
        // the fit past the room
        s.centre.bore = Bore::Bearing { size: BearingSize::B623, count: 1, fit: 0.11 };
        let e = valid(&s).unwrap_err();
        assert_eq!(e.field, "bearing_fit");
        assert_eq!(e.reason, "Bearing fit 0.11 mm is too large for a 623 bearing in this gear: use 0 to 0.1 mm (1.2 mm of the gear round the pocket under the roots).");
        // the fit's own range
        let mut s = bearing(BearingSize::B608, 1);
        s.centre.bore = Bore::Bearing { size: BearingSize::B608, count: 1, fit: 0.6 };
        assert_eq!(valid(&s).unwrap_err().reason, "Bearing fit 0.6 mm is too large: use 0 to 0.5 mm.");
        s.centre.bore = Bore::Bearing { size: BearingSize::B608, count: 1, fit: -0.1 };
        assert_eq!(valid(&s).unwrap_err().reason, "Bearing fit -0.1 mm is too small: use 0 to 0.5 mm.");
        s.centre.bore = Bore::Bearing { size: BearingSize::B608, count: 1, fit: f64::NAN };
        assert_eq!(valid(&s).unwrap_err().field, "bearing_fit");
        // two need the length
        let s = bearing(BearingSize::B608, 2);
        let e = valid(&s).unwrap_err();
        assert_eq!(e.field, "bearing_count");
        assert_eq!(e.reason, "two 608 bearings need the gear and its hub at least 15 mm long (this one is 10 mm): choose one bearing, or a wider gear or a higher hub");
        let mut s = bearing(BearingSize::B608, 3);
        assert_eq!(valid(&s).unwrap_err().field, "bearing_count");
        // no set screw
        s.centre.bore = Bore::Bearing { size: BearingSize::B608, count: 1, fit: 0.1 };
        s.centre.hub = Some((30.0, 8.0));
        s.centre.set_screw = crate::spec::SetScrew::M3;
        assert_eq!(valid(&s).unwrap_err().field, "set_screw");
        // a hub holds the pocket with 1.2 mm round it
        s.centre.set_screw = crate::spec::SetScrew::None;
        s.centre.hub = Some((24.5, 8.0));
        assert_eq!(valid(&s), Ok(()));
        s.centre.hub = Some((24.49, 8.0));
        let e = valid(&s).unwrap_err();
        assert_eq!(e.field, "hub_diameter");
        assert_eq!(e.reason, "Hub diameter 24.49 mm is too small for this gear: use 24.5 to 35 mm (at least the bearing's pocket + 2.4 mm, at most the root diameter).");
        // a grown hub is judged as built
        let mut s = bearing(BearingSize::B608, 1);
        s.face_width = 4.0;
        assert_eq!(valid(&s), Ok(()));
        s.centre.hub = Some((20.0, 1.0));
        assert_eq!(valid(&s).unwrap_err().field, "hub_diameter");
    }

    #[test]
    fn rings_and_racks_take_no_bearing() {
        assert!(type_takes_bearing(&GearType::Ring).is_err());
        assert!(type_takes_bearing(&GearType::Rack).is_err());
        assert!(type_takes_bearing(&GearType::Spur).is_ok());
        assert!(type_takes_bearing(&GearType::WormWheel).is_ok());
        assert_eq!(type_takes_bearing(&GearType::Worm).unwrap_err().reason, WORM_TAKES_NO_BEARING);
    }

    /// Every fit the range offers is accepted, and the first value past either end refused with
    /// that range, over gears of many sizes and every bearing that fits them; every bearing
    /// refused on Bearing is one `size_fits` refuses.
    #[test]
    fn every_suggested_fit_is_accepted() {
        let mut checked = 0;
        for module in [0.5, 0.8, 1.0, 1.25, 1.5, 2.0, 3.0] {
            for teeth in [8, 12, 15, 17, 20, 24, 30, 40, 60] {
                for face_width in [3.0, 6.0, 9.0, 12.0, 20.0] {
                    for gear_type in [GearType::Spur, GearType::Helical, GearType::Herringbone] {
                        for size in BearingSize::ALL {
                            let mut s = bearing(size, 1);
                            s.gear_type = gear_type.clone();
                            s.module = module;
                            s.teeth = teeth;
                            s.face_width = face_width;
                            let mut plain = s.clone();
                            plain.centre.bore = Bore::None;
                            if plain.validate().is_err() {
                                continue;
                            }
                            let Some(range) = fit_range(&s, size) else {
                                assert_eq!(valid(&s).unwrap_err().field, "bearing", "{s:?}");
                                continue;
                            };
                            let (crate::ranges::End::Incl(lo), crate::ranges::End::Incl(hi)) = (range.low, range.high) else { panic!() };
                            for count in [1, 2] {
                                if count == 2 && !two_fit(&s, size) {
                                    continue;
                                }
                                for fit in [lo, hi, (lo + hi) / 2.0] {
                                    s.centre.bore = Bore::Bearing { size, count, fit };
                                    assert_eq!(valid(&s), Ok(()), "{size:?} x{count} fit {fit} m{module} z{teeth} w{face_width}");
                                    checked += 1;
                                }
                                for fit in [hi + 0.01, lo - 0.01] {
                                    s.centre.bore = Bore::Bearing { size, count, fit };
                                    let e = valid(&s).unwrap_err();
                                    assert_eq!(e.field, "bearing_fit");
                                    assert!(e.reason.contains(&format!("use {}", range.text())), "{}", e.reason);
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(checked > 3000, "{checked}");
    }
}
