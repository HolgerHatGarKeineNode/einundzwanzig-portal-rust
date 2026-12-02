const BASE32: &[u8; 32] = b"0123456789bcdefghjkmnpqrstuvwxyz";

/// The geohash of the `g` tag, as the PHP app's `GeoHash::encode` computes it. The framework has no
/// geohash: its `geography` columns (schema.md) need PostGIS, and the hash is all the payload needs.
pub fn encode(latitude: f64, longitude: f64, precision: usize) -> String {
    let mut latitude_range = [-90.0, 90.0];
    let mut longitude_range = [-180.0, 180.0];
    let mut geohash = String::with_capacity(precision);
    let mut is_longitude_bit = true;
    let mut bits = 0;
    let mut char_bits = 0;

    while geohash.len() < precision {
        let (range, value) = if is_longitude_bit {
            (&mut longitude_range, longitude)
        } else {
            (&mut latitude_range, latitude)
        };
        let mid = (range[0] + range[1]) / 2.0;
        if value >= mid {
            char_bits = (char_bits << 1) | 1;
            range[0] = mid;
        } else {
            char_bits <<= 1;
            range[1] = mid;
        }

        is_longitude_bit = !is_longitude_bit;
        bits += 1;

        if bits == 5 {
            geohash.push(char::from(BASE32[char_bits]));
            bits = 0;
            char_bits = 0;
        }
    }

    geohash
}
