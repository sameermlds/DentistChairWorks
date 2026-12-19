//! Safe CSV export with spreadsheet formula injection neutralization.

pub fn sanitize_csv_cell(value: &str) -> String {
    let trimmed_start = value.trim_start();
    if let Some(first) = trimmed_start.chars().next() {
        if matches!(first, '=' | '+' | '-' | '@' | '\t' | '\r') {
            return format!("'{value}");
        }
    }
    value.to_string()
}

pub fn build_csv(headers: &[&str], rows: &[Vec<String>]) -> Result<String, String> {
    let mut wtr = csv::Writer::from_writer(vec![]);
    wtr.write_record(headers).map_err(|e| e.to_string())?;
    for row in rows {
        let safe: Vec<String> = row.iter().map(|c| sanitize_csv_cell(c)).collect();
        wtr.write_record(&safe).map_err(|e| e.to_string())?;
    }
    let data = wtr.into_inner().map_err(|e| e.to_string())?;
    String::from_utf8(data).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_formula_escape() {
        assert_eq!(sanitize_csv_cell("=CMD|' /C calc'!A0"), "'=CMD|' /C calc'!A0");
        assert_eq!(sanitize_csv_cell("+1234"), "'+1234");
        assert_eq!(sanitize_csv_cell("@SUM(A1:A2)"), "'@SUM(A1:A2)");
        assert_eq!(sanitize_csv_cell("Normal text"), "Normal text");
    }
}
