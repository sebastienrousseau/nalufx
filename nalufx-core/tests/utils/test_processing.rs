// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Price processing and date formatting, through the public interface.

use nalufx::services::processing_svc::{align_returns, calculate_daily_returns};
use nalufx::utils::date::{format_date, validate_date};

#[test]
fn daily_returns_come_from_valid_prices_only() {
    let r = calculate_daily_returns(&[100.0, 110.0, 99.0]).unwrap();
    assert!((r[0] - 0.1).abs() < 1e-12 && (r[1] + 0.1).abs() < 1e-12);
    assert!(calculate_daily_returns(&[100.0, f64::NAN]).is_err());
}

#[test]
fn series_align_on_their_shared_tail() {
    let m = align_returns(&[vec![0.1, 0.2, 0.3], vec![0.5, 0.6]]).unwrap();
    assert_eq!(m.column(0).to_vec(), vec![0.2, 0.3]);
    assert!(align_returns(&[vec![0.1], vec![0.2, 0.3]]).is_err());
    assert!(align_returns(&[]).is_err());
}

/// Years past four digits carry their sign, as ISO 8601 expands them.
#[test]
fn dates_format_as_iso_8601_with_expanded_years_signed() {
    assert_eq!(format_date(validate_date("2024-01-05").unwrap()), "2024-01-05");
    assert_eq!(format_date(validate_date("+10000-01-05").unwrap()), "+10000-01-05");
}
