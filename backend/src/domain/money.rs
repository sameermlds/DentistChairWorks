//! Exact integer money & tax calculations in paise, milli-units, and basis points.
//! Zero floating point arithmetic is used anywhere in financial logic.

use serde::{Deserialize, Serialize};

/// Round integer division numerator / denominator using half-away-from-zero.
pub fn div_round_i128(num: i128, den: i128) -> i128 {
    assert!(den > 0, "denominator must be positive");
    if num >= 0 {
        (num + den / 2) / den
    } else {
        -((-num + den / 2) / den)
    }
}

/// Multiply rate_paise by quantity_milli / 1000, rounded half-away-from-zero.
pub fn line_gross_paise(unit_rate_paise: i64, quantity_milli: i64) -> i64 {
    let raw = (unit_rate_paise as i128) * (quantity_milli as i128);
    div_round_i128(raw, 1000) as i64
}

/// Apply basis-point percentage to an amount in paise.
pub fn apply_bps(amount_paise: i64, bps: i64) -> i64 {
    let raw = (amount_paise as i128) * (bps as i128);
    div_round_i128(raw, 10_000) as i64
}

/// Allocate an invoice-level discount proportionally across lines, reconciling final paise to last line.
pub fn allocate_discount_paise(line_grosses: &[i64], total_discount_paise: i64) -> Vec<i64> {
    if line_grosses.is_empty() || total_discount_paise <= 0 {
        return vec![0; line_grosses.len()];
    }
    let total_gross: i128 = line_grosses.iter().map(|v| *v as i128).sum();
    if total_gross <= 0 {
        return vec![0; line_grosses.len()];
    }
    let clamped = (total_discount_paise as i128).min(total_gross) as i64;
    let mut allocated = vec![0i64; line_grosses.len()];
    let mut running = 0i64;
    for (idx, gross) in line_grosses.iter().enumerate() {
        if idx + 1 == line_grosses.len() {
            allocated[idx] = (clamped - running).max(0).min(*gross);
        } else {
            let share = div_round_i128((*gross as i128) * (clamped as i128), total_gross) as i64;
            let safe = share.min(*gross);
            allocated[idx] = safe;
            running += safe;
        }
    }
    allocated
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaxLineResult {
    pub gross_paise: i64,
    pub discount_paise: i64,
    pub taxable_paise: i64,
    pub exempt_paise: i64,
    pub cgst_bps: i64,
    pub sgst_bps: i64,
    pub igst_bps: i64,
    pub cgst_paise: i64,
    pub sgst_paise: i64,
    pub igst_paise: i64,
    pub line_total_paise: i64,
}

/// Compute line GST according to tax profile and whether supply is inter-state.
/// Supports both tax-exclusive and tax-inclusive pricing in exact integer paise.
pub fn compute_tax_line(
    gross_paise: i64,
    discount_paise: i64,
    tax_treatment: &str,
    cgst_bps: i64,
    sgst_bps: i64,
    igst_bps: i64,
    price_includes_tax: bool,
    is_interstate: bool,
) -> TaxLineResult {
    let net_after_disc = (gross_paise - discount_paise).max(0);
    if tax_treatment != "taxable" {
        return TaxLineResult {
            gross_paise,
            discount_paise,
            taxable_paise: 0,
            exempt_paise: net_after_disc,
            cgst_bps: 0,
            sgst_bps: 0,
            igst_bps: 0,
            cgst_paise: 0,
            sgst_paise: 0,
            igst_paise: 0,
            line_total_paise: net_after_disc,
        };
    }

    let (eff_cgst, eff_sgst, eff_igst) = if is_interstate {
        let rate = if igst_bps > 0 {
            igst_bps
        } else {
            cgst_bps + sgst_bps
        };
        (0, 0, rate)
    } else {
        (cgst_bps, sgst_bps, 0)
    };
    let total_bps = eff_cgst + eff_sgst + eff_igst;

    if total_bps == 0 {
        return TaxLineResult {
            gross_paise,
            discount_paise,
            taxable_paise: net_after_disc,
            exempt_paise: 0,
            cgst_bps: 0,
            sgst_bps: 0,
            igst_bps: 0,
            cgst_paise: 0,
            sgst_paise: 0,
            igst_paise: 0,
            line_total_paise: net_after_disc,
        };
    }

    if price_includes_tax {
        // Back-calculate base taxable value: taxable = round(net * 10000 / (10000 + total_bps))
        let taxable = div_round_i128((net_after_disc as i128) * 10_000, (10_000 + total_bps) as i128) as i64;
        let total_tax = net_after_disc - taxable;
        let (cgst, sgst, igst) = if is_interstate {
            (0, 0, total_tax)
        } else {
            let c = div_round_i128((total_tax as i128) * (eff_cgst as i128), total_bps as i128) as i64;
            let s = total_tax - c; // reconcile final paise
            (c, s, 0)
        };
        TaxLineResult {
            gross_paise,
            discount_paise,
            taxable_paise: taxable,
            exempt_paise: 0,
            cgst_bps: eff_cgst,
            sgst_bps: eff_sgst,
            igst_bps: eff_igst,
            cgst_paise: cgst,
            sgst_paise: sgst,
            igst_paise: igst,
            line_total_paise: net_after_disc,
        }
    } else {
        let cgst = apply_bps(net_after_disc, eff_cgst);
        let sgst = apply_bps(net_after_disc, eff_sgst);
        let igst = apply_bps(net_after_disc, eff_igst);
        TaxLineResult {
            gross_paise,
            discount_paise,
            taxable_paise: net_after_disc,
            exempt_paise: 0,
            cgst_bps: eff_cgst,
            sgst_bps: eff_sgst,
            igst_bps: eff_igst,
            cgst_paise: cgst,
            sgst_paise: sgst,
            igst_paise: igst,
            line_total_paise: net_after_disc + cgst + sgst + igst,
        }
    }
}

/// Round invoice total to nearest rupee (100 paise) and return (rounded_total, round_off_paise).
pub fn round_to_rupee(total_paise: i64) -> (i64, i64) {
    let rem = total_paise % 100;
    let rounded = if rem >= 50 {
        total_paise + (100 - rem)
    } else {
        total_paise - rem
    };
    (rounded, rounded - total_paise)
}

/// Format paise using Indian digit grouping (e.g. ₹1,23,456.50).
pub fn format_inr(paise: i64) -> String {
    let neg = paise < 0;
    let abs = paise.abs();
    let rupees = abs / 100;
    let p = abs % 100;
    let s = rupees.to_string();
    let grouped = if s.len() <= 3 {
        s
    } else {
        let last3 = &s[s.len() - 3..];
        let rest = &s[..s.len() - 3];
        let mut rev_chunks = Vec::new();
        let bytes = rest.as_bytes();
        let mut i = bytes.len();
        while i > 0 {
            let start = i.saturating_sub(2);
            rev_chunks.push(std::str::from_utf8(&bytes[start..i]).unwrap_or(""));
            i = start;
        }
        rev_chunks.reverse();
        format!("{},{}", rev_chunks.join(","), last3)
    };
    if neg {
        format!("-₹{grouped}.{p:02}")
    } else {
        format!("₹{grouped}.{p:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_indian_formatting() {
        assert_eq!(format_inr(0), "₹0.00");
        assert_eq!(format_inr(150000), "₹1,500.00");
        assert_eq!(format_inr(12345650), "₹1,23,456.50");
        assert_eq!(format_inr(-50025), "-₹500.25");
    }

    #[test]
    fn test_tax_exclusive_and_inclusive() {
        let ex = compute_tax_line(100_000, 0, "taxable", 900, 900, 1800, false, false);
        assert_eq!(ex.cgst_paise, 9_000);
        assert_eq!(ex.sgst_paise, 9_000);
        assert_eq!(ex.line_total_paise, 118_000);

        let inc = compute_tax_line(118_000, 0, "taxable", 900, 900, 1800, true, false);
        assert_eq!(inc.taxable_paise, 100_000);
        assert_eq!(inc.cgst_paise + inc.sgst_paise, 18_000);
        assert_eq!(inc.line_total_paise, 118_000);
    }

    #[test]
    fn test_discount_allocation_reconciles() {
        let alloc = allocate_discount_paise(&[100_000, 100_000, 100_000], 100);
        assert_eq!(alloc.iter().sum::<i64>(), 100);
        assert_eq!(alloc, vec![33, 33, 34]);
    }
}
