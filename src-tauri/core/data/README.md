# Bundled data

`cities.tsv` and `countries.tsv` come from [GeoNames](https://www.geonames.org/)
(`cities5000.zip` and `countryInfo.txt` from
<https://download.geonames.org/export/dump/>), licensed under
[Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/).

They are trimmed to the columns the app uses:

- `cities.tsv`: name, ASCII name (empty when identical), country code,
  latitude, longitude, population. Every town with more than 5,000 inhabitants; districts of
  a city (GeoNames feature code `PPLX`) are left out.
- `countries.tsv`: country code, country name.

The app uses them to name the place where a photo was taken (`src/places.rs`).

`aesthetic_vit_b32.bin` is LAION's aesthetic predictor for CLIP ViT-B/32
(`sa_0_4_vit_b_32_linear.pth` from
<https://github.com/LAION-AI/aesthetic-predictor>, MIT licence, © 2022
LAION AI): a linear layer, stored as its 512 weights then its bias, as
little-endian 32-bit floats. Applied to a photo's CLIP point (length 1), it
gives how good the photo looks, about 1 to 10 (`src/quality.rs`).
