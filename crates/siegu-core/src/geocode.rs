//! Offline reverse geocoding backed by the GeoNames city dataset bundled in
//! `reverse_geocoder` (144k places worldwide, indexed by a k-d tree).
//!
//! Unlike the old 434-city table with its 200 km cutoff, this resolves even
//! small towns and islands. A generous 500 km cutoff still keeps mid-ocean
//! coordinates from being assigned an arbitrary city.

use reverse_geocoder::ReverseGeocoder;
use std::sync::OnceLock;

static GEOCODER: OnceLock<ReverseGeocoder> = OnceLock::new();
static COUNTRIES: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();

/// Maximum great-circle distance (km) from the nearest known city.
const MAX_DISTANCE_KM: f64 = 500.0;

fn geocoder() -> &'static ReverseGeocoder {
    GEOCODER.get_or_init(ReverseGeocoder::new)
}

fn countries() -> &'static [(&'static str, &'static str)] {
    COUNTRIES.get_or_init(|| {
        include_str!("countries.csv")
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(','))
            .map(|(cc, name)| (cc, name))
            .collect()
    })
}

fn country_name(cc: &str) -> &'static str {
    countries()
        .iter()
        .find(|(code, _)| *code == cc)
        .map(|(_, name)| *name)
        .unwrap_or("Unknown")
}

/// Returns `(city, country)` for the nearest GeoNames place within
/// [`MAX_DISTANCE_KM`], or `None` for missing/invalid/ocean coordinates.
pub fn find_nearest_city(lat: f64, lon: f64) -> Option<(String, String)> {
    if (lat == 0.0 && lon == 0.0) || !lat.is_finite() || !lon.is_finite() {
        return None;
    }
    let result = geocoder().search((lat, lon));
    // `distance` is squared Euclidean on the unit sphere: chord^2 = 2 - 2cos(theta).
    let chord = result.distance.sqrt().min(2.0);
    let km = 2.0 * 6371.0 * (chord / 2.0).asin();
    if km > MAX_DISTANCE_KM {
        return None;
    }
    // Keep a few canonical display names stable across dataset changes (and
    // consistent with existing place rows / generated trip album names).
    let city = match result.record.name.as_str() {
        "New York City" => "New York",
        other => other,
    };
    Some((
        city.to_string(),
        country_name(&result.record.cc).to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zero_coordinates_return_none() {
        assert!(find_nearest_city(0.0, 0.0).is_none());
    }

    #[test]
    fn test_new_york() {
        let result = find_nearest_city(40.7128, -74.0060).unwrap();
        assert!(result.0.contains("New York"));
        assert_eq!(result.1, "United States");
    }

    #[test]
    fn test_tokyo() {
        let result = find_nearest_city(35.6762, 139.6503).unwrap();
        assert_eq!(result.0, "Tokyo");
        assert_eq!(result.1, "Japan");
    }

    #[test]
    fn test_london() {
        let result = find_nearest_city(51.5074, -0.1278).unwrap();
        assert_eq!(result.0, "London");
        assert_eq!(result.1, "United Kingdom");
    }

    #[test]
    fn test_sydney() {
        let result = find_nearest_city(-33.8688, 151.2093).unwrap();
        assert_eq!(result.0, "Sydney");
        assert_eq!(result.1, "Australia");
    }

    #[test]
    fn test_small_town_outside_old_200km_cutoff() {
        // Curaçao was rejected by the old 434-city, 200 km cutoff.
        let result = find_nearest_city(12.08, -68.88).unwrap();
        assert_eq!(result.0, "Willemstad");
    }

    #[test]
    fn test_ocean_point_returns_none() {
        let result = find_nearest_city(25.0, -40.0);
        assert!(result.is_none());
    }
}
