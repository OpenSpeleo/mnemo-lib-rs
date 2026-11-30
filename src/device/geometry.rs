//! Bounded native survey geometry and display statistics. Coordinates are
//! rounded to binary32 at each station, while leg angles use binary64.
use super::records::SectionIndex as Section;

pub type Point = [f32; 3];
#[derive(Debug)]
pub struct Geometry {
    pub stations: Vec<Point>,
    pub markers: Vec<u8>,
    pub min: Point,
    pub max: Point,
    pub length_cm: f64,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Statistics {
    pub count: u8,
    pub length_cm: u32,
    pub mean_depth_cm: i32,
    pub minimum_cm: i16,
    pub maximum_cm: i16,
    pub first: [u8; 3],
    pub last: [u8; 3],
}

pub struct SectionView<'a> {
    pub header: Section,
    records: &'a [u8],
}

impl<'a> SectionView<'a> {
    pub fn read(storage: &'a [u8], header: Section) -> Option<Self> {
        let first = usize::from(header.first_shot);
        let actual = storage.get(first.checked_sub(13)?..first)?;
        if actual.get(..4)? != b"\x05DYe"
            || actual[4..9] != header.date
            || actual[9..12] != header.name
            || actual[12] != header.direction
            || header.shot_count == 0
        {
            return None;
        }
        let len = usize::from(header.shot_count.min(100)) * 35;
        let records = storage.get(first..first.checked_add(len)?)?;
        if !records
            .as_chunks::<35>()
            .0
            .iter()
            .all(|r| r.starts_with(b"9CM") && r[3] <= 2 && r[32..] == [95, 25, 35])
        {
            return None;
        }
        Some(Self { header, records })
    }

    pub fn geometry(&self, offset_degrees: f32) -> Option<Geometry> {
        let count = (self.records.len() / 35).min(99);
        let mut stations = Vec::new();
        stations.try_reserve_exact(count + 1).ok()?;
        let mut markers = Vec::new();
        markers.try_reserve_exact(count + 1).ok()?;
        let mut point = [0.0f32; 3];
        stations.push(point);
        markers.push(0);
        let mut length_cm = 0.0;
        for r in self.records.as_chunks::<35>().0.iter().take(count) {
            let length = f64::from(u16::from_be_bytes([r[8], r[9]]));
            let pitch =
                f64::from(i16::from_be_bytes([r[16], r[17]])) / 10.0 * std::f64::consts::PI / 180.0;
            let turns = f64::from(u16::from_be_bytes([r[6], r[7]])) / 3600.0
                + f64::from(offset_degrees) / 360.0;
            let angle = (turns + turns) * std::f64::consts::PI;
            let horizontal = length * pitch.cos();
            let delta = [
                angle.sin() * horizontal,
                angle.cos() * horizontal,
                length * pitch.sin(),
            ];
            point = std::array::from_fn(|i| (f64::from(point[i]) + delta[i]) as f32);
            stations.push(point);
            markers.push(r[31]);
            length_cm += length;
        }
        Geometry::from_points(stations, markers, length_cm)
    }

    pub fn statistics(&self) -> Statistics {
        let mut result = Statistics::default();
        let mut depth_sum = 0i32;
        for r in self.records.as_chunks::<35>().0.iter() {
            let a = i16::from_be_bytes([r[10], r[11]]);
            let b = i16::from_be_bytes([r[12], r[13]]);
            let time = r[28..31].try_into().unwrap();
            if result.count == 0 {
                result.minimum_cm = a;
                result.maximum_cm = a;
                result.first = time;
            }
            result.count += 1;
            result.last = time;
            result.length_cm += u32::from(u16::from_be_bytes([r[8], r[9]]));
            depth_sum += i32::from(a) + i32::from(b);
            result.minimum_cm = result.minimum_cm.min(a).min(b);
            // In the original both comparisons assign B. The displayed maximum may decrease.
            if a > result.maximum_cm || b > result.maximum_cm {
                result.maximum_cm = b;
            }
        }
        result.mean_depth_cm = depth_sum / (2 * i32::from(result.count));
        result
    }
}

impl Geometry {
    pub fn from_points(stations: Vec<Point>, markers: Vec<u8>, length_cm: f64) -> Option<Self> {
        if !(2..=100).contains(&stations.len())
            || stations.len() != markers.len()
            || !stations.iter().flatten().all(|v| v.is_finite())
        {
            return None;
        }
        let mut min = stations[0];
        let mut max = min;
        for p in &stations[1..] {
            for i in 0..3 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
        Some(Self {
            stations,
            markers,
            min,
            max,
            length_cm,
        })
    }
    pub fn from_shots(storage: &[u8], header: &Section) -> Option<Self> {
        let mut map_header = *header;
        map_header.shot_count = header.shot_count.min(99);
        SectionView::read(storage, map_header)?.geometry(0.0)
    }
    pub fn project(&self, p: Point) -> [i16; 2] {
        let width = self.max[0] - self.min[0];
        let height = self.max[1] - self.min[1];
        let span = width.max(height);
        if span == 0.0 {
            return [-1; 2];
        }
        [
            ((p[0] - self.min[0] - width / 2.0) * 120.0 / span + 63.0) as i16,
            ((p[1] - self.min[1] - height / 2.0) * 120.0 / span + 63.0) as i16,
        ]
    }
    pub fn extent(&self) -> f32 {
        (0..3)
            .map(|i| self.max[i] - self.min[i])
            .fold(1.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Construct framed native records directly, independently of Shot::record.
    fn archive(count: u8) -> (Vec<u8>, Section) {
        let header = Section {
            date: [26, 11, 29, 12, 34],
            name: *b"RAW",
            direction: 1,
            first_shot: 13,
            shot_count: count,
        };
        let mut bytes = vec![0; 13 + usize::from(count) * 35];
        bytes[..4].copy_from_slice(b"\x05DYe");
        bytes[4..9].copy_from_slice(&header.date);
        bytes[9..12].copy_from_slice(&header.name);
        bytes[12] = header.direction;
        for (index, record) in bytes[13..].as_chunks_mut::<35>().0.iter_mut().enumerate() {
            record[..4].copy_from_slice(b"9CM\x02");
            record[8..10].copy_from_slice(&100u16.to_be_bytes());
            record[28..31].copy_from_slice(&[12, 34, index as u8]);
            record[31] = index as u8 + 1;
            record[32..].copy_from_slice(b"_\x19#");
        }
        (bytes, header)
    }

    #[test]
    fn cardinal_leg_and_offset_keep_native_units_and_markers() {
        let (bytes, header) = archive(1);
        let view = SectionView::read(&bytes, header).unwrap();
        let north = view.geometry(0.0).unwrap();
        assert_eq!(north.stations, [[0.0, 0.0, 0.0], [0.0, 100.0, 0.0]]);
        assert_eq!(north.markers, [0, 1]);
        assert_eq!(north.length_cm, 100.0);
        let east = view.geometry(90.0).unwrap();
        assert_eq!(east.stations[1][0], 100.0);
        assert!(east.stations[1][1].abs() < 0.0001);
        assert_eq!(east.stations[1][2], 0.0);
    }

    #[test]
    fn statistics_preserve_native_maximum_assignment_and_integer_mean() {
        let (mut bytes, header) = archive(2);
        for (record, (entry, exit)) in bytes[13..]
            .as_chunks_mut::<35>()
            .0
            .iter_mut()
            .zip([(100i16, 200i16), (300, -50)])
        {
            record[10..12].copy_from_slice(&entry.to_be_bytes());
            record[12..14].copy_from_slice(&exit.to_be_bytes());
        }
        let statistics = SectionView::read(&bytes, header).unwrap().statistics();
        assert_eq!(
            statistics,
            Statistics {
                count: 2,
                length_cm: 200,
                mean_depth_cm: 137,
                minimum_cm: -50,
                maximum_cm: -50,
                first: [12, 34, 0],
                last: [12, 34, 1],
            }
        );
    }

    #[test]
    fn hundred_record_statistics_and_ninety_nine_leg_geometry_remain_distinct() {
        let (mut bytes, header) = archive(100);
        let view = SectionView::read(&bytes, header).unwrap();
        assert_eq!(view.statistics().count, 100);
        assert_eq!(view.statistics().length_cm, 10_000);
        let geometry = view.geometry(0.0).unwrap();
        assert_eq!(geometry.stations.len(), 100);
        assert_eq!(geometry.stations[99], [0.0, 9900.0, 0.0]);
        assert_eq!(geometry.markers.last(), Some(&99));
        assert_eq!(geometry.length_cm, 9900.0);
        // The convenience geometry reader validates only its 99-record prefix.
        bytes[13 + 99 * 35 + 34] = 0;
        assert!(SectionView::read(&bytes, header).is_none());
        assert!(Geometry::from_shots(&bytes, &header).is_some());
    }

    #[test]
    fn bounds_and_finite_coordinates_reject_unrenderable_geometry() {
        assert!(Geometry::from_points(vec![[0.0; 3]], vec![0], 0.0).is_none());
        assert!(Geometry::from_points(vec![[0.0; 3]; 101], vec![0; 101], 0.0).is_none());
        assert!(Geometry::from_points(vec![[0.0; 3]; 2], vec![0], 0.0).is_none());
        assert!(Geometry::from_points(vec![[0.0; 3], [f32::NAN; 3]], vec![0; 2], 0.0).is_none());
    }
}
