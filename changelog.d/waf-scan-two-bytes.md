### Changed

- The WAF's text scan looks further only at the places where two bytes can
  start a signature, and the rules added under `[app] behavior = "13.1"` no
  longer cost anything under `"13.0"`. The verdicts do not change. On hosted
  runners, screening a small form took 6 to 8 % less time than before under
  the 13.0 rules and about 11 % less under 13.1, and 1 MiB of JSON 17 to 25 %
  less.
